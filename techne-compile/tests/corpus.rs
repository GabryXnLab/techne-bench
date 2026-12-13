//! K2.2: il sottoinsieme accetta i programmi TypeScript scritti davvero dai modelli (corpus K2.1) e ne
//! riconosce le chiamate di strumento (quelle dell'intestazione `// ok | chiamate: …`).

use std::collections::BTreeSet;
use std::path::Path;

#[test]
fn accepts_typescript_corpus() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/typescript");
    let entries = std::fs::read_dir(&dir).unwrap();
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ts")).collect();
    files.sort();
    let (mut accepted, mut rejected, mut wrong_calls) = (0, Vec::new(), Vec::new());
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        match techne_compile::compile_ts(&src) {
            Ok(p) => {
                accepted += 1;
                let header = src.lines().next().unwrap_or("");
                if let Some(calls) = header.strip_prefix("// ok | chiamate: ") {
                    let want: BTreeSet<&str> = calls.split(", ").map(str::trim).collect();
                    let got: Vec<(String, u32)> = p.tool_calls();
                    let got: BTreeSet<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
                    if want != got {
                        wrong_calls.push(format!("{name}: attese {want:?}, trovate {got:?}"));
                    }
                }
            }
            Err(e) => rejected.push(format!("{name}: {}", e.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))),
        }
    }
    assert!(files.len() >= 100, "corpus troppo piccolo: {}", files.len());
    let rate = accepted as f64 / files.len() as f64;
    eprintln!("accettati {accepted}/{} ({:.1}%)", files.len(), rate * 100.0);
    assert!(rate >= 0.98, "rifiutati:\n{}", rejected.join("\n"));
    assert!(wrong_calls.is_empty(), "chiamate diverse dall'intestazione:\n{}", wrong_calls.join("\n"));
}

/// K2.6: stessa prova per i programmi Python del corpus; le chiamate attese sono quelle dopo l'ultimo
/// `| chiamate: ` dell'intestazione (`# ok | …` o `# errore runtime: … | …`).
#[test]
fn accepts_python_corpus() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/python");
    let entries = std::fs::read_dir(&dir).unwrap();
    let mut files: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "py")).collect();
    files.sort();
    let (mut accepted, mut rejected, mut wrong_calls) = (0, Vec::new(), Vec::new());
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        match techne_compile::compile_py(&src) {
            Ok(p) => {
                accepted += 1;
                let header = src.lines().next().unwrap_or("");
                if let Some((_, calls)) = header.rsplit_once("| chiamate: ") {
                    let want: BTreeSet<&str> = calls.split(", ").map(str::trim).collect();
                    let got: Vec<(String, u32)> = p.tool_calls();
                    let got: BTreeSet<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
                    // Dopo un errore a runtime l'intestazione elenca solo le chiamate fino all'errore.
                    let complete = header.starts_with("# ok");
                    if (complete && want != got) || !want.is_subset(&got) {
                        wrong_calls.push(format!("{name}: attese {want:?}, trovate {got:?}"));
                    }
                }
            }
            Err(e) => rejected.push(format!("{name}: {}", e.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))),
        }
    }
    assert!(files.len() >= 100, "corpus troppo piccolo: {}", files.len());
    eprintln!("python accettati {accepted}/{} ({:.1}%)", files.len(), accepted as f64 / files.len() as f64 * 100.0);
    assert!(rejected.is_empty(), "rifiutati:\n{}", rejected.join("\n"));
    assert!(wrong_calls.is_empty(), "chiamate diverse dall'intestazione:\n{}", wrong_calls.join("\n"));
}
