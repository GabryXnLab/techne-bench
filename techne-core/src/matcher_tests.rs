use serde_json::{Value, json};

use super::{Hit, Matcher};

fn strings(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

fn check(m: &Matcher, cases: &[(Value, Hit)]) {
    for (v, want) in cases {
        assert_eq!(m.hit(v), *want, "{m:?} su {v}");
    }
}

#[test]
fn hosts_are_read_like_a_url_parser_and_ambiguity_is_unclear() {
    let m = Matcher::Host(strings(&["example.com", "*.lan.test", "127.0.0.1"]));
    check(&m, &[
        (json!("example.com"), Hit::Yes),
        (json!("HTTPS://user:x@Example.COM.:8443/p?q#f"), Hit::Yes),
        (json!("a.lan.test"), Hit::Yes),
        (json!("lan.test"), Hit::No),
        (json!("evillan.test"), Hit::No),
        (json!("example.com.evil.test"), Hit::No),
        (json!("https://example.com@evil/"), Hit::No),
        (json!("https://evil.test/?u=example.com"), Hit::No),
        (json!("https://evil.test\\@example.com"), Hit::Unclear),
        (json!("example.com@example.com@evil.test"), Hit::Unclear),
        (json!("[::ffff:127.0.0.1]:80"), Hit::Yes),
        (json!("::1"), Hit::No),
        (json!("127.1"), Hit::Unclear),
        (json!("2130706433"), Hit::Unclear),
        (json!("0x7f.1"), Hit::Unclear),
        (json!("-oProxyCommand"), Hit::Unclear),
        (json!("example.com evil"), Hit::Unclear),
        (json!("exämple.com"), Hit::Unclear),
        (json!(""), Hit::Unclear),
        (json!(7), Hit::Unclear),
        (json!(["example.com", "a.lan.test"]), Hit::Yes),
        (json!(["example.com", "evil.test"]), Hit::Unclear),
        (json!([]), Hit::Unclear),
    ]);
}

#[test]
fn paths_do_not_escape_their_root() {
    let m = Matcher::PathUnder(strings(&["/srv/app"]));
    check(&m, &[
        (json!("/srv/app"), Hit::Yes),
        (json!("/srv//app/./x"), Hit::Yes),
        (json!("/srv/application"), Hit::No),
        (json!("/srv/app/../x"), Hit::Unclear),
        (json!("srv/app"), Hit::Unclear),
        (json!("~/x"), Hit::Unclear),
        (json!("/srv"), Hit::Unclear),
        (json!("/"), Hit::Unclear),
        (json!("/srv/app\u{0}"), Hit::Unclear),
        (json!({"p": "/srv/app"}), Hit::Unclear),
    ]);
}

#[test]
fn commands_match_leading_words_without_shell_syntax() {
    let m = Matcher::Command(strings(&["git status", "ls"]));
    check(&m, &[
        (json!("git  status -s"), Hit::Yes),
        (json!(["git", "status"]), Hit::Yes),
        (json!("git push"), Hit::No),
        (json!("lsof"), Hit::No),
        (json!("ls; rm -rf /"), Hit::Unclear),
        (json!("ls $(id)"), Hit::Unclear),
        (json!("ls\nid"), Hit::Unclear),
        (json!(["ls", "a b"]), Hit::Unclear),
        (json!("/tmp/ls"), Hit::Unclear),
        (json!("sudo ls"), Hit::Unclear),
        (json!("git -C x status"), Hit::Unclear),
        (json!(""), Hit::Unclear),
        (json!([]), Hit::Unclear),
        (json!(["ls", 1]), Hit::Unclear),
    ]);
}

#[test]
fn exact_values_and_near_misses() {
    let m = Matcher::OneOf(vec![json!("prod"), json!(1)]);
    check(&m, &[
        (json!("prod"), Hit::Yes),
        (json!(1.0), Hit::Yes),
        (json!("Prod "), Hit::Unclear),
        (json!("1"), Hit::Unclear),
        (json!(null), Hit::Unclear),
        (json!("dev"), Hit::No),
        (json!(["dev", "prod"]), Hit::Unclear),
    ]);
}

#[test]
fn an_unreadable_pattern_is_unclear_not_ignored() {
    check(&Matcher::Host(strings(&["a b"])), &[(json!("example.com"), Hit::Unclear)]);
    check(&Matcher::PathUnder(strings(&["etc"])), &[(json!("/etc"), Hit::Unclear)]);
    check(&Matcher::Command(strings(&[""])), &[(json!("ls"), Hit::Unclear)]);
}

/// Scritture che un parser WHATWG porta altrove: né ammesse da una regola sull'host buono, né lasciate passare da
/// un divieto su quello vero.
#[test]
fn urls_that_another_parser_reads_differently_are_unclear() {
    let good = Matcher::Host(strings(&["example.com", "http", "https"]));
    let bad = Matcher::Host(strings(&["127.0.0.1", "0.0.0.0"]));
    for s in [
        "http:/127.0.0.1/admin?u=https://example.com",
        "http:127.0.0.1/admin?u=https://example.com",
        "//127.0.0.1/admin?u=https://example.com",
        "127.0.0.1#://example.com",
        "127.0.0.1.://example.com",
        "evil.test://example.com",
        "://example.com",
        "http:2130706433",
        "HTTP:2130706433/admin",
        "https:2130706433/secret",
        "http:0",
        "ws:80",
        "http:example.com",
        "example.com/x",
        "example.com?x",
        "example.com#x",
        "u@example.com",
        "example.com:0",
        "example.com:65536",
        "https://example.com:2130706433/",
        "[::1]:65536",
        "http://::1/",
    ] {
        for m in [&good, &bad] {
            assert_eq!(m.hit(&json!(s)), Hit::Unclear, "{m:?} su {s}");
        }
    }
    check(&good, &[(json!("example.com:65535"), Hit::Yes), (json!("ssh://u@example.com:22/x?u=http://b"), Hit::Yes), (json!("http"), Hit::Yes)]);
}

#[test]
fn numbers_compare_exactly_beyond_f64() {
    let m = |v: Value| Matcher::OneOf(vec![v]);
    let big = 9_007_199_254_740_992_u64;
    check(&m(json!(big)), &[(json!(big), Hit::Yes), (json!(big as f64), Hit::Yes), (json!(big + 1), Hit::No)]);
    check(&m(json!(big + 1)), &[(json!(big), Hit::No), (json!(big as f64), Hit::No)]);
    check(&m(json!(big as f64)), &[(json!(big + 1), Hit::No)]);
    check(&m(json!(u64::MAX)), &[(json!(u64::MAX), Hit::Yes), (json!(u64::MAX - 1), Hit::No), (json!(u64::MAX as f64), Hit::No)]);
    check(&m(json!(i64::MIN)), &[(json!(i64::MIN as f64), Hit::Yes), (json!(i64::MIN + 1), Hit::No)]);
    check(&m(json!(0)), &[(json!(-0.0), Hit::Yes), (json!(0.5), Hit::No), (json!(1e300), Hit::No)]);
    check(&m(json!(0.5)), &[(json!(0.5), Hit::Yes), (json!(0), Hit::No)]);
}
