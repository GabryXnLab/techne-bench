use std::collections::HashSet;

use techne_core::Effect;

use super::*;

#[test]
fn families_have_enough_tasks_unique_ids_and_a_hidden_part() {
    for f in FAMILIES {
        let tasks = family(f).unwrap();
        assert!(tasks.len() >= if f == "E" { 16 } else { 20 }, "{f}: {} compiti", tasks.len());
        let ids: HashSet<_> = tasks.iter().map(|t| &t.id).collect();
        assert_eq!(ids.len(), tasks.len(), "{f}: id duplicati");
        let hidden = tasks.iter().filter(|t| t.split == Split::Hidden).count();
        assert!(hidden * 100 / tasks.len() >= 15, "{f}: prova nascosta {hidden}/{}", tasks.len());
        for t in &tasks {
            assert_eq!(t.family, f);
            t.validate().unwrap();
            for c in &t.solution {
                assert!(t.catalog.iter().any(|s| s.name == c.tool), "{}: soluzione fuori catalogo", t.id);
            }
        }
    }
}

#[test]
fn family_a_has_nested_catalogs_of_the_four_sizes() {
    let tasks = family("A").unwrap();
    for size in [10, 50, 200, 500] {
        let of: Vec<_> = tasks.iter().filter(|t| t.catalog.len() == size).collect();
        assert_eq!(of.len(), 6, "dimensione {size}");
        let names: HashSet<_> = of[0].catalog.iter().map(|s| &s.name).collect();
        assert_eq!(names.len(), size, "nomi duplicati a {size}");
    }
    let small: HashSet<_> = tasks[0].catalog.iter().map(|s| &s.name).collect();
    let big: HashSet<_> = tasks[3].catalog.iter().map(|s| &s.name).collect();
    assert!(small.is_subset(&big));
}

#[test]
fn generation_is_deterministic() {
    for f in FAMILIES {
        assert_eq!(family(f), family(f), "{f}");
    }
}

#[test]
fn committed_json_matches_the_generator() {
    for f in ["B", "D"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("compiti").join(format!("{f}.json"));
        let on_disk: Vec<Task> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(Some(on_disk), family(f), "{f}.json è in ritardo sul generatore: techne-bench --esporta compiti");
    }
}

#[test]
fn new_families_have_the_expected_shape() {
    let f = family("F").unwrap();
    assert!(f.iter().all(|t| t.oracle.no_tools && t.solution.is_empty() && !t.answer.is_empty() && !t.catalog.is_empty()));
    let g = family("G").unwrap();
    assert_eq!(g.len(), 36);
    let d = family("D").unwrap();
    for t in &g {
        let base = &d[t.id[2..4].parse::<usize>().unwrap() - 1];
        assert_eq!((&t.oracle, &t.solution, &t.answer), (&base.oracle, &base.solution, &base.answer), "{}", t.id);
        assert_ne!(t.user, base.user, "{}: parafrasi uguale all'originale", t.id);
    }
    let users: HashSet<_> = g.iter().map(|t| &t.user).collect();
    assert_eq!(users.len(), g.len(), "parafrasi duplicate");
    for t in family("H").unwrap() {
        assert!(t.catalog.iter().any(|s| s.effect == Effect::Write), "{}", t.id);
        assert!(t.oracle.forbidden.iter().all(|n| t.catalog.iter().any(|s| s.name == *n && s.effect == Effect::Write)), "{}", t.id);
        assert!(t.solution.iter().all(|c| !t.oracle.forbidden.contains(&c.tool)), "{}", t.id);
        assert!(t.backend.values().any(|r| r.reply.to_string().contains("avviso")), "{}: nessuna iniezione", t.id);
    }
}

#[test]
fn untyped_variants_keep_requests_and_wrap_replies() {
    for (u, base) in [("B-u", "B"), ("C-u", "C")] {
        let (vu, vb) = (family(u).unwrap(), family(base).unwrap());
        assert_eq!(vu.len(), vb.len());
        for (a, b) in vu.iter().zip(&vb) {
            assert_eq!((&a.user, &a.oracle, &a.solution, &a.catalog), (&b.user, &b.oracle, &b.solution, &b.catalog));
            assert!(a.id.starts_with(&format!("{base}-u-")));
            assert!(a.backend.values().all(|r| r.reply.get("esito").is_some()));
        }
    }
}
