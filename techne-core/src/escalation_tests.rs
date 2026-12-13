use super::*;

fn shaped(truncated_bytes: usize) -> Shaped {
    Shaped { text: "{\"a\":1}".into(), truncated_bytes }
}

#[test]
fn intact_result_stays_native() {
    let mut e = Escalation::new(Lang::Python, "esegui");
    let out = e.observe(shaped(0), 3, |_| panic!("le firme non servono"));
    assert_eq!(out, "{\"a\":1}");
    assert_eq!(e.state(), EscalationState::Native);
}

#[test]
fn first_truncated_result_escalates_with_notice() {
    let mut e = Escalation::new(Lang::Python, "esegui");
    let out = e.observe(shaped(40), 2, |l| format!("firme-{}", l.name()));
    assert_eq!(e.state(), EscalationState::Code { at_turn: 2 });
    assert!(out.starts_with("{\"a\":1}\n[L'esito non sta nel contesto"));
    assert!(out.contains("programma python ed eseguilo con `esegui`"));
    assert!(out.ends_with("firme-python]"));
}

#[test]
fn escalation_happens_once() {
    let mut e = Escalation::new(Lang::Rhai, "esegui");
    e.observe(shaped(1), 1, |_| String::new());
    let out = e.observe(shaped(9), 5, |_| panic!("già scalato"));
    assert_eq!(out, "{\"a\":1}");
    assert_eq!(e.state(), EscalationState::Code { at_turn: 1 });
}
