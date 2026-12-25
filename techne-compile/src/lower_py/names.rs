//! I nomi che un corpo assegna e quelli da dichiarare in testa al suo ambito.
//!
//! Python ha l'ambito di funzione, l'IR (come JavaScript) quello di blocco. La prima assegnazione di un nome è
//! la sua dichiarazione: basta finché ogni uso successivo sta nello stesso blocco o sotto. Altrimenti il nome
//! va dichiarato in testa, o flusso e provenienza perdono il legame fra chi lo scrive e chi lo legge.

use std::collections::{BTreeSet, HashMap, HashSet};

use ruff_python_ast::visitor::{Visitor, walk_expr, walk_stmt};
use ruff_python_ast::{Comprehension, ExceptHandler, Expr as PyExpr, Parameters, Stmt};

pub(super) struct Names {
    /// Con il numero di assegnazioni, senza entrare nelle funzioni annidate.
    pub(super) assigned: HashMap<String, u32>,
    /// Da dichiarare in testa all'ambito, in ordine alfabetico.
    pub(super) hoisted: BTreeSet<String>,
}

pub(super) fn param_names(p: &Parameters) -> Vec<String> {
    p.iter_non_variadic_params()
        .map(|x| x.parameter.name.to_string())
        .chain(p.vararg.iter().map(|v| v.name.to_string()))
        .chain(p.kwarg.iter().map(|v| v.name.to_string()))
        .collect()
}

/// L'ambito di una funzione con i suoi `params`, o del modulo.
pub(super) fn scope(params: &[String], stmts: &[Stmt], module: bool) -> Names {
    let mut assigned = assigned(stmts);
    let mut h = Hoist { local: params.to_vec(), blocks: vec![0], ..Hoist::default() };
    h.visit_body(stmts);
    for n in &h.walrus {
        *assigned.entry(n.clone()).or_default() += 2;
    }
    if module {
        // `global x` in una funzione fa di `x` un nome del modulo anche se il modulo non lo assegna mai.
        for n in &h.nested_global {
            *assigned.entry(n.clone()).or_default() += 2;
        }
    } else {
        h.outer.iter().for_each(|n| {
            assigned.remove(n);
        });
    }
    let hoisted = h
        .uncovered
        .iter()
        .chain(&h.walrus)
        .chain(&h.nested_global)
        .chain(&h.nested_nonlocal)
        .filter(|n| assigned.contains_key(*n) && !params.contains(n) && !h.defs.contains(*n))
        .cloned()
        .collect();
    Names { assigned, hoisted }
}

/// Percorre il corpo nell'ordine di esecuzione e segna gli usi che la dichiarazione non copre.
#[derive(Default)]
struct Hoist {
    /// Blocchi aperti, dal più esterno.
    blocks: Vec<u32>,
    last_block: u32,
    /// Blocco della prima assegnazione di ogni nome.
    declared: HashMap<String, u32>,
    /// Nomi legati solo nel blocco in corso: variabile di `for`, `except … as`, parametri.
    local: Vec<String>,
    /// Nomi di funzioni annidate, lambda e comprehension: non sono quelli di questo ambito.
    shadow: Vec<String>,
    /// Profondità di `def` e `lambda`.
    depth: u32,
    uncovered: HashSet<String>,
    walrus: HashSet<String>,
    defs: HashSet<String>,
    /// `global`/`nonlocal` di questo corpo.
    outer: HashSet<String>,
    nested_global: HashSet<String>,
    nested_nonlocal: HashSet<String>,
}

fn has(v: &[String], n: &str) -> bool {
    v.iter().any(|x| x == n)
}

impl Hoist {
    fn visible(&self, block: u32) -> bool {
        self.blocks.contains(&block)
    }

    fn read(&mut self, n: &str) {
        if has(&self.shadow, n) || has(&self.local, n) || self.declared.get(n).is_some_and(|b| self.visible(*b)) {
            return;
        }
        self.uncovered.insert(n.to_string());
    }

    fn write(&mut self, n: &str) {
        if has(&self.shadow, n) {
            return;
        }
        match self.declared.get(n) {
            Some(b) => {
                if !self.visible(*b) && !has(&self.local, n) {
                    self.uncovered.insert(n.to_string());
                }
            }
            None => {
                let here = self.blocks.last().copied().unwrap_or_default();
                self.declared.insert(n.to_string(), here);
            }
        }
    }

    fn store(&mut self, t: &PyExpr) {
        match t {
            PyExpr::Name(n) => self.write(n.id.as_str()),
            PyExpr::Tuple(x) => x.elts.iter().for_each(|e| self.store(e)),
            PyExpr::List(x) => x.elts.iter().for_each(|e| self.store(e)),
            PyExpr::Starred(s) => self.store(&s.value),
            // `d["k"] = v` e `o.a = v` leggono la base.
            other => self.visit_expr(other),
        }
    }

    fn block(&mut self, f: impl FnOnce(&mut Self)) {
        let mark = self.local.len();
        self.last_block += 1;
        self.blocks.push(self.last_block);
        f(self);
        self.blocks.pop();
        self.local.truncate(mark);
    }

    fn function(&mut self, locals: impl IntoIterator<Item = String>, f: impl FnOnce(&mut Self)) {
        let mark = self.shadow.len();
        self.shadow.extend(locals);
        self.depth += 1;
        self.block(f);
        self.depth -= 1;
        self.shadow.truncate(mark);
    }

    fn comprehension<'a>(&mut self, gens: &'a [Comprehension], elts: [Option<&'a PyExpr>; 2]) {
        // L'iterabile più esterno si valuta fuori dalla comprehension.
        if let Some(g) = gens.first() {
            self.visit_expr(&g.iter);
        }
        let mark = self.shadow.len();
        for (i, g) in gens.iter().enumerate() {
            if i > 0 {
                self.visit_expr(&g.iter);
            }
            let mut names = HashMap::new();
            target(&g.target, &mut names);
            self.shadow.extend(names.into_keys());
            g.ifs.iter().for_each(|c| self.visit_expr(c));
        }
        elts.into_iter().flatten().for_each(|e| self.visit_expr(e));
        self.shadow.truncate(mark);
    }
}

impl<'a> Visitor<'a> for Hoist {
    fn visit_stmt(&mut self, s: &'a Stmt) {
        match s {
            Stmt::Assign(a) => {
                self.visit_expr(&a.value);
                a.targets.iter().for_each(|t| self.store(t));
            }
            Stmt::AugAssign(a) => {
                self.visit_expr(&a.target);
                self.visit_expr(&a.value);
                self.store(&a.target);
            }
            Stmt::AnnAssign(a) => {
                if let Some(v) = &a.value {
                    self.visit_expr(v);
                    self.store(&a.target);
                }
            }
            Stmt::For(f) => {
                self.visit_expr(&f.iter);
                self.block(|h| {
                    let mut names = HashMap::new();
                    target(&f.target, &mut names);
                    for n in names.into_keys() {
                        // Un nome già dichiarato altrove riceve il valore del ciclo: è una scrittura.
                        if h.declared.get(&n).is_some_and(|b| !h.visible(*b)) {
                            h.uncovered.insert(n.clone());
                        }
                        h.local.push(n);
                    }
                    h.visit_body(&f.body);
                });
                self.block(|h| h.visit_body(&f.orelse));
            }
            Stmt::While(w) => {
                self.visit_expr(&w.test);
                self.block(|h| h.visit_body(&w.body));
                self.block(|h| h.visit_body(&w.orelse));
            }
            Stmt::If(i) => {
                self.visit_expr(&i.test);
                self.block(|h| h.visit_body(&i.body));
                for c in &i.elif_else_clauses {
                    if let Some(t) = &c.test {
                        self.visit_expr(t);
                    }
                    self.block(|h| h.visit_body(&c.body));
                }
            }
            Stmt::Try(t) => {
                self.block(|h| h.visit_body(&t.body));
                for ExceptHandler::ExceptHandler(x) in &t.handlers {
                    self.block(|h| {
                        h.local.extend(x.name.iter().map(ToString::to_string));
                        h.visit_body(&x.body);
                    });
                }
                self.block(|h| h.visit_body(&t.orelse));
                self.block(|h| h.visit_body(&t.finalbody));
            }
            Stmt::FunctionDef(f) => {
                f.parameters.iter_non_variadic_params().filter_map(|p| p.default.as_deref()).for_each(|d| self.visit_expr(d));
                if self.depth == 0 {
                    self.defs.insert(f.name.to_string());
                }
                self.write(f.name.as_str());
                let mut locals = assigned(&f.body);
                for s in &f.body {
                    match s {
                        Stmt::Global(g) => g.names.iter().for_each(|n| {
                            locals.remove(n.as_str());
                        }),
                        Stmt::Nonlocal(g) => g.names.iter().for_each(|n| {
                            locals.remove(n.as_str());
                        }),
                        _ => {}
                    }
                }
                let locals = locals.into_keys().chain(param_names(&f.parameters));
                self.function(locals, |h| h.visit_body(&f.body));
            }
            Stmt::Global(g) => {
                let set = if self.depth == 0 { &mut self.outer } else { &mut self.nested_global };
                set.extend(g.names.iter().map(ToString::to_string));
            }
            Stmt::Nonlocal(g) => {
                let set = if self.depth == 0 { &mut self.outer } else { &mut self.nested_nonlocal };
                set.extend(g.names.iter().map(ToString::to_string));
            }
            other => walk_stmt(self, other),
        }
    }

    fn visit_expr(&mut self, e: &'a PyExpr) {
        match e {
            PyExpr::Name(n) => self.read(n.id.as_str()),
            PyExpr::Named(n) => {
                self.visit_expr(&n.value);
                if let PyExpr::Name(t) = &*n.target
                    && self.depth == 0
                {
                    self.walrus.insert(t.id.to_string());
                }
            }
            PyExpr::Lambda(l) => {
                let params = l.parameters.as_deref();
                if let Some(p) = params {
                    p.iter_non_variadic_params().filter_map(|x| x.default.as_deref()).for_each(|d| self.visit_expr(d));
                }
                self.function(params.map(param_names).unwrap_or_default(), |h| h.visit_expr(&l.body));
            }
            PyExpr::ListComp(c) => self.comprehension(&c.generators, [Some(&c.elt), None]),
            PyExpr::SetComp(c) => self.comprehension(&c.generators, [Some(&c.elt), None]),
            PyExpr::Generator(c) => self.comprehension(&c.generators, [Some(&c.elt), None]),
            PyExpr::DictComp(c) => self.comprehension(&c.generators, [c.key.as_deref(), Some(&c.value)]),
            other => walk_expr(self, other),
        }
    }
}

fn bump(out: &mut HashMap<String, u32>, n: &str) {
    *out.entry(n.to_string()).or_default() += 1;
}

pub(super) fn target(e: &PyExpr, out: &mut HashMap<String, u32>) {
    match e {
        PyExpr::Name(n) => bump(out, n.id.as_str()),
        PyExpr::Tuple(t) => t.elts.iter().for_each(|x| target(x, out)),
        PyExpr::List(t) => t.elts.iter().for_each(|x| target(x, out)),
        PyExpr::Starred(s) => target(&s.value, out),
        _ => {}
    }
}

fn assigned(stmts: &[Stmt]) -> HashMap<String, u32> {
    let mut out = HashMap::new();
    walk(stmts, &mut out);
    out
}

fn walk(stmts: &[Stmt], out: &mut HashMap<String, u32>) {
    for s in stmts {
        match s {
            Stmt::Assign(a) => a.targets.iter().for_each(|t| target(t, out)),
            Stmt::AugAssign(a) => {
                target(&a.target, out);
                // Una `x += 1` è una seconda assegnazione: `x` non è una costante.
                target(&a.target, out);
            }
            Stmt::AnnAssign(a) if a.value.is_some() => target(&a.target, out),
            Stmt::FunctionDef(f) => bump(out, f.name.as_str()),
            Stmt::For(f) => {
                target(&f.target, out);
                target(&f.target, out);
                walk(&f.body, out);
                walk(&f.orelse, out);
            }
            Stmt::While(w) => {
                walk(&w.body, out);
                walk(&w.orelse, out);
            }
            Stmt::If(i) => {
                walk(&i.body, out);
                i.elif_else_clauses.iter().for_each(|c| walk(&c.body, out));
            }
            Stmt::Try(t) => {
                walk(&t.body, out);
                for ExceptHandler::ExceptHandler(h) in &t.handlers {
                    if let Some(n) = &h.name {
                        bump(out, n.as_str());
                        bump(out, n.as_str());
                    }
                    walk(&h.body, out);
                }
                walk(&t.orelse, out);
                walk(&t.finalbody, out);
            }
            _ => {}
        }
    }
}
