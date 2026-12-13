//! Visita mutabile in pre-ordine di istruzioni ed espressioni (stesso ordine di `visit`), per le
//! analisi che devono anche correggere l'IR sul posto.

use crate::ir::{Arg, Expr, Function, Pattern, Place, Prop, PropKey, Stmt, StmtKind};

pub trait VisitMut {
    fn stmt(&mut self, _s: &mut Stmt) {}
    fn expr(&mut self, _e: &mut Expr) {}
}

pub fn stmts(v: &mut impl VisitMut, body: &mut [Stmt]) {
    for s in body {
        stmt(v, s);
    }
}

pub fn stmt(v: &mut impl VisitMut, s: &mut Stmt) {
    v.stmt(s);
    match &mut s.kind {
        StmtKind::Let { pat, init, .. } => {
            pattern(v, pat);
            if let Some(e) = init {
                expr(v, e);
            }
        }
        StmtKind::Assign { target, value, .. } => {
            place(v, target);
            expr(v, value);
        }
        StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::Return(Some(e)) => expr(v, e),
        StmtKind::If { test, then, els } => {
            expr(v, test);
            stmts(v, then);
            stmts(v, els);
        }
        StmtKind::For { init, test, update, body } => {
            stmts(v, init);
            for e in test.iter_mut().chain(update.iter_mut()) {
                expr(v, e);
            }
            stmts(v, body);
        }
        StmtKind::ForOf { pat, iter: e, body } | StmtKind::ForIn { pat, obj: e, body } => {
            expr(v, e);
            pattern(v, pat);
            stmts(v, body);
        }
        StmtKind::While { test, body, .. } => {
            expr(v, test);
            stmts(v, body);
        }
        StmtKind::Switch { disc, cases } => {
            expr(v, disc);
            for c in cases {
                if let Some(t) = &mut c.test {
                    expr(v, t);
                }
                stmts(v, &mut c.body);
            }
        }
        StmtKind::Try { body, catch, finally } => {
            stmts(v, body);
            if let Some(c) = catch {
                if let Some(p) = &mut c.param {
                    pattern(v, p);
                }
                stmts(v, &mut c.body);
            }
            stmts(v, finally);
        }
        StmtKind::Function(func) => function(v, func),
        StmtKind::Block(b) => stmts(v, b),
        StmtKind::Return(None) | StmtKind::Break | StmtKind::Continue => {}
    }
}

fn function(v: &mut impl VisitMut, func: &mut Function) {
    for p in func.params.iter_mut().chain(func.rest.as_deref_mut()) {
        pattern(v, p);
    }
    stmts(v, &mut func.body);
}

fn pattern(v: &mut impl VisitMut, p: &mut Pattern) {
    match p {
        Pattern::Ident(_) => {}
        Pattern::Object { props, .. } => {
            for pp in props {
                key(v, &mut pp.key);
                pattern(v, &mut pp.value);
            }
        }
        Pattern::Array { items, rest } => {
            items.iter_mut().flatten().for_each(|i| pattern(v, i));
            if let Some(r) = rest {
                pattern(v, r);
            }
        }
        Pattern::Default { pat, value } => {
            pattern(v, pat);
            expr(v, value);
        }
    }
}

fn place(v: &mut impl VisitMut, p: &mut Place) {
    match p {
        Place::Var(_) => {}
        Place::Field { obj, .. } => expr(v, obj),
        Place::Index { obj, index } => {
            expr(v, obj);
            expr(v, index);
        }
    }
}

fn key(v: &mut impl VisitMut, k: &mut PropKey) {
    if let PropKey::Computed(e) = k {
        expr(v, e);
    }
}

fn args(v: &mut impl VisitMut, a: &mut [Arg]) {
    for x in a {
        let (Arg::Value(e) | Arg::Spread(e)) = x;
        expr(v, e);
    }
}

pub fn expr(v: &mut impl VisitMut, e: &mut Expr) {
    v.expr(e);
    match e {
        Expr::Lit(_) | Expr::Var(_) | Expr::Global(_) => {}
        Expr::Template { exprs, .. } => exprs.iter_mut().for_each(|x| expr(v, x)),
        Expr::Array(items) => args(v, items),
        Expr::Object(props) => {
            for p in props {
                match p {
                    Prop::Init { key: k, value } => {
                        key(v, k);
                        expr(v, value);
                    }
                    Prop::Spread(x) => expr(v, x),
                }
            }
        }
        Expr::ToolCall { args: a, .. } | Expr::New { args: a, .. } => args(v, a),
        Expr::Call { callee, args: a, .. } => {
            expr(v, callee);
            args(v, a);
        }
        Expr::Field { obj, .. } => expr(v, obj),
        Expr::Index { obj, index, .. } => {
            expr(v, obj);
            expr(v, index);
        }
        Expr::Unary { expr: x, .. } | Expr::Await(x) => expr(v, x),
        Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
            expr(v, left);
            expr(v, right);
        }
        Expr::Cond { test, then, els } => {
            expr(v, test);
            expr(v, then);
            expr(v, els);
        }
        Expr::Lambda(func) => function(v, func),
        Expr::Assign { target, value, .. } => {
            place(v, target);
            expr(v, value);
        }
        Expr::Update { target, .. } => place(v, target),
    }
}
