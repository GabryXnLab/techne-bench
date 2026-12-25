//! Grafo delle chiamate di strumento di un programma (K2.4): chi dipende da chi, quali si possono
//! lanciare insieme, quante possono essere al massimo. Analisi statica sull'IR, senza eseguire.
//!
//! Una chiamata dipende da un'altra se il suo esito arriva negli argomenti (variabili, campi,
//! destructuring, parametri di `map`/`filter`…) o se sta in un ramo deciso da quell'esito.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use techne_core::{Effect, ToolSpec};

use crate::ir::{AssignOp, Expr, Function, Pattern, Place, Program, PropKey, Stmt, StmtKind};
use crate::scan::{array_len, array_len_opt, collect_funcs, for_count, root_var, times};
use crate::visit;

pub(crate) type Deps = BTreeSet<u32>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallNode {
    pub id: u32,
    pub line: u32,
    pub tool: String,
    /// Chiamate il cui esito arriva alla sua esecuzione, per dati o per controllo.
    pub deps: Vec<u32>,
    pub in_loop: bool,
    /// Sta in un ramo (`if`, `switch`, `?:`, `&&`, `catch`): può non girare.
    pub conditional: bool,
    /// Uno strumento sconosciuto alle firme conta come `Write`: il caso prudente.
    pub effect: Effect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowGraph {
    /// Per id.
    pub nodes: Vec<CallNode>,
    /// Livelli eseguibili in parallelo; i `Write` restano fra loro nell'ordine del programma.
    pub batches: Vec<Vec<u32>>,
    /// Limite superiore delle chiamate; `None` se un ciclo ha un numero di giri non noto.
    pub max_calls: Option<u32>,
    /// Numero di livelli: la latenza è questa, non il numero di chiamate.
    pub critical_path: u32,
}

pub(crate) const HOF: &[&str] = &["map", "flatMap", "filter", "forEach", "find", "findIndex", "some", "every", "reduce", "sort"];
pub(crate) const MUTATORS: &[&str] = &["push", "unshift", "splice", "set", "add", "append", "extend"];

pub fn flow(program: &Program, tools: &[ToolSpec]) -> FlowGraph {
    let mut cx = Cx {
        tools: tools.iter().map(|t| (t.name.as_str(), t)).collect(),
        funcs: HashMap::new(),
        scopes: vec![HashMap::new()],
        nodes: BTreeMap::new(),
        order: Vec::new(),
        total: Some(0),
        ctrl: Deps::new(),
        in_loop: false,
        cond: false,
        mult: Some(1),
        rets: Vec::new(),
        active: Vec::new(),
        inlined: 0,
    };
    collect_funcs(&program.body, &mut cx.funcs);
    cx.block(&program.body);
    cx.add_unreached(program);
    cx.finish()
}

#[derive(Clone, Default)]
pub(crate) struct Info {
    pub(crate) deps: Deps,
    pub(crate) len: Option<u32>,
}

pub(crate) struct Cx<'a> {
    pub(crate) tools: HashMap<&'a str, &'a ToolSpec>,
    pub(crate) funcs: HashMap<&'a str, &'a Function>,
    pub(crate) scopes: Vec<HashMap<String, Info>>,
    pub(crate) nodes: BTreeMap<u32, CallNode>,
    pub(crate) order: Vec<u32>,
    pub(crate) total: Option<u32>,
    pub(crate) ctrl: Deps,
    pub(crate) in_loop: bool,
    pub(crate) cond: bool,
    pub(crate) mult: Option<u32>,
    pub(crate) rets: Vec<Deps>,
    pub(crate) active: Vec<&'a str>,
    /// Funzioni locali già espanse, contro [`crate::scan::MAX_INLININGS`].
    pub(crate) inlined: usize,
}

impl<'a> Cx<'a> {
    pub(crate) fn lookup(&self, name: &str) -> Option<&Info> {
        self.scopes.iter().rev().find_map(|s| s.get(name))
    }

    pub(crate) fn define(&mut self, name: &str, deps: Deps, len: Option<u32>) {
        if let Some(s) = self.scopes.last_mut() {
            s.insert(name.to_string(), Info { deps, len });
        }
    }

    pub(crate) fn union_var(&mut self, name: &str, deps: &Deps) {
        if let Some(info) = self.scopes.iter_mut().rev().find_map(|s| s.get_mut(name)) {
            info.deps.extend(deps);
            info.len = None;
        }
    }

    pub(crate) fn looped<R>(&mut self, n: Option<u32>, f: impl FnOnce(&mut Self) -> R) -> R {
        let (il, m) = (self.in_loop, self.mult);
        self.in_loop = true;
        self.mult = times(m, n);
        let r = f(self);
        (self.in_loop, self.mult) = (il, m);
        r
    }

    pub(crate) fn branch<R>(&mut self, extra: &Deps, f: impl FnOnce(&mut Self) -> R) -> R {
        let (ctrl, cond) = (self.ctrl.clone(), self.cond);
        self.ctrl.extend(extra);
        self.cond = true;
        let r = f(self);
        (self.ctrl, self.cond) = (ctrl, cond);
        r
    }

    pub(crate) fn scoped<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        self.scopes.push(HashMap::new());
        let r = f(self);
        self.scopes.pop();
        r
    }

    pub(crate) fn bind(&mut self, p: &'a Pattern, d: &Deps, len: Option<u32>) {
        match p {
            Pattern::Ident(n) => self.define(n, d.clone(), len),
            Pattern::Object { props, rest } => {
                for pp in props {
                    if let PropKey::Computed(e) = &pp.key {
                        self.eval(e);
                    }
                    self.bind(&pp.value, d, None);
                }
                if let Some(r) = rest {
                    self.define(r, d.clone(), None);
                }
            }
            Pattern::Array { items, rest } => {
                items.iter().flatten().for_each(|i| self.bind(i, d, None));
                if let Some(r) = rest {
                    self.bind(r, d, None);
                }
            }
            Pattern::Default { pat, value } => {
                let mut dd = d.clone();
                dd.extend(self.eval(value));
                self.bind(pat, &dd, len);
            }
        }
    }

    pub(crate) fn block(&mut self, body: &'a [Stmt]) {
        body.iter().for_each(|s| self.stmt(s));
    }

    pub(crate) fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Let { pat, init, .. } => {
                let mut d = init.as_ref().map(|e| self.eval(e)).unwrap_or_default();
                d.extend(&self.ctrl);
                let len = match init {
                    Some(Expr::Array(items)) => array_len(items),
                    Some(Expr::Var(v)) => self.lookup(v).and_then(|i| i.len),
                    _ => None,
                };
                self.bind(pat, &d, len);
            }
            StmtKind::Assign { target, op, value } => {
                self.assign(target, *op, value);
            }
            StmtKind::Expr(e) | StmtKind::Throw(e) => {
                self.eval(e);
            }
            StmtKind::Return(e) => {
                let mut d = e.as_ref().map(|e| self.eval(e)).unwrap_or_default();
                d.extend(&self.ctrl);
                if let Some(r) = self.rets.last_mut() {
                    r.extend(d);
                }
            }
            StmtKind::If { test, then, els } => {
                let t = self.eval(test);
                self.branch(&t, |c| {
                    c.scoped(|c| c.block(then));
                    c.scoped(|c| c.block(els));
                });
            }
            StmtKind::For { init, test, update, body } => self.scoped(|c| {
                c.block(init);
                let n = for_count(init, test, update);
                c.looped(n, |c| {
                    let t = test.as_ref().map(|e| c.eval(e)).unwrap_or_default();
                    c.branch(&t, |c| {
                        c.scoped(|c| c.block(body));
                        update.iter().for_each(|e| {
                            c.eval(e);
                        });
                    });
                });
            }),
            StmtKind::ForOf { pat, iter, body } => {
                let d = self.eval(iter);
                let n = match iter {
                    Expr::Array(items) => array_len(items),
                    Expr::Var(v) => self.lookup(v).and_then(|i| i.len),
                    _ => None,
                };
                self.scoped(|c| {
                    c.bind(pat, &d, None);
                    c.looped(n, |c| c.branch(&d, |c| c.block(body)));
                });
            }
            StmtKind::ForIn { pat, obj, body } => {
                let d = self.eval(obj);
                self.scoped(|c| {
                    c.bind(pat, &d, None);
                    c.looped(None, |c| c.branch(&d, |c| c.block(body)));
                });
            }
            StmtKind::While { test, body, .. } => self.looped(None, |c| {
                let t = c.eval(test);
                c.branch(&t, |c| c.scoped(|c| c.block(body)));
            }),
            StmtKind::Switch { disc, cases } => {
                let mut d = self.eval(disc);
                for case in cases {
                    if let Some(t) = &case.test {
                        d.extend(self.eval(t));
                    }
                }
                self.branch(&d, |c| {
                    for case in cases {
                        c.scoped(|c| c.block(&case.body));
                    }
                });
            }
            StmtKind::Try { body, catch, finally } => {
                let before = self.order.len();
                self.scoped(|c| c.block(body));
                let seen: Deps = self.order[before..].iter().copied().collect();
                if let Some(ca) = catch {
                    self.scoped(|c| {
                        if let Some(p) = &ca.param {
                            c.bind(p, &seen, None);
                        }
                        c.branch(&Deps::new(), |c| c.block(&ca.body));
                    });
                }
                self.scoped(|c| c.block(finally));
            }
            // L'IR usa `Block` anche per `const a = 1, b = 2`: senza scope proprio i nomi restano visibili.
            StmtKind::Block(b) => self.block(b),
            StmtKind::Function(_) | StmtKind::Break | StmtKind::Continue => {}
        }
    }

    pub(crate) fn assign(&mut self, target: &'a Place, op: AssignOp, value: &'a Expr) -> Deps {
        let mut d = self.eval(value);
        d.extend(&self.ctrl);
        match target {
            Place::Var(n) => {
                self.union_var(n, &d);
                if let (AssignOp::Set, Some(len)) = (op, array_len_opt(value))
                    && let Some(info) = self.scopes.iter_mut().rev().find_map(|s| s.get_mut(n.as_str()))
                {
                    info.len = Some(len);
                }
            }
            Place::Field { obj, .. } => {
                self.eval(obj);
                if let Some(r) = root_var(obj) {
                    self.union_var(r, &d);
                }
            }
            Place::Index { obj, index } => {
                self.eval(obj);
                self.eval(index);
                if let Some(r) = root_var(obj) {
                    self.union_var(r, &d);
                }
            }
        }
        d
    }

    /// Chiamate che nessun percorso ha raggiunto (funzioni mai chiamate, passate come valori):
    /// restano nel grafo, senza dipendenze note e da considerare incerte.
    pub(crate) fn add_unreached(&mut self, program: &Program) {
        let mut missing = Vec::new();
        visit::stmts(&program.body, &mut |e| {
            if let Expr::ToolCall { id, line, tool, .. } = e {
                missing.push((*id, *line, tool.clone()));
            }
        });
        for (id, line, tool) in missing {
            if self.nodes.contains_key(&id) {
                continue;
            }
            let effect = self.tools.get(tool.as_str()).map_or(Effect::Write, |t| t.effect);
            self.nodes.insert(id, CallNode { id, line, tool, deps: Vec::new(), in_loop: true, conditional: true, effect });
            self.order.push(id);
            self.total = None;
        }
    }

    pub(crate) fn finish(self) -> FlowGraph {
        let mut prev_write = HashMap::new();
        let mut last = None;
        for id in &self.order {
            if self.nodes[id].effect == Effect::Write {
                prev_write.insert(*id, last);
                last = Some(*id);
            }
        }
        let mut level: HashMap<u32, u32> = HashMap::new();
        let mut visiting = BTreeSet::new();
        for id in self.nodes.keys() {
            level_of(*id, &self.nodes, &prev_write, &mut level, &mut visiting);
        }
        let depth = level.values().copied().max().unwrap_or(0);
        let mut batches = vec![Vec::new(); depth as usize];
        for (id, l) in &level {
            batches[*l as usize - 1].push(*id);
        }
        batches.iter_mut().for_each(|b| b.sort_unstable());
        FlowGraph { nodes: self.nodes.into_values().collect(), batches, max_calls: self.total, critical_path: depth }
    }
}

/// Livello (da 1) di una chiamata: uno più il massimo fra dipendenze e `Write` precedente. Un ciclo
/// di dipendenze (variabile portata da un giro all'altro) si spezza dove si richiude.
fn level_of(
    id: u32,
    nodes: &BTreeMap<u32, CallNode>,
    prev_write: &HashMap<u32, Option<u32>>,
    level: &mut HashMap<u32, u32>,
    visiting: &mut BTreeSet<u32>,
) -> u32 {
    if let Some(l) = level.get(&id) {
        return *l;
    }
    if !visiting.insert(id) {
        return 0;
    }
    let mut below = 0;
    let after = prev_write.get(&id).copied().flatten();
    for d in nodes[&id].deps.iter().copied().chain(after) {
        if nodes.contains_key(&d) && d != id {
            below = below.max(level_of(d, nodes, prev_write, level, visiting));
        }
    }
    visiting.remove(&id);
    level.insert(id, below + 1);
    below + 1
}
