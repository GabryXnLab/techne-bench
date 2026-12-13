//! I nomi che un corpo assegna (con il numero di assegnazioni), senza entrare nelle funzioni annidate.

use std::collections::HashMap;

use ruff_python_ast::{Expr as PyExpr, ExceptHandler, Stmt};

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

pub(super) fn assigned(stmts: &[Stmt]) -> HashMap<String, u32> {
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
