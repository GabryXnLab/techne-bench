//! Utilità di visita condivise da `flow` e `prov`.

use std::collections::HashMap;

use crate::ir::{Arg, BinOp, Expr, Function, Lit, Pattern, Place, Stmt, StmtKind};

/// Tetti dell'espansione delle funzioni locali in `flow` e `prov`: `f1` che chiama due volte `f2`, che
/// chiama due volte `f3`…, costa 2^k. Oltre, la chiamata si tratta come ricorsiva.
pub(crate) const MAX_INLINE_DEPTH: usize = 64;
pub(crate) const MAX_INLININGS: usize = 10_000;

/// Funzioni dichiarate (anche `const f = () => …`) per nome, ovunque nel programma.
pub(crate) fn collect_funcs<'a>(body: &'a [Stmt], out: &mut HashMap<&'a str, &'a Function>) {
    for s in body {
        match &s.kind {
            StmtKind::Function(f) => {
                if let Some(n) = &f.name {
                    out.insert(n, f);
                }
                collect_funcs(&f.body, out);
            }
            StmtKind::Let { pat: Pattern::Ident(n), init: Some(Expr::Lambda(f)), .. } => {
                out.insert(n, f);
                collect_funcs(&f.body, out);
            }
            StmtKind::If { then, els, .. } => {
                collect_funcs(then, out);
                collect_funcs(els, out);
            }
            StmtKind::For { init, body, .. } => {
                collect_funcs(init, out);
                collect_funcs(body, out);
            }
            StmtKind::ForOf { body, .. } | StmtKind::ForIn { body, .. } | StmtKind::While { body, .. } | StmtKind::Block(body) => {
                collect_funcs(body, out)
            }
            StmtKind::Switch { cases, .. } => cases.iter().for_each(|c| collect_funcs(&c.body, out)),
            StmtKind::Try { body, catch, finally } => {
                collect_funcs(body, out);
                if let Some(c) = catch {
                    collect_funcs(&c.body, out);
                }
                collect_funcs(finally, out);
            }
            _ => {}
        }
    }
}

pub(crate) fn root_var(e: &Expr) -> Option<&str> {
    match e {
        Expr::Var(n) => Some(n),
        Expr::Field { obj, .. } | Expr::Index { obj, .. } => root_var(obj),
        _ => None,
    }
}

pub(crate) fn times(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    a.zip(b).map(|(x, y)| x.saturating_mul(y))
}

pub(crate) fn array_len(items: &[Arg]) -> Option<u32> {
    items.iter().all(|a| matches!(a, Arg::Value(_))).then_some(items.len() as u32)
}

pub(crate) fn array_len_opt(e: &Expr) -> Option<u32> {
    match e {
        Expr::Array(items) => array_len(items),
        _ => None,
    }
}

/// Giri di `for (let i = a; i < b; i++)` (e le varianti `<=`, `>`, `>=`, `i--`) con estremi letterali.
pub(crate) fn for_count(init: &[Stmt], test: &Option<Expr>, update: &Option<Expr>) -> Option<u32> {
    let [Stmt { kind: StmtKind::Let { pat: Pattern::Ident(i), init: Some(Expr::Lit(Lit::Num(a))), .. }, .. }] = init else {
        return None;
    };
    let Some(Expr::Binary { op, left, right }) = test else { return None };
    let (Expr::Var(t), Expr::Lit(Lit::Num(b))) = (&**left, &**right) else { return None };
    let Some(Expr::Update { target: Place::Var(u), increment, .. }) = update else { return None };
    if t != i || u != i {
        return None;
    }
    let n = match (op, increment) {
        (BinOp::Lt, true) => (b - a).ceil(),
        (BinOp::Le, true) => (b - a).floor() + 1.0,
        (BinOp::Gt, false) => (a - b).ceil(),
        (BinOp::Ge, false) => (a - b).floor() + 1.0,
        _ => return None,
    };
    (n.is_finite() && n < 1e6).then(|| n.max(0.0) as u32)
}
