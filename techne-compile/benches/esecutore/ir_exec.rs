//! Prototipo (K2.5): esecutore diretto dell'IR, solo per la misura. Valori come `serde_json::Value`
//! (`undefined` = `null`); copre il sottoinsieme che il corpus usa davvero e rifiuta il resto.

use std::collections::HashMap;

use serde_json::{Map, Value, json};
use techne_compile::ir::*;

pub trait Host {
    fn call(&mut self, tool: &str, args: &Value) -> Value;
}

type R<T> = Result<T, String>;

enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

pub struct Interp<'h, H> {
    host: &'h mut H,
    scopes: Vec<HashMap<String, Value>>,
    pub out: String,
}

fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 { Value::from(n as i64) } else { json!(n) }
}

fn as_f64(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn display(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "undefined".into(),
        other => other.to_string(),
    }
}

fn stringify(v: &Value, indent: usize) -> String {
    if indent == 0 {
        return v.to_string();
    }
    let pad = " ".repeat(indent);
    let fmt = serde_json::ser::PrettyFormatter::with_indent(pad.as_bytes());
    let mut buf = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
    serde::Serialize::serialize(v, &mut ser).ok();
    String::from_utf8(buf).unwrap_or_default()
}

fn index_range(len: usize, a: Option<&Value>, b: Option<&Value>) -> (usize, usize) {
    let norm = |v: Option<&Value>, d: usize| match v {
        None | Some(Value::Null) => d,
        Some(x) => {
            let n = as_f64(x) as i64;
            if n < 0 { (len as i64 + n).max(0) as usize } else { (n as usize).min(len) }
        }
    };
    let (s, e) = (norm(a, 0), norm(b, len));
    (s, e.max(s))
}

impl<'h, H: Host> Interp<'h, H> {
    pub fn new(host: &'h mut H) -> Self {
        Interp { host, scopes: vec![HashMap::new()], out: String::new() }
    }

    pub fn run(&mut self, p: &Program) -> R<Option<Value>> {
        match self.block(&p.body)? {
            Flow::Return(v) => Ok(Some(v)),
            _ => Ok(None),
        }
    }

    fn block(&mut self, body: &[Stmt]) -> R<Flow> {
        for s in body {
            match self.stmt(s)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    fn scoped(&mut self, body: &[Stmt]) -> R<Flow> {
        self.scopes.push(HashMap::new());
        let r = self.block(body);
        self.scopes.pop();
        r
    }

    fn lookup(&mut self, name: &str) -> R<&mut Value> {
        self.scopes.iter_mut().rev().find_map(|s| s.get_mut(name)).ok_or_else(|| format!("{name} non definito"))
    }

    fn stmt(&mut self, s: &Stmt) -> R<Flow> {
        match &s.kind {
            StmtKind::Let { pat: Pattern::Ident(n), init, .. } => {
                let v = match init {
                    Some(e) => self.eval(e)?,
                    None => Value::Null,
                };
                self.scopes.last_mut().ok_or("scope")?.insert(n.clone(), v);
            }
            StmtKind::Assign { target: Place::Var(n), op, value } => {
                let v = self.eval(value)?;
                self.assign(n, *op, v)?;
            }
            StmtKind::Expr(e) => {
                self.eval(e)?;
            }
            StmtKind::If { test, then, els } => {
                let t = self.eval(test)?;
                return self.scoped(if truthy(&t) { then } else { els });
            }
            StmtKind::For { init, test, update, body } => {
                self.scopes.push(HashMap::new());
                let r = self.for_loop(init, test.as_ref(), update.as_ref(), body);
                self.scopes.pop();
                return r;
            }
            StmtKind::While { test, body, do_while } => {
                let mut first = *do_while;
                while first || truthy(&self.eval(test)?) {
                    first = false;
                    match self.scoped(body)? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
            }
            StmtKind::ForOf { pat: Pattern::Ident(n), iter, body } => {
                let Value::Array(items) = self.eval(iter)? else { return Err("for-of su non array".into()) };
                for it in items {
                    self.scopes.push(HashMap::from([(n.clone(), it)]));
                    let r = self.block(body);
                    self.scopes.pop();
                    match r? {
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
            }
            StmtKind::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e)?,
                    None => Value::Null,
                };
                return Ok(Flow::Return(v));
            }
            StmtKind::Break => return Ok(Flow::Break),
            StmtKind::Continue => return Ok(Flow::Continue),
            StmtKind::Block(b) => return self.scoped(b),
            other => return Err(format!("istruzione non supportata: {other:?}").chars().take(40).collect()),
        }
        Ok(Flow::Next)
    }

    fn for_loop(&mut self, init: &[Stmt], test: Option<&Expr>, update: Option<&Expr>, body: &[Stmt]) -> R<Flow> {
        self.block(init)?;
        while match test {
            Some(t) => truthy(&self.eval(t)?),
            None => true,
        } {
            match self.scoped(body)? {
                Flow::Break => break,
                Flow::Return(v) => return Ok(Flow::Return(v)),
                _ => {}
            }
            if let Some(u) = update {
                self.eval(u)?;
            }
        }
        Ok(Flow::Next)
    }

    fn assign(&mut self, name: &str, op: AssignOp, v: Value) -> R<Value> {
        let new = match op {
            AssignOp::Set => v,
            AssignOp::Arith(b) => {
                let cur = self.lookup(name)?.clone();
                binary(b, &cur, &v)?
            }
            AssignOp::Logical(_) => return Err("assegnamento logico non supportato".into()),
        };
        *self.lookup(name)? = new.clone();
        Ok(new)
    }

    fn args(&mut self, args: &[Arg]) -> R<Vec<Value>> {
        let mut out = Vec::with_capacity(args.len());
        for a in args {
            match a {
                Arg::Value(e) => out.push(self.eval(e)?),
                Arg::Spread(e) => match self.eval(e)? {
                    Value::Array(v) => out.extend(v),
                    _ => return Err("spread su non array".into()),
                },
            }
        }
        Ok(out)
    }

    fn eval(&mut self, e: &Expr) -> R<Value> {
        Ok(match e {
            Expr::Lit(Lit::Null | Lit::Undefined) => Value::Null,
            Expr::Lit(Lit::Bool(b)) => Value::Bool(*b),
            Expr::Lit(Lit::Num(n)) => num(*n),
            Expr::Lit(Lit::Str(s)) => Value::String(s.clone()),
            Expr::Lit(Lit::Regex(_)) => return Err("regex non supportata".into()),
            Expr::Template { quasis, exprs } => {
                let mut s = quasis[0].clone();
                for (x, q) in exprs.iter().zip(&quasis[1..]) {
                    s.push_str(&display(&self.eval(x)?));
                    s.push_str(q);
                }
                Value::String(s)
            }
            Expr::Array(items) => Value::Array(self.args(items)?),
            Expr::Object(props) => {
                let mut m = Map::new();
                for p in props {
                    match p {
                        Prop::Init { key, value } => {
                            let k = match key {
                                PropKey::Name(n) => n.clone(),
                                PropKey::Computed(c) => display(&self.eval(c)?),
                            };
                            m.insert(k, self.eval(value)?);
                        }
                        Prop::Spread(x) => {
                            if let Value::Object(o) = self.eval(x)? {
                                m.extend(o);
                            }
                        }
                    }
                }
                Value::Object(m)
            }
            Expr::Var(n) => self.lookup(n)?.clone(),
            Expr::ToolCall { tool, args, .. } => {
                let a = self.args(args)?;
                let a = a.into_iter().next().unwrap_or_else(|| json!({}));
                self.host.call(tool, &a)
            }
            Expr::Call { callee, args, .. } => self.call(callee, args)?,
            Expr::Field { obj, name, optional } => {
                let o = self.eval(obj)?;
                match (&o, name.as_str()) {
                    (Value::Null, _) if *optional => Value::Null,
                    (Value::Array(a), "length") => num(a.len() as f64),
                    (Value::String(s), "length") => num(s.encode_utf16().count() as f64),
                    (Value::Object(m), n) => m.get(n).cloned().unwrap_or(Value::Null),
                    (Value::Null, _) => return Err(format!("lettura di `{name}` su undefined")),
                    _ => Value::Null,
                }
            }
            Expr::Index { obj, index, .. } => {
                let (o, i) = (self.eval(obj)?, self.eval(index)?);
                match (&o, &i) {
                    (Value::Array(a), Value::Number(n)) => a.get(n.as_f64().unwrap_or(-1.0) as usize).cloned().unwrap_or(Value::Null),
                    (Value::Object(m), k) => m.get(&display(k)).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                }
            }
            Expr::Unary { op, expr } => {
                let v = self.eval(expr)?;
                match op {
                    UnaryOp::Neg => num(-as_f64(&v)),
                    UnaryOp::Plus => num(as_f64(&v)),
                    UnaryOp::Not => Value::Bool(!truthy(&v)),
                    _ => return Err("operatore unario non supportato".into()),
                }
            }
            Expr::Binary { op, left, right } => {
                let (l, r) = (self.eval(left)?, self.eval(right)?);
                binary(*op, &l, &r)?
            }
            Expr::Logical { op, left, right } => {
                let l = self.eval(left)?;
                let short = match op {
                    LogicalOp::And => !truthy(&l),
                    LogicalOp::Or => truthy(&l),
                    LogicalOp::Nullish => !l.is_null(),
                };
                if short { l } else { self.eval(right)? }
            }
            Expr::Cond { test, then, els } => {
                let t = self.eval(test)?;
                self.eval(if truthy(&t) { then } else { els })?
            }
            Expr::Await(x) => self.eval(x)?,
            Expr::Assign { target: Place::Var(n), op, value } => {
                let v = self.eval(value)?;
                self.assign(n, *op, v)?
            }
            Expr::Update { target: Place::Var(n), increment, prefix } => {
                let old = as_f64(self.lookup(n)?);
                let new = num(old + if *increment { 1.0 } else { -1.0 });
                *self.lookup(n)? = new.clone();
                if *prefix { new } else { num(old) }
            }
            other => return Err(format!("espressione non supportata: {other:?}").chars().take(40).collect()),
        })
    }

    fn call(&mut self, callee: &Expr, args: &[Arg]) -> R<Value> {
        let Expr::Field { obj, name, .. } = callee else { return Err("chiamata non supportata".into()) };
        let a = self.args(args)?;
        if let Expr::Global(g) = &**obj {
            return match (g.as_str(), name.as_str()) {
                ("console", "log" | "info" | "error") => {
                    let line: Vec<String> = a.iter().map(display).collect();
                    self.out.push_str(&line.join(" "));
                    self.out.push('\n');
                    Ok(Value::Null)
                }
                ("JSON", "stringify") => {
                    let indent = a.get(2).map_or(0, |v| as_f64(v) as usize);
                    Ok(Value::String(stringify(a.first().unwrap_or(&Value::Null), indent)))
                }
                ("JSON", "parse") => serde_json::from_str(&display(&a[0])).map_err(|e| e.to_string()),
                ("Math", "sqrt") => Ok(num(as_f64(&a[0]).sqrt())),
                ("Math", "abs") => Ok(num(as_f64(&a[0]).abs())),
                ("Math", "floor") => Ok(num(as_f64(&a[0]).floor())),
                _ => Err(format!("{g}.{name} non supportato")),
            };
        }
        let o = self.eval(obj)?;
        match (&o, name.as_str()) {
            (Value::String(s), "slice") => {
                let c: Vec<u16> = s.encode_utf16().collect();
                let (b, e) = index_range(c.len(), a.first(), a.get(1));
                Ok(Value::String(String::from_utf16_lossy(&c[b..e])))
            }
            (Value::Array(v), "slice") => {
                let (b, e) = index_range(v.len(), a.first(), a.get(1));
                Ok(Value::Array(v[b..e].to_vec()))
            }
            (Value::Array(v), "join") => {
                let sep = a.first().map_or(",".to_string(), display);
                Ok(Value::String(v.iter().map(display).collect::<Vec<_>>().join(&sep)))
            }
            (Value::Number(n), "toFixed") => Ok(Value::String(format!("{:.*}", a.first().map_or(0, |d| as_f64(d) as usize), n.as_f64().unwrap_or(0.0)))),
            _ => Err(format!("metodo `{name}` non supportato")),
        }
    }
}

fn binary(op: BinOp, l: &Value, r: &Value) -> R<Value> {
    use BinOp::*;
    Ok(match op {
        Add if l.is_string() || r.is_string() => Value::String(format!("{}{}", display(l), display(r))),
        Add => num(as_f64(l) + as_f64(r)),
        Sub => num(as_f64(l) - as_f64(r)),
        Mul => num(as_f64(l) * as_f64(r)),
        Div => num(as_f64(l) / as_f64(r)),
        Rem => num(as_f64(l) % as_f64(r)),
        Pow => num(as_f64(l).powf(as_f64(r))),
        Lt => Value::Bool(as_f64(l) < as_f64(r)),
        Le => Value::Bool(as_f64(l) <= as_f64(r)),
        Gt => Value::Bool(as_f64(l) > as_f64(r)),
        Ge => Value::Bool(as_f64(l) >= as_f64(r)),
        StrictEq | Eq => Value::Bool(l == r || (l.is_number() && r.is_number() && as_f64(l) == as_f64(r))),
        StrictNe | Ne => Value::Bool(!(l == r || (l.is_number() && r.is_number() && as_f64(l) == as_f64(r)))),
        _ => return Err("operatore binario non supportato".into()),
    })
}
