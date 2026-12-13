//! Dall'IR a JavaScript eseguibile da QuickJS (K4.2): serve a eseguire il programma dopo le
//! correzioni sicure di K2.3. Una istruzione per riga; il corpo delle funzioni anonime sta sulla riga
//! dell'espressione che le contiene. Gli operandi composti sono sempre fra parentesi: l'IR non ha
//! precedenze e il testo emesso non deve dipenderne.

use crate::ir::{
    Arg, AssignOp, BinOp, Expr, Function, Lit, LogicalOp, Pattern, Place, Program, Prop, PropKey, Stmt, StmtKind, UnaryOp,
};

pub fn emit_js(program: &Program) -> String {
    let mut out = String::new();
    for l in block(&program.body, 0) {
        out.push_str(&l);
        out.push('\n');
    }
    out
}

fn pad(depth: usize, s: String) -> String {
    format!("{}{s}", "  ".repeat(depth))
}

fn block(stmts: &[Stmt], depth: usize) -> Vec<String> {
    stmts.iter().flat_map(|s| stmt(s, depth)).collect()
}

/// Intestazione, corpo indentato e chiusura.
fn braces(head: String, body: &[Stmt], tail: &str, depth: usize) -> Vec<String> {
    let mut v = vec![pad(depth, format!("{head} {{"))];
    v.extend(block(body, depth + 1));
    v.push(pad(depth, format!("}}{tail}")));
    v
}

/// `const a = 1, b = 2` si abbassa a un `Block` di `Let`: va riemesso come una sola dichiarazione.
fn declaration_group(stmts: &[Stmt]) -> Option<String> {
    let mut parts = Vec::new();
    let mut kind = None;
    for s in stmts {
        let StmtKind::Let { pat, init, mutable } = &s.kind else { return None };
        if *kind.get_or_insert(*mutable) != *mutable {
            return None;
        }
        parts.push(match init {
            Some(i) => format!("{} = {}", pattern(pat), expr(i)),
            None => pattern(pat),
        });
    }
    Some(format!("{} {}", if kind? { "let" } else { "const" }, parts.join(", ")))
}

fn stmt(s: &Stmt, d: usize) -> Vec<String> {
    match &s.kind {
        StmtKind::Let { pat, init, mutable } => {
            let kw = if *mutable { "let" } else { "const" };
            let text = match init {
                Some(i) => format!("{kw} {} = {};", pattern(pat), expr(i)),
                None => format!("{kw} {};", pattern(pat)),
            };
            vec![pad(d, text)]
        }
        StmtKind::Assign { target, op, value } => {
            vec![pad(d, format!("{} {} {};", place(target), assign_op(*op), expr(value)))]
        }
        StmtKind::Expr(e) => {
            let t = expr(e);
            let t = if matches!(e, Expr::Object(_) | Expr::Lambda(_)) { format!("({t})") } else { t };
            vec![pad(d, format!("{t};"))]
        }
        StmtKind::If { test, then, els } => {
            let mut v = vec![pad(d, format!("if ({}) {{", expr(test)))];
            v.extend(block(then, d + 1));
            if els.is_empty() {
                v.push(pad(d, "}".into()));
            } else {
                v.push(pad(d, "} else {".into()));
                v.extend(block(els, d + 1));
                v.push(pad(d, "}".into()));
            }
            v
        }
        StmtKind::For { init, test, update, body } => {
            let init = match init.as_slice() {
                [] => String::new(),
                [one] if matches!(one.kind, StmtKind::Let { .. }) => stmt_inline(one),
                [one] => match &one.kind {
                    StmtKind::Block(inner) => declaration_group(inner).unwrap_or_default(),
                    _ => stmt_inline(one),
                },
                many => declaration_group(many).unwrap_or_default(),
            };
            let head = format!(
                "for ({init}; {}; {})",
                test.as_ref().map(expr).unwrap_or_default(),
                update.as_ref().map(expr).unwrap_or_default()
            );
            braces(head, body, "", d)
        }
        StmtKind::ForOf { pat, iter, body } => braces(format!("for (let {} of {})", pattern(pat), expr(iter)), body, "", d),
        StmtKind::ForIn { pat, obj, body } => braces(format!("for (let {} in {})", pattern(pat), expr(obj)), body, "", d),
        StmtKind::While { test, body, do_while: false } => braces(format!("while ({})", expr(test)), body, "", d),
        StmtKind::While { test, body, do_while: true } => {
            let mut v = vec![pad(d, "do {".into())];
            v.extend(block(body, d + 1));
            v.push(pad(d, format!("}} while ({});", expr(test))));
            v
        }
        StmtKind::Switch { disc, cases } => {
            let mut v = vec![pad(d, format!("switch ({}) {{", expr(disc)))];
            for c in cases {
                v.push(pad(d + 1, c.test.as_ref().map_or("default:".into(), |t| format!("case {}:", expr(t)))));
                v.extend(block(&c.body, d + 2));
            }
            v.push(pad(d, "}".into()));
            v
        }
        StmtKind::Try { body, catch, finally } => {
            let mut v = vec![pad(d, "try {".into())];
            v.extend(block(body, d + 1));
            if let Some(c) = catch {
                let head = c.param.as_ref().map_or("} catch {".to_string(), |p| format!("}} catch ({}) {{", pattern(p)));
                v.push(pad(d, head));
                v.extend(block(&c.body, d + 1));
            }
            if !finally.is_empty() || catch.is_none() {
                v.push(pad(d, "} finally {".into()));
                v.extend(block(finally, d + 1));
            }
            v.push(pad(d, "}".into()));
            v
        }
        StmtKind::Function(f) => {
            let head = format!(
                "{}function {}({})",
                if f.is_async { "async " } else { "" },
                f.name.as_deref().unwrap_or(""),
                params(f)
            );
            braces(head, &f.body, "", d)
        }
        StmtKind::Return(e) => vec![pad(d, e.as_ref().map_or("return;".into(), |e| format!("return {};", expr(e))))],
        StmtKind::Throw(e) => vec![pad(d, format!("throw {};", expr(e)))],
        StmtKind::Break => vec![pad(d, "break;".into())],
        StmtKind::Continue => vec![pad(d, "continue;".into())],
        StmtKind::Block(inner) => match declaration_group(inner).filter(|_| inner.len() > 1) {
            Some(g) => vec![pad(d, format!("{g};"))],
            None => {
                let mut v = vec![pad(d, "{".into())];
                v.extend(block(inner, d + 1));
                v.push(pad(d, "}".into()));
                v
            }
        },
    }
}

/// Un'istruzione su una riga, senza `;` finale (testa di un `for`).
fn stmt_inline(s: &Stmt) -> String {
    let t = stmt(s, 0).join(" ");
    t.trim_end_matches(';').to_string()
}

fn params(f: &Function) -> String {
    let mut v: Vec<String> = f.params.iter().map(pattern).collect();
    if let Some(r) = &f.rest {
        v.push(format!("...{}", pattern(r)));
    }
    v.join(", ")
}

fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_ascii_alphabetic() || f == '_' || f == '$')
        && c.all(|x| x.is_ascii_alphanumeric() || x == '_' || x == '$')
}

fn key(k: &PropKey) -> String {
    match k {
        PropKey::Name(n) if is_ident(n) => n.clone(),
        PropKey::Name(n) => string(n),
        PropKey::Computed(e) => format!("[{}]", expr(e)),
    }
}

fn pattern(p: &Pattern) -> String {
    match p {
        Pattern::Ident(n) => n.clone(),
        Pattern::Default { pat, value } => format!("{} = {}", pattern(pat), expr(value)),
        Pattern::Object { props, rest } => {
            let mut v: Vec<String> = props
                .iter()
                .map(|pp| match (&pp.key, &pp.value) {
                    (PropKey::Name(n), Pattern::Ident(i)) if n == i => n.clone(),
                    (k, val) => format!("{}: {}", key(k), pattern(val)),
                })
                .collect();
            if let Some(r) = rest {
                v.push(format!("...{r}"));
            }
            format!("{{ {} }}", v.join(", "))
        }
        Pattern::Array { items, rest } => {
            let mut v: Vec<String> = items.iter().map(|i| i.as_ref().map_or(String::new(), pattern)).collect();
            if let Some(r) = rest {
                v.push(format!("...{}", pattern(r)));
            }
            format!("[{}]", v.join(", "))
        }
    }
}

fn place(p: &Place) -> String {
    match p {
        Place::Var(n) => n.clone(),
        Place::Field { obj, name } => format!("{}.{name}", operand(obj)),
        Place::Index { obj, index } => format!("{}[{}]", operand(obj), expr(index)),
    }
}

fn assign_op(op: AssignOp) -> String {
    match op {
        AssignOp::Set => "=".into(),
        AssignOp::Arith(b) => format!("{}=", bin_op(b)),
        AssignOp::Logical(l) => format!("{}=", logical_op(l)),
    }
}

fn bin_op(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::Pow => "**",
        BinOp::Eq => "==",
        BinOp::StrictEq => "===",
        BinOp::Ne => "!=",
        BinOp::StrictNe => "!==",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::In => "in",
        BinOp::InstanceOf => "instanceof",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::UShr => ">>>",
    }
}

fn logical_op(op: LogicalOp) -> &'static str {
    match op {
        LogicalOp::And => "&&",
        LogicalOp::Or => "||",
        LogicalOp::Nullish => "??",
    }
}

fn string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

fn lit(l: &Lit) -> String {
    match l {
        Lit::Null => "null".into(),
        Lit::Undefined => "undefined".into(),
        Lit::Bool(b) => b.to_string(),
        Lit::Num(n) if n.is_nan() => "NaN".into(),
        Lit::Num(n) if n.is_infinite() => (if *n < 0.0 { "-Infinity" } else { "Infinity" }).into(),
        Lit::Num(n) => n.to_string(),
        Lit::Str(s) => string(s),
        Lit::Regex(r) => r.clone(),
    }
}

/// Fra parentesi tutto ciò che non è atomico o postfisso.
fn operand(e: &Expr) -> String {
    let atomic = match e {
        Expr::Lit(Lit::Num(n)) => n.is_finite() && *n >= 0.0 && n.fract() != 0.0,
        Expr::Lit(Lit::Regex(_) | Lit::Str(_) | Lit::Bool(_) | Lit::Null | Lit::Undefined) => true,
        Expr::Template { .. }
        | Expr::Array(_)
        | Expr::Var(_)
        | Expr::Global(_)
        | Expr::ToolCall { .. }
        | Expr::Call { .. }
        | Expr::New { .. }
        | Expr::Field { .. }
        | Expr::Index { .. } => true,
        Expr::Object(_) => true,
        _ => false,
    };
    if atomic { expr(e) } else { format!("({})", expr(e)) }
}

fn args(a: &[Arg]) -> String {
    a.iter()
        .map(|x| match x {
            Arg::Value(e) => expr(e),
            Arg::Spread(e) => format!("...{}", expr(e)),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn lambda(f: &Function) -> String {
    let body = block(&f.body, 0).join(" ");
    let a = if f.is_async { "async " } else { "" };
    match &f.name {
        Some(n) => format!("{a}function {n}({}) {{ {body} }}", params(f)),
        None => format!("{a}({}) => {{ {body} }}", params(f)),
    }
}

pub(crate) fn expr(e: &Expr) -> String {
    match e {
        Expr::Lit(l) => lit(l),
        Expr::Template { quasis, exprs } => {
            let mut s = String::from("`");
            for (i, q) in quasis.iter().enumerate() {
                s.push_str(&q.replace('\\', "\\\\").replace('`', "\\`").replace("${", "\\${").replace('\n', "\\n").replace('\r', "\\r"));
                if let Some(x) = exprs.get(i) {
                    s.push_str(&format!("${{{}}}", expr(x)));
                }
            }
            s.push('`');
            s
        }
        Expr::Array(items) => format!("[{}]", args(items)),
        Expr::Object(props) => {
            if props.is_empty() {
                return "{}".into();
            }
            let v: Vec<String> = props
                .iter()
                .map(|p| match p {
                    Prop::Init { key: k, value } => format!("{}: {}", key(k), expr(value)),
                    Prop::Spread(x) => format!("...{}", expr(x)),
                })
                .collect();
            format!("{{ {} }}", v.join(", "))
        }
        Expr::Var(n) | Expr::Global(n) => n.clone(),
        Expr::ToolCall { tool, args: a, .. } => format!("{tool}({})", args(a)),
        Expr::Call { callee, args: a, optional } => {
            format!("{}{}({})", operand(callee), if *optional { "?." } else { "" }, args(a))
        }
        Expr::New { class, args: a } => format!("new {class}({})", args(a)),
        Expr::Field { obj, name, optional } => format!("{}{}{name}", operand(obj), if *optional { "?." } else { "." }),
        Expr::Index { obj, index, optional } => {
            format!("{}{}[{}]", operand(obj), if *optional { "?." } else { "" }, expr(index))
        }
        Expr::Unary { op, expr: x } => {
            let o = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Plus => "+",
                UnaryOp::Not => "!",
                UnaryOp::BitNot => "~",
                UnaryOp::TypeOf => "typeof ",
            };
            format!("{o}{}", operand(x))
        }
        Expr::Binary { op, left, right } => format!("{} {} {}", operand(left), bin_op(*op), operand(right)),
        Expr::Logical { op, left, right } => format!("{} {} {}", operand(left), logical_op(*op), operand(right)),
        Expr::Cond { test, then, els } => format!("{} ? {} : {}", operand(test), operand(then), operand(els)),
        Expr::Lambda(f) => lambda(f),
        Expr::Await(x) => format!("await {}", operand(x)),
        Expr::Assign { target, op, value } => format!("{} {} {}", place(target), assign_op(*op), expr(value)),
        Expr::Update { target, increment, prefix } => {
            let op = if *increment { "++" } else { "--" };
            if *prefix { format!("{op}{}", place(target)) } else { format!("{}{op}", place(target)) }
        }
    }
}

#[cfg(test)]
#[path = "emit_js_tests.rs"]
mod tests;
