//! Local, explicit bookmarks. No project paths or bead data are stored here.
use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read},
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub row: usize,
    pub reverse: bool,
    pub alternate: bool,
    pub focus: Option<RangeInclusive<i32>>,
}
type Key = [u8; 32];
const LIMIT: usize = 32;
#[derive(Default)]
pub struct Bookmarks {
    file: Option<PathBuf>,
    entries: Vec<(Key, Position)>,
    active: Option<Key>,
}
impl Bookmarks {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let mut entries: Vec<(Key, Position)> = if path.try_exists()? {
            let file = std::fs::File::open(&path)?;
            if file.metadata()?.len() > 65536 {
                return Err(io::Error::other("Завеликий файл закладок"));
            }
            serde_json::from_reader(file.take(65536))?
        } else {
            Vec::new()
        };
        entries.truncate(LIMIT);
        Ok(Self {
            file: Some(path),
            entries,
            active: None,
        })
    }
    pub fn available(&self) -> bool {
        self.file.is_some() && self.active.is_some()
    }
    pub fn unbind(&mut self) {
        self.active = None;
    }
    pub fn bind(&mut self, path: &Path, bytes: &[u8]) {
        let canonical = path.canonicalize();
        let name = canonical
            .as_deref()
            .unwrap_or(path)
            .as_os_str()
            .as_encoded_bytes();
        let mut context = Context::new(&SHA256);
        context.update(name);
        context.update(&[0]);
        context.update(bytes);
        self.active = context.finish().as_ref().try_into().ok();
    }
    pub fn route_path(&self) -> Option<PathBuf> {
        let dir = self.file.as_ref()?.parent()?;
        let key = self.active?;
        let name = key
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join("");
        Some(dir.join("routes").join(format!("{name}.json")))
    }
    pub fn current(&self) -> Option<&Position> {
        let key = self.active?;
        self.entries
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, position)| position)
    }
    pub fn update(&mut self, position: Option<Position>) -> io::Result<()> {
        let (Some(path), Some(key)) = (&self.file, self.active) else {
            return Err(io::Error::other("Закладки недоступні"));
        };
        let mut entries = self.entries.clone();
        entries.retain(|(k, _)| *k != key);
        if let Some(p) = position {
            entries.insert(0, (key, p));
            entries.truncate(LIMIT);
        }
        crate::project::write_atomic(path, &serde_json::to_vec(&entries)?)?;
        self.entries = entries;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_is_scoped_to_path_and_saved_content_and_keeps_no_filenames() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("positions.json");
        let mut book = Bookmarks::open(path.clone())?;
        let file = folder.path().join("Secret.biser");
        book.bind(&file, b"version a");
        let step = Position {
            row: 7,
            reverse: true,
            alternate: false,
            focus: Some(43..=54),
        };
        book.update(Some(step.clone()))?;
        assert!(!std::fs::read_to_string(&path)?.contains("Secret"));
        let mut restored = Bookmarks::open(path)?;
        restored.bind(&file, b"version b");
        assert!(restored.current().is_none());
        restored.bind(&folder.path().join("other.biser"), b"version a");
        assert!(restored.current().is_none());
        restored.bind(&file, b"version a");
        assert_eq!(restored.current(), Some(&step));
        restored.update(None)?;
        assert!(restored.current().is_none());
        Ok(())
    }
    #[test]
    fn failed_write_never_reports_success() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let mut book = Bookmarks::open(folder.path().join("missing").join("positions.json"))?;
        book.bind(folder.path(), b"a");
        assert!(book.update(Some(Position::default())).is_err());
        assert!(book.current().is_none());
        Ok(())
    }
}
