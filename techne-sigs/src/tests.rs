use serde_json::json;
use techne_core::{Effect, EffectTrust};

use super::*;

fn integra() -> ToolSpec {
    ToolSpec::read(
        "integra",
        "calcolo",
        "Integrale di f. Definito se dai da e a.",
        json!({
            "type": "object",
            "required": ["f"],
            "properties": {
                "da": {"type": "string", "description": "estremo inferiore"},
                "f": {"type": "string"},
                "costante": {"type": "boolean"},
                "modo": {"enum": ["esatto", "numerico"]},
                "punti": {"type": "array", "items": {"type": "number"}}
            }
        }),
    )
}

#[test]
fn typescript_signature() {
    let s = signature(Lang::TypeScript, &integra());
    assert_eq!(
        s,
        "/** Integrale di f. Definito se dai da e a. */\n\
         export declare function integra(args: {\n  f: string;\n  costante?: boolean;\n  /** estremo inferiore */\n  \
         da?: string;\n  modo?: \"esatto\" | \"numerico\";\n  punti?: number[];\n}): { risultato: string; dati: unknown };\n"
    );
}

#[test]
fn python_signature() {
    let s = signature(Lang::Python, &integra());
    assert!(s.starts_with(
        "def integra(*, f: str, costante: bool | None = None, da: str | None = None, \
         modo: Literal[\"esatto\", \"numerico\"] | None = None, punti: list[float] | None = None) -> dict:\n"
    ));
    assert!(s.contains("    da (str): estremo inferiore\n"));
}

#[test]
fn python_falls_back_to_dict_on_keyword() {
    let m = ToolSpec::read("t", "x", "d", json!({"properties": {"from": {"type": "string"}}}));
    assert!(signature(Lang::Python, &m).starts_with("def t(args: dict = {}) -> dict:"));
}

#[test]
fn rhai_signature_and_proposal_follow_the_effect() {
    let m = ToolSpec::read(
        "proponi_blocco",
        "quaderno",
        "Propone un blocco.",
        json!({"required": ["testo"], "properties": {"testo": {"type": "string"}}}),
    )
    .with_effect(Effect::Propose, EffectTrust::Verified);
    assert_eq!(signature(Lang::Rhai, &m), "// Propone un blocco.\n// proponi_blocco(#{ \"testo\": string }) -> #{ proposta, risultato }\n");
    // Il prefisso del nome non decide: conta l'effetto.
    let r = ToolSpec { name: "proponi_x".into(), ..integra() };
    assert!(signature(Lang::Rhai, &r).contains("-> #{ risultato, dati }"));
}

#[test]
fn index_is_sorted_and_deterministic() {
    let a = ToolSpec::read("simula", "fisica", "Simula. Altro", json!({}));
    let b = integra();
    let i1 = index(&[a.clone(), b.clone()]);
    assert_eq!(i1, index(&[b, a]));
    assert_eq!(i1, "# calcolo\n- integra: Integrale di f.\n# fisica\n- simula: Simula.\n");
}

#[test]
fn paths_and_vfs_are_deterministic_for_every_lang() {
    assert_eq!(module_path(Lang::TypeScript, &integra()), "/moduli/calcolo/integra.d.ts");
    assert_eq!(module_path(Lang::Python, &integra()), "/moduli/calcolo/integra.pyi");
    let a = vec![integra(), ToolSpec::read("deriva", "calcolo", "deriva.", json!({}))];
    let b: Vec<ToolSpec> = a.iter().rev().cloned().collect();
    for lang in Lang::ALL {
        let (va, vb) = (module_vfs(lang, &a), module_vfs(lang, &b));
        assert_eq!(va, vb);
        assert!(va.read(&format!("/moduli/calcolo/integra.{}", lang.extension())).is_ok());
    }
}
