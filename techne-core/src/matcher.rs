//! Confronto di un argomento con un elenco: host, percorsi, comandi o valori esatti. L'esito ha tre valori,
//! perché ciò che non si sa leggere con certezza deve fermare sia una regola che ammette sia una che nega.

use std::net::{Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use serde_json::{Number, Value};

/// Cosa confrontare. Un argomento che è un elenco vale elemento per elemento (salvo `Command`: è l'argv).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Matcher {
    /// Valori esatti.
    OneOf(Vec<Value>),
    /// Host, da solo o dentro un URL: `example.com` è quel nome, `*.example.com` solo i sottodomini.
    Host(Vec<String>),
    /// Percorsi assoluti: la radice indicata e ciò che contiene. I link simbolici non si risolvono.
    PathUnder(Vec<String>),
    /// Prime parole di un comando (`git status`); niente metacaratteri di shell.
    Command(Vec<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hit {
    Yes,
    No,
    /// Non si può dire: una regola che ammette lo rifiuta, una che nega lo ferma.
    Unclear,
}

impl Matcher {
    pub(crate) fn hit(&self, v: &Value) -> Hit {
        match (self, v) {
            (Matcher::Command(allowed), _) => command(allowed, v),
            (_, Value::Array(items)) => {
                let mut hits = items.iter().map(|x| self.one(x));
                // Un elenco vuoto può voler dire «tutti».
                let Some(first) = hits.next() else { return Hit::Unclear };
                if hits.all(|h| h == first) { first } else { Hit::Unclear }
            }
            _ => self.one(v),
        }
    }

    fn one(&self, v: &Value) -> Hit {
        match self {
            Matcher::OneOf(values) => any(values.iter().map(|x| same(x, v))),
            Matcher::Host(patterns) => match v.as_str().and_then(host_of) {
                Some(h) => any(patterns.iter().map(|p| host(p, &h))),
                None => Hit::Unclear,
            },
            Matcher::PathUnder(roots) => match v.as_str().and_then(components) {
                Some(p) => any(roots.iter().map(|r| path(r, &p))),
                None => Hit::Unclear,
            },
            Matcher::Command(allowed) => command(allowed, v),
        }
    }
}

fn any(hits: impl Iterator<Item = Hit>) -> Hit {
    hits.fold(Hit::No, |acc, h| match (acc, h) {
        (Hit::Yes, _) | (_, Hit::Yes) => Hit::Yes,
        (Hit::Unclear, _) | (_, Hit::Unclear) => Hit::Unclear,
        _ => Hit::No,
    })
}

fn same(a: &Value, b: &Value) -> Hit {
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string).trim().to_lowercase();
    if a == b || matches!((a, b), (Value::Number(x), Value::Number(y)) if same_number(x, y)) {
        Hit::Yes
    } else if text(a) == text(b) || b.is_object() || b.is_array() || b.is_null() {
        Hit::Unclear
    } else {
        Hit::No
    }
}

/// Il numero come intero esatto, se lo è (`3.0` sì). `i128` contiene ogni `i64` e `u64`.
fn integer(n: &Number) -> Option<i128> {
    let whole = |f: f64| (f.fract() == 0.0 && f >= i64::MIN as f64 && f < (1_u128 << 64) as f64).then_some(f as i128);
    n.as_i64().map(i128::from).or_else(|| n.as_u64().map(i128::from)).or_else(|| n.as_f64().and_then(whole))
}

/// Uguaglianza esatta: oltre 2^53 due interi diversi hanno lo stesso `f64`.
fn same_number(a: &Number, b: &Number) -> bool {
    match (integer(a), integer(b)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => a.as_f64() == b.as_f64(),
        _ => false,
    }
}

/// Senza `://` questi prefissi aprono comunque un URL (`http:2130706433`), non un `host:porta`.
const URL_SCHEMES: [&str; 6] = ["http", "https", "ws", "wss", "ftp", "file"];

/// L'host in forma canonica, `None` se la scrittura è ambigua (due lettori potrebbero capire host diversi).
fn host_of(s: &str) -> Option<String> {
    let rest = match s.split_once("://") {
        // Lo schema deve stare in testa, non in una query. Niente punti, anche se RFC 3986 li ammette:
        // `evil.test://x` diventa un host per chi antepone `http://`.
        Some((scheme, rest)) => {
            let tail = |b: u8| b.is_ascii_alphanumeric() || b == b'+' || b == b'-';
            (scheme.starts_with(|c: char| c.is_ascii_alphabetic()) && scheme.bytes().all(tail)).then_some(rest)?
        }
        // Senza schema si accetta solo `host` o `host:porta`.
        None if s.contains(['/', '?', '#', '@']) => return None,
        None if s.split_once(':').is_some_and(|(h, _)| URL_SCHEMES.iter().any(|u| h.eq_ignore_ascii_case(u))) => return None,
        None => s,
    };
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if s.contains(|c: char| c == '\\' || c.is_whitespace() || c.is_control()) || authority.matches('@').count() > 1 {
        return None;
    }
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    // Senza parentesi un IPv6 vale solo da solo: in un URL non è valido e chi lo ripara lo legge a modo suo.
    if let Ok(ip) = host_port.parse::<Ipv6Addr>() {
        if s.contains("://") {
            return None;
        }
        return Some(ip.to_canonical().to_string());
    }
    let port_ok = |p: &str| p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|n| n > 0);
    if let Some(v6) = host_port.strip_prefix('[') {
        let (ip, tail) = v6.split_once(']')?;
        if !tail.is_empty() && !tail.strip_prefix(':').is_some_and(port_ok) {
            return None;
        }
        return Some(ip.parse::<Ipv6Addr>().ok()?.to_canonical().to_string());
    }
    let name = match host_port.split_once(':') {
        Some((h, p)) => port_ok(p).then_some(h)?,
        None => host_port,
    };
    let name = name.strip_suffix('.').unwrap_or(name).to_ascii_lowercase();
    let label = |l: &str| !l.is_empty() && !l.starts_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !name.split('.').all(label) {
        return None;
    }
    // `127.1`, `0x7f.1`, `2130706433`: forme che alcuni risolutori leggono come indirizzi.
    let numeric = name.rsplit('.').next().is_some_and(|l| l.starts_with(|c: char| c.is_ascii_digit()));
    if numeric && name.parse::<Ipv4Addr>().is_err() {
        return None;
    }
    Some(name)
}

fn host(pattern: &str, h: &str) -> Hit {
    let (sub, base) = pattern.strip_prefix("*.").map_or((false, pattern), |b| (true, b));
    let Some(base) = host_of(base) else { return Hit::Unclear };
    let yes = if sub { h.strip_suffix(&base).is_some_and(|p| p.ends_with('.')) } else { h == base };
    if yes { Hit::Yes } else { Hit::No }
}

/// Le parti di un percorso assoluto; `None` se è relativo o contiene `..` (con i link non è `lessicale`).
fn components(p: &str) -> Option<Vec<&str>> {
    if !p.starts_with('/') || p.contains(|c: char| c == '\\' || c.is_control()) {
        return None;
    }
    let parts: Vec<&str> = p.split('/').filter(|c| !c.is_empty() && *c != ".").collect();
    (!parts.contains(&"..")).then_some(parts)
}

fn path(root: &str, p: &[&str]) -> Hit {
    match components(root) {
        Some(r) if p.starts_with(&r) => Hit::Yes,
        // Un antenato della radice la contiene: cancellare `/` tocca anche `/etc`.
        Some(r) if !r.starts_with(p) => Hit::No,
        _ => Hit::Unclear,
    }
}

fn words(v: &Value) -> Option<Vec<&str>> {
    let words: Vec<&str> = match v {
        Value::String(s) if !s.contains(['\n', '\r']) => s.split_whitespace().collect(),
        Value::Array(a) => a.iter().map(Value::as_str).collect::<Option<_>>()?,
        _ => return None,
    };
    let plain = |w: &&str| !w.is_empty() && w.chars().all(|c| c.is_alphanumeric() || "-_./:,@+%".contains(c));
    (!words.is_empty() && words.iter().all(plain)).then_some(words)
}

fn command(patterns: &[String], v: &Value) -> Hit {
    let Some(argv) = words(v) else { return Hit::Unclear };
    let base = |w: &str| w.rsplit('/').next().unwrap_or(w).to_lowercase();
    any(patterns.iter().map(|p| {
        let want: Vec<&str> = p.split_whitespace().collect();
        if want.is_empty() {
            return Hit::Unclear;
        }
        if argv.starts_with(&want) {
            return Hit::Yes;
        }
        // `/bin/rm`, `sudo rm`, `git -C x push`: le stesse parole, in ordine, ma non in testa.
        let mut rest = argv.iter();
        if want.iter().all(|w| rest.any(|a| base(a) == base(w))) { Hit::Unclear } else { Hit::No }
    }))
}

#[cfg(test)]
#[path = "matcher_tests.rs"]
mod tests;
