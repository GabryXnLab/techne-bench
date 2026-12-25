//! Il nome di una funzione dell'agente finisce tale e quale nel preludio (`function {name}(args)`): deve
//! essere un identificatore che la lingua della funzione accetta lì, senza poter portare codice né percorsi.

use crate::Lang;

pub(super) const FN_NAME_MAX: usize = 64;

/// Parole chiave e riservate di ECMAScript, comprese quelle del modo strict, più `eval` e `arguments`.
const TYPESCRIPT: &[&str] = &[
    "arguments", "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete",
    "do", "else", "enum", "eval", "export", "extends", "false", "finally", "for", "function", "if", "implements",
    "import", "in", "instanceof", "interface", "let", "new", "null", "package", "private", "protected", "public",
    "return", "static", "super", "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with",
    "yield",
];

/// Parole chiave di Python 3 (quelle «soft», come `match`, sono nomi validi) e `__debug__`.
const PYTHON: &[&str] = &[
    "False", "None", "True", "__debug__", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
    "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
];

/// Parole chiave e `RESERVED_LIST` di Rhai 1.27 (`rhai/src/types/token.rs`).
const RHAI: &[&str] = &[
    "Fn", "as", "async", "await", "break", "call", "case", "catch", "const", "continue", "curry", "debug",
    "default", "do", "else", "eval", "exit", "export", "false", "fn", "for", "go", "goto", "if", "import", "in",
    "is", "is_def_fn", "is_def_var", "is_shared", "let", "loop", "match", "module", "new", "nil", "null", "package",
    "print", "private", "protected", "public", "return", "shared", "spawn", "static", "super", "switch", "sync",
    "this", "thread", "throw", "true", "try", "type_of", "until", "use", "var", "void", "while", "with", "yield",
];

pub(super) fn valid_fn_name(name: &str, lang: Lang) -> bool {
    let identifier = name.len() <= FN_NAME_MAX
        && name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    identifier
        && match lang {
            Lang::TypeScript => !TYPESCRIPT.contains(&name),
            Lang::Python => !PYTHON.contains(&name),
            // Per Rhai dopo gli eventuali `_` iniziali serve una lettera: `_` e `_1` non sono nomi.
            Lang::Rhai => !RHAI.contains(&name) && name.trim_start_matches('_').starts_with(|c: char| c.is_ascii_alphabetic()),
        }
}
