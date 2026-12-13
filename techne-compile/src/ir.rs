//! IR comune alle lingue di superficie (D49): istruzioni e valori con la riga d'origine, le chiamate
//! di strumento separate da quelle di funzioni locali o globali della lingua. Niente tipi di oxc qui:
//! il front-end Python (K2.6) produce gli stessi nodi.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceLang {
    TypeScript,
    Python,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Program {
    pub lang: SourceLang,
    pub body: Vec<Stmt>,
    /// Numero di chiamate di strumento: gli `id` vanno da 0 a `tool_calls - 1`, in ordine di sorgente.
    pub tool_calls: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stmt {
    pub line: u32,
    pub kind: StmtKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StmtKind {
    Let { pat: Pattern, init: Option<Expr>, mutable: bool },
    Assign { target: Place, op: AssignOp, value: Expr },
    Expr(Expr),
    If { test: Expr, then: Vec<Stmt>, els: Vec<Stmt> },
    /// `for (init; test; update)`: `init` è già un `Let` o un'espressione.
    For { init: Vec<Stmt>, test: Option<Expr>, update: Option<Expr>, body: Vec<Stmt> },
    ForOf { pat: Pattern, iter: Expr, body: Vec<Stmt> },
    ForIn { pat: Pattern, obj: Expr, body: Vec<Stmt> },
    While { test: Expr, body: Vec<Stmt>, do_while: bool },
    Switch { disc: Expr, cases: Vec<SwitchCase> },
    Try { body: Vec<Stmt>, catch: Option<Catch>, finally: Vec<Stmt> },
    Function(Function),
    Return(Option<Expr>),
    Throw(Expr),
    Break,
    Continue,
    Block(Vec<Stmt>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SwitchCase {
    /// `None` è `default`.
    pub test: Option<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Catch {
    pub param: Option<Pattern>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Function {
    pub name: Option<String>,
    pub params: Vec<Pattern>,
    /// `...resto` in fondo ai parametri.
    pub rest: Option<Box<Pattern>>,
    pub body: Vec<Stmt>,
    pub is_async: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Pattern {
    Ident(String),
    Object { props: Vec<PatProp>, rest: Option<String> },
    Array { items: Vec<Option<Pattern>>, rest: Option<Box<Pattern>> },
    Default { pat: Box<Pattern>, value: Expr },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatProp {
    pub key: PropKey,
    pub value: Pattern,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Place {
    Var(String),
    Field { obj: Box<Expr>, name: String },
    Index { obj: Box<Expr>, index: Box<Expr> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssignOp {
    Set,
    Arith(BinOp),
    /// `??=`, `||=`, `&&=`.
    Logical(LogicalOp),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Lit {
    Null,
    Undefined,
    Bool(bool),
    Num(f64),
    Str(String),
    /// Sorgente della regex com'è scritta (`/x/g`): solo argomento dei metodi delle stringhe.
    Regex(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PropKey {
    Name(String),
    Computed(Box<Expr>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Prop {
    Init { key: PropKey, value: Expr },
    Spread(Expr),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Arg {
    Value(Expr),
    Spread(Expr),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnaryOp {
    Neg,
    Plus,
    Not,
    BitNot,
    TypeOf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Eq,
    StrictEq,
    Ne,
    StrictNe,
    Lt,
    Le,
    Gt,
    Ge,
    In,
    InstanceOf,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    UShr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogicalOp {
    And,
    Or,
    Nullish,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Expr {
    Lit(Lit),
    Template { quasis: Vec<String>, exprs: Vec<Expr> },
    Array(Vec<Arg>),
    Object(Vec<Prop>),
    /// Variabile o funzione dichiarata nel programma.
    Var(String),
    /// Nome globale della lingua (`JSON`, `Math`, `console`, `Promise`, `parseFloat`…), mai uno strumento.
    Global(String),
    /// Chiamata di uno strumento dell'host: nome libero non dichiarato e non globale.
    ToolCall { id: u32, line: u32, tool: String, args: Vec<Arg> },
    Call { callee: Box<Expr>, args: Vec<Arg>, optional: bool },
    New { class: String, args: Vec<Arg> },
    Field { obj: Box<Expr>, name: String, optional: bool },
    Index { obj: Box<Expr>, index: Box<Expr>, optional: bool },
    Unary { op: UnaryOp, expr: Box<Expr> },
    Binary { op: BinOp, left: Box<Expr>, right: Box<Expr> },
    Logical { op: LogicalOp, left: Box<Expr>, right: Box<Expr> },
    Cond { test: Box<Expr>, then: Box<Expr>, els: Box<Expr> },
    /// Funzione anonima o freccia; il corpo di una freccia a espressione è un `Return`.
    Lambda(Box<Function>),
    Await(Box<Expr>),
    /// Assegnamento usato come valore (`x = y` dentro un'espressione).
    Assign { target: Place, op: AssignOp, value: Box<Expr> },
    Update { target: Place, increment: bool, prefix: bool },
}

impl Program {
    /// Chiamate di strumento in ordine di sorgente, con la riga.
    pub fn tool_calls(&self) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        crate::visit::stmts(&self.body, &mut |e| {
            if let Expr::ToolCall { tool, line, .. } = e {
                out.push((tool.clone(), *line));
            }
        });
        out
    }
}
