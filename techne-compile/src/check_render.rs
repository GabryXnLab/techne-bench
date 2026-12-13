//! Il messaggio unico per il modello: un problema per riga con la correzione proposta, le correzioni
//! già applicate e la firma di ogni strumento coinvolto. Deterministico byte per byte.

use std::collections::BTreeSet;

use techne_core::ToolSpec;

use crate::check::{CheckReport, FixKind, IssueKind};
use crate::check_schema::signature;

pub fn render(report: &CheckReport, tools: &[ToolSpec]) -> String {
    if report.issues.is_empty() && report.fixes.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    if !report.issues.is_empty() {
        out.push_str(&format!("Il programma ha {} problemi da correggere:\n", report.issues.len()));
        for i in &report.issues {
            let call = i.call.map_or(String::new(), |c| format!(", chiamata {}", c + 1));
            out.push_str(&format!("- riga {}{call}, `{}`: {}", i.line, i.tool, i.message));
            match (&i.suggestion, i.kind) {
                (Some(s), IssueKind::UnknownTool) => out.push_str(&format!(". Correzione proposta: usa `{s}`")),
                (Some(s), IssueKind::UnknownArg) => out.push_str(&format!(". Correzione proposta: rinomina in `{s}`")),
                (Some(s), IssueKind::UnknownField) => out.push_str(&format!(". Correzione proposta: usa `{s}`")),
                (Some(s), _) => out.push_str(&format!(". Correzione proposta: {s}")),
                (None, _) => {}
            }
            out.push('\n');
        }
    }
    if !report.fixes.is_empty() {
        out.push_str("Correzioni già applicate (nomi con una sola candidata):\n");
        for f in &report.fixes {
            let what = match &f.kind {
                FixKind::RenameTool { from, to } => format!("strumento `{from}` letto come `{to}`"),
                FixKind::RenameArg { from, to } => format!("parametro `{from}` di `{}` letto come `{to}`", f.tool),
            };
            out.push_str(&format!("- riga {}, chiamata {}: {what}\n", f.line, f.call + 1));
        }
    }
    let mut involved: BTreeSet<&str> = report.issues.iter().map(|i| i.tool.as_str()).collect();
    involved.extend(report.fixes.iter().map(|f| f.tool.as_str()));
    involved.extend(report.issues.iter().filter(|i| i.kind == IssueKind::UnknownTool).filter_map(|i| i.suggestion.as_deref()));
    let sigs: Vec<String> = involved.iter().filter_map(|n| tools.iter().find(|t| t.name == *n)).map(|t| signature(&t.name, &t.input_schema)).collect();
    if !sigs.is_empty() {
        out.push_str("Firme degli strumenti coinvolti:\n");
        for s in sigs {
            out.push_str(&format!("  {s}\n"));
        }
    }
    out
}
