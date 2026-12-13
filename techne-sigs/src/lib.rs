//! Firme per lingua generate dagli stessi `ToolSpec` del registro (D30): un modulo per strumento in
//! `/moduli/<modulo>/<nome>.<ext>` e un indice di una riga per strumento. Deterministiche byte per
//! byte (schemi con chiavi ordinate, famiglie e nomi ordinati): l'indice sta nel System e il prefisso
//! deve restare in cache.
//!
//! Convenzioni comuni alle tre lingue (gli adattatori le rispettano): ogni strumento è una funzione
//! globale col suo nome che prende un oggetto/mappa di argomenti (Python accetta anche gli argomenti per
//! nome) e restituisce `{risultato, dati}`; uno strumento con effetto Propose restituisce `{proposta, risultato}`; un errore
//! dello strumento è un'eccezione col messaggio e il suggerimento.

use std::fmt::Write as _;

use serde_json::Value;
use techne_core::{Effect, Lang, ToolSpec, Vfs, canonical_json};

/// Le firme di `modules` in `lang`, una per file, come file di sola lettura del [`Vfs`].
pub fn module_vfs(lang: Lang, modules: &[ToolSpec]) -> Vfs {
    Vfs::from_files(modules.iter().map(|m| (module_path(lang, m), signature(lang, m))))
}

pub fn module_path(lang: Lang, m: &ToolSpec) -> String {
    format!("/moduli/{}/{}.{}", m.module, m.name, lang.extension())
}

/// Prima frase della descrizione, al più `SUMMARY_MAX` caratteri: la riga dell'indice.
const SUMMARY_MAX: usize = 110;

fn summary(desc: &str) -> String {
    let line = desc.lines().next().unwrap_or("").trim();
    let first = match line.find(". ") {
        Some(i) => &line[..=i],
        None => line,
    };
    match first.char_indices().nth(SUMMARY_MAX) {
        Some((i, _)) => format!("{}…", first[..i].trim_end()),
        None => first.to_string(),
    }
}

/// Indice per il System: famiglie in ordine, poi `- nome: prima frase`.
pub fn index(modules: &[ToolSpec]) -> String {
    let mut sorted: Vec<&ToolSpec> = modules.iter().collect();
    sorted.sort_by(|a, b| (&a.module, &a.name).cmp(&(&b.module, &b.name)));
    let mut out = String::new();
    let mut family: Option<&str> = None;
    for m in sorted {
        if family != Some(m.module.as_str()) {
            let _ = writeln!(out, "# {}", m.module);
            family = Some(&m.module);
        }
        let _ = writeln!(out, "- {}: {}", m.name, summary(&m.description));
    }
    out
}

pub(crate) struct Prop<'a> {
    pub(crate) name: &'a str,
    pub(crate) schema: &'a Value,
    pub(crate) required: bool,
}

pub(crate) fn props(params: &Value) -> Vec<Prop<'_>> {
    let required: Vec<&str> =
        params.get("required").and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let Some(obj) = params.get("properties").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut v: Vec<Prop<'_>> =
        obj.iter().map(|(name, schema)| Prop { name, schema, required: required.contains(&name.as_str()) }).collect();
    // Obbligatori prima: un modello debole legge le prime righe.
    v.sort_by(|a, b| (!a.required, a.name).cmp(&(!b.required, b.name)));
    v
}

fn desc_of(schema: &Value) -> Option<&str> {
    schema.get("description").and_then(Value::as_str).filter(|d| !d.is_empty())
}

#[derive(Clone, Copy)]
enum Dialect {
    Ts,
    Py,
}

fn ty(schema: &Value, d: Dialect) -> String {
    if let Some(e) = schema.get("enum").and_then(Value::as_array) {
        let lits: Vec<String> = e.iter().map(|v| v.to_string()).collect();
        return match d {
            Dialect::Ts => lits.join(" | "),
            Dialect::Py => format!("Literal[{}]", lits.join(", ")),
        };
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(alts) = schema.get(key).and_then(Value::as_array) {
            let parts: Vec<String> = alts.iter().map(|a| ty(a, d)).collect();
            return parts.join(" | ");
        }
    }
    match schema.get("type") {
        Some(Value::Array(ts)) => {
            let parts: Vec<String> = ts.iter().map(|t| prim(t.as_str().unwrap_or(""), schema, d)).collect();
            parts.join(" | ")
        }
        Some(Value::String(t)) => prim(t, schema, d),
        _ => match d {
            Dialect::Ts => "unknown".into(),
            Dialect::Py => "Any".into(),
        },
    }
}

fn prim(t: &str, schema: &Value, d: Dialect) -> String {
    match (t, d) {
        ("string", Dialect::Ts) => "string".into(),
        ("string", Dialect::Py) => "str".into(),
        ("number", Dialect::Ts) | ("integer", Dialect::Ts) => "number".into(),
        ("number", Dialect::Py) => "float".into(),
        ("integer", Dialect::Py) => "int".into(),
        ("boolean", Dialect::Ts) => "boolean".into(),
        ("boolean", Dialect::Py) => "bool".into(),
        ("null", Dialect::Ts) => "null".into(),
        ("null", Dialect::Py) => "None".into(),
        ("array", _) => {
            let item = schema.get("items").map_or_else(
                || match d {
                    Dialect::Ts => "unknown".into(),
                    Dialect::Py => "Any".into(),
                },
                |i| ty(i, d),
            );
            match d {
                Dialect::Ts if item.contains(' ') => format!("({item})[]"),
                Dialect::Ts => format!("{item}[]"),
                Dialect::Py => format!("list[{item}]"),
            }
        }
        ("object", Dialect::Ts) => {
            let ps = props(schema);
            if ps.is_empty() {
                return "Record<string, unknown>".into();
            }
            let fields: Vec<String> =
                ps.iter().map(|p| format!("{}{}: {}", p.name, if p.required { "" } else { "?" }, ty(p.schema, d))).collect();
            format!("{{ {} }}", fields.join("; "))
        }
        ("object", Dialect::Py) => "dict".into(),
        (_, Dialect::Ts) => "unknown".into(),
        (_, Dialect::Py) => "Any".into(),
    }
}

fn returns(m: &ToolSpec, d: Dialect) -> String {
    let propose = m.effect == Effect::Propose;
    match (propose, d, &m.output_schema) {
        (false, Dialect::Ts, None) => "{ risultato: string; dati: unknown }".into(),
        (false, Dialect::Ts, Some(o)) => format!("{{ risultato: string; dati: {} }}", ty(&canonical_json(o.clone()), Dialect::Ts)),
        (true, Dialect::Ts, _) => "{ proposta: number; risultato: string }".into(),
        (_, Dialect::Py, _) => "dict".into(),
    }
}

fn clean(s: &str, forbidden: &str) -> String {
    s.replace(forbidden, "")
}

const PY_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
    "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
    "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

pub(crate) fn py_ident(s: &str) -> bool {
    let mut cs = s.chars();
    cs.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !PY_KEYWORDS.contains(&s)
}

/// Firma di un modulo nella lingua data.
pub fn signature(lang: Lang, m: &ToolSpec) -> String {
    let params = m.canonical_input();
    let ps = props(&params);
    let name = &m.name;
    let propose = m.effect == Effect::Propose;
    let mut out = String::new();
    match lang {
        Lang::TypeScript => {
            let _ = writeln!(out, "/** {} */", clean(&m.description, "*/"));
            let _ = writeln!(out, "export declare function {name}(args: {{");
            for p in &ps {
                if let Some(d) = desc_of(p.schema) {
                    let _ = writeln!(out, "  /** {} */", clean(d, "*/"));
                }
                let opt = if p.required { "" } else { "?" };
                let _ = writeln!(out, "  {}{opt}: {};", p.name, ty(p.schema, Dialect::Ts));
            }
            let _ = writeln!(out, "}}): {};", returns(m, Dialect::Ts));
        }
        Lang::Python => {
            let kw = ps.iter().all(|p| py_ident(p.name));
            if kw && !ps.is_empty() {
                let args: Vec<String> = ps
                    .iter()
                    .map(|p| {
                        let t = ty(p.schema, Dialect::Py);
                        if p.required { format!("{}: {t}", p.name) } else { format!("{}: {t} | None = None", p.name) }
                    })
                    .collect();
                let _ = writeln!(out, "def {name}(*, {}) -> {}:", args.join(", "), returns(m, Dialect::Py));
            } else {
                let _ = writeln!(out, "def {name}(args: dict = {{}}) -> {}:", returns(m, Dialect::Py));
            }
            let _ = writeln!(out, "    \"\"\"{}", clean(&m.description, "\"\"\""));
            if !ps.is_empty() {
                let _ = writeln!(out);
            }
            for p in &ps {
                let t = ty(p.schema, Dialect::Py);
                match desc_of(p.schema) {
                    Some(d) => {
                        let _ = writeln!(out, "    {} ({t}): {}", p.name, clean(d, "\"\"\""));
                    }
                    None => {
                        let _ = writeln!(out, "    {} ({t})", p.name);
                    }
                }
            }
            let _ = writeln!(out, "    \"\"\"");
        }
        // Chiavi tra virgolette: senza, `var`/`in`/`fn` sono parole riservate di Rhai (CM.7, misurato).
        Lang::Rhai => {
            for l in m.description.lines() {
                let _ = writeln!(out, "// {l}");
            }
            let fields: Vec<String> =
                ps.iter().map(|p| format!("\"{}\"{}: {}", p.name, if p.required { "" } else { "?" }, ty(p.schema, Dialect::Ts))).collect();
            let ret = if propose { "#{ proposta, risultato }" } else { "#{ risultato, dati }" };
            let _ = writeln!(out, "// {name}(#{{ {} }}) -> {ret}", fields.join(", "));
            for p in &ps {
                if let Some(d) = desc_of(p.schema) {
                    let _ = writeln!(out, "//   {}: {d}", p.name);
                }
            }
        }
    }
    out
}

mod search;
mod stubs;

pub use search::{CatalogIndex, tokenize};
pub use stubs::{example_call, schema_of_sample, stubs};

#[cfg(test)]
mod tests;
