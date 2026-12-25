//! Dall'AST di `ruff_python_parser` (lo stesso parser di Monty) allo stesso IR del front-end TypeScript
//! (K2.6). Una chiamata a un nome libero (né assegnato nel programma né builtin) è una chiamata di
//! strumento; `strumento(x=1)` diventa l'argomento unico `{x: 1}`, come `strumento({x: 1})` in TypeScript.

mod expr;
mod names;
mod stmt;

use std::collections::{HashMap, HashSet};

use ruff_python_ast::Stmt as PyStmt;
use ruff_text_size::TextRange;

use crate::ir::{Expr, Lit, Pattern, Program, SourceLang, Stmt, StmtKind};
use crate::{CompileError, ErrorKind};

/// Builtin ed eccezioni di Python che il sottoinsieme ammette: mai strumenti.
const GLOBALS: &[&str] = &[
    "print", "len", "range", "sum", "min", "max", "abs", "round", "sorted", "reversed", "enumerate", "zip", "map",
    "filter", "any", "all", "str", "int", "float", "bool", "list", "dict", "set", "tuple", "isinstance", "repr",
    "format", "divmod", "pow", "next", "iter", "type", "hasattr", "getattr", "chr", "ord", "hex", "bin", "id",
    "Exception", "ValueError", "TypeError", "KeyError", "IndexError", "RuntimeError", "ZeroDivisionError",
    "AttributeError", "StopIteration", "AssertionError", "NotImplementedError", "ArithmeticError",
];

/// Moduli che Monty sa importare; il nome diventa un globale (`math` è lo stesso `Math` del front-end TS,
/// così provenienza e flusso trattano `math.sqrt` come `Math.sqrt`).
const MODULES: &[&str] = &["math", "json", "re", "sys", "typing", "asyncio", "itertools", "functools", "collections", "statistics", "datetime"];

pub(crate) fn python(src: &str) -> Result<Program, Vec<CompileError>> {
    let mut cx = Lower::new(src);
    let parsed = match ruff_python_parser::parse_module(src) {
        Ok(p) => p,
        Err(e) => {
            let line = cx.line(e.location);
            return Err(vec![CompileError { line, kind: ErrorKind::Syntax, message: e.error.to_string(), allowed: None }]);
        }
    };
    let module = parsed.into_syntax();
    cx.open_function(&[], &module.body, true);
    let body = cx.block(&module.body);
    let body = cx.close_function(1, body);
    if cx.errors.is_empty() {
        Ok(Program { lang: SourceLang::Python, body, tool_calls: cx.next_call })
    } else {
        cx.errors.sort_by_key(|e| e.line);
        Err(cx.errors)
    }
}

/// Ambito di una funzione (o del modulo, o di una lambda/comprehension): i nomi assegnati con quante volte,
/// e quali hanno già avuto la loro prima assegnazione (che diventa la dichiarazione dell'IR).
#[derive(Default)]
pub(crate) struct Scope {
    assigned: HashMap<String, u32>,
    seen: HashSet<String>,
    /// Per modulo e funzioni (non lambda né comprehension): i nomi da dichiarare in testa.
    declare: Option<Vec<String>>,
}

pub(crate) struct Lower {
    line_starts: Vec<u32>,
    scopes: Vec<Scope>,
    /// Nomi importati dai moduli ammessi: globali, mai strumenti.
    imported: HashSet<String>,
    next_call: u32,
    next_temp: u32,
    /// `except` aperti: il nome dell'eccezione e se un `raise` senza argomento lo usa.
    handlers: Vec<(String, bool)>,
    errors: Vec<CompileError>,
}

impl Lower {
    fn new(src: &str) -> Self {
        let line_starts = std::iter::once(0)
            .chain(src.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i as u32 + 1))
            .collect();
        Self { line_starts, scopes: Vec::new(), imported: HashSet::new(), next_call: 0, next_temp: 0, handlers: Vec::new(), errors: Vec::new() }
    }

    fn line(&self, r: TextRange) -> u32 {
        let off = r.start().to_u32();
        self.line_starts.partition_point(|&s| s <= off) as u32
    }

    fn unsupported(&mut self, r: TextRange, what: &str, allowed: &'static str) {
        let line = self.line(r);
        self.errors.push(CompileError {
            line,
            kind: ErrorKind::Unsupported,
            message: format!("{what} non è nel sottoinsieme ammesso"),
            allowed: Some(allowed),
        });
    }

    fn declared(&self, name: &str) -> bool {
        self.scopes.iter().any(|s| s.assigned.contains_key(name)) || self.imported.contains(name)
    }

    fn is_global(&self, name: &str) -> bool {
        GLOBALS.contains(&name) || self.imported.contains(name)
    }

    /// Un nome letto come valore: variabile, globale, letterale o errore.
    fn name(&mut self, name: &str, r: TextRange) -> Expr {
        if self.scopes.iter().any(|s| s.assigned.contains_key(name)) {
            return Expr::Var(name.to_string());
        }
        match name {
            "math" if self.imported.contains(name) => Expr::Global("Math".into()),
            _ if self.is_global(name) => Expr::Global(name.to_string()),
            _ => {
                let line = self.line(r);
                self.errors.push(CompileError {
                    line,
                    kind: ErrorKind::Unbound,
                    message: format!("«{name}» non è definito"),
                    allowed: Some("assegna la variabile prima di usarla; gli strumenti si chiamano per nome, es. nome(x=1)"),
                });
                Expr::Lit(Lit::Undefined)
            }
        }
    }

    fn block(&mut self, stmts: &[PyStmt]) -> Vec<Stmt> {
        stmts.iter().flat_map(|s| self.stmt(s)).collect()
    }

    /// Apre l'ambito di una funzione o del modulo: i nomi assegnati ovunque nel corpo valgono dall'inizio, e
    /// quelli da dichiarare in testa risultano già dichiarati.
    fn open_function(&mut self, params: &[String], stmts: &[PyStmt], module: bool) {
        let names = names::scope(params, stmts, module);
        let seen = names.hoisted.iter().cloned().collect();
        let declare = Some(names.hoisted.into_iter().collect());
        self.scopes.push(Scope { assigned: names.assigned, seen, declare });
    }

    /// Chiude l'ambito di `open_function` e antepone al corpo le sue dichiarazioni.
    fn close_function(&mut self, line: u32, mut body: Vec<Stmt>) -> Vec<Stmt> {
        let declare = self.scopes.pop().and_then(|s| s.declare).unwrap_or_default();
        let lets = declare.into_iter().map(|n| Stmt { line, kind: StmtKind::Let { pat: Pattern::Ident(n), init: None, mutable: true } });
        body.splice(0..0, lets);
        body
    }

    /// Ambito di una lambda, di una comprehension o dei parametri di una `def`: nomi già dichiarati.
    fn push_params(&mut self, names: impl IntoIterator<Item = String>) {
        let assigned: HashMap<String, u32> = names.into_iter().map(|n| (n, 2)).collect();
        let seen = assigned.keys().cloned().collect();
        self.scopes.push(Scope { assigned, seen, declare: None });
    }

    /// Una variabile del compilatore, dichiarata in testa alla funzione in corso.
    fn temp(&mut self) -> String {
        let name = format!("__py_cmp{}", self.next_temp);
        self.next_temp += 1;
        if let Some(d) = self.scopes.iter_mut().rev().find_map(|s| s.declare.as_mut()) {
            d.push(name.clone());
        }
        name
    }

    /// `name` è già dichiarato nel suo ambito?
    fn is_bound(&self, name: &str) -> bool {
        self.scopes.iter().rev().find(|s| s.assigned.contains_key(name)).is_some_and(|s| s.seen.contains(name))
    }

    /// Prima assegnazione di `name` nel suo ambito? Se sì la segna come vista; dice anche se sarà riassegnata.
    fn first_binding(&mut self, name: &str) -> Option<bool> {
        let scope = self.scopes.iter_mut().rev().find(|s| s.assigned.contains_key(name))?;
        let mutable = scope.assigned[name] > 1;
        scope.seen.insert(name.to_string()).then_some(mutable)
    }
}

pub(crate) fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_alphabetic() || f == '_') && c.all(|x| x.is_alphanumeric() || x == '_')
}
