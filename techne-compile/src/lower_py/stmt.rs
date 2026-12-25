use ruff_python_ast::{self as ast, ExceptHandler, Expr as PyExpr, Stmt as PyStmt};
use ruff_text_size::Ranged;

use super::expr::{is_list, method};
use super::{Lower, MODULES, is_ident, names};
use crate::ir::{AssignOp, BinOp, Catch, Expr, Function, Lit, Pattern, Place, Stmt, StmtKind, UnaryOp};

impl Lower {
    pub(super) fn stmt(&mut self, s: &PyStmt) -> Vec<Stmt> {
        let line = self.line(s.range());
        let one = |kind| vec![Stmt { line, kind }];
        match s {
            PyStmt::Pass(_) | PyStmt::Global(_) | PyStmt::Nonlocal(_) => Vec::new(),
            PyStmt::Expr(e) => match self.expr(&e.value) {
                Expr::Assign { target, op, value } => one(StmtKind::Assign { target, op, value: *value }),
                other => one(StmtKind::Expr(other)),
            },
            PyStmt::Assign(a) => self.assign(&a.targets, &a.value, line),
            PyStmt::AnnAssign(a) => match &a.value {
                Some(v) => self.assign(std::slice::from_ref(&*a.target), v, line),
                None => Vec::new(),
            },
            // `xs += [y]` allunga la lista, non somma.
            PyStmt::AugAssign(a) if a.op == ast::Operator::Add && is_list(&a.value) => {
                let list = self.expr(&a.target);
                let more = self.expr(&a.value);
                one(StmtKind::Expr(method(list, "extend", vec![more])))
            }
            PyStmt::AugAssign(a) => {
                let target = self.place(&a.target);
                let op = AssignOp::Arith(match a.op {
                    ast::Operator::Add => BinOp::Add,
                    ast::Operator::Sub => BinOp::Sub,
                    ast::Operator::Mult => BinOp::Mul,
                    ast::Operator::Div => BinOp::Div,
                    ast::Operator::Mod => BinOp::Rem,
                    ast::Operator::Pow => BinOp::Pow,
                    ast::Operator::BitOr => BinOp::BitOr,
                    ast::Operator::BitAnd => BinOp::BitAnd,
                    ast::Operator::BitXor => BinOp::BitXor,
                    ast::Operator::LShift => BinOp::Shl,
                    ast::Operator::RShift => BinOp::Shr,
                    ast::Operator::FloorDiv | ast::Operator::MatMult => {
                        self.unsupported(a.range, "questo operatore di assegnamento", "x = x // y (per // scrivi Math.floor via x = int(x / y))");
                        BinOp::Add
                    }
                });
                one(StmtKind::Assign { target, op, value: self.expr(&a.value) })
            }
            PyStmt::If(i) => {
                let test = self.expr(&i.test);
                let then = self.block(&i.body);
                let els = self.elifs(&i.elif_else_clauses);
                one(StmtKind::If { test, then, els })
            }
            PyStmt::For(f) => {
                if f.is_async {
                    self.unsupported(f.range, "`async for`", "for x in await tool(…): …");
                }
                if !f.orelse.is_empty() {
                    self.unsupported(f.range, "`for … else`", "un flag booleano dopo il ciclo");
                }
                let iter = self.expr(&f.iter);
                let mut pat = self.pattern(&f.target);
                let mut body = Vec::new();
                self.rebind(&mut pat, line, &mut body);
                body.extend(self.block(&f.body));
                one(StmtKind::ForOf { pat, iter, body })
            }
            PyStmt::While(w) => {
                if !w.orelse.is_empty() {
                    self.unsupported(w.range, "`while … else`", "un flag booleano dopo il ciclo");
                }
                one(StmtKind::While { test: self.expr(&w.test), body: self.block(&w.body), do_while: false })
            }
            PyStmt::FunctionDef(f) => {
                if !f.decorator_list.is_empty() {
                    self.unsupported(f.range, "un decoratore", "def f(x): … senza decoratori");
                }
                let pnames = names::param_names(&f.parameters);
                self.open_function(&pnames, &f.body, false);
                self.push_params(pnames);
                let (params, rest) = self.params(&f.parameters);
                let body = self.block(&f.body);
                self.scopes.pop();
                let body = self.close_function(line, body);
                one(StmtKind::Function(Function { name: Some(f.name.to_string()), params, rest, body, is_async: f.is_async }))
            }
            PyStmt::Return(r) => one(StmtKind::Return(r.value.as_ref().map(|v| self.expr(v)))),
            PyStmt::Raise(r) => {
                let exc = match &r.exc {
                    Some(e) => self.expr(e),
                    // `raise` da solo rilancia l'eccezione dell'`except` in corso.
                    None => match self.handlers.last_mut() {
                        Some((name, used)) => {
                            *used = true;
                            Expr::Var(name.clone())
                        }
                        None => Expr::Lit(Lit::Null),
                    },
                };
                one(StmtKind::Throw(exc))
            }
            PyStmt::Assert(a) => {
                let test = Expr::Unary { op: UnaryOp::Not, expr: Box::new(self.expr(&a.test)) };
                let msg = a.msg.as_ref().map_or(Expr::Lit(Lit::Str("assert".into())), |m| self.expr(m));
                let throw = vec![Stmt { line, kind: StmtKind::Throw(msg) }];
                one(StmtKind::If { test, then: throw, els: Vec::new() })
            }
            PyStmt::Break(_) => one(StmtKind::Break),
            PyStmt::Continue(_) => one(StmtKind::Continue),
            PyStmt::Try(t) => {
                if !t.orelse.is_empty() || t.is_star {
                    self.unsupported(t.range, "`try … else` o `except*`", "try: … except Exception as e: … finally: …");
                }
                if t.handlers.len() > 1 {
                    self.unsupported(t.range, "più clausole `except`", "un solo `except Exception as e:` con un if sul tipo");
                }
                let body = self.block(&t.body);
                let catch = t.handlers.first().map(|ExceptHandler::ExceptHandler(h)| {
                    let name = h.name.as_ref().map(|n| {
                        self.first_binding(n.as_str());
                        n.to_string()
                    });
                    self.handlers.push((name.clone().unwrap_or_else(|| "__py_exc".into()), false));
                    let body = self.block(&h.body);
                    let rethrown = self.handlers.pop().filter(|(_, used)| *used).map(|(n, _)| n);
                    Catch { param: name.or(rethrown).map(Pattern::Ident), body }
                });
                let finally = self.block(&t.finalbody);
                one(StmtKind::Try { body, catch, finally })
            }
            PyStmt::Import(i) => {
                for a in &i.names {
                    let top = a.name.as_str();
                    if MODULES.contains(&top) {
                        let alias = a.asname.as_ref().map_or(top, |x| x.as_str());
                        self.imported.insert(alias.to_string());
                    } else {
                        self.unsupported(i.range, &format!("`import {top}`"), "nessun import: gli strumenti sono funzioni già disponibili, es. nome(x=1)");
                    }
                }
                Vec::new()
            }
            PyStmt::ImportFrom(i) => {
                let module = i.module.as_ref().map_or("", |m| m.as_str());
                if i.level == 0 && MODULES.contains(&module) {
                    i.names.iter().for_each(|a| {
                        self.imported.insert(a.asname.as_ref().map_or_else(|| a.name.to_string(), ToString::to_string));
                    });
                } else {
                    self.unsupported(i.range, &format!("`from {module} import …`"), "nessun import: gli strumenti sono funzioni già disponibili, es. nome(x=1)");
                }
                Vec::new()
            }
            other => {
                let (what, allowed) = match other {
                    PyStmt::ClassDef(_) => ("una classe", "funzioni (def f(x): …) e dict ({\"a\": 1})"),
                    PyStmt::With(_) => ("`with`", "chiamate dirette, senza context manager"),
                    PyStmt::Match(_) => ("`match`", "if / elif / else"),
                    PyStmt::Delete(_) => ("`del`", "assegna un nuovo valore"),
                    _ => ("questa istruzione", "assegnamenti, if, for, while, def, try/except"),
                };
                self.unsupported(other.range(), what, allowed);
                Vec::new()
            }
        }
    }

    fn elifs(&mut self, clauses: &[ast::ElifElseClause]) -> Vec<Stmt> {
        let Some((first, rest)) = clauses.split_first() else { return Vec::new() };
        match &first.test {
            None => self.block(&first.body),
            Some(t) => {
                let line = self.line(first.range);
                let test = self.expr(t);
                let then = self.block(&first.body);
                let els = self.elifs(rest);
                vec![Stmt { line, kind: StmtKind::If { test, then, els } }]
            }
        }
    }

    /// Più bersagli (`a = b = v`): il valore va al primo, gli altri leggono quello.
    fn assign(&mut self, targets: &[PyExpr], value: &PyExpr, line: u32) -> Vec<Stmt> {
        let value = self.expr(value);
        let mut out = Vec::new();
        let mut prev: Option<String> = None;
        for t in targets {
            let v = match &prev {
                Some(n) => Expr::Var(n.clone()),
                None => value.clone(),
            };
            if prev.is_some() || targets.len() == 1 {
                out.extend(self.assign_one(t, v, line));
            } else {
                out.extend(self.assign_one(t, value.clone(), line));
            }
            match t {
                PyExpr::Name(n) if prev.is_none() => prev = Some(n.id.to_string()),
                _ if targets.len() > 1 && prev.is_none() => {
                    self.unsupported(t.range(), "un assegnamento a catena su questo bersaglio", "una riga per assegnamento");
                    break;
                }
                _ => {}
            }
        }
        out
    }

    fn assign_one(&mut self, target: &PyExpr, value: Expr, line: u32) -> Vec<Stmt> {
        let kind = match target {
            PyExpr::Name(n) => match self.first_binding(n.id.as_str()) {
                Some(mutable) => StmtKind::Let { pat: Pattern::Ident(n.id.to_string()), init: Some(value), mutable },
                None => StmtKind::Assign { target: Place::Var(n.id.to_string()), op: AssignOp::Set, value },
            },
            PyExpr::Tuple(_) | PyExpr::List(_) => {
                let mut pat = self.pattern(target);
                let mut assigns = Vec::new();
                self.rebind(&mut pat, line, &mut assigns);
                let mut ns = std::collections::HashMap::new();
                names::target(target, &mut ns);
                ns.keys().for_each(|n| {
                    self.first_binding(n);
                });
                let mut out = vec![Stmt { line, kind: StmtKind::Let { pat, init: Some(value), mutable: true } }];
                out.extend(assigns);
                return out;
            }
            other => StmtKind::Assign { target: self.place(other), op: AssignOp::Set, value },
        };
        vec![Stmt { line, kind }]
    }

    /// Un nome già dichiarato non si ridichiara nel pattern (oscurerebbe il primo): il pattern lega un
    /// temporaneo e il nome lo riceve con un'assegnazione, aggiunta a `out`.
    fn rebind(&self, p: &mut Pattern, line: u32, out: &mut Vec<Stmt>) {
        match p {
            Pattern::Ident(n) if self.is_bound(n) => {
                let tmp = format!("__py_{n}");
                let name = std::mem::replace(n, tmp.clone());
                let kind = StmtKind::Assign { target: Place::Var(name), op: AssignOp::Set, value: Expr::Var(tmp) };
                out.push(Stmt { line, kind });
            }
            Pattern::Array { items, rest } => {
                items.iter_mut().flatten().for_each(|i| self.rebind(i, line, out));
                if let Some(r) = rest {
                    self.rebind(r, line, out);
                }
            }
            _ => {}
        }
    }

    pub(super) fn place(&mut self, e: &PyExpr) -> Place {
        match e {
            PyExpr::Name(n) => {
                if !self.declared(n.id.as_str()) {
                    self.name(n.id.as_str(), n.range);
                }
                Place::Var(n.id.to_string())
            }
            PyExpr::Attribute(a) => Place::Field { obj: Box::new(self.expr(&a.value)), name: a.attr.to_string() },
            PyExpr::Subscript(s) => {
                let obj = Box::new(self.expr(&s.value));
                match &*s.slice {
                    PyExpr::StringLiteral(k) if is_ident(k.value.to_str()) => Place::Field { obj, name: k.value.to_str().to_string() },
                    idx => Place::Index { obj, index: Box::new(self.expr(idx)) },
                }
            }
            other => {
                self.unsupported(other.range(), "questo bersaglio di assegnamento", "variabile = valore, oggetto[\"chiave\"] = valore");
                Place::Var(String::new())
            }
        }
    }

    pub(super) fn pattern(&mut self, e: &PyExpr) -> Pattern {
        match e {
            PyExpr::Name(n) => Pattern::Ident(n.id.to_string()),
            PyExpr::Tuple(t) => self.array_pattern(&t.elts),
            PyExpr::List(t) => self.array_pattern(&t.elts),
            other => {
                self.unsupported(other.range(), "questo bersaglio", "nomi o tuple di nomi: for k, v in coppie");
                Pattern::Ident(String::new())
            }
        }
    }

    fn array_pattern(&mut self, elts: &[PyExpr]) -> Pattern {
        let mut items = Vec::new();
        let mut rest = None;
        for x in elts {
            match x {
                PyExpr::Starred(s) => rest = Some(Box::new(self.pattern(&s.value))),
                other => items.push(Some(self.pattern(other))),
            }
        }
        Pattern::Array { items, rest }
    }

    pub(super) fn params(&mut self, p: &ast::Parameters) -> (Vec<Pattern>, Option<Box<Pattern>>) {
        if let Some(k) = &p.kwarg {
            self.unsupported(k.range, "`**kwargs`", "parametri con nome");
        }
        let params = p
            .iter_non_variadic_params()
            .map(|x| {
                let pat = Pattern::Ident(x.parameter.name.to_string());
                match &x.default {
                    Some(d) => Pattern::Default { pat: Box::new(pat), value: self.expr(d) },
                    None => pat,
                }
            })
            .collect();
        let rest = p.vararg.as_ref().map(|v| Box::new(Pattern::Ident(v.name.to_string())));
        (params, rest)
    }
}
