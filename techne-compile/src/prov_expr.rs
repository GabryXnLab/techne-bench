//! Valutazione delle espressioni della provenienza (vedi `prov`).

use crate::ir::{Arg, BinOp, Expr, Function, Lit, Place, Prop, PropKey, UnaryOp};
use crate::prov_stmt::Cx;
use crate::prov_val::Val;
use crate::scan::{MAX_INLINE_DEPTH, MAX_INLININGS};
use crate::prov::Origin;
use techne_core::tokens;

const PRINT: &[&str] = &["log", "info", "warn", "error"];
const MUTATORS: &[&str] = &["push", "unshift", "splice", "set", "add", "append", "extend"];
/// Metodi che selezionano o riordinano senza cambiare i valori: l'origine resta quella degli elementi.
const KEEPS: &[&str] = &["filter", "find", "slice", "sort", "reverse", "at", "flat", "concat"];

pub(crate) fn stringy(e: &Expr) -> bool {
    match e {
        Expr::Lit(Lit::Str(_)) | Expr::Template { .. } => true,
        Expr::Binary { op: BinOp::Add, left, right } => stringy(left) || stringy(right),
        _ => false,
    }
}


impl<'a> Cx<'a> {
    pub(crate) fn eval(&mut self, e: &'a Expr) -> Val {
        match e {
            Expr::Lit(Lit::Num(n)) => Val::literal(vec![*n]),
            Expr::Lit(Lit::Str(s)) => Val::literal(tokens(s).iter().map(|t| t.value).collect()),
            Expr::Lit(_) | Expr::Global(_) | Expr::Lambda(_) => Val::literal(vec![]),
            Expr::Var(n) => self.lookup(n).cloned().unwrap_or_else(|| Val::literal(vec![])),
            Expr::Template { quasis, exprs } => {
                let mut v = Val::literal(quasis.iter().flat_map(|q| tokens(q).into_iter().map(|t| t.value)).collect());
                exprs.iter().for_each(|x| {
                    let xv = self.eval(x);
                    v.merge(xv);
                });
                v
            }
            Expr::Array(items) => {
                let vs: Vec<Val> = self.arg_vals(items);
                Val::union(vs)
            }
            Expr::Object(props) => {
                let mut vs = Vec::new();
                for p in props {
                    match p {
                        Prop::Init { key, value } => {
                            if let PropKey::Computed(k) = key {
                                self.eval(k);
                            }
                            vs.push(self.eval(value));
                        }
                        Prop::Spread(x) => vs.push(self.eval(x)),
                    }
                }
                Val::union(vs)
            }
            Expr::ToolCall { id, args, .. } => {
                self.arg_vals(args);
                Val { origins: vec![Origin::Tool { call: *id, path: Vec::new() }], lits: Default::default() }
            }
            Expr::Call { callee, args, .. } => self.call(callee, args),
            Expr::New { args, .. } => {
                let vs = self.arg_vals(args);
                Val::computed(vs)
            }
            Expr::Field { obj, name, .. } => self.eval(obj).project(name),
            Expr::Index { obj, index, .. } => {
                let seg = match &**index {
                    Expr::Lit(Lit::Num(n)) if n.fract() == 0.0 => format!("{}", *n as i64),
                    Expr::Lit(Lit::Str(s)) => s.clone(),
                    other => {
                        self.eval(other);
                        "*".to_string()
                    }
                };
                self.eval(obj).project(&seg)
            }
            Expr::Unary { op, expr } => {
                let v = self.eval(expr);
                match (op, &**expr) {
                    (UnaryOp::Neg | UnaryOp::Plus, Expr::Lit(Lit::Num(_))) => v,
                    _ => Val::computed([v]),
                }
            }
            Expr::Binary { op, left, right } => {
                let (l, r) = (self.eval(left), self.eval(right));
                if *op == BinOp::Add && (stringy(left) || stringy(right)) { Val::union([l, r]) } else { Val::computed([l, r]) }
            }
            Expr::Logical { left, right, .. } => {
                let (l, r) = (self.eval(left), self.branched(|c| c.eval(right)));
                Val::union([l, r])
            }
            Expr::Cond { test, then, els } => {
                self.eval(test);
                let (a, b) = self.branched(|c| (c.eval(then), c.eval(els)));
                Val::union([a, b])
            }
            Expr::Await(x) => self.eval(x),
            Expr::Assign { target, op, value } => self.assign(target, *op, value),
            Expr::Update { target, .. } => {
                let cur = match target {
                    Place::Var(n) => self.lookup(n).cloned().unwrap_or_default(),
                    Place::Field { obj, .. } | Place::Index { obj, .. } => self.eval(obj),
                };
                let v = Val::computed([cur]);
                if let Place::Var(n) = target {
                    self.set_var(n, v.clone(), false);
                }
                v
            }
        }
    }

    pub(crate) fn arg_vals(&mut self, args: &'a [Arg]) -> Vec<Val> {
        let mut vals = Vec::new();
        let mut lambdas = Vec::new();
        for a in args {
            let (Arg::Value(e) | Arg::Spread(e)) = a;
            match e {
                Expr::Lambda(f) => lambdas.push(&**f),
                _ => vals.push(self.eval(e)),
            }
        }
        let shared = Val::union(vals.clone());
        for f in lambdas {
            self.lambda(f, &shared);
        }
        vals
    }

    /// Esegue il corpo con i parametri legati a `param`; restituisce l'unione dei `return`.
    pub(crate) fn lambda(&mut self, f: &'a Function, param: &Val) -> Val {
        self.fn_depth += 1;
        let r = self.scoped(|c| {
            for p in f.params.iter().chain(f.rest.as_deref()) {
                c.bind(p, param);
            }
            c.rets.push(Val::default());
            c.branched(|c| c.block(&f.body));
            c.rets.pop().unwrap_or_default()
        });
        self.fn_depth -= 1;
        Val::union([r])
    }

    pub(crate) fn call(&mut self, callee: &'a Expr, args: &'a [Arg]) -> Val {
        match callee {
            Expr::Var(n) => {
                if let Some((name, f)) = self.funcs.get_key_value(n.as_str()).map(|(k, v)| (*k, *v)) {
                    return self.inline(name, f, args);
                }
                let vs = self.arg_vals(args);
                Val::computed(vs)
            }
            Expr::Global(g) => {
                let vs = self.arg_vals(args);
                if g == "print" {
                    vs.into_iter().for_each(|v| self.print(v));
                    return Val::literal(vec![]);
                }
                // `Number(x)`, `String(x)`, `parseFloat(x)`: cambiano il tipo, non il valore.
                Val::union(vs.into_iter().take(1))
            }
            Expr::Field { obj, name, .. } => self.method(obj, name, args),
            other => {
                let c = self.eval(other);
                let mut vs = self.arg_vals(args);
                vs.push(c);
                Val::computed(vs)
            }
        }
    }

    pub(crate) fn method(&mut self, obj: &'a Expr, name: &str, args: &'a [Arg]) -> Val {
        if let Expr::Global(g) = obj {
            let vs = self.arg_vals(args);
            return match (g.as_str(), name) {
                ("console", n) if PRINT.contains(&n) => {
                    vs.into_iter().for_each(|v| self.print(v));
                    Val::literal(vec![])
                }
                ("Math", _) => Val::computed(vs),
                _ => Val::union(vs.into_iter().take(1)),
            };
        }
        let recv = self.eval(obj);
        let lambda = args.iter().find_map(|a| match a {
            Arg::Value(Expr::Lambda(f)) => Some(&**f),
            _ => None,
        });
        let mut others = Vec::new();
        for a in args {
            if let Arg::Value(e) | Arg::Spread(e) = a
                && !matches!(e, Expr::Lambda(_))
            {
                others.push(self.eval(e));
            }
        }
        if let Some(f) = lambda {
            let ret = self.lambda(f, &recv.project("*"));
            return match name {
                "map" | "flatMap" => ret,
                "reduce" => Val::computed([recv, ret]),
                n if KEEPS.contains(&n) => recv,
                _ => Val::computed([recv, ret]),
            };
        }
        if MUTATORS.contains(&name) {
            self.touch(obj, Val::union(others));
            return Val::literal(vec![]);
        }
        // Metodi sulle stringhe e sui numeri (`toFixed`, `join`, `trim`…): il valore è ancora suo.
        let mut v = recv;
        others.into_iter().filter(|_| name == "concat").for_each(|o| v.merge(o));
        v
    }

    pub(crate) fn inline(&mut self, name: &'a str, f: &'a Function, args: &'a [Arg]) -> Val {
        let per_arg = self.arg_vals(args);
        let all = Val::union(per_arg.clone());
        if self.active.contains(&name) || self.active.len() >= MAX_INLINE_DEPTH || self.inlined >= MAX_INLININGS {
            return Val::computed([all]);
        }
        self.inlined += 1;
        self.active.push(name);
        self.fn_depth += 1;
        let spread = args.iter().any(|a| matches!(a, Arg::Spread(_)));
        let ret = self.scoped(|c| {
            for (i, p) in f.params.iter().enumerate() {
                let v = if spread { all.clone() } else { per_arg.get(i).cloned().unwrap_or_default() };
                c.bind(p, &v);
            }
            if let Some(r) = f.rest.as_deref() {
                c.bind(r, &all);
            }
            c.rets.push(Val::default());
            c.block(&f.body);
            c.rets.pop().unwrap_or_default()
        });
        self.fn_depth -= 1;
        self.active.pop();
        Val::union([ret])
    }
}
