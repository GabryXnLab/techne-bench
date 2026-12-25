//! Il confine di sicurezza: politica per dominio, gate dei programmi, proposte sigillate e approvazione.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

use crate::testkit::{LineRuntime, stop_after};
use crate::{
    Access, ArgMatch, ArgRule, BackendReply, Decision, DenyRule, DomainPolicy, Effect, EffectTrust, ErrorKind, Gate, HostApi, Level, Limits,
    Matcher, Meter, RateLimits, RunOutcome, Scope, SealedProposal, ToolBackend, ToolSpec, Vfs, run_program,
};

const LEVELS: [Level; 4] = [Level::Off, Level::Read, Level::Propose, Level::Write];
const EFFECTS: [Effect; 3] = [Effect::Read, Effect::Propose, Effect::Write];
const TRUSTS: [EffectTrust; 2] = [EffectTrust::Declared, EffectTrust::Verified];

/// Un backend che esegue davvero tutto ciò che riceve: se una scrittura ci arriva, il mondo cambia.
#[derive(Clone, Default)]
struct World(Arc<Mutex<Vec<String>>>);

impl World {
    fn touched(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl ToolBackend for World {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        self.0.lock().unwrap().push(tool.to_string());
        BackendReply::ok("vale 21.5", json!({"args": args}))
    }
}

fn spec(name: &str, effect: Effect, trust: EffectTrust) -> ToolSpec {
    let schema = json!({"type": "object", "properties": {"host": {"type": "string"}, "gradi": {"type": "number"}}});
    ToolSpec::read(name, "casa", "Prova.", schema).with_effect(effect, trust)
}

fn write_spec() -> ToolSpec {
    spec("scrivi", Effect::Write, EffectTrust::Verified)
}

fn scope(level: Level) -> Scope {
    Scope { levels: [("casa".to_string(), level)].into(), ..Scope::default() }
}

fn access_at(scopes: Vec<Scope>, clock: &Arc<AtomicU64>) -> Arc<Access> {
    let c = clock.clone();
    Arc::new(Access::new(DomainPolicy { scopes }, "prova", Arc::default(), Arc::new(move || c.load(Ordering::Relaxed))))
}

fn access(scopes: Vec<Scope>) -> Arc<Access> {
    access_at(scopes, &Arc::default())
}

fn guarded(world: &World, specs: &[ToolSpec], access: Arc<Access>) -> Arc<Gate> {
    Gate::guarded(Box::new(world.clone()), specs, access, Vfs::default(), Limits::default(), stop_after(u32::MAX))
}

fn run(program: &str, specs: &[ToolSpec], access: Arc<Access>) -> (RunOutcome, Vec<SealedProposal>, World) {
    let world = World::default();
    let gate = guarded(&world, specs, access);
    let o = run_program(&LineRuntime, program, &gate, &Limits::default());
    (o, gate.take_sealed(), world)
}

fn denied(d: &Decision) -> bool {
    matches!(d, Decision::Deny(_))
}

/// La tabella della richiesta: cosa fa una chiamata diretta per effetto, livello e fiducia.
#[test]
fn every_effect_and_level_direct() {
    for level in LEVELS {
        for effect in EFFECTS {
            for trust in TRUSTS {
                let got = access(vec![scope(level)]).decide(&spec("t", effect, trust), &json!({}));
                let label = format!("{level:?} {effect:?} {trust:?}: {got:?}");
                match (level, effect, trust) {
                    (Level::Off, _, _) | (Level::Read, Effect::Propose | Effect::Write, _) => assert!(denied(&got), "{label}"),
                    (_, Effect::Read, _) | (Level::Write, Effect::Write, EffectTrust::Verified) => assert_eq!(got, Decision::Run, "{label}"),
                    _ => assert_eq!(got, Decision::Propose, "{label}"),
                }
            }
        }
    }
}

/// La stessa tabella dentro un programma, guardando il mondo e non solo il verdetto.
#[test]
fn every_effect_and_level_in_a_program() {
    for level in LEVELS {
        for effect in EFFECTS {
            for trust in TRUSTS {
                let (o, sealed, world) = run("call t {}", &[spec("t", effect, trust)], access(vec![scope(level)]));
                let label = format!("{level:?} {effect:?} {trust:?}");
                let kind = o.error.as_ref().map(|e| e.kind);
                let allowed = level >= if effect == Effect::Read { Level::Read } else { Level::Propose };
                assert_eq!(kind, (!allowed).then_some(ErrorKind::ToolNotAllowed), "{label}");
                assert_eq!(sealed.len(), usize::from(allowed && effect != Effect::Read), "{label}");
                assert_eq!(o.proposals.len(), sealed.len(), "{label}");
                // Solo una lettura, o il calcolo verificato di una proposta, arriva allo strumento.
                let runs = allowed && (effect == Effect::Read || (effect == Effect::Propose && trust == EffectTrust::Verified));
                assert_eq!(world.touched().len(), usize::from(runs), "{label}");
            }
        }
    }
}

#[test]
fn a_write_in_a_program_changes_nothing_until_approved() {
    let access = access(vec![scope(Level::Write)]);
    let specs = [write_spec()];
    let (o, sealed, mut world) = run(r#"call scrivi {"gradi":19}"#, &specs, access.clone());
    assert!(o.ok(), "{:?}", o.error);
    assert_eq!(o.stdout, "proposta registrata: scrivi, da approvare\n");
    assert!(world.touched().is_empty(), "nessuna approvazione, nessuna scrittura");
    let p = &sealed[0];
    access.authorize(p, &specs[0]).unwrap();
    world.call(&p.proposal.tool, &p.proposal.args);
    assert_eq!(world.touched(), ["scrivi"]);
}

/// Il divieto vince in ogni posizione, contro ogni livello, effetto e regola che ammette.
#[test]
fn deny_always_wins() {
    let on_host = |h: &str| Some(ArgMatch { arg: "host".into(), is: Matcher::Host(vec![h.into()]) });
    let args = json!({"host": "a.test"});
    for level in LEVELS {
        for effect in EFFECTS {
            for trust in TRUSTS {
                let denies = [
                    DenyRule::default(),
                    DenyRule { domain: Some("casa".into()), ..DenyRule::default() },
                    DenyRule { tool: Some("t".into()), ..DenyRule::default() },
                    DenyRule { effect: Some(effect), ..DenyRule::default() },
                    DenyRule { when: on_host("a.test"), ..DenyRule::default() },
                ];
                for (i, deny) in denies.into_iter().enumerate() {
                    for at in 0..3 {
                        let mut scopes = vec![Scope::default(), scope(level), Scope { levels: [("*".to_string(), Level::Write)].into(), ..Scope::default() }];
                        scopes[2].require.push(ArgRule { domain: None, tool: None, matching: on_host("a.test").unwrap() });
                        scopes[at].deny.push(deny.clone());
                        let label = format!("{level:?} {effect:?} {trust:?} deny {i} in ambito {at}");
                        let a = access(scopes);
                        let s = spec("t", effect, trust);
                        assert!(denied(&a.decide(&s, &args)), "{label}");
                        assert!(denied(&a.decide_in_program(&s, &args)), "{label}");
                        let (o, sealed, world) = run(r#"call t {"host":"a.test"}"#, &[s], a);
                        assert!(!o.ok() && sealed.is_empty() && world.touched().is_empty(), "{label}");
                    }
                }
            }
        }
    }
}

#[test]
fn deny_touches_only_what_it_names() {
    let mut s = scope(Level::Write);
    s.deny = vec![
        DenyRule { tool: Some("altro".into()), ..DenyRule::default() },
        DenyRule { domain: Some("altrove".into()), ..DenyRule::default() },
        DenyRule { effect: Some(Effect::Write), ..DenyRule::default() },
        DenyRule { when: Some(ArgMatch { arg: "host".into(), is: Matcher::Host(vec!["b.test".into()]) }), ..DenyRule::default() },
    ];
    let a = access(vec![s]);
    let read = spec("t", Effect::Read, EffectTrust::Declared);
    assert_eq!(a.decide(&read, &json!({"host": "a.test"})), Decision::Run);
    // L'argomento è dichiarato ma manca: il predefinito dello strumento potrebbe essere proprio l'host vietato.
    assert!(denied(&a.decide(&read, &json!({}))));
    let no_host = ToolSpec { input_schema: json!({"properties": {}}), ..read };
    assert_eq!(a.decide(&no_host, &json!({})), Decision::Run);
    assert!(denied(&a.decide(&no_host, &json!({"host": "b.test"}))), "anche se lo schema non lo dichiara");
    assert!(denied(&a.decide(&no_host, &json!(["b.test"]))), "argomenti che non sono un oggetto");
}

#[test]
fn narrower_scope_sets_the_level_but_only_restricts_arguments() {
    let rule = |h: &[&str]| ArgRule {
        domain: Some("casa".into()),
        tool: None,
        matching: ArgMatch { arg: "host".into(), is: Matcher::Host(h.iter().map(|s| s.to_string()).collect()) },
    };
    let mut wide = scope(Level::Write);
    wide.require.push(rule(&["a.test", "b.test"]));
    let mut narrow = scope(Level::Read);
    narrow.require.push(rule(&["b.test", "c.test"]));
    let a = access(vec![wide, narrow]);
    assert_eq!(a.policy().level("casa"), Level::Read);
    assert_eq!(a.policy().level("altrove"), Level::Off, "ciò che nessuno accende è spento");
    let read = spec("t", Effect::Read, EffectTrust::Declared);
    let hosts = ["a.test", "b.test", "c.test"].map(|h| !denied(&a.decide(&read, &json!({"host": h}))));
    assert_eq!(hosts, [false, true, false]);
    assert!(denied(&a.decide(&read, &json!({}))), "argomento assente");
}

#[test]
fn an_argument_refusal_is_catchable_and_the_program_goes_on() {
    let mut s = scope(Level::Read);
    s.require.push(ArgRule { domain: None, tool: Some("t".into()), matching: ArgMatch { arg: "host".into(), is: Matcher::Host(vec!["a.test".into()]) } });
    let program = "try call t {\"host\":\"evil.test\"}\ncall t {\"host\":\"a.test\"}";
    let (o, _, world) = run(program, &[spec("t", Effect::Read, EffectTrust::Declared)], access(vec![s]));
    assert!(o.ok(), "{:?}", o.error);
    assert!(o.stdout.starts_with("preso: «t» negato: "), "{}", o.stdout);
    assert_eq!(world.touched().len(), 1);
}

#[test]
fn calls_per_minute_slide_and_are_per_client_and_domain() {
    let clock = Arc::new(AtomicU64::new(1000));
    let mut s = scope(Level::Read);
    s.levels.insert("altrove".into(), Level::Read);
    s.limits.insert("*".into(), RateLimits { calls_per_minute: Some(2), writes_per_day: None });
    s.limits.insert("casa".into(), RateLimits { calls_per_minute: Some(5), writes_per_day: None });
    let policy = DomainPolicy { scopes: vec![s] };
    let meter = Arc::new(Meter::default());
    let client = |name: &str, meter: &Arc<Meter>| {
        let c = clock.clone();
        Access::new(policy.clone(), name, meter.clone(), Arc::new(move || c.load(Ordering::Relaxed)))
    };
    let read = spec("t", Effect::Read, EffectTrust::Declared);
    let a = client("a", &meter);
    let ok = |x: &Access, s: &ToolSpec| !denied(&x.decide(s, &json!({})));
    assert!(ok(&a, &read));
    clock.store(1030, Ordering::Relaxed);
    assert!(ok(&a, &read));
    assert!(!ok(&a, &read), "vale il tetto minore");
    assert!(ok(&client("b", &meter), &read), "un altro cliente ha i suoi");
    assert!(ok(&a, &ToolSpec { module: "altrove".into(), ..read.clone() }), "un altro dominio anche");
    let restored = Arc::new(Meter::new(serde_json::from_value(serde_json::to_value(meter.snapshot()).unwrap()).unwrap()));
    assert!(!ok(&client("a", &restored), &read), "il conto sopravvive al riavvio");
    clock.store(1059, Ordering::Relaxed);
    assert!(!ok(&a, &read));
    clock.store(1060, Ordering::Relaxed);
    assert!(ok(&a, &read), "la prima è uscita dalla finestra");
    clock.store(10, Ordering::Relaxed);
    assert!(!ok(&a, &read), "un orologio che torna indietro non azzera");
}

#[test]
fn writes_per_day_count_what_is_written_not_what_is_proposed() {
    let clock = Arc::new(AtomicU64::new(0));
    let mut s = scope(Level::Write);
    s.limits.insert("casa".into(), RateLimits { calls_per_minute: None, writes_per_day: Some(2) });
    let a = access_at(vec![s], &clock);
    let w = write_spec();
    let (_, sealed, _) = run("repeat 3 call scrivi {}", std::slice::from_ref(&w), a.clone());
    assert_eq!(sealed.len(), 3, "le proposte non consumano il tetto");
    a.authorize(&sealed[0], &w).unwrap();
    assert_eq!(a.decide(&w, &json!({})), Decision::Run);
    assert!(a.authorize(&sealed[1], &w).unwrap_err().contains("2 scritture al giorno"));
    assert!(denied(&a.decide(&w, &json!({}))));
    clock.store(86_400, Ordering::Relaxed);
    a.authorize(&sealed[1], &w).unwrap();
}

#[test]
fn a_rate_limit_stops_a_program_loop() {
    let mut s = scope(Level::Read);
    s.limits.insert("casa".into(), RateLimits { calls_per_minute: Some(2), writes_per_day: None });
    let (o, _, world) = run("repeat 5 call t {}", &[spec("t", Effect::Read, EffectTrust::Declared)], access(vec![s]));
    assert!(o.error.unwrap().message.contains("2 chiamate al minuto"));
    assert_eq!(world.touched().len(), 2);
}

#[test]
fn a_proposal_reports_where_each_number_comes_from() {
    let specs = [spec("leggi", Effect::Read, EffectTrust::Declared), write_spec()];
    // 21.5 lo dice `leggi`; 19 è scritto nel programma; 40.25 no: il runtime a righe non calcola argomenti, quindi si
    // chiama il gate direttamente. La seconda proposta ripete 40.25: una proposta non fa da fonte.
    let world = World::default();
    let gate = guarded(&world, &specs, access(vec![scope(Level::Propose)]));
    gate.call("leggi", &json!({})).unwrap();
    let args = json!({"gradi": 21.5, "nota": "da 19 a 40.25", "l/x": [{"n": 3}], "ok": true});
    gate.call("scrivi", &args).unwrap();
    gate.call("scrivi", &args).unwrap();
    run_program(&LineRuntime, "print 19", &gate, &Limits::default());
    let sealed = gate.take_sealed();
    assert!(gate.take_sealed().is_empty());
    for s in &sealed {
        let mut got: Vec<_> = s.numbers.iter().map(|n| (n.path.as_str(), n.text.as_str(), n.sources.len(), n.literal, n.computed())).collect();
        got.sort();
        assert_eq!(got, [("/gradi", "21.5", 1, false, false), ("/l~1x/0/n", "3", 0, false, true), ("/nota", "19", 0, true, false), ("/nota", "40.25", 0, false, true)]);
        let src = &s.numbers.iter().find(|n| n.path == "/gradi").unwrap().sources[0];
        assert_eq!((src.call, src.tool.as_str()), (0, "leggi"));
    }
}

#[test]
fn a_sealed_proposal_survives_json_and_reveals_changes() {
    let specs = [write_spec()];
    let a = access(vec![scope(Level::Propose)]);
    // Numeri che la lettura approssimata di serde_json sbaglierebbe di un'ultima cifra.
    for x in [0.1 + 0.2, 1.0 / 3.0, 367.18780682363604, 244.05683789396414, 5e-324, 1e23] {
        let world = World::default();
        let gate = guarded(&world, &specs, a.clone());
        gate.call("scrivi", &json!({"gradi": x})).unwrap();
        let p = gate.take_sealed().remove(0);
        assert_eq!(p.hash.len(), 64);
        let back: SealedProposal = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
        a.authorize(&back, &specs[0]).unwrap();
        let mut forged = back.clone();
        forged.proposal.args = json!({"gradi": 99});
        assert!(a.authorize(&forged, &specs[0]).unwrap_err().contains("hash"));
        let mut forged = back;
        forged.numbers[0].literal = true;
        assert!(!forged.intact());
    }
}

#[test]
fn approval_uses_the_policy_of_now() {
    let w = write_spec();
    let (_, sealed, _) = run(r#"call scrivi {"host":"a.test"}"#, std::slice::from_ref(&w), access(vec![scope(Level::Propose)]));
    let p = &sealed[0];
    access(vec![scope(Level::Propose)]).authorize(p, &w).unwrap();
    access(vec![scope(Level::Write)]).authorize(p, &w).unwrap();
    for level in [Level::Off, Level::Read] {
        assert!(access(vec![scope(level)]).authorize(p, &w).is_err(), "{level:?}");
    }
    let mut s = scope(Level::Write);
    s.deny.push(DenyRule { when: Some(ArgMatch { arg: "host".into(), is: Matcher::Host(vec!["a.test".into()]) }), ..DenyRule::default() });
    assert!(access(vec![s]).authorize(p, &w).is_err(), "vietato dopo la proposta");
    let other = ToolSpec { name: "altro".into(), ..w.clone() };
    assert!(access(vec![scope(Level::Write)]).authorize(p, &other).is_err());
    let read = ToolSpec { effect: Effect::Read, ..w };
    assert!(access(vec![scope(Level::Write)]).authorize(p, &read).is_err());
}

#[test]
fn effective_specs_hide_what_is_off_and_never_say_write() {
    let specs = [spec("a", Effect::Read, EffectTrust::Declared), spec("b", Effect::Write, EffectTrust::Verified)];
    let names = |l| access(vec![scope(l)]).effective_specs(&specs).into_iter().map(|s| (s.name, s.effect)).collect::<Vec<_>>();
    assert!(names(Level::Off).is_empty());
    assert_eq!(names(Level::Read), [("a".to_string(), Effect::Read)]);
    for l in [Level::Propose, Level::Write] {
        assert_eq!(names(l), [("a".to_string(), Effect::Read), ("b".to_string(), Effect::Propose)]);
    }
}

#[test]
fn policy_json_round_trips_and_refuses_typos() {
    let text = json!({"scopes": [{
        "levels": {"casa": "write", "*": "off"},
        "deny": [{"domain": "casa", "when": {"arg": "host", "is": {"host": ["*.prod.test"]}}}],
        "require": [{"tool": "scrivi", "match": {"arg": "host", "is": {"one_of": ["a", 1]}}}],
        "limits": {"casa": {"calls_per_minute": 30, "writes_per_day": 5}}
    }]});
    let p: DomainPolicy = serde_json::from_value(text.clone()).unwrap();
    assert_eq!(p.level("casa"), Level::Write);
    assert_eq!(serde_json::from_value::<DomainPolicy>(serde_json::to_value(&p).unwrap()).unwrap(), p);
    for (from, to) in [("\"deny\"", "\"denied\""), ("\"domain\"", "\"dominio\""), ("\"when\"", "\"if\""), ("writes_per_day", "writes_a_day")] {
        let bad = text.to_string().replace(from, to);
        assert!(serde_json::from_str::<DomainPolicy>(&bad).is_err(), "{to}");
    }
}

#[test]
fn dangling_rules_name_the_typos() {
    let mut s = scope(Level::Write);
    s.levels.insert("cassa".into(), Level::Read);
    let on = |arg: &str| ArgMatch { arg: arg.into(), is: Matcher::Host(vec!["a.test".into()]) };
    s.deny = vec![DenyRule { when: Some(on("host")), ..DenyRule::default() }, DenyRule { when: Some(on("hots")), ..DenyRule::default() }];
    s.require = vec![ArgRule { domain: None, tool: Some("scrvi".into()), matching: on("host") }];
    let got = DomainPolicy { scopes: vec![s] }.dangling_rules(&[write_spec()]);
    assert_eq!(got, [
        "ambito 0: nessuno strumento nel dominio «cassa»",
        "ambito 0: deny[1] non riguarda nessuno strumento",
        "ambito 0: require[0] non riguarda nessuno strumento",
    ]);
}

/// Le spec effettive dicono «proposta» anche di una scrittura verificata: ripassarle al gate non deve farla eseguire.
#[test]
fn feeding_effective_specs_back_to_the_gate_stays_safe() {
    let a = access(vec![scope(Level::Write)]);
    let effective = a.effective_specs(&[write_spec()]);
    let (o, sealed, world) = run("call scrivi {}", &effective, a);
    assert!(o.ok() && sealed.len() == 1);
    assert!(world.touched().is_empty());
}

/// Un intero vicino a quello di uno strumento non viene da lì: chi approva leggerebbe un'origine falsa.
#[test]
fn a_nearby_large_integer_is_not_attributed_to_a_tool() {
    let mut read = spec("leggi", Effect::Read, EffectTrust::Declared);
    read.input_schema = json!({});
    let gate = guarded(&World::default(), &[read, write_spec()], access(vec![scope(Level::Propose)]));
    gate.call("leggi", &json!({"id": 1_234_567_890_123_u64, "id2": 9_007_199_254_740_992_u64})).unwrap();
    let ids = [1_234_567_890_123_u64, 1_234_567_890_124, 9_007_199_254_740_993];
    gate.call("scrivi", &json!({"ids": ids})).unwrap();
    run_program(&LineRuntime, "print 1234567890125", &gate, &Limits::default());
    let computed: Vec<bool> = gate.take_sealed()[0].numbers.iter().map(|n| n.computed()).collect();
    assert_eq!(computed, [false, true, true]);
}

/// Un argomento dichiarato in un ramo o dietro un `$ref` è dichiarato: ometterlo non aggira le regole di dominio.
#[test]
fn an_argument_declared_in_a_branch_cannot_be_dodged_by_omitting_it() {
    let host = json!({"properties": {"host": {"type": "string"}}});
    let on_host = || ArgMatch { arg: "host".into(), is: Matcher::Host(vec!["a.test".into()]) };
    let mut deny = scope(Level::Read);
    deny.deny.push(DenyRule { when: Some(on_host()), ..DenyRule::default() });
    let mut require = scope(Level::Read);
    require.require.push(ArgRule { domain: None, tool: None, matching: on_host() });
    for schema in [
        json!({"allOf": [host]}),
        json!({"oneOf": [{"properties": {"x": {}}}, host]}),
        json!({"anyOf": [{"allOf": [host]}]}),
        json!({"$ref": "#/$defs/A", "$defs": {"A": host}}),
        json!({"$ref": "#/$defs/A", "$defs": {"A": {"anyOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/B"}]}, "B": host}}),
        json!({"if": host, "then": {}}),
        json!({"if": {}, "then": host}),
        json!({"if": {}, "else": host}),
        json!({"dependentSchemas": {"x": host}}),
        json!({"required": ["host"]}),
        // Ciò che non si sa leggere potrebbe dichiararlo.
        json!({"$ref": "https://altrove.test/schema"}),
        json!({"$ref": "#/$defs/manca"}),
        json!({"$dynamicRef": "#x"}),
        json!({"patternProperties": {"^h": {}}}),
    ] {
        let s = ToolSpec { input_schema: schema.clone(), ..spec("t", Effect::Read, EffectTrust::Verified) };
        for policy in [&deny, &require] {
            let a = access(vec![policy.clone()]);
            assert!(denied(&a.decide(&s, &json!({}))), "{schema} {policy:?}");
            assert!(a.policy().dangling_rules(std::slice::from_ref(&s)).is_empty(), "{schema}");
            let (_, _, world) = run("try call t {}", std::slice::from_ref(&s), a);
            assert!(world.touched().is_empty(), "{schema}");
        }
    }
    // Le regole restano fuori da chi quell'argomento non ce l'ha, anche con uno schema ricorsivo o un omonimo annidato.
    for schema in [json!({"anyOf": [{"$ref": "#"}, {"properties": {"x": {}}}]}), json!({"properties": {"x": host}})] {
        let s = ToolSpec { input_schema: schema.clone(), ..spec("t", Effect::Read, EffectTrust::Verified) };
        for policy in [&deny, &require] {
            assert_eq!(access(vec![policy.clone()]).decide(&s, &json!({})), Decision::Run, "{schema}");
        }
    }
}

/// Lo stesso intero scritto come float (JavaScript, Python `x * 1.0`) segue le stesse regole.
#[test]
fn an_integer_written_as_float_is_attributed_only_if_exact() {
    let mut read = spec("leggi", Effect::Read, EffectTrust::Declared);
    read.input_schema = json!({});
    let gate = guarded(&World::default(), &[read, write_spec()], access(vec![scope(Level::Propose)]));
    gate.call("leggi", &json!({"v": [1_234_567_890_123_u64, 9_007_199_254_740_992_u64, 12_000_000_000_000_000_u64, 5_000_000_000_000.5, 12.98, 1.0 / 3.0]})).unwrap();
    let cases = [
        (json!(1_234_567_890_123.0), false),
        (json!(1_234_567_890_124.0), true),
        (json!(9_007_199_254_740_992.0), true),
        (json!(1e16), true),
        (json!(5_000_000_000_000.5), false),
        (json!(5_000_000_000_001.5), true),
        (json!(13.0), true),
        (json!("13.0"), false),
        (json!("1234567890124.0"), true),
        (json!(0.333), false),
    ];
    let values: Vec<&Value> = cases.iter().map(|(v, _)| v).collect();
    gate.call("scrivi", &json!({"v": values})).unwrap();
    let sealed = gate.take_sealed();
    assert_eq!(sealed[0].numbers.len(), cases.len());
    for (n, (v, computed)) in sealed[0].numbers.iter().zip(&cases) {
        assert_eq!(n.computed(), *computed, "{v}: {n:?}");
    }
}

/// L'attribuzione usa la ricerca binaria: l'esito di una lettura con molti numeri non rende quadratica la proposta,
/// e oltre il tetto i numeri restano senza fonte (calcolati), mai attribuiti.
#[test]
fn attribution_is_capped_and_never_verifies_past_the_cap() {
    let mut read = spec("leggi", Effect::Read, EffectTrust::Declared);
    read.input_schema = json!({});
    let gate = guarded(&World::default(), &[read, write_spec()], access(vec![scope(Level::Propose)]));
    let n = crate::proposal::MAX_ATTRIBUTED + 50;
    let nums: Vec<u64> = (0..n as u64).rev().collect();
    gate.call("leggi", &json!({"v": nums})).unwrap();
    gate.call("scrivi", &json!({"v": nums})).unwrap();
    run_program(&LineRuntime, "print 999999", &gate, &Limits::default());
    let numbers = gate.take_sealed().remove(0).numbers;
    assert_eq!(numbers.len(), n);
    assert_eq!(numbers.iter().filter(|x| !x.computed()).count(), crate::proposal::MAX_ATTRIBUTED);
    assert!(numbers.iter().rev().take(50).all(|x| x.computed()));
}

/// Una chiamata negata dalla politica consuma il tetto di byte: un programma non può insistere all'infinito.
#[test]
fn denied_calls_consume_the_byte_cap() {
    let mut only = scope(Level::Read);
    only.require.push(ArgRule { domain: None, tool: None, matching: ArgMatch { arg: "host".into(), is: Matcher::Host(vec!["a.test".into()]) } });
    let read = spec("t", Effect::Read, EffectTrust::Declared);
    let limits = Limits { max_call_bytes: 64, ..Limits::default() };
    let gate = Gate::guarded(Box::new(World::default()), &[read], access(vec![only]), Vfs::default(), limits, stop_after(u32::MAX));
    let args = json!({"host": format!("{}.test", "y".repeat(30))});
    assert!(matches!(gate.call("t", &args), Err(crate::HostError::Tool(m)) if m.contains("negato")));
    assert_eq!(gate.call("t", &args), Err(crate::HostError::TooManyBytes(64)));
}
