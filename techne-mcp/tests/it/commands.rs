//! Registro di comandi `echo`-like da `tools.json`, attraverso il protocollo MCP vero.

use std::path::Path;
use std::sync::Arc;

use crate::common::{self, call, text, with_client};
use rmcp::model::CallToolRequestParams;
use serde_json::{Value, json};
use techne_core::{Access, DomainPolicy, SealedProposal};
use techne_mcp::{Options, RegistryFile, TechneMcp};

fn registry(dir: &Path) -> RegistryFile {
    let file = dir.join("tools.json");
    let mark = dir.join("scritto").display().to_string();
    let real = dir.join("scritto_vero").display().to_string();
    let obj = json!({"type": "object", "properties": {"x": {"type": "number", "description": "Un numero"}}});
    let tools = json!({"tools": [
        {"name": "eco", "module": "prova", "description": "Restituisce gli argomenti ricevuti. Utile per provare.", "input_schema": obj, "effect": "read", "command": ["cat"]},
        {"name": "costante", "module": "conti", "description": "Dà la costante di prova.", "input_schema": {"type": "object"}, "effect": "read",
         "command": ["sh", "-c", "cat >/dev/null; echo '{\"valore\": 42}'"]},
        {"name": "fallisce", "module": "prova", "description": "Fallisce sempre.", "input_schema": {"type": "object"}, "effect": "read",
         "command": ["sh", "-c", "cat >/dev/null; echo 'dominio errato' >&2; exit 3"]},
        {"name": "scrivi", "module": "fs", "description": "Scrive un segno.", "input_schema": {"type": "object"}, "effect": "write",
         "command": ["sh", "-c", format!("cat > {mark}")]},
        {"name": "scrivi_vero", "module": "fs", "description": "Scrive un segno, verificato.", "input_schema": {"type": "object"}, "effect": "write",
         "effect_trust": "verified", "command": ["sh", "-c", format!("cat > {real}")]}
    ]});
    std::fs::write(&file, tools.to_string()).unwrap();
    RegistryFile::load(&file).unwrap()
}

fn serve(dir: &Path, f: impl AsyncFnOnce(common::Client)) {
    let reg = registry(dir);
    with_client(async move || TechneMcp::open(reg, Options::default()).await.unwrap(), f);
}

#[test]
fn lists_three_tools_with_annotations_and_index_in_instructions() {
    let dir = tempfile::tempdir().unwrap();
    serve(dir.path(), async |c| {
        let tools = c.list_all_tools().await.unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        assert_eq!(names, ["cerca", "firme", "esegui"]);
        let ann = |i: usize| tools[i].annotations.clone().unwrap();
        assert_eq!(ann(0).read_only_hint, Some(true));
        // C'è uno scrittore verificato: esegui può modificare il mondo.
        assert_eq!((ann(2).read_only_hint, ann(2).destructive_hint), (Some(false), Some(true)));
        let info = c.peer_info().unwrap();
        let instr = info.instructions.as_deref().unwrap();
        assert!(instr.contains("# conti\n- costante: Dà la costante di prova."), "{instr}");
        assert!(instr.contains("- eco: Restituisce gli argomenti ricevuti."), "{instr}");
    });
}

#[test]
fn cerca_and_firme_answer_from_the_registry() {
    let dir = tempfile::tempdir().unwrap();
    serve(dir.path(), async |c| {
        let r = call(&c, "cerca", json!({"query": "costante"})).await;
        assert_eq!(text(&r), "- costante: Dà la costante di prova.");
        let r = call(&c, "firme", json!({"nomi": ["eco"], "lingua": "typescript"})).await;
        assert!(text(&r).contains("export declare function eco(args: {"), "{}", text(&r));
        assert!(text(&r).contains("/** Un numero */"), "{}", text(&r));
        let r = call(&c, "firme", json!({"nomi": ["inesistente"]})).await;
        assert_eq!(r.is_error, Some(true));
    });
}

#[test]
fn esegui_gives_the_same_outcome_in_every_language() {
    let dir = tempfile::tempdir().unwrap();
    let programs = [
        ("rhai", "let r = eco(#{x: 7}); let k = costante(#{}); print(r.dati.x + k.dati.valore);"),
        ("typescript", "const r = eco({x: 7}); const k = costante({}); console.log(r.dati.x + k.dati.valore);"),
        ("python", "r = eco(x=7)\nk = costante({})\nprint(r[\"dati\"][\"x\"] + k[\"dati\"][\"valore\"])"),
    ];
    serve(dir.path(), async |c| {
        for (lang, prog) in programs {
            let r = call(&c, "esegui", json!({"programma": prog, "lingua": lang})).await;
            assert_ne!(r.is_error, Some(true), "{lang}: {}", text(&r));
            let o: Value = r.structured_content.clone().unwrap();
            assert_eq!(o["stdout"].as_str().unwrap().trim(), "49", "{lang}");
            let calls: Vec<&str> = o["calls"].as_array().unwrap().iter().map(|c| c["tool"].as_str().unwrap()).collect();
            assert_eq!(calls, ["eco", "costante"], "{lang}");
            // 49 è una somma fatta dallo script, non un esito di strumento.
            assert!(text(&r).contains("[non verificati"), "{lang}: {}", text(&r));
        }
    });
}

#[test]
fn tool_failure_is_an_mcp_tool_error_and_unknown_tool_a_protocol_error() {
    let dir = tempfile::tempdir().unwrap();
    serve(dir.path(), async |c| {
        let r = call(&c, "esegui", json!({"programma": "fallisce(#{});"})).await;
        assert_eq!(r.is_error, Some(true));
        assert!(text(&r).contains("dominio errato"), "{}", text(&r));
        let e = c.call_tool(CallToolRequestParams::new("boh")).await.unwrap_err();
        assert!(e.to_string().contains("inesistente"), "{e}");
    });
}

#[test]
fn declared_writers_become_proposals_verified_ones_run() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    serve(dir.path(), async |c| {
        let r = call(&c, "esegui", json!({"programma": "let p = scrivi(#{x: 1}); print(p.proposta); scrivi_vero(#{x: 2});"})).await;
        assert_ne!(r.is_error, Some(true), "{}", text(&r));
        assert!(text(&r).contains("[proposta 1] scrivi {\"x\":1}"), "{}", text(&r));
        let sig = call(&c, "firme", json!({"nomi": ["scrivi"], "lingua": "typescript"})).await;
        assert!(text(&sig).contains("proposta"), "{}", text(&sig));
    });
    assert!(!path.join("scritto").exists(), "uno scrittore dichiarato non deve girare");
    assert_eq!(std::fs::read_to_string(path.join("scritto_vero")).unwrap(), "{\"x\":2}");
}

#[test]
fn a_program_timeout_too_long_for_the_clock_means_no_deadline() {
    let dir = tempfile::tempdir().unwrap();
    let reg = registry(dir.path());
    let opts = Options { timeout: std::time::Duration::MAX, ..Options::default() };
    with_client(async move || TechneMcp::open(reg, opts).await.unwrap(), async |c| {
        let r = call(&c, "esegui", json!({"programma": "print(costante(#{}).dati.valore);"})).await;
        assert_ne!(r.is_error, Some(true), "{}", text(&r));
        assert!(text(&r).contains("42"), "{}", text(&r));
    });
}

fn serve_guarded(dir: &Path, policy: Value, f: impl AsyncFnOnce(common::Client)) {
    let reg = registry(dir);
    let policy: DomainPolicy = serde_json::from_value(policy).unwrap();
    let access = Arc::new(Access::new(policy, "prova", Arc::default(), Arc::new(|| 0)));
    with_client(async move || TechneMcp::open(reg, Options::default()).await.unwrap().with_access(access), f);
}

#[test]
fn with_a_policy_even_a_verified_write_only_proposes() {
    let dir = tempfile::tempdir().unwrap();
    serve_guarded(dir.path(), json!({"scopes": [{"levels": {"*": "write"}}]}), async |c| {
        let tools = c.list_all_tools().await.unwrap();
        assert_eq!(tools[2].annotations.clone().unwrap().destructive_hint, Some(false));
        for (lang, prog) in [
            ("rhai", "let k = costante(#{}); scrivi_vero(#{x: k.dati.valore}); scrivi(#{x: 17});"),
            ("typescript", "const k = costante({}); scrivi_vero({x: k.dati.valore}); scrivi({x: 17});"),
            ("python", "k = costante({})\nscrivi_vero(x=k[\"dati\"][\"valore\"])\nscrivi(x=17)"),
        ] {
            let r = call(&c, "esegui", json!({"programma": prog, "lingua": lang})).await;
            assert_ne!(r.is_error, Some(true), "{lang}: {}", text(&r));
            let o = r.structured_content.clone().unwrap();
            let sealed: Vec<SealedProposal> = serde_json::from_value(o["sealed_proposals"].clone()).unwrap();
            let names: Vec<&str> = sealed.iter().map(|p| p.proposal.tool.as_str()).collect();
            assert_eq!(names, ["scrivi_vero", "scrivi"], "{lang}");
            assert!(sealed.iter().all(SealedProposal::intact), "{lang}");
            let origin = |i: usize| (sealed[i].numbers[0].sources.first().map(|s| s.tool.as_str()), sealed[i].numbers[0].literal);
            assert_eq!((origin(0), origin(1)), ((Some("costante"), false), (None, true)), "{lang}");
        }
    });
    assert!(!dir.path().join("scritto_vero").exists() && !dir.path().join("scritto").exists());
}

#[test]
fn a_policy_hides_what_is_off_and_refuses_arguments() {
    let dir = tempfile::tempdir().unwrap();
    let policy = json!({"scopes": [
        {"levels": {"prova": "read", "fs": "read"}, "deny": [{"tool": "fallisce"}, {"when": {"arg": "x", "is": {"one_of": [13]}}}]},
        {"levels": {"prova": "write"}}
    ]});
    serve_guarded(dir.path(), policy, async |c| {
        let instr = c.peer_info().unwrap().instructions.clone().unwrap();
        assert!(instr.contains("- eco:"), "{instr}");
        for hidden in ["costante", "fallisce", "scrivi", "scrivi_vero"] {
            assert!(!instr.contains(&format!("- {hidden}:")), "{hidden}: {instr}");
            let r = call(&c, "firme", json!({"nomi": [hidden]})).await;
            assert_eq!(r.is_error, Some(true), "{hidden}");
            let r = call(&c, "esegui", json!({"programma": format!("{hidden}(#{{}});")})).await;
            assert_eq!(r.is_error, Some(true), "{hidden}");
        }
        assert_eq!(text(&call(&c, "cerca", json!({"limit": 1})).await), "- eco: Restituisce gli argomenti ricevuti.");
        let r = call(&c, "esegui", json!({"programma": "eco(#{x: 12}); try { eco(#{x: 13}); } catch(e) { print(e); }"})).await;
        assert_ne!(r.is_error, Some(true), "{}", text(&r));
        assert!(text(&r).contains("negato"), "{}", text(&r));
    });
    assert!(!dir.path().join("scritto_vero").exists());
}
