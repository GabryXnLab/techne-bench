//! Valutazione delle espressioni del grafo del flusso (vedi `flow`).

use crate::flow::{CallNode, Cx, Deps, HOF, MUTATORS};
use crate::ir::{Arg, Expr, Function, Place, Prop, PropKey};
use crate::scan::{MAX_INLINE_DEPTH, MAX_INLININGS, array_len, root_var};
use techne_core::Effect;

impl<'a> Cx<'a> {
    pub(crate) fn args(&mut self, args: &'a [Arg]) -> Deps {
        let mut d = Deps::new();
        let mut lambdas = Vec::new();
        for a in args {
            let (Arg::Value(e) | Arg::Spread(e)) = a;
            match e {
                Expr::Lambda(f) => lambdas.push(&**f),
                _ => d.extend(self.eval(e)),
            }
        }
        for f in lambdas {
            let r = self.lambda(f, &d, None);
            d.extend(r);
        }
        d
    }

    /// Esegue il corpo di una funzione anonima per ogni elemento: un ciclo, `n` giri se noti.
    pub(crate) fn lambda(&mut self, f: &'a Function, params: &Deps, n: Option<u32>) -> Deps {
        self.scoped(|c| {
            for p in f.params.iter().chain(f.rest.as_deref()) {
                c.bind(p, params, None);
            }
            c.rets.push(Deps::new());
            c.looped(n, |c| c.block(&f.body));
            c.rets.pop().unwrap_or_default()
        })
    }

    pub(crate) fn inline(&mut self, name: &'a str, f: &'a Function, args: &'a [Arg]) -> Deps {
        let per_arg: Vec<Deps> = args
            .iter()
            .map(|a| {
                let (Arg::Value(e) | Arg::Spread(e)) = a;
                self.eval(e)
            })
            .collect();
        let all: Deps = per_arg.iter().flatten().copied().collect();
        if self.active.contains(&name) || self.active.len() >= MAX_INLINE_DEPTH || self.inlined >= MAX_INLININGS {
            self.total = None;
            return all;
        }
        self.inlined += 1;
        self.active.push(name);
        let ret = self.scoped(|c| {
            for (i, p) in f.params.iter().enumerate() {
                let d = if args.iter().any(|a| matches!(a, Arg::Spread(_))) { all.clone() } else { per_arg.get(i).cloned().unwrap_or_default() };
                c.bind(p, &d, None);
            }
            if let Some(r) = f.rest.as_deref() {
                c.bind(r, &all, None);
            }
            c.rets.push(Deps::new());
            c.block(&f.body);
            c.rets.pop().unwrap_or_default()
        });
        self.active.pop();
        ret
    }

    pub(crate) fn eval(&mut self, e: &'a Expr) -> Deps {
        match e {
            Expr::Lit(_) | Expr::Global(_) | Expr::Lambda(_) => Deps::new(),
            Expr::Var(n) => self.lookup(n).map(|i| i.deps.clone()).unwrap_or_default(),
            Expr::Template { exprs, .. } => exprs.iter().flat_map(|x| self.eval(x)).collect(),
            Expr::Array(items) => self.args(items),
            Expr::Object(props) => {
                let mut d = Deps::new();
                for p in props {
                    match p {
                        Prop::Init { key, value } => {
                            if let PropKey::Computed(k) = key {
                                d.extend(self.eval(k));
                            }
                            d.extend(self.eval(value));
                        }
                        Prop::Spread(x) => d.extend(self.eval(x)),
                    }
                }
                d
            }
            Expr::ToolCall { id, line, tool, args } => self.tool_call(*id, *line, tool, args),
            Expr::Call { callee, args, .. } => self.call(callee, args),
            Expr::New { args, .. } => self.args(args),
            Expr::Field { obj, .. } => self.eval(obj),
            Expr::Index { obj, index, .. } => {
                let mut d = self.eval(obj);
                d.extend(self.eval(index));
                d
            }
            Expr::Unary { expr, .. } | Expr::Await(expr) => self.eval(expr),
            Expr::Binary { left, right, .. } => {
                let mut d = self.eval(left);
                d.extend(self.eval(right));
                d
            }
            Expr::Logical { left, right, .. } => {
                let l = self.eval(left);
                let r = self.branch(&l, |c| c.eval(right));
                l.union(&r).copied().collect()
            }
            Expr::Cond { test, then, els } => {
                let t = self.eval(test);
                let (a, b) = self.branch(&t, |c| (c.eval(then), c.eval(els)));
                t.into_iter().chain(a).chain(b).collect()
            }
            Expr::Assign { target, op, value } => self.assign(target, *op, value),
            Expr::Update { target, .. } => match target {
                Place::Var(n) => self.lookup(n).map(|i| i.deps.clone()).unwrap_or_default(),
                Place::Field { obj, .. } | Place::Index { obj, .. } => self.eval(obj),
            },
        }
    }

    pub(crate) fn tool_call(&mut self, id: u32, line: u32, tool: &str, args: &'a [Arg]) -> Deps {
        let mut deps = self.args(args);
        deps.extend(&self.ctrl);
        deps.remove(&id);
        self.total = self.total.zip(self.mult).map(|(a, b)| a.saturating_add(b));
        let effect = self.tools.get(tool).map_or(Effect::Write, |t| t.effect);
        match self.nodes.get_mut(&id) {
            Some(n) => {
                n.deps.extend(deps);
                n.deps.sort_unstable();
                n.deps.dedup();
                n.in_loop |= self.in_loop;
                n.conditional &= self.cond;
            }
            None => {
                self.order.push(id);
                let node = CallNode {
                    id,
                    line,
                    tool: tool.to_string(),
                    deps: deps.into_iter().collect(),
                    in_loop: self.in_loop,
                    conditional: self.cond,
                    effect,
                };
                self.nodes.insert(id, node);
            }
        }
        Deps::from([id])
    }

    pub(crate) fn call(&mut self, callee: &'a Expr, args: &'a [Arg]) -> Deps {
        if let Expr::Var(n) = callee
            && let Some((name, f)) = self.funcs.get_key_value(n.as_str()).map(|(k, v)| (*k, *v))
        {
            return self.inline(name, f, args);
        }
        let Expr::Field { obj, name, .. } = callee else {
            let mut d = self.eval(callee);
            d.extend(self.args(args));
            return d;
        };
        let mut d = self.eval(obj);
        let lambda = args.iter().find_map(|a| match a {
            Arg::Value(Expr::Lambda(f)) => Some(&**f),
            _ => None,
        });
        if let (Some(f), true) = (lambda, HOF.contains(&name.as_str())) {
            let n = match &**obj {
                Expr::Array(items) => array_len(items),
                Expr::Var(v) => self.lookup(v).and_then(|i| i.len),
                _ => None,
            };
            for a in args {
                if let Arg::Value(e) | Arg::Spread(e) = a
                    && !matches!(e, Expr::Lambda(_))
                {
                    d.extend(self.eval(e));
                }
            }
            let r = self.lambda(f, &d, n);
            d.extend(r);
            return d;
        }
        let ad = self.args(args);
        if MUTATORS.contains(&name.as_str())
            && let Some(r) = root_var(obj)
        {
            self.union_var(r, &ad);
        }
        d.extend(ad);
        d
    }
}
