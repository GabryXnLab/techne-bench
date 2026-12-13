//! Visita in pre-ordine di ogni espressione dell'IR, corpi delle funzioni compresi.

use crate::ir::{Arg, Expr, Function, Pattern, Place, Prop, PropKey, Stmt, StmtKind};

pub fn stmts(body: &[Stmt], f: &mut impl FnMut(&Expr)) {
    for s in body {
        stmt(s, f);
    }
}

pub fn stmt(s: &Stmt, f: &mut impl FnMut(&Expr)) {
    match &s.kind {
        StmtKind::Let { pat, init, .. } => {
            pattern(pat, f);
            if let Some(e) = init {
                expr(e, f);
            }
        }
        StmtKind::Assign { target, value, .. } => {
            place(target, f);
            expr(value, f);
        }
        StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::Return(Some(e)) => expr(e, f),
        StmtKind::If { test, then, els } => {
            expr(test, f);
            stmts(then, f);
            stmts(els, f);
        }
        StmtKind::For { init, test, update, body } => {
            stmts(init, f);
            test.iter().chain(update.iter()).for_each(|e| expr(e, f));
            stmts(body, f);
        }
        StmtKind::ForOf { pat, iter: e, body } | StmtKind::ForIn { pat, obj: e, body } => {
            expr(e, f);
            pattern(pat, f);
            stmts(body, f);
        }
        StmtKind::While { test, body, .. } => {
            expr(test, f);
            stmts(body, f);
        }
        StmtKind::Switch { disc, cases } => {
            expr(disc, f);
            for c in cases {
                if let Some(t) = &c.test {
                    expr(t, f);
                }
                stmts(&c.body, f);
            }
        }
        StmtKind::Try { body, catch, finally } => {
            stmts(body, f);
            if let Some(c) = catch {
                if let Some(p) = &c.param {
                    pattern(p, f);
                }
                stmts(&c.body, f);
            }
            stmts(finally, f);
        }
        StmtKind::Function(func) => function(func, f),
        StmtKind::Block(b) => stmts(b, f),
        StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
    }
}

fn function(func: &Function, f: &mut impl FnMut(&Expr)) {
    func.params.iter().chain(func.rest.as_deref()).for_each(|p| pattern(p, f));
    stmts(&func.body, f);
}

fn pattern(p: &Pattern, f: &mut impl FnMut(&Expr)) {
    match p {
        Pattern::Ident(_) => {}
        Pattern::Object { props, .. } => {
            for pp in props {
                key(&pp.key, f);
                pattern(&pp.value, f);
            }
        }
        Pattern::Array { items, rest } => {
            items.iter().flatten().for_each(|i| pattern(i, f));
            if let Some(r) = rest {
                pattern(r, f);
            }
        }
        Pattern::Default { pat, value } => {
            pattern(pat, f);
            expr(value, f);
        }
    }
}

fn place(p: &Place, f: &mut impl FnMut(&Expr)) {
    match p {
        Place::Var(_) => {}
        Place::Field { obj, .. } => expr(obj, f),
        Place::Index { obj, index } => {
            expr(obj, f);
            expr(index, f);
        }
    }
}

fn key(k: &PropKey, f: &mut impl FnMut(&Expr)) {
    if let PropKey::Computed(e) = k {
        expr(e, f);
    }
}

fn args(a: &[Arg], f: &mut impl FnMut(&Expr)) {
    for x in a {
        let (Arg::Value(e) | Arg::Spread(e)) = x;
        expr(e, f);
    }
}

pub fn expr(e: &Expr, f: &mut impl FnMut(&Expr)) {
    f(e);
    match e {
        Expr::Lit(_) | Expr::Var(_) | Expr::Global(_) => {}
        Expr::Template { exprs, .. } => exprs.iter().for_each(|x| expr(x, f)),
        Expr::Array(items) => args(items, f),
        Expr::Object(props) => {
            for p in props {
                match p {
                    Prop::Init { key: k, value } => {
                        key(k, f);
                        expr(value, f);
                    }
                    Prop::Spread(x) => expr(x, f),
                }
            }
        }
        Expr::ToolCall { args: a, .. } | Expr::New { args: a, .. } => args(a, f),
        Expr::Call { callee, args: a, .. } => {
            expr(callee, f);
            args(a, f);
        }
        Expr::Field { obj, .. } => expr(obj, f),
        Expr::Index { obj, index, .. } => {
            expr(obj, f);
            expr(index, f);
        }
        Expr::Unary { expr: x, .. } | Expr::Await(x) => expr(x, f),
        Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
            expr(left, f);
            expr(right, f);
        }
        Expr::Cond { test, then, els } => {
            expr(test, f);
            expr(then, f);
            expr(els, f);
        }
        Expr::Lambda(func) => function(func, f),
        Expr::Assign { target, value, .. } => {
            place(target, f);
            expr(value, f);
        }
        Expr::Update { target, .. } => place(target, f),
    }
}
