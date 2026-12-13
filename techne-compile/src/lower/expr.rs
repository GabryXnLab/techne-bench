use std::collections::HashSet;

use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionExpression, AssignmentTarget, ChainElement, Expression,
    MemberExpression, ObjectPropertyKind, PropertyKind, SimpleAssignmentTarget,
};
use oxc_span::GetSpan;

use super::{GLOBALS, Lower, NEW_CLASSES};
use crate::ir::{
    Arg, AssignOp, BinOp, Expr, Function, Lit, LogicalOp, Place, Prop, Stmt, StmtKind, UnaryOp,
};

impl Lower<'_> {
    pub(super) fn expr(&mut self, e: &Expression<'_>) -> Expr {
        match e {
            Expression::BooleanLiteral(b) => Expr::Lit(Lit::Bool(b.value)),
            Expression::NullLiteral(_) => Expr::Lit(Lit::Null),
            Expression::NumericLiteral(n) => Expr::Lit(Lit::Num(n.value)),
            Expression::StringLiteral(s) => Expr::Lit(Lit::Str(s.value.display().to_string())),
            Expression::RegExpLiteral(r) => Expr::Lit(Lit::Regex(self.text(r.span).to_string())),
            Expression::TemplateLiteral(t) => Expr::Template {
                quasis: t
                    .quasis
                    .iter()
                    .map(|q| q.value.cooked.as_ref().map_or_else(|| q.value.raw.to_string(), |c| c.display().to_string()))
                    .collect(),
                exprs: t.expressions.iter().map(|x| self.expr(x)).collect(),
            },
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                if self.declared(name) { Expr::Var(name.to_string()) } else { self.free_name(name, id.span) }
            }
            Expression::ArrayExpression(a) => Expr::Array(
                a.elements
                    .iter()
                    .map(|el| match el {
                        ArrayExpressionElement::SpreadElement(s) => Arg::Spread(self.expr(&s.argument)),
                        ArrayExpressionElement::Elision(_) => Arg::Value(Expr::Lit(Lit::Undefined)),
                        other => Arg::Value(self.expr(other.to_expression())),
                    })
                    .collect(),
            ),
            Expression::ObjectExpression(o) => Expr::Object(
                o.properties
                    .iter()
                    .filter_map(|p| match p {
                        ObjectPropertyKind::SpreadProperty(s) => Some(Prop::Spread(self.expr(&s.argument))),
                        ObjectPropertyKind::ObjectProperty(p) if p.kind != PropertyKind::Init => {
                            self.unsupported(p.span, "un getter/setter", "{ nome: valore }");
                            None
                        }
                        ObjectPropertyKind::ObjectProperty(p) => {
                            let key = self.key(&p.key, p.computed);
                            Some(Prop::Init { key, value: self.expr(&p.value) })
                        }
                    })
                    .collect(),
            ),
            Expression::ArrowFunctionExpression(a) => Expr::Lambda(Box::new(self.arrow(a))),
            Expression::FunctionExpression(f) => {
                if f.id.is_some() {
                    // Il nome di un'espressione funzione vale solo dentro il suo corpo (ricorsione).
                    let mut s = HashSet::new();
                    s.extend(f.id.as_ref().map(|i| i.name.to_string()));
                    self.scopes.push(s);
                    let func = self.function(f);
                    self.scopes.pop();
                    Expr::Lambda(Box::new(func))
                } else {
                    Expr::Lambda(Box::new(self.function(f)))
                }
            }
            Expression::AssignmentExpression(a) => {
                let op = assign_op(a.operator.as_str());
                let target = self.assign_target(&a.left);
                Expr::Assign { target, op, value: Box::new(self.expr(&a.right)) }
            }
            Expression::UpdateExpression(u) => {
                let target = self.simple_target(&u.argument);
                Expr::Update { target, increment: u.operator.as_str() == "++", prefix: u.prefix }
            }
            Expression::AwaitExpression(a) => Expr::Await(Box::new(self.expr(&a.argument))),
            Expression::UnaryExpression(u) => {
                let op = match u.operator.as_str() {
                    "-" => UnaryOp::Neg,
                    "+" => UnaryOp::Plus,
                    "!" => UnaryOp::Not,
                    "~" => UnaryOp::BitNot,
                    "typeof" => UnaryOp::TypeOf,
                    other => {
                        let what = format!("l'operatore `{other}`");
                        self.unsupported(u.span, &what, "assegna undefined o crea un oggetto nuovo con lo spread");
                        UnaryOp::Plus
                    }
                };
                Expr::Unary { op, expr: Box::new(self.expr(&u.argument)) }
            }
            Expression::BinaryExpression(b) => Expr::Binary {
                op: bin_op(b.operator.as_str()),
                left: Box::new(self.expr(&b.left)),
                right: Box::new(self.expr(&b.right)),
            },
            Expression::LogicalExpression(l) => Expr::Logical {
                op: logical_op(l.operator.as_str()),
                left: Box::new(self.expr(&l.left)),
                right: Box::new(self.expr(&l.right)),
            },
            Expression::ConditionalExpression(c) => Expr::Cond {
                test: Box::new(self.expr(&c.test)),
                then: Box::new(self.expr(&c.consequent)),
                els: Box::new(self.expr(&c.alternate)),
            },
            Expression::CallExpression(c) => self.call(&c.callee, &c.arguments, c.optional, c.span),
            Expression::ChainExpression(c) => match &c.expression {
                ChainElement::CallExpression(call) => self.call(&call.callee, &call.arguments, call.optional, call.span),
                ChainElement::TSNonNullExpression(n) => self.expr(&n.expression),
                other => match other.as_member_expression() {
                    Some(m) => self.member(m),
                    None => Expr::Lit(Lit::Undefined),
                },
            },
            Expression::NewExpression(n) => match &n.callee {
                Expression::Identifier(id) if NEW_CLASSES.contains(&id.name.as_str()) && !self.declared(id.name.as_str()) => {
                    Expr::New { class: id.name.to_string(), args: self.args(&n.arguments) }
                }
                _ => {
                    self.unsupported(n.span, "`new` di questa classe", "oggetti letterali; new solo per Error, Map, Set, Array");
                    Expr::Lit(Lit::Undefined)
                }
            },
            Expression::ParenthesizedExpression(p) => self.expr(&p.expression),
            Expression::TSAsExpression(t) => self.expr(&t.expression),
            Expression::TSSatisfiesExpression(t) => self.expr(&t.expression),
            Expression::TSTypeAssertion(t) => self.expr(&t.expression),
            Expression::TSNonNullExpression(t) => self.expr(&t.expression),
            Expression::TSInstantiationExpression(t) => self.expr(&t.expression),
            Expression::SequenceExpression(s) => {
                self.unsupported(s.span, "l'operatore virgola", "un'istruzione per riga");
                Expr::Lit(Lit::Undefined)
            }
            other => {
                if let Some(m) = other.as_member_expression() {
                    return self.member(m);
                }
                let (what, allowed) = match other {
                    Expression::ClassExpression(_) => ("una classe", "funzioni e oggetti letterali"),
                    Expression::ImportExpression(_) => ("import()", "gli strumenti sono funzioni già disponibili"),
                    Expression::ThisExpression(_) | Expression::Super(_) => ("this/super", "passa i valori come argomenti"),
                    Expression::YieldExpression(_) => ("yield", "una funzione che restituisce una lista"),
                    Expression::TaggedTemplateExpression(_) => ("un template con tag", "`testo ${valore}`"),
                    Expression::BigIntLiteral(_) => ("un BigInt", "numeri normali"),
                    _ => ("questa espressione", "chiamate, letterali, operatori, frecce"),
                };
                self.unsupported(other.span(), what, allowed);
                Expr::Lit(Lit::Undefined)
            }
        }
    }

    fn member(&mut self, m: &MemberExpression<'_>) -> Expr {
        match m {
            MemberExpression::StaticMemberExpression(s) => Expr::Field {
                obj: Box::new(self.expr(&s.object)),
                name: s.property.name.to_string(),
                optional: s.optional,
            },
            MemberExpression::ComputedMemberExpression(c) => Expr::Index {
                obj: Box::new(self.expr(&c.object)),
                index: Box::new(self.expr(&c.expression)),
                optional: c.optional,
            },
            MemberExpression::PrivateFieldExpression(p) => {
                self.unsupported(p.span, "un campo privato", "oggetto.campo");
                Expr::Lit(Lit::Undefined)
            }
        }
    }

    fn call(&mut self, callee: &Expression<'_>, args: &[Argument<'_>], optional: bool, span: oxc_span::Span) -> Expr {
        if let Expression::Identifier(id) = callee.without_parentheses() {
            let name = id.name.as_str();
            if !self.declared(name) && !GLOBALS.contains(&name) {
                let id_num = self.next_call;
                self.next_call += 1;
                let line = self.line(span);
                return Expr::ToolCall { id: id_num, line, tool: name.to_string(), args: self.args(args) };
            }
        }
        let callee = Box::new(self.expr(callee));
        Expr::Call { callee, args: self.args(args), optional }
    }

    fn args(&mut self, args: &[Argument<'_>]) -> Vec<Arg> {
        args.iter()
            .map(|a| match a {
                Argument::SpreadElement(s) => Arg::Spread(self.expr(&s.argument)),
                other => Arg::Value(self.expr(other.to_expression())),
            })
            .collect()
    }

    fn arrow(&mut self, a: &ArrowFunctionExpression<'_>) -> Function {
        self.scopes.push(HashSet::new());
        let (params, rest) = self.params(&a.params);
        let body = match (a.get_expression(), a.get_function_body()) {
            (Some(e), _) => {
                let line = self.line(e.span());
                vec![Stmt { line, kind: StmtKind::Return(Some(self.expr(e))) }]
            }
            (None, Some(b)) => self.block(&b.statements),
            (None, None) => Vec::new(),
        };
        self.scopes.pop();
        Function { name: None, params, rest, body, is_async: a.r#async }
    }

    fn assign_target(&mut self, t: &AssignmentTarget<'_>) -> Place {
        match t.as_simple_assignment_target() {
            Some(s) => self.simple_target(s),
            None => {
                self.unsupported(t.span(), "un assegnamento destrutturato", "const [a, b] = …; oppure un assegnamento per variabile");
                Place::Var(String::new())
            }
        }
    }

    fn simple_target(&mut self, t: &SimpleAssignmentTarget<'_>) -> Place {
        match t {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                let name = id.name.as_str();
                if !self.declared(name) {
                    self.free_name(name, id.span);
                }
                Place::Var(name.to_string())
            }
            SimpleAssignmentTarget::TSAsExpression(x) => self.place_of(&x.expression),
            SimpleAssignmentTarget::TSSatisfiesExpression(x) => self.place_of(&x.expression),
            SimpleAssignmentTarget::TSNonNullExpression(x) => self.place_of(&x.expression),
            SimpleAssignmentTarget::TSTypeAssertion(x) => self.place_of(&x.expression),
            other => match other.as_member_expression().map(|m| self.member(m)) {
                Some(Expr::Field { obj, name, .. }) => Place::Field { obj, name },
                Some(Expr::Index { obj, index, .. }) => Place::Index { obj, index },
                _ => Place::Var(String::new()),
            },
        }
    }

    fn place_of(&mut self, e: &Expression<'_>) -> Place {
        match self.expr(e) {
            Expr::Var(n) => Place::Var(n),
            Expr::Field { obj, name, .. } => Place::Field { obj, name },
            Expr::Index { obj, index, .. } => Place::Index { obj, index },
            _ => {
                self.unsupported(e.span(), "questo assegnamento", "variabile = valore, oggetto.campo = valore");
                Place::Var(String::new())
            }
        }
    }
}

fn assign_op(op: &str) -> AssignOp {
    match op {
        "||=" => AssignOp::Logical(LogicalOp::Or),
        "&&=" => AssignOp::Logical(LogicalOp::And),
        "??=" => AssignOp::Logical(LogicalOp::Nullish),
        "=" => AssignOp::Set,
        other => AssignOp::Arith(bin_op(other.trim_end_matches('='))),
    }
}

fn bin_op(op: &str) -> BinOp {
    match op {
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*" => BinOp::Mul,
        "/" => BinOp::Div,
        "%" => BinOp::Rem,
        "**" => BinOp::Pow,
        "==" => BinOp::Eq,
        "===" => BinOp::StrictEq,
        "!=" => BinOp::Ne,
        "!==" => BinOp::StrictNe,
        "<" => BinOp::Lt,
        "<=" => BinOp::Le,
        ">" => BinOp::Gt,
        ">=" => BinOp::Ge,
        "in" => BinOp::In,
        "instanceof" => BinOp::InstanceOf,
        "&" => BinOp::BitAnd,
        "|" => BinOp::BitOr,
        "^" => BinOp::BitXor,
        "<<" => BinOp::Shl,
        ">>" => BinOp::Shr,
        _ => BinOp::UShr,
    }
}

fn logical_op(op: &str) -> LogicalOp {
    match op {
        "&&" => LogicalOp::And,
        "||" => LogicalOp::Or,
        _ => LogicalOp::Nullish,
    }
}
