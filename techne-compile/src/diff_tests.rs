use crate::diff::Change::{Added, Changed, Removed, Same};
use crate::{compile_ts, diff};

fn d(a: &str, b: &str) -> Vec<crate::Change> {
    diff(&compile_ts(a).expect("vecchio"), &compile_ts(b).expect("nuovo"))
}

#[test]
fn layout_quotes_and_call_numbering_do_not_count() {
    let a = "titolo({ text: \"Moto\", level: 1 });\ntesto({ md: 'a' });\n";
    let b = "\n\ntitolo({\n  text: 'Moto',\n  level: 1,\n});\n\n\ntesto({ md: \"a\" })\n";
    assert!(d(a, b).iter().all(|c| !c.is_edit()));
}

#[test]
fn a_changed_field_is_one_node_with_its_field() {
    let a = "titolo({ text: \"Moto\" });\nformula({ expr: \"F = m*a\", legend: [] });\ntesto({ md: \"fine\" });\n";
    let b = "titolo({ text: \"Moto\" });\nformula({ expr: \"F = m*a + q\", legend: [], label: \"eq1\" });\ntesto({ md: \"fine\" });\n";
    assert_eq!(d(a, b), vec![Same { old: 0, new: 0 }, Changed { old: 1, new: 1, fields: vec!["expr".into(), "label".into()] }, Same { old: 2, new: 2 }]);
}

#[test]
fn insertion_removal_and_other_constructor_are_not_paired() {
    let a = "testo({ md: \"a\" });\nformula({ expr: \"x\" });\ntesto({ md: \"z\" });\n";
    let b = "testo({ md: \"a\" });\nelenco({ items: [\"p\"] });\ntesto({ md: \"z\" });\ntesto({ md: \"nuovo\" });\n";
    assert_eq!(d(a, b), vec![Same { old: 0, new: 0 }, Added { new: 1 }, Removed { old: 1 }, Same { old: 2, new: 2 }, Added { new: 3 }]);
}

#[test]
fn variables_pair_by_name_and_moves_are_remove_plus_add() {
    let a = "const g = grafico({ f: \"sin(x)\" });\nconst r = risolvi({ eq: \"x^2=2\" });\n";
    let b = "const r = risolvi({ eq: \"x^2=2\" });\nconst g = grafico({ f: \"cos(x)\" });\n";
    let c = d(a, b);
    assert_eq!(c.iter().filter(|c| c.is_edit()).count(), 2, "{c:?}");
    assert!(c.contains(&Same { old: 1, new: 0 }));
    let b2 = "const g = grafico({ f: \"cos(x)\" });\nconst r = risolvi({ eq: \"x^2=2\" });\n";
    assert_eq!(d(a, b2)[0], Changed { old: 0, new: 0, fields: vec!["f".into()] });
}

#[test]
fn empty_programs() {
    assert!(d("", "").is_empty());
    assert_eq!(d("", "testo({ md: \"a\" });"), vec![Added { new: 0 }]);
    assert_eq!(d("testo({ md: \"a\" });", ""), vec![Removed { old: 0 }]);
}

#[test]
fn many_fields_report_only_the_changed_one_and_a_repeated_key_counts_once() {
    let fields = |last: u32| (0..5000).map(|i| format!("k{i}: {}", if i == 4999 { last } else { i })).collect::<Vec<_>>().join(", ");
    let (a, b) = (format!("t({{ {} }});", fields(1)), format!("t({{ {} }});", fields(2)));
    assert_eq!(d(&a, &b), vec![Changed { old: 0, new: 0, fields: vec!["k4999".into()] }]);
    // Di una chiave ripetuta conta la prima occorrenza.
    assert_eq!(d("t({ a: 1, a: 2 });", "t({ a: 1, a: 3 });"), vec![Changed { old: 0, new: 0, fields: vec![] }]);
}
