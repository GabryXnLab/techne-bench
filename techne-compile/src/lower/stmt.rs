use std::collections::HashSet;

use oxc_ast::ast::{
    BindingPattern, ForStatementInit, ForStatementLeft, Function as OxcFunction, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_span::GetSpan;

use super::Lower;
use crate::ir::{Catch, Function, Pattern, Stmt, StmtKind, SwitchCase};

/// Nomi che un'istruzione dichiara nel blocco che la contiene.
pub(super) fn declared_names(s: &Statement<'_>, out: &mut HashSet<String>) {
    match s {
        Statement::VariableDeclaration(v) => {
            for d in &v.declarations {
                binding_names(&d.id, out);
            }
        }
        Statement::FunctionDeclaration(f) => {
            if let Some(id) = &f.id {
                out.insert(id.name.to_string());
            }
        }
        _ => {}
    }
}

fn binding_names(p: &BindingPattern<'_>, out: &mut HashSet<String>) {
    match p {
        BindingPattern::BindingIdentifier(id) => {
            out.insert(id.name.to_string());
        }
        BindingPattern::ObjectPattern(o) => {
            o.properties.iter().for_each(|bp| binding_names(&bp.value, out));
            if let Some(r) = &o.rest {
                binding_names(&r.argument, out);
            }
        }
        BindingPattern::ArrayPattern(a) => {
            a.elements.iter().flatten().for_each(|e| binding_names(e, out));
            if let Some(r) = &a.rest {
                binding_names(&r.argument, out);
            }
        }
        BindingPattern::AssignmentPattern(ap) => binding_names(&ap.left, out),
    }
}

impl Lower<'_> {
    /// `None` per le istruzioni che non producono nulla (tipi, `;` vuoto) o che sono già errori.
    pub(super) fn stmt(&mut self, s: &Statement<'_>) -> Option<Stmt> {
        let line = self.line(s.span());
        let kind = match s {
            Statement::EmptyStatement(_)
            | Statement::TSTypeAliasDeclaration(_)
            | Statement::TSInterfaceDeclaration(_) => return None,
            Statement::ExpressionStatement(e) => match self.expr(&e.expression) {
                crate::ir::Expr::Assign { target, op, value } => StmtKind::Assign { target, op, value: *value },
                other => StmtKind::Expr(other),
            },
            Statement::VariableDeclaration(v) => return self.var_decl(v, line),
            Statement::FunctionDeclaration(f) => StmtKind::Function(self.function(f)),
            Statement::BlockStatement(b) => StmtKind::Block(self.block(&b.body)),
            Statement::IfStatement(i) => StmtKind::If {
                test: self.expr(&i.test),
                then: self.body(&i.consequent),
                els: i.alternate.as_ref().map(|a| self.body(a)).unwrap_or_default(),
            },
            Statement::ForStatement(f) => {
                self.scopes.push(HashSet::new());
                let init = match &f.init {
                    None => Vec::new(),
                    Some(ForStatementInit::VariableDeclaration(v)) => self.var_decl(v, line).into_iter().collect(),
                    Some(other) => {
                        let e = self.expr(other.to_expression());
                        vec![Stmt { line, kind: StmtKind::Expr(e) }]
                    }
                };
                let test = f.test.as_ref().map(|e| self.expr(e));
                let update = f.update.as_ref().map(|e| self.expr(e));
                let body = self.body(&f.body);
                self.scopes.pop();
                StmtKind::For { init, test, update, body }
            }
            Statement::ForOfStatement(f) => {
                if f.r#await {
                    self.unsupported(f.span, "`for await`", "for (const x of await Promise.all(lista)) {…}");
                }
                let iter = self.expr(&f.right);
                self.scopes.push(HashSet::new());
                let pat = self.for_left(&f.left);
                let body = self.body(&f.body);
                self.scopes.pop();
                StmtKind::ForOf { pat, iter, body }
            }
            Statement::ForInStatement(f) => {
                let obj = self.expr(&f.right);
                self.scopes.push(HashSet::new());
                let pat = self.for_left(&f.left);
                let body = self.body(&f.body);
                self.scopes.pop();
                StmtKind::ForIn { pat, obj, body }
            }
            Statement::WhileStatement(w) => {
                StmtKind::While { test: self.expr(&w.test), body: self.body(&w.body), do_while: false }
            }
            Statement::DoWhileStatement(w) => {
                let body = self.body(&w.body);
                StmtKind::While { test: self.expr(&w.test), body, do_while: true }
            }
            Statement::SwitchStatement(sw) => {
                let disc = self.expr(&sw.discriminant);
                self.scopes.push(HashSet::new());
                let cases = sw
                    .cases
                    .iter()
                    .map(|c| SwitchCase {
                        test: c.test.as_ref().map(|t| self.expr(t)),
                        body: c.consequent.iter().filter_map(|s| self.stmt(s)).collect(),
                    })
                    .collect();
                self.scopes.pop();
                StmtKind::Switch { disc, cases }
            }
            Statement::TryStatement(t) => {
                let body = self.block(&t.block.body);
                let catch = t.handler.as_ref().map(|h| {
                    self.scopes.push(HashSet::new());
                    let param = h.param.as_ref().map(|p| self.pattern(&p.pattern));
                    let body = self.block(&h.body.body);
                    self.scopes.pop();
                    Catch { param, body }
                });
                let finally = t.finalizer.as_ref().map(|f| self.block(&f.body)).unwrap_or_default();
                StmtKind::Try { body, catch, finally }
            }
            Statement::ReturnStatement(r) => StmtKind::Return(r.argument.as_ref().map(|e| self.expr(e))),
            Statement::ThrowStatement(t) => StmtKind::Throw(self.expr(&t.argument)),
            Statement::BreakStatement(b) => {
                if let Some(l) = &b.label {
                    self.unsupported(l.span, "un'etichetta", "break senza etichetta, o una funzione con return");
                }
                StmtKind::Break
            }
            Statement::ContinueStatement(c) => {
                if let Some(l) = &c.label {
                    self.unsupported(l.span, "un'etichetta", "continue senza etichetta");
                }
                StmtKind::Continue
            }
            Statement::LabeledStatement(l) => {
                self.unsupported(l.span, "un'istruzione etichettata", "cicli senza etichette; per uscire da più cicli una funzione con return");
                return None;
            }
            Statement::ClassDeclaration(c) => {
                self.unsupported(c.span, "una classe", "funzioni (function f(x) {…}) e oggetti letterali ({ a: 1 })");
                return None;
            }
            Statement::ImportDeclaration(_)
            | Statement::ExportNamedDeclaration(_)
            | Statement::ExportDefaultDeclaration(_)
            | Statement::ExportAllDeclaration(_)
            | Statement::TSImportEqualsDeclaration(_)
            | Statement::TSExportAssignment(_) => {
                self.unsupported(s.span(), "import/export", "nessun import: gli strumenti sono funzioni già disponibili, es. nome({…})");
                return None;
            }
            other => {
                let what = match other {
                    Statement::TSEnumDeclaration(_) => "un enum",
                    Statement::WithStatement(_) => "`with`",
                    Statement::DebuggerStatement(_) => "`debugger`",
                    _ => "questa dichiarazione",
                };
                self.unsupported(other.span(), what, "const, let, function, if, for, while, try/catch");
                return None;
            }
        };
        Some(Stmt { line, kind })
    }

    /// Corpo di un `if`/ciclo: un blocco o una sola istruzione.
    fn body(&mut self, s: &Statement<'_>) -> Vec<Stmt> {
        match s {
            Statement::BlockStatement(b) => self.block(&b.body),
            other => self.block(std::slice::from_ref(other)),
        }
    }

    fn var_decl(&mut self, v: &VariableDeclaration<'_>, line: u32) -> Option<Stmt> {
        let mutable = match v.kind {
            VariableDeclarationKind::Const => false,
            VariableDeclarationKind::Let | VariableDeclarationKind::Var => true,
            VariableDeclarationKind::Using | VariableDeclarationKind::AwaitUsing => {
                self.unsupported(v.span, "`using`", "const x = …");
                return None;
            }
        };
        if v.kind == VariableDeclarationKind::Var {
            let mut names = HashSet::new();
            v.declarations.iter().for_each(|d| binding_names(&d.id, &mut names));
            // Un `var` di blocco è della funzione: nell'IR nascerebbe una variabile nuova che copre la prima.
            let outer = &self.scopes[..self.scopes.len().saturating_sub(1)];
            if names.iter().any(|n| outer.iter().any(|s| s.contains(n))) {
                self.unsupported(v.span, "un `var` che ridichiara un nome di un blocco esterno", "x = … senza var, o let con un altro nome");
            }
        }
        let mut out: Vec<Stmt> = v
            .declarations
            .iter()
            .map(|d| {
                let init = d.init.as_ref().map(|e| self.expr(e));
                let pat = self.pattern(&d.id);
                Stmt { line: self.line(d.span), kind: StmtKind::Let { pat, init, mutable } }
            })
            .collect();
        if out.len() == 1 { out.pop() } else { Some(Stmt { line, kind: StmtKind::Block(out) }) }
    }

    fn for_left(&mut self, left: &ForStatementLeft<'_>) -> Pattern {
        match left {
            ForStatementLeft::VariableDeclaration(v) => match v.declarations.first() {
                Some(d) if v.declarations.len() == 1 => self.pattern(&d.id),
                _ => {
                    self.unsupported(v.span, "più variabili nel ciclo", "for (const x of lista)");
                    Pattern::Ident(String::new())
                }
            },
            other => match other.as_assignment_target().and_then(|t| t.get_identifier_name()) {
                Some(name) => Pattern::Ident(name.to_string()),
                None => {
                    self.unsupported(other.span(), "questa variabile del ciclo", "for (const x of lista)");
                    Pattern::Ident(String::new())
                }
            },
        }
    }

    pub(super) fn function(&mut self, f: &OxcFunction<'_>) -> Function {
        if f.generator {
            self.unsupported(f.span, "un generatore", "una funzione che restituisce una lista");
        }
        self.scopes.push(HashSet::new());
        let (params, rest) = self.params(&f.params);
        let body = f.body.as_ref().map(|b| self.block(&b.statements)).unwrap_or_default();
        self.scopes.pop();
        Function { name: f.id.as_ref().map(|i| i.name.to_string()), params, rest, body, is_async: f.r#async }
    }

    pub(super) fn params(&mut self, p: &oxc_ast::ast::FormalParameters<'_>) -> (Vec<Pattern>, Option<Box<Pattern>>) {
        let out: Vec<Pattern> = p
            .items
            .iter()
            .map(|fp| {
                let pat = self.pattern(&fp.pattern);
                match &fp.initializer {
                    Some(init) => Pattern::Default { pat: Box::new(pat), value: self.expr(init) },
                    None => pat,
                }
            })
            .collect();
        let rest = p.rest.as_ref().map(|r| Box::new(self.pattern(&r.rest.argument)));
        (out, rest)
    }
}
