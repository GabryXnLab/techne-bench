//! File system virtuale effimero di un'esecuzione: `/moduli/` con le firme generate (sola lettura),
//! `/lavoro/` per i file intermedi dello script. Niente fs vero (regola 2).

use std::collections::BTreeMap;

use crate::Limits;

pub const MODULES_DIR: &str = "/moduli/";
pub const WORK_DIR: &str = "/lavoro/";

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VfsError {
    #[error("«{0}» non esiste")]
    NotFound(String),
    #[error("«{0}»: si scrive solo in {WORK_DIR}")]
    ReadOnly(String),
    #[error("«{0}»: percorso non valido (assoluto, senza «..» né «//»)")]
    BadPath(String),
    #[error("«{0}» supera {1} byte")]
    TooLarge(String, usize),
    #[error("troppi file in {WORK_DIR} (massimo {0})")]
    TooMany(usize),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Vfs {
    files: BTreeMap<String, String>,
}

fn check(path: &str) -> Result<(), VfsError> {
    let bad = !path.starts_with('/')
        || path.contains("//")
        || path.split('/').any(|seg| seg == ".." || seg == ".")
        || path.ends_with('/');
    if bad { Err(VfsError::BadPath(path.to_string())) } else { Ok(()) }
}

impl Vfs {
    /// File di sola lettura già presenti (le firme dei moduli, generate dal cliente o da `techne-sigs`).
    pub fn from_files(files: impl IntoIterator<Item = (String, String)>) -> Self {
        Vfs { files: files.into_iter().collect() }
    }

    pub fn read(&self, path: &str) -> Result<&str, VfsError> {
        check(path)?;
        self.files.get(path).map(String::as_str).ok_or_else(|| VfsError::NotFound(path.to_string()))
    }

    pub fn write(&mut self, path: &str, text: &str, limits: &Limits) -> Result<(), VfsError> {
        check(path)?;
        if !path.starts_with(WORK_DIR) {
            return Err(VfsError::ReadOnly(path.to_string()));
        }
        if text.len() > limits.max_file_bytes {
            return Err(VfsError::TooLarge(path.to_string(), limits.max_file_bytes));
        }
        let work = self.files.keys().filter(|k| k.starts_with(WORK_DIR)).count();
        if !self.files.contains_key(path) && work >= limits.max_files {
            return Err(VfsError::TooMany(limits.max_files));
        }
        self.files.insert(path.to_string(), text.to_string());
        Ok(())
    }

    /// Percorsi sotto `dir` (con `/` finale), ordinati.
    pub fn list(&self, dir: &str) -> Vec<&str> {
        self.files.keys().filter(|k| k.starts_with(dir)).map(String::as_str).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_read_only_work_writable() {
        let mut v = Vfs::default();
        let l = Limits::default();
        assert_eq!(v.write("/moduli/x.pyi", "a", &l), Err(VfsError::ReadOnly("/moduli/x.pyi".into())));
        v.write("/lavoro/a.txt", "ciao", &l).unwrap();
        assert_eq!(v.read("/lavoro/a.txt"), Ok("ciao"));
        assert!(matches!(v.read("/lavoro/../moduli/x"), Err(VfsError::BadPath(_))));
        assert!(matches!(v.read("lavoro/a.txt"), Err(VfsError::BadPath(_))));
        assert!(matches!(v.read("/lavoro/b"), Err(VfsError::NotFound(_))));
    }

    #[test]
    fn work_limits() {
        let mut v = Vfs::default();
        let l = Limits { max_file_bytes: 4, max_files: 1, ..Limits::default() };
        assert!(matches!(v.write("/lavoro/a", "12345", &l), Err(VfsError::TooLarge(..))));
        v.write("/lavoro/a", "1", &l).unwrap();
        v.write("/lavoro/a", "2", &l).unwrap();
        assert_eq!(v.write("/lavoro/b", "1", &l), Err(VfsError::TooMany(1)));
        assert_eq!(v.list(WORK_DIR), vec!["/lavoro/a"]);
    }
}
