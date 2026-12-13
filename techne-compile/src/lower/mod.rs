//! Dall'AST di oxc all'IR. Una chiamata a un nome libero (non dichiarato nel programma né globale della
//! lingua) è una chiamata di strumento: così il compilatore non ha bisogno del catalogo, che entra solo
//! nel controllo (K2.3).

mod expr;
mod stmt;

use std::collections::HashSet;

use oxc_allocator::Allocator;
use oxc_ast::ast::{BindingPattern, PropertyKey, Statement};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::{GetSpan, SourceType, Span};

use crate::ir::{Expr, Lit, PatProp, Pattern, Program, PropKey, SourceLang};
use crate::{CompileError, ErrorKind};

/// Globali del sottoinsieme TS: mai strumenti. `Date` resta fuori (orologio: la riesecuzione deve dare
/// gli stessi valori).
const GLOBALS: &[&str] = &[
    "console", "JSON", "Math", "Object", "Array", "Number", "String", "Boolean", "Promise", "parseFloat",
    "parseInt", "isNaN", "isFinite", "Error", "TypeError", "RangeError", "Map", "Set",
];

/// Classi ammesse dopo `new`.
const NEW_CLASSES: &[&str] = &["Error", "TypeError", "RangeError", "Map", "Set", "Array"];

pub(crate) fn typescript(src: &str) -> Result<Program, Vec<CompileError>> {
    let allocator = Allocator::default();
    // Modulo, non script: `await` al primo livello è ammesso (import/export restano rifiutati dopo).
    let source_type = SourceType::ts().with_module(true);
    let options = ParseOptions { allow_return_outside_function: true, ..ParseOptions::default() };
    let parsed = Parser::new(&allocator, src, source_type).with_options(options).parse();
    let mut cx = Lower::new(src);
    if !parsed.diagnostics.is_empty() {
        for d in &parsed.diagnostics {
            let line = d.labels.first().map_or(1, |l| cx.line_at(l.offset()));
            cx.errors.push(CompileError { line, kind: ErrorKind::Syntax, message: d.message.to_string(), allowed: None });
        }
        return Err(cx.errors);
    }
    let body = cx.block(&parsed.program.body);
    if cx.errors.is_empty() {
        Ok(Program { lang: SourceLang::TypeScript, body, tool_calls: cx.next_call })
    } else {
        cx.errors.sort_by_key(|e| e.line);
        Err(cx.errors)
    }
}

pub(crate) struct Lower<'s> {
    src: &'s str,
    line_starts: Vec<u32>,
    scopes: Vec<HashSet<String>>,
    next_call: u32,
    errors: Vec<CompileError>,
}

impl<'s> Lower<'s> {
    fn new(src: &'s str) -> Self {
        let line_starts = std::iter::once(0)
            .chain(src.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i as u32 + 1))
            .collect();
        Self { src, line_starts, scopes: Vec::new(), next_call: 0, errors: Vec::new() }
    }

    fn line_at(&self, offset: u32) -> u32 {
        self.line_starts.partition_point(|&s| s <= offset) as u32
    }

    fn line(&self, span: Span) -> u32 {
        self.line_at(span.start)
    }

    fn text(&self, span: Span) -> &'s str {
        self.src.get(span.start as usize..span.end as usize).unwrap_or("")
    }

    fn unsupported(&mut self, span: Span, what: &str, allowed: &'static str) {
        let line = self.line(span);
        self.errors.push(CompileError {
            line,
            kind: ErrorKind::Unsupported,
            message: format!("{what} non è nel sottoinsieme ammesso"),
            allowed: Some(allowed),
        });
    }

    fn declared(&self, name: &str) -> bool {
        self.scopes.iter().rev().any(|s| s.contains(name))
    }

    fn declare(&mut self, name: &str) {
        if let Some(s) = self.scopes.last_mut() {
            s.insert(name.to_string());
        }
    }

    /// Un nome libero letto come valore: globale, letterale o errore.
    fn free_name(&mut self, name: &str, span: Span) -> Expr {
        match name {
            "undefined" => Expr::Lit(Lit::Undefined),
            "NaN" => Expr::Lit(Lit::Num(f64::NAN)),
            "Infinity" => Expr::Lit(Lit::Num(f64::INFINITY)),
            _ if GLOBALS.contains(&name) => Expr::Global(name.to_string()),
            _ => {
                let line = self.line(span);
                self.errors.push(CompileError {
                    line,
                    kind: ErrorKind::Unbound,
                    message: format!("«{name}» non è dichiarato"),
                    allowed: Some("dichiara la variabile con const/let prima di usarla; gli strumenti si chiamano, es. nome({…})"),
                });
                Expr::Lit(Lit::Undefined)
            }
        }
    }

    /// Un blocco con il suo ambito: i nomi dichiarati ovunque nel blocco valgono dall'inizio
    /// (sollevamento delle funzioni; chiusure che usano un `const` dichiarato più sotto).
    fn block(&mut self, stmts: &[Statement<'_>]) -> Vec<crate::ir::Stmt> {
        let mut scope = HashSet::new();
        for s in stmts {
            stmt::declared_names(s, &mut scope);
        }
        self.scopes.push(scope);
        let out = stmts.iter().filter_map(|s| self.stmt(s)).collect();
        self.scopes.pop();
        out
    }

    fn pattern(&mut self, p: &BindingPattern<'_>) -> Pattern {
        match p {
            BindingPattern::BindingIdentifier(id) => {
                self.declare(id.name.as_str());
                Pattern::Ident(id.name.to_string())
            }
            BindingPattern::ObjectPattern(o) => {
                let props = o
                    .properties
                    .iter()
                    .map(|bp| PatProp { key: self.key(&bp.key, bp.computed), value: self.pattern(&bp.value) })
                    .collect();
                let rest = o.rest.as_ref().and_then(|r| match &r.argument {
                    BindingPattern::BindingIdentifier(id) => {
                        self.declare(id.name.as_str());
                        Some(id.name.to_string())
                    }
                    other => {
                        self.unsupported(other.span(), "un resto annidato", "const { a, ...resto } = oggetto");
                        None
                    }
                });
                Pattern::Object { props, rest }
            }
            BindingPattern::ArrayPattern(a) => {
                let items = a.elements.iter().map(|e| e.as_ref().map(|p| self.pattern(p))).collect();
                let rest = a.rest.as_ref().map(|r| Box::new(self.pattern(&r.argument)));
                Pattern::Array { items, rest }
            }
            BindingPattern::AssignmentPattern(ap) => {
                let pat = Box::new(self.pattern(&ap.left));
                Pattern::Default { pat, value: self.expr(&ap.right) }
            }
        }
    }

    fn key(&mut self, k: &PropertyKey<'_>, computed: bool) -> PropKey {
        match k {
            PropertyKey::StaticIdentifier(id) => PropKey::Name(id.name.to_string()),
            PropertyKey::PrivateIdentifier(p) => {
                self.unsupported(p.span, "un campo privato", "chiavi normali: { nome: valore }");
                PropKey::Name(p.name.to_string())
            }
            _ => {
                let e = k.to_expression();
                if !computed {
                    if let oxc_ast::ast::Expression::StringLiteral(s) = e {
                        return PropKey::Name(s.value.display().to_string());
                    }
                    if let oxc_ast::ast::Expression::NumericLiteral(n) = e {
                        return PropKey::Name(n.value.to_string());
                    }
                }
                PropKey::Computed(Box::new(self.expr(e)))
            }
        }
    }
}
