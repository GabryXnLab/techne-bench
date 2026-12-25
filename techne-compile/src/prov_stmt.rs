//! Passi sulle istruzioni della provenienza (vedi `prov`).

use std::collections::HashMap;

use crate::ir::{AssignOp, Expr, Function, Pattern, Place, PropKey, Stmt, StmtKind};
use crate::prov::{Printed, Output};
use crate::prov_val::Val;
use crate::scan::root_var;

#[derive(Default)]
pub(crate) struct Cx<'a> {
    pub(crate) funcs: HashMap<&'a str, &'a Function>,
    pub(crate) scopes: Vec<HashMap<String, Val>>,
    pub(crate) printed: Vec<Printed>,
    pub(crate) rets: Vec<Val>,
    pub(crate) active: Vec<&'a str>,
    /// Funzioni locali già espanse, contro [`crate::scan::MAX_INLININGS`].
    pub(crate) inlined: usize,
    pub(crate) line: u32,
    /// Funzioni (anche anonime) in corso: fuori da ogni funzione un `return` è l'uscita del programma.
    pub(crate) fn_depth: usize,
    /// Dentro un ramo o un ciclo un assegnamento aggiunge origini invece di sostituirle.
    pub(crate) branch_depth: usize,
}


impl<'a> Cx<'a> {
    pub(crate) fn lookup(&self, name: &str) -> Option<&Val> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    pub(crate) fn define(&mut self, name: &str, v: Val) {
        if let Some(s) = self.scopes.last_mut() {
            s.insert(name.to_string(), v);
        }
    }

    pub(crate) fn scoped<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.scopes.push(HashMap::new());
        let r = f(self);
        self.scopes.pop();
        r
    }

    pub(crate) fn branched<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.branch_depth += 1;
        let r = f(self);
        self.branch_depth -= 1;
        r
    }

    pub(crate) fn set_var(&mut self, name: &str, v: Val, replace: bool) {
        match self.scopes.iter_mut().rev().find_map(|s| s.get_mut(name)) {
            Some(slot) if replace => *slot = v,
            Some(slot) => slot.merge(v),
            None => self.define(name, v),
        }
    }

    pub(crate) fn bind(&mut self, p: &'a Pattern, v: &Val) {
        match p {
            Pattern::Ident(n) => self.define(n, v.clone()),
            Pattern::Object { props, rest } => {
                for pp in props {
                    let seg = match &pp.key {
                        PropKey::Name(k) => k.clone(),
                        PropKey::Computed(e) => {
                            self.eval(e);
                            "*".to_string()
                        }
                    };
                    self.bind(&pp.value, &v.project(&seg));
                }
                if let Some(r) = rest {
                    self.define(r, v.clone());
                }
            }
            Pattern::Array { items, rest } => {
                for (i, it) in items.iter().enumerate() {
                    if let Some(it) = it {
                        self.bind(it, &v.project(&i.to_string()));
                    }
                }
                if let Some(r) = rest {
                    self.bind(r, &v.project("*"));
                }
            }
            Pattern::Default { pat, value } => {
                let mut vv = v.clone();
                vv.merge(self.eval(value));
                self.bind(pat, &vv);
            }
        }
    }

    pub(crate) fn block(&mut self, body: &'a [Stmt]) {
        body.iter().for_each(|s| self.stmt(s));
    }

    pub(crate) fn stmt(&mut self, s: &'a Stmt) {
        self.line = s.line;
        match &s.kind {
            StmtKind::Let { pat, init, .. } => {
                let v = init.as_ref().map_or_else(|| Val::literal(vec![]), |e| self.eval(e));
                self.bind(pat, &v);
            }
            StmtKind::Assign { target, op, value } => {
                self.assign(target, *op, value);
            }
            StmtKind::Expr(e) | StmtKind::Throw(e) => {
                self.eval(e);
            }
            StmtKind::Return(e) => {
                let v = e.as_ref().map(|e| self.eval(e));
                match (v, self.fn_depth) {
                    (Some(v), 0) => self.print(v),
                    (Some(v), _) => {
                        if let Some(r) = self.rets.last_mut() {
                            r.merge(v);
                        }
                    }
                    (None, _) => {}
                }
            }
            StmtKind::If { test, then, els } => {
                self.eval(test);
                self.branched(|c| {
                    c.scoped(|c| c.block(then));
                    c.scoped(|c| c.block(els));
                });
            }
            StmtKind::For { init, test, update, body } => self.scoped(|c| {
                c.block(init);
                c.branched(|c| {
                    test.iter().chain(update.iter()).for_each(|e| {
                        c.eval(e);
                    });
                    c.scoped(|c| c.block(body));
                });
            }),
            StmtKind::ForOf { pat, iter, body } => {
                let v = self.eval(iter).project("*");
                self.scoped(|c| {
                    c.bind(pat, &v);
                    c.branched(|c| c.block(body));
                });
            }
            StmtKind::ForIn { pat, obj, body } => {
                self.eval(obj);
                self.scoped(|c| {
                    c.bind(pat, &Val::literal(vec![]));
                    c.branched(|c| c.block(body));
                });
            }
            StmtKind::While { test, body, .. } => self.branched(|c| {
                c.eval(test);
                c.scoped(|c| c.block(body));
            }),
            StmtKind::Switch { disc, cases } => {
                self.eval(disc);
                self.branched(|c| {
                    for case in cases {
                        if let Some(t) = &case.test {
                            c.eval(t);
                        }
                        c.scoped(|c| c.block(&case.body));
                    }
                });
            }
            StmtKind::Try { body, catch, finally } => {
                self.branched(|c| c.scoped(|c| c.block(body)));
                if let Some(ca) = catch {
                    self.branched(|c| {
                        c.scoped(|c| {
                            if let Some(p) = &ca.param {
                                c.bind(p, &Val::computed([]));
                            }
                            c.block(&ca.body);
                        })
                    });
                }
                self.scoped(|c| c.block(finally));
            }
            // L'IR usa `Block` anche per `const a = 1, b = 2`: senza scope proprio i nomi restano visibili.
            StmtKind::Block(b) => self.block(b),
            StmtKind::Function(_) | StmtKind::Break | StmtKind::Continue => {}
        }
    }

    pub(crate) fn print(&mut self, v: Val) {
        self.printed.push(Printed { output: Output { line: self.line, origins: v.origins }, lits: v.lits });
    }

    pub(crate) fn assign(&mut self, target: &'a Place, op: AssignOp, value: &'a Expr) -> Val {
        let v = self.eval(value);
        let replace = self.branch_depth == 0;
        match target {
            Place::Var(n) => {
                let nv = match op {
                    AssignOp::Set => v.clone(),
                    AssignOp::Arith(_) => Val::computed([self.lookup(n).cloned().unwrap_or_default(), v.clone()]),
                    AssignOp::Logical(_) => Val::union([self.lookup(n).cloned().unwrap_or_default(), v.clone()]),
                };
                self.set_var(n, nv, replace && op == AssignOp::Set);
            }
            Place::Field { obj, .. } => {
                self.eval(obj);
                self.touch(obj, v.clone());
            }
            Place::Index { obj, index } => {
                self.eval(obj);
                self.eval(index);
                self.touch(obj, v.clone());
            }
        }
        v
    }

    pub(crate) fn touch(&mut self, obj: &Expr, v: Val) {
        if let Some(r) = root_var(obj) {
            self.set_var(r, v, false);
        }
    }
}
