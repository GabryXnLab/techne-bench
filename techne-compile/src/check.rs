//! Controllo statico delle chiamate di strumento contro gli schemi dei `ToolSpec` (K2.3). Corregge
//! in automatico solo i nomi con una sola candidata compatibile; tipi, enum e valori tornano al
//! modello con la correzione proposta.

use std::collections::{BTreeSet, HashMap};

use serde_json::{Map, Value};
use techne_core::{Effect, ToolSpec};

use crate::check_schema::{Found, check_value, closest, compatible, near};
use crate::ir::{Arg, Expr, Pattern, Program, Prop, PropKey, Stmt, StmtKind};
use crate::visit_mut::{self, VisitMut};

pub use crate::check_render::render;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    UnknownTool,
    UnknownArg,
    MissingArg,
    WrongType,
    NotInEnum,
    UnknownField,
}

/// Un problema non riparabile da solo. `suggestion`: per `UnknownTool`, `UnknownArg` e `UnknownField`
/// il solo nome proposto; per gli altri una frase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub line: u32,
    pub call: Option<u32>,
    pub tool: String,
    pub kind: IssueKind,
    /// Percorso del parametro (`/op`) o del campo (`/risultato`).
    pub path: String,
    pub message: String,
    pub suggestion: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FixKind {
    RenameTool { from: String, to: String },
    RenameArg { from: String, to: String },
}

/// Correzione applicata all'IR; `tool` è il nome dopo la correzione.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    pub line: u32,
    pub call: u32,
    pub tool: String,
    pub kind: FixKind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckReport {
    pub issues: Vec<Issue>,
    pub fixes: Vec<Fix>,
}

/// Applica in `program` solo le correzioni sicure (registrate in `fixes`), il resto va in `issues`.
pub fn check(program: &mut Program, tools: &[ToolSpec], host_builtins: &[&str]) -> CheckReport {
    let mut ck = Checker {
        tools: tools.iter().map(|t| (t.name.as_str(), t)).collect(),
        builtins: host_builtins,
        report: CheckReport::default(),
        phase: Phase::Declarations,
        decls: HashMap::new(),
        bound: HashMap::new(),
        final_tool: HashMap::new(),
        line: 0,
    };
    for phase in [Phase::Declarations, Phase::Calls, Phase::Fields] {
        ck.phase = phase;
        visit_mut::stmts(&mut ck, &mut program.body);
    }
    let mut report = ck.report;
    report.issues.sort_by_key(|i| i.line);
    report.issues.dedup();
    report
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Declarations,
    Calls,
    Fields,
}

struct Checker<'a> {
    tools: HashMap<&'a str, &'a ToolSpec>,
    builtins: &'a [&'a str],
    report: CheckReport,
    phase: Phase,
    /// Quante volte il programma dichiara ogni nome: un campo `r.x` si controlla solo se `r` ha una dichiarazione.
    decls: HashMap<String, u32>,
    /// Variabile `const` inizializzata con la chiamata di id dato.
    bound: HashMap<String, u32>,
    final_tool: HashMap<u32, String>,
    line: u32,
}

fn pattern_names(p: &Pattern, out: &mut Vec<String>) {
    match p {
        Pattern::Ident(n) => out.push(n.clone()),
        Pattern::Object { props, rest } => {
            props.iter().for_each(|pp| pattern_names(&pp.value, out));
            out.extend(rest.clone());
        }
        Pattern::Array { items, rest } => {
            items.iter().flatten().for_each(|i| pattern_names(i, out));
            if let Some(r) = rest {
                pattern_names(r, out);
            }
        }
        Pattern::Default { pat, .. } => pattern_names(pat, out),
    }
}

fn peel_await(e: &Expr) -> &Expr {
    match e {
        Expr::Await(x) => peel_await(x),
        other => other,
    }
}

impl<'a> Checker<'a> {
    fn declare(&mut self, p: &Pattern) {
        let mut names = Vec::new();
        pattern_names(p, &mut names);
        for n in names {
            *self.decls.entry(n).or_default() += 1;
        }
    }

    fn collect(&mut self, s: &Stmt) {
        match &s.kind {
            StmtKind::Let { pat, init, mutable } => {
                self.declare(pat);
                if let (Pattern::Ident(n), Some(init), false) = (pat, init, mutable)
                    && let Expr::ToolCall { id, .. } = peel_await(init)
                {
                    self.bound.insert(n.clone(), *id);
                }
            }
            StmtKind::ForOf { pat, .. } | StmtKind::ForIn { pat, .. } => self.declare(pat),
            StmtKind::Try { catch: Some(c), .. } => c.param.iter().for_each(|p| self.declare(p)),
            StmtKind::Function(f) => {
                f.name.iter().for_each(|n| *self.decls.entry(n.clone()).or_default() += 1);
                f.params.iter().chain(f.rest.as_deref()).for_each(|p| self.declare(p));
            }
            _ => {}
        }
    }

    fn issue(&mut self, line: u32, call: u32, tool: &str, f: Found) {
        self.report.issues.push(Issue { line, call: Some(call), tool: tool.into(), kind: f.kind, path: f.path, message: f.message, suggestion: f.suggestion });
    }

    fn call(&mut self, id: u32, line: u32, tool: &mut String, args: &mut [Arg]) {
        if self.builtins.contains(&tool.as_str()) {
            return;
        }
        let spec = match self.tools.get(tool.as_str()) {
            Some(s) => *s,
            None => {
                let mut near_tools: Vec<&str> = self.tools.keys().copied().filter(|n| near(tool, n).is_some()).collect();
                near_tools.sort_unstable();
                if let [only] = near_tools[..] {
                    let spec = self.tools[only];
                    let kind = FixKind::RenameTool { from: tool.clone(), to: only.into() };
                    self.report.fixes.push(Fix { line, call: id, tool: only.into(), kind });
                    *tool = only.into();
                    spec
                } else {
                    let suggestion = closest(tool, self.tools.keys().copied()).map(str::to_string);
                    let message = match &suggestion {
                        Some(s) => format!("lo strumento `{tool}` non esiste; quello più vicino è `{s}`"),
                        None => format!("lo strumento `{tool}` non esiste e nessun nome del catalogo gli somiglia"),
                    };
                    let found = Found { kind: IssueKind::UnknownTool, path: String::new(), message, suggestion };
                    self.issue(line, id, tool, found);
                    return;
                }
            }
        };
        self.final_tool.insert(id, tool.clone());
        self.args(id, line, spec, args);
    }

    fn args(&mut self, id: u32, line: u32, spec: &ToolSpec, args: &mut [Arg]) {
        let schema = &spec.input_schema;
        let props = schema.get("properties").and_then(Value::as_object);
        let required: Vec<&str> = schema.get("required").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).collect();
        let name = spec.name.as_str();
        let (Some(props), true) = (props, !matches!(args.first(), Some(Arg::Spread(_)))) else { return };
        let obj_props = match args.first_mut() {
            None => {
                for r in required {
                    self.missing(id, line, name, r, props);
                }
                return;
            }
            Some(Arg::Value(Expr::Object(ps))) => ps,
            Some(_) => return,
        };
        let dynamic = obj_props.iter().any(|p| !matches!(p, Prop::Init { key: PropKey::Name(_), .. }));
        let closed = schema.get("additionalProperties") == Some(&Value::Bool(false));
        let keys: BTreeSet<String> = obj_props.iter().filter_map(|p| if let Prop::Init { key: PropKey::Name(k), .. } = p { Some(k.clone()) } else { None }).collect();
        let unknown: Vec<&String> = if closed { keys.iter().filter(|k| !props.contains_key(*k)).collect() } else { Vec::new() };
        let unused: Vec<&String> = props.keys().filter(|p| !keys.contains(*p)).collect();
        // Gli argomenti li scrive il modello e possono essere migliaia: niente scansioni per chiave.
        let mut by_name: HashMap<&str, &Expr> = HashMap::new();
        for p in obj_props.iter() {
            if let Prop::Init { key: PropKey::Name(n), value } = p {
                by_name.entry(n.as_str()).or_insert(value);
            }
        }
        let value_of = |k: &str| by_name.get(k).copied();
        let mut cands: Vec<(&String, Vec<&String>)> = unknown
            .iter()
            .map(|k| (*k, unused.iter().copied().filter(|p| near(k, p).is_some() && value_of(k).is_none_or(|v| compatible(v, &props[*p]))).collect()))
            .collect();
        if let ([(k, c)], false) = (&mut cands[..], dynamic)
            && c.is_empty()
        {
            let missing: Vec<&String> = props.keys().filter(|p| required.contains(&p.as_str()) && !keys.contains(*p)).collect();
            if let [m] = missing[..]
                && value_of(k).is_none_or(|v| compatible(v, &props[m]))
            {
                c.push(m);
            }
        }
        let mut renames: Vec<(String, String)> = Vec::new();
        let mut found = Vec::new();
        // Quante chiavi sconosciute vogliono ogni parametro (le chiavi di `cands` sono distinte).
        let mut claims: HashMap<&str, u32> = HashMap::new();
        for x in cands.iter().flat_map(|(_, c)| c) {
            *claims.entry(x.as_str()).or_default() += 1;
        }
        for (k, c) in &cands {
            let shared = c.iter().any(|x| claims[x.as_str()] > 1);
            match (&c[..], dynamic || shared) {
                ([only], false) => renames.push(((*k).clone(), (*only).clone())),
                _ => {
                    let near_unused = closest(k, unused.iter().map(|s| s.as_str())).map(str::to_string);
                    let allowed = props.keys().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(", ");
                    let hint = near_unused.as_ref().map_or(String::new(), |s| format!("; forse intendevi `{s}`"));
                    found.push(Found { kind: IssueKind::UnknownArg, path: format!("/{k}"), message: format!("`{k}` non è un parametro di `{name}` (ammessi: {allowed}){hint}"), suggestion: near_unused });
                }
            }
        }
        for p in obj_props.iter_mut() {
            if let Prop::Init { key: PropKey::Name(k), .. } = p
                && let Some((from, to)) = renames.iter().find(|(f, _)| f == k)
            {
                self.report.fixes.push(Fix { line, call: id, tool: name.into(), kind: FixKind::RenameArg { from: from.clone(), to: to.clone() } });
                *k = to.clone();
            }
        }
        let present: BTreeSet<String> = obj_props.iter().filter_map(|p| if let Prop::Init { key: PropKey::Name(k), .. } = p { Some(k.clone()) } else { None }).collect();
        for f in found {
            self.issue(line, id, name, f);
        }
        if !dynamic {
            for r in required.iter().filter(|r| !present.contains(**r)) {
                self.missing(id, line, name, r, props);
            }
        }
        let mut values = Vec::new();
        for p in obj_props.iter() {
            if let Prop::Init { key: PropKey::Name(k), value } = p
                && let Some(s) = props.get(k)
            {
                check_value(value, s, &format!("/{k}"), &mut values);
            }
        }
        for f in values {
            self.issue(line, id, name, f);
        }
    }

    fn missing(&mut self, id: u32, line: u32, tool: &str, param: &str, props: &Map<String, Value>) {
        let ty = props.get(param).and_then(|s| s.get("type")).and_then(Value::as_str).map_or(String::new(), |t| format!(" (tipo `{t}`)"));
        let message = format!("manca il parametro obbligatorio `{param}`{ty} di `{tool}`");
        self.issue(line, id, tool, Found { kind: IssueKind::MissingArg, path: format!("/{param}"), message, suggestion: Some(format!("aggiungi `{param}`")) });
    }

    /// Lo strumento tipizzato la cui chiamata inizializza `var` (dichiarata una volta sola).
    fn typed(&self, var: &str) -> Option<(u32, &'a ToolSpec)> {
        let (Some(&id), Some(1)) = (self.bound.get(var), self.decls.get(var)) else { return None };
        let spec = *self.final_tool.get(&id).and_then(|t| self.tools.get(t.as_str()))?;
        spec.output_schema.as_ref().map(|_| (id, spec))
    }

    /// `r.x`: l'esito come lo vede il programma è la busta del ponte (`risultato` + `dati`, o `proposta` +
    /// `risultato` per una proposta, techne-core `Gate`); `output_schema` descrive `dati`, non la busta.
    fn envelope_field(&mut self, var: &str, field: &str) {
        let Some((id, spec)) = self.typed(var) else { return };
        let envelope: &[&str] = if spec.effect == Effect::Propose { &["proposta", "risultato"] } else { &["risultato", "dati"] };
        if envelope.contains(&field) || JS_OBJECT_METHODS.contains(&field) {
            return;
        }
        let data = spec.output_schema.as_ref().and_then(|o| o.get("properties")).and_then(Value::as_object);
        let hint = match data {
            Some(p) if spec.effect != Effect::Propose && p.contains_key(field) => format!("; `{field}` sta in `dati`: `{var}.dati.{field}`"),
            _ => String::new(),
        };
        let allowed = envelope.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(", ");
        let message = format!("l'esito di `{}` non ha il campo `{field}` (campi: {allowed}){hint}", spec.name);
        let suggestion = if hint.is_empty() { closest(field, envelope.iter().copied()).map(str::to_string) } else { Some(format!("dati.{field}")) };
        self.unknown_field(id, spec, field, message, suggestion);
    }

    /// `r.dati.x`, controllato contro `output_schema`.
    fn data_field(&mut self, var: &str, field: &str) {
        let Some((id, spec)) = self.typed(var).filter(|(_, s)| s.effect != Effect::Propose) else { return };
        let Some(out) = spec.output_schema.as_ref() else { return };
        let Some(props) = out.get("properties").and_then(Value::as_object) else { return };
        if out.get("type").is_some_and(|t| t != "object") || props.contains_key(field) || JS_OBJECT_METHODS.contains(&field) {
            return;
        }
        let suggestion = closest(field, props.keys().map(String::as_str)).map(str::to_string);
        let allowed = props.keys().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(", ");
        let message = format!("`dati` nell'esito di `{}` non ha il campo `{field}` (campi di `dati`: {allowed})", spec.name);
        self.unknown_field(id, spec, field, message, suggestion);
    }

    fn unknown_field(&mut self, id: u32, spec: &ToolSpec, field: &str, message: String, suggestion: Option<String>) {
        let name = spec.name.clone();
        let line = self.line;
        self.issue(line, id, &name, Found { kind: IssueKind::UnknownField, path: format!("/{field}"), message, suggestion });
    }
}

const JS_OBJECT_METHODS: &[&str] = &["toString", "valueOf", "hasOwnProperty", "constructor"];

impl VisitMut for Checker<'_> {
    fn stmt(&mut self, s: &mut Stmt) {
        self.line = s.line;
        if self.phase == Phase::Declarations {
            self.collect(s);
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match (self.phase, e) {
            (Phase::Declarations, Expr::Lambda(f)) => {
                f.params.iter().chain(f.rest.as_deref()).for_each(|p| self.declare(p));
            }
            (Phase::Calls, Expr::ToolCall { id, line, tool, args }) => self.call(*id, *line, tool, args),
            (Phase::Fields, Expr::Field { obj, name, .. }) => match &**obj {
                Expr::Var(v) => {
                    let (v, name) = (v.clone(), name.clone());
                    self.envelope_field(&v, &name);
                }
                Expr::Field { obj: inner, name: data, .. } if data == "dati" => {
                    if let Expr::Var(v) = &**inner {
                        let (v, name) = (v.clone(), name.clone());
                        self.data_field(&v, &name);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
