use techne_core::Lang;

use crate::corpus::family;
use crate::{FakeProvider, Mode, grade, run_task};

#[test]
fn shape_is_eight_write_four_compute_four_edit() {
    let t = family("E").unwrap();
    assert_eq!(t.len(), 16);
    assert!(t[..8].iter().all(|t| t.state.is_null() && t.oracle.chain.len() >= 4));
    assert!(t[8..12].iter().all(|t| t.oracle.chain.len() == 2 && t.solution.len() == 2));
    assert!(t[12..].iter().all(|t| t.oracle.chain.len() == 1 && t.state.as_object().is_some_and(|s| s.len() >= 4)));
    assert!(t.iter().all(|t| t.catalog.iter().all(|s| !t.user.is_empty() && !s.description.is_empty())));
}

#[test]
fn fake_solution_passes_native_and_code_modes() {
    let tasks = family("E").unwrap();
    for m in ["native", "code:typescript", "stub:typescript", "check:python"] {
        let m: Mode = m.parse().unwrap();
        let lang = match m {
            Mode::Check(l) => l,
            Mode::Code(l) | Mode::Stub(l, _) => l,
            _ => Lang::Rhai,
        };
        let p = FakeProvider::new(&tasks, lang).unwrap();
        for t in &tasks {
            let trace = run_task(t, m, &p, "fake", 8).unwrap();
            let v = grade(t, &trace);
            assert!(v.passed, "{} {m:?}: {:?} {:?}", t.id, v.notes, trace.program_errors);
        }
    }
}

#[test]
fn an_edit_that_skips_the_change_fails() {
    let mut t = family("E").unwrap().remove(12);
    t.solution.clear();
    let p = FakeProvider::new(std::slice::from_ref(&t), Lang::Rhai).unwrap();
    let trace = run_task(&t, Mode::Native, &p, "fake", 8).unwrap();
    assert!(!grade(&t, &trace).passed);
}
