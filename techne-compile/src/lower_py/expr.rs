use ruff_python_ast::{
    self as ast, BoolOp, CmpOp, Comprehension, Expr as PyExpr, InterpolatedStringElement, Number, Operator, UnaryOp as PyUnary,
};
use ruff_text_size::Ranged;

use super::{Lower, is_ident};
use crate::ir::{Arg, AssignOp, BinOp, Expr, Function, Lit, LogicalOp, Pattern, Place, Prop, PropKey, Stmt, StmtKind, UnaryOp};

fn field(obj: Expr, name: &str) -> Expr {
    Expr::Field { obj: Box::new(obj), name: name.to_string(), optional: false }
}

pub(super) fn method(obj: Expr, name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call { callee: Box::new(field(obj, name)), args: args.into_iter().map(Arg::Value).collect(), optional: false }
}

/// Il testo di `e` è di sicuro una lista o una tupla: `+` la concatena, non somma.
pub(super) fn is_list(e: &PyExpr) -> bool {
    match e {
        PyExpr::List(_) | PyExpr::Tuple(_) | PyExpr::ListComp(_) => true,
        PyExpr::BinOp(b) => b.op == Operator::Add && (is_list(&b.left) || is_list(&b.right)),
        _ => false,
    }
}

/// Valutare `e` due volte cambierebbe il programma.
fn has_effects(e: &Expr) -> bool {
    let mut found = false;
    crate::visit::expr(e, &mut |x| {
        found |= matches!(x, Expr::ToolCall { .. } | Expr::Call { .. } | Expr::New { .. } | Expr::Assign { .. } | Expr::Await(_));
    });
    found
}

fn lambda(pat: Pattern, body: Expr, line: u32) -> Expr {
    Expr::Lambda(Box::new(Function {
        name: None,
        params: vec![pat],
        rest: None,
        body: vec![Stmt { line, kind: StmtKind::Return(Some(body)) }],
        is_async: false,
    }))
}

impl Lower {
    pub(super) fn expr(&mut self, e: &PyExpr) -> Expr {
        match e {
            PyExpr::BooleanLiteral(b) => Expr::Lit(Lit::Bool(b.value)),
            PyExpr::NoneLiteral(_) | PyExpr::EllipsisLiteral(_) => Expr::Lit(Lit::Null),
            PyExpr::NumberLiteral(n) => match &n.value {
                Number::Int(i) => Expr::Lit(Lit::Num(i.to_string().parse().unwrap_or(f64::NAN))),
                Number::Float(f) => Expr::Lit(Lit::Num(*f)),
                Number::Complex { .. } => {
                    self.unsupported(n.range, "un numero complesso", "numeri interi o decimali");
                    Expr::Lit(Lit::Undefined)
                }
            },
            PyExpr::StringLiteral(s) => Expr::Lit(Lit::Str(s.value.to_str().to_string())),
            PyExpr::FString(f) => self.fstring(f),
            PyExpr::Name(n) => self.name(n.id.as_str(), n.range),
            PyExpr::List(l) => Expr::Array(self.items(&l.elts)),
            PyExpr::Tuple(l) => Expr::Array(self.items(&l.elts)),
            PyExpr::Set(l) => Expr::New { class: "Set".into(), args: vec![Arg::Value(Expr::Array(self.items(&l.elts)))] },
            PyExpr::Dict(d) => Expr::Object(self.dict_items(&d.items)),
            PyExpr::ListComp(c) => self.comprehension(&c.generators, &c.elt),
            PyExpr::Generator(c) => self.comprehension(&c.generators, &c.elt),
            PyExpr::SetComp(c) => {
                let list = self.comprehension(&c.generators, &c.elt);
                Expr::New { class: "Set".into(), args: vec![Arg::Value(list)] }
            }
            PyExpr::DictComp(c) => {
                let Some(key) = &c.key else {
                    self.unsupported(c.range, "`**` in un dict comprehension", "{k: v for k, v in coppie}");
                    return Expr::Lit(Lit::Undefined);
                };
                let pair = PyExpr::Tuple(ast::ExprTuple {
                    node_index: Default::default(),
                    range: c.range,
                    elts: vec![(**key).clone(), (*c.value).clone()],
                    ctx: ast::ExprContext::Load,
                    parenthesized: true,
                });
                let entries = self.comprehension(&c.generators, &pair);
                method(Expr::Global("Object".into()), "fromEntries", vec![entries])
            }
            PyExpr::Attribute(a) => Expr::Field { obj: Box::new(self.expr(&a.value)), name: a.attr.to_string(), optional: false },
            PyExpr::Subscript(s) => self.subscript(s),
            PyExpr::Call(c) => self.call(c),
            PyExpr::BoolOp(b) => {
                let op = if b.op == BoolOp::And { LogicalOp::And } else { LogicalOp::Or };
                let mut it = b.values.iter().map(|v| self.expr(v));
                let first = it.next().unwrap_or(Expr::Lit(Lit::Undefined));
                it.fold(first, |l, r| Expr::Logical { op, left: Box::new(l), right: Box::new(r) })
            }
            PyExpr::BinOp(b) => self.binop(b),
            PyExpr::UnaryOp(u) => {
                let op = match u.op {
                    PyUnary::Not => UnaryOp::Not,
                    PyUnary::USub => UnaryOp::Neg,
                    PyUnary::UAdd => UnaryOp::Plus,
                    PyUnary::Invert => UnaryOp::BitNot,
                };
                Expr::Unary { op, expr: Box::new(self.expr(&u.operand)) }
            }
            PyExpr::Compare(c) => self.compare(c),
            PyExpr::If(i) => Expr::Cond {
                test: Box::new(self.expr(&i.test)),
                then: Box::new(self.expr(&i.body)),
                els: Box::new(self.expr(&i.orelse)),
            },
            PyExpr::Lambda(l) => self.lambda_expr(l),
            PyExpr::Await(a) => Expr::Await(Box::new(self.expr(&a.value))),
            PyExpr::Named(n) => {
                let PyExpr::Name(t) = &*n.target else { return Expr::Lit(Lit::Undefined) };
                Expr::Assign { target: Place::Var(t.id.to_string()), op: AssignOp::Set, value: Box::new(self.expr(&n.value)) }
            }
            other => {
                let (what, allowed) = match other {
                    PyExpr::Yield(_) | PyExpr::YieldFrom(_) => ("yield", "una funzione che restituisce una lista"),
                    PyExpr::BytesLiteral(_) => ("un letterale bytes", "stringhe normali"),
                    PyExpr::TString(_) => ("un t-string", "f\"testo {valore}\""),
                    PyExpr::Starred(_) => ("`*` fuori da una chiamata o da una lista", "f(*args), [*a, *b]"),
                    PyExpr::Slice(_) => ("una slice fuori da [ ]", "lista[a:b]"),
                    _ => ("questa espressione", "chiamate, letterali, operatori, comprehension"),
                };
                self.unsupported(other.range(), what, allowed);
                Expr::Lit(Lit::Undefined)
            }
        }
    }

    fn items(&mut self, elts: &[PyExpr]) -> Vec<Arg> {
        elts.iter()
            .map(|x| match x {
                PyExpr::Starred(s) => Arg::Spread(self.expr(&s.value)),
                other => Arg::Value(self.expr(other)),
            })
            .collect()
    }

    fn dict_items(&mut self, items: &[ast::DictItem]) -> Vec<Prop> {
        items
            .iter()
            .map(|it| match &it.key {
                None => Prop::Spread(self.expr(&it.value)),
                Some(PyExpr::StringLiteral(s)) => {
                    Prop::Init { key: PropKey::Name(s.value.to_str().to_string()), value: self.expr(&it.value) }
                }
                Some(k) => Prop::Init { key: PropKey::Computed(Box::new(self.expr(k))), value: self.expr(&it.value) },
            })
            .collect()
    }

    /// `r["dati"]` con una chiave che è un identificatore è l'accesso al campo `dati`, come `r.dati` in
    /// TypeScript: il controllo dei campi dell'esito lo vede.
    fn subscript(&mut self, s: &ast::ExprSubscript) -> Expr {
        let obj = Box::new(self.expr(&s.value));
        match &*s.slice {
            PyExpr::StringLiteral(k) if is_ident(k.value.to_str()) => {
                Expr::Field { obj, name: k.value.to_str().to_string(), optional: false }
            }
            PyExpr::Slice(sl) => {
                if sl.step.is_some() {
                    self.unsupported(sl.range, "una slice con passo", "lista[a:b]");
                }
                let bound = |cx: &mut Self, b: &Option<Box<PyExpr>>| b.as_ref().map_or(Expr::Lit(Lit::Undefined), |x| cx.expr(x));
                let (lo, hi) = (bound(self, &sl.lower), bound(self, &sl.upper));
                method(*obj, "slice", vec![lo, hi])
            }
            idx => Expr::Index { obj, index: Box::new(self.expr(idx)), optional: false },
        }
    }

    fn binop(&mut self, b: &ast::ExprBinOp) -> Expr {
        let (l, r) = (self.expr(&b.left), self.expr(&b.right));
        if b.op == Operator::Add && (is_list(&b.left) || is_list(&b.right)) {
            return method(l, "concat", vec![r]);
        }
        let op = match b.op {
            Operator::Add => BinOp::Add,
            Operator::Sub => BinOp::Sub,
            Operator::Mult => BinOp::Mul,
            Operator::Div => BinOp::Div,
            Operator::Mod => BinOp::Rem,
            Operator::Pow => BinOp::Pow,
            Operator::LShift => BinOp::Shl,
            Operator::RShift => BinOp::Shr,
            Operator::BitOr => BinOp::BitOr,
            Operator::BitXor => BinOp::BitXor,
            Operator::BitAnd => BinOp::BitAnd,
            Operator::FloorDiv => {
                let q = Expr::Binary { op: BinOp::Div, left: Box::new(l), right: Box::new(r) };
                return method(Expr::Global("Math".into()), "floor", vec![q]);
            }
            Operator::MatMult => {
                self.unsupported(b.range, "il prodotto `@`", "usa gli strumenti per le matrici");
                BinOp::Mul
            }
        };
        Expr::Binary { op, left: Box::new(l), right: Box::new(r) }
    }

    fn compare(&mut self, c: &ast::ExprCompare) -> Expr {
        let operands: Vec<Expr> = c.operands.iter().map(|o| self.expr(o)).collect();
        let mut operands = operands.into_iter();
        let mut left = operands.next().unwrap_or(Expr::Lit(Lit::Undefined));
        let mut parts = Vec::new();
        for (i, (op, mut right)) in c.ops.iter().zip(operands).enumerate() {
            // In `a < f() < b` il termine di mezzo si valuta una volta sola.
            let next = if i + 1 < c.ops.len() && has_effects(&right) {
                let t = self.temp();
                right = Expr::Assign { target: Place::Var(t.clone()), op: AssignOp::Set, value: Box::new(right) };
                Expr::Var(t)
            } else {
                right.clone()
            };
            let (l, r) = (Box::new(std::mem::replace(&mut left, next)), Box::new(right));
            let bin = |op| Expr::Binary { op, left: l.clone(), right: r.clone() };
            parts.push(match op {
                CmpOp::Eq => bin(BinOp::StrictEq),
                CmpOp::NotEq => bin(BinOp::StrictNe),
                CmpOp::Lt => bin(BinOp::Lt),
                CmpOp::LtE => bin(BinOp::Le),
                CmpOp::Gt => bin(BinOp::Gt),
                CmpOp::GtE => bin(BinOp::Ge),
                CmpOp::Is => bin(BinOp::StrictEq),
                CmpOp::IsNot => bin(BinOp::StrictNe),
                CmpOp::In => bin(BinOp::In),
                CmpOp::NotIn => Expr::Unary { op: UnaryOp::Not, expr: Box::new(bin(BinOp::In)) },
            });
        }
        let mut it = parts.into_iter();
        let first = it.next().unwrap_or(Expr::Lit(Lit::Undefined));
        it.fold(first, |l, r| Expr::Logical { op: LogicalOp::And, left: Box::new(l), right: Box::new(r) })
    }

    fn fstring(&mut self, f: &ast::ExprFString) -> Expr {
        let (mut quasis, mut exprs, mut cur) = (Vec::new(), Vec::new(), String::new());
        for part in f.value.iter() {
            match part {
                ast::FStringPartRef::Literal(l) => cur.push_str(&l.value),
                ast::FStringPartRef::FString(fs) => {
                    for el in &fs.elements {
                        match el {
                            InterpolatedStringElement::Literal(l) => cur.push_str(&l.value),
                            InterpolatedStringElement::Interpolation(i) => {
                                quasis.push(std::mem::take(&mut cur));
                                let mut value = self.expr(&i.expression);
                                if let Some(spec) = &i.format_spec {
                                    let text = match &spec.elements[..] {
                                        [] => String::new(),
                                        [InterpolatedStringElement::Literal(l)] => l.value.to_string(),
                                        _ => {
                                            self.unsupported(i.range, "un formato annidato nell'f-string", "{x:.2f}");
                                            String::new()
                                        }
                                    };
                                    value = Expr::Call {
                                        callee: Box::new(Expr::Global("format".into())),
                                        args: vec![Arg::Value(value), Arg::Value(Expr::Lit(Lit::Str(text)))],
                                        optional: false,
                                    };
                                }
                                exprs.push(value);
                            }
                        }
                    }
                }
            }
        }
        quasis.push(cur);
        Expr::Template { quasis, exprs }
    }

    fn lambda_expr(&mut self, l: &ast::ExprLambda) -> Expr {
        let params = l.parameters.as_deref();
        let names = params.map(super::names::param_names).unwrap_or_default();
        self.push_params(names);
        let (params, rest) = params.map_or((Vec::new(), None), |p| self.params(p));
        let line = self.line(l.body.range());
        let body = vec![Stmt { line, kind: StmtKind::Return(Some(self.expr(&l.body))) }];
        self.scopes.pop();
        Expr::Lambda(Box::new(Function { name: None, params, rest, body, is_async: false }))
    }

    /// `[e for x in it if c]` è `it.filter(x => c).map(x => e)`; più `for` annidati con `flatMap`.
    fn comprehension(&mut self, gens: &[Comprehension], elt: &PyExpr) -> Expr {
        let Some((g, rest)) = gens.split_first() else { return self.expr(elt) };
        if g.is_async {
            self.unsupported(g.range, "un `async for` in una comprehension", "un ciclo for con await");
        }
        let line = self.line(g.range);
        let mut base = self.expr(&g.iter);
        let mut names = std::collections::HashMap::new();
        super::names::target(&g.target, &mut names);
        self.push_params(names.into_keys());
        let pat = self.pattern(&g.target);
        if !g.ifs.is_empty() {
            let conds: Vec<Expr> = g.ifs.iter().map(|c| self.expr(c)).collect();
            let test = conds
                .into_iter()
                .reduce(|l, r| Expr::Logical { op: LogicalOp::And, left: Box::new(l), right: Box::new(r) })
                .unwrap_or(Expr::Lit(Lit::Bool(true)));
            base = method(base, "filter", vec![lambda(pat.clone(), test, line)]);
        }
        let inner = self.comprehension(rest, elt);
        self.scopes.pop();
        method(base, if rest.is_empty() { "map" } else { "flatMap" }, vec![lambda(pat, inner, line)])
    }

    pub(super) fn call(&mut self, c: &ast::ExprCall) -> Expr {
        let args = &c.arguments;
        if let PyExpr::Name(n) = &*c.func
            && !self.declared(n.id.as_str())
            && !self.is_global(n.id.as_str())
        {
            let id = self.next_call;
            self.next_call += 1;
            let line = self.line(c.range());
            let args = self.tool_args(args, n.id.as_str());
            return Expr::ToolCall { id, line, tool: n.id.to_string(), args };
        }
        if let PyExpr::Attribute(a) = &*c.func
            && let Some(e) = self.dict_method(a, args)
        {
            return e;
        }
        let callee = Box::new(self.expr(&c.func));
        let mut out = self.items(&args.args);
        if let Some(opts) = self.keywords(&args.keywords) {
            out.push(Arg::Value(opts));
        }
        Expr::Call { callee, args: out, optional: false }
    }

    /// Un oggetto con le opzioni per nome; `None` se non ce ne sono.
    fn keywords(&mut self, kws: &[ast::Keyword]) -> Option<Expr> {
        if kws.is_empty() {
            return None;
        }
        let props = kws
            .iter()
            .map(|k| match &k.arg {
                Some(name) => Prop::Init { key: PropKey::Name(name.to_string()), value: self.expr(&k.value) },
                None => Prop::Spread(self.expr(&k.value)),
            })
            .collect();
        Some(Expr::Object(props))
    }

    /// `strumento(a=1, b=2)` e `strumento({"a": 1})` danno entrambi un solo oggetto; l'esecutore Python
    /// rifiuta le due forme mischiate, e così il compilatore.
    fn tool_args(&mut self, args: &ast::Arguments, tool: &str) -> Vec<Arg> {
        if args.keywords.is_empty() {
            return self.items(&args.args);
        }
        if !args.args.is_empty() {
            self.unsupported(args.range, &format!("argomenti posizionali e per nome insieme in `{tool}`"), "strumento(a=1, b=2) oppure strumento({\"a\": 1})");
        }
        self.keywords(&args.keywords).map(|o| vec![Arg::Value(o)]).unwrap_or_default()
    }

    /// `d.items()`, `.keys()`, `.values()` e `d.get(k[, def])`: stessi nodi di `Object.entries(d)` e dell'accesso
    /// opzionale, così il controllo dei campi non scambia un metodo di dict per un campo dell'esito.
    fn dict_method(&mut self, a: &ast::ExprAttribute, args: &ast::Arguments) -> Option<Expr> {
        if !args.keywords.is_empty() {
            return None;
        }
        let name = a.attr.as_str();
        match (name, args.args.len()) {
            ("items" | "keys" | "values", 0) => {
                let f = match name {
                    "items" => "entries",
                    other => other,
                };
                Some(method(Expr::Global("Object".into()), f, vec![self.expr(&a.value)]))
            }
            ("get", 1 | 2) => {
                let obj = Box::new(self.expr(&a.value));
                let got = match &args.args[0] {
                    PyExpr::StringLiteral(k) if is_ident(k.value.to_str()) => {
                        Expr::Field { obj, name: k.value.to_str().to_string(), optional: true }
                    }
                    k => Expr::Index { obj, index: Box::new(self.expr(k)), optional: true },
                };
                Some(match args.args.get(1) {
                    Some(d) => Expr::Logical { op: LogicalOp::Nullish, left: Box::new(got), right: Box::new(self.expr(d)) },
                    None => got,
                })
            }
            _ => None,
        }
    }
}
