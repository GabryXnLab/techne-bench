//! Registro di comandi `echo`-like da `tools.json`, attraverso il protocollo MCP vero.

mod common;

use std::path::Path;

use common::{call, text, with_client};
use rmcp::model::CallToolRequestParams;
use serde_json::{Value, json};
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
