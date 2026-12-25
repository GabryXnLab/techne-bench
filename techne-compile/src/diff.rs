//! Diff semantico fra due programmi (K5.2, D49 punto 6): istruzioni allineate sull'IR, non sul testo,
//! quindi righe spostate, spazi, virgolette o numerazione delle chiamate non contano. Un'istruzione
//! cambiata che resta la stessa chiamata (stesso strumento, stessa variabile) è un `Changed` con i
//! campi toccati: chi propone una modifica mostra «formula: expr», non due blocchi di testo.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::ir::{Arg, Expr, Pattern, Program, Prop, PropKey, Stmt, StmtKind};
use crate::visit_mut::{self, VisitMut};

/// Indici delle istruzioni di primo livello in `old.body` e `new.body`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Same { old: usize, new: usize },
    Removed { old: usize },
    Added { new: usize },
    /// Stessa chiamata con argomenti diversi; `fields` sono le chiavi dell'oggetto di argomenti
    /// cambiate, aggiunte o tolte (vuoto quando l'argomento non è un oggetto di campi).
    Changed { old: usize, new: usize, fields: Vec<String> },
}

impl Change {
    pub fn is_edit(&self) -> bool {
        !matches!(self, Change::Same { .. })
    }
}

/// Le istruzioni di `new` rispetto a `old`, nell'ordine di `new` (le tolte dopo le aggiunte dello
/// stesso tratto).
pub fn diff(old: &Program, new: &Program) -> Vec<Change> {
    let a: Vec<StmtKind> = old.body.iter().map(normalized).collect();
    let b: Vec<StmtKind> = new.body.iter().map(normalized).collect();
    let (n, m) = (a.len(), b.len());
    // LCS quadratica: documenti e programmi sono di decine o centinaia di istruzioni e la tabella si
    // costruisce una volta per proposta, non in un percorso caldo.
    let mut lcs = vec![0u32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            lcs[at(i, j)] = if a[i] == b[j] { lcs[at(i + 1, j + 1)] + 1 } else { lcs[at(i + 1, j)].max(lcs[at(i, j + 1)]) };
        }
    }
    let mut out = Vec::with_capacity(n.max(m));
    let (mut i, mut j) = (0, 0);
    let (mut removed, mut added) = (Vec::new(), Vec::new());
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            pair(old, new, &mut removed, &mut added, &mut out);
            out.push(Change::Same { old: i, new: j });
            i += 1;
            j += 1;
        } else if j < m && (i == n || lcs[at(i, j + 1)] >= lcs[at(i + 1, j)]) {
            added.push(j);
            j += 1;
        } else {
            removed.push(i);
            i += 1;
        }
    }
    pair(old, new, &mut removed, &mut added, &mut out);
    out
}

/// Fra due istruzioni comuni, accoppia in ordine le tolte e le aggiunte con la stessa testa.
fn pair(old: &Program, new: &Program, removed: &mut Vec<usize>, added: &mut Vec<usize>, out: &mut Vec<Change>) {
    let mut free: Vec<Option<usize>> = removed.drain(..).map(Some).collect();
    for j in added.drain(..) {
        let matched = head(&new.body[j].kind).and_then(|h| {
            free.iter_mut().find(|o| o.is_some_and(|i| head(&old.body[i].kind).as_ref() == Some(&h))).and_then(Option::take)
        });
        out.push(match matched {
            Some(i) => Change::Changed { old: i, new: j, fields: fields(&old.body[i].kind, &new.body[j].kind) },
            None => Change::Added { new: j },
        });
    }
    out.extend(free.into_iter().flatten().map(|old| Change::Removed { old }));
}

/// Ciò che identifica un'istruzione attraverso una modifica: lo strumento chiamato o il nome dichiarato.
fn head(k: &StmtKind) -> Option<String> {
    match k {
        StmtKind::Expr(e) => call_of(e).map(|t| format!("call:{t}")),
        StmtKind::Let { pat: Pattern::Ident(name), .. } => Some(format!("let:{name}")),
        StmtKind::Function(f) => f.name.as_ref().map(|n| format!("fn:{n}")),
        _ => None,
    }
}

fn call_of(e: &Expr) -> Option<&str> {
    match e {
        Expr::ToolCall { tool, .. } => Some(tool),
        Expr::Await(x) => call_of(x),
        _ => None,
    }
}

fn fields(a: &StmtKind, b: &StmtKind) -> Vec<String> {
    let (Some(pa), Some(pb)) = (arg_object(a), arg_object(b)) else { return Vec::new() };
    let (na, nb) = (named(pa), named(pb));
    let (ia, ib) = (by_key(&na), by_key(&nb));
    let keys: BTreeSet<&String> = na.iter().chain(&nb).map(|(k, _)| k).collect();
    let mut out: Vec<String> = keys.into_iter().filter(|k| ia.get(k.as_str()).map(|x| x.1) != ib.get(k.as_str()).map(|x| x.1)).cloned().collect();
    // Ordine di sorgente del nuovo, poi le chiavi tolte: è l'ordine in cui l'utente legge i campi.
    out.sort_by_key(|k| ib.get(k.as_str()).map_or(usize::MAX, |&(i, _)| i));
    out
}

/// Posizione e valore della prima occorrenza di ogni chiave.
fn by_key(v: &[(String, Expr)]) -> HashMap<&str, (usize, &Expr)> {
    let mut m = HashMap::new();
    for (i, (k, e)) in v.iter().enumerate() {
        m.entry(k.as_str()).or_insert((i, e));
    }
    m
}

fn named(props: &[Prop]) -> Vec<(String, Expr)> {
    props
        .iter()
        .filter_map(|p| match p {
            Prop::Init { key: PropKey::Name(k), value } => Some((k.clone(), normalized_expr(value))),
            _ => None,
        })
        .collect()
}

/// L'oggetto di campi di `strumento({…})`, `let x = strumento({…})` o `await strumento({…})`.
fn arg_object(k: &StmtKind) -> Option<&[Prop]> {
    let mut e = match k {
        StmtKind::Expr(e) | StmtKind::Let { init: Some(e), .. } => e,
        _ => return None,
    };
    while let Expr::Await(x) = e {
        e = x;
    }
    match e {
        Expr::ToolCall { args, .. } => match args.as_slice() {
            [Arg::Value(Expr::Object(props))] => Some(props),
            _ => None,
        },
        _ => None,
    }
}

struct Erase;

impl VisitMut for Erase {
    fn stmt(&mut self, s: &mut Stmt) {
        s.line = 0;
    }
    fn expr(&mut self, e: &mut Expr) {
        if let Expr::ToolCall { id, line, .. } = e {
            *id = 0;
            *line = 0;
        }
    }
}

/// L'istruzione senza righe né numerazione delle chiamate, che dipendono dalla posizione.
fn normalized(s: &Stmt) -> StmtKind {
    let mut s = s.clone();
    visit_mut::stmt(&mut Erase, &mut s);
    s.kind
}

fn normalized_expr(e: &Expr) -> Expr {
    let mut e = e.clone();
    visit_mut::expr(&mut Erase, &mut e);
    e
}
