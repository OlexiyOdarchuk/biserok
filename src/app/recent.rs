use crate::project;
use std::{fs, io, path::PathBuf};
#[derive(Default)]
pub(super) struct Recent {
    pub(super) file: Option<PathBuf>,
    pub(super) paths: Vec<PathBuf>,
}
impl Recent {
    pub(super) fn load(file: PathBuf) -> io::Result<Self> {
        use std::io::Read;
        let mut paths: Vec<PathBuf> = if file.try_exists()? {
            serde_json::from_reader(fs::File::open(&file)?.take(1024 * 1024))?
        } else {
            vec![]
        };
        paths.truncate(8);
        Ok(Self {
            file: Some(file),
            paths,
        })
    }
    pub(super) fn remember(&mut self, path: PathBuf) -> io::Result<()> {
        self.paths.retain(|p| *p != path);
        self.paths.insert(0, path);
        self.paths.truncate(8);
        self.persist()
    }
    pub(super) fn clear(&mut self) -> io::Result<()> {
        let previous = std::mem::take(&mut self.paths);
        if let Err(e) = self.persist() {
            self.paths = previous;
            return Err(e);
        }
        Ok(())
    }
    fn persist(&self) -> io::Result<()> {
        if let Some(path) = &self.file {
            project::write_atomic(path, &serde_json::to_vec(&self.paths)?)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_clear_can_be_retried() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut recent = Recent {
            file: Some(dir.path().to_owned()),
            paths: vec![PathBuf::from("A.biser")],
        };
        assert!(recent.clear().is_err());
        assert_eq!(recent.paths.len(), 1);
        Ok(())
    }
    #[test]
    fn recent_paths_survive_restart_and_clear() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("recent.json");
        let mut recent = Recent::load(path.clone())?;
        for i in 0..10 {
            recent.remember(d.path().join(format!("Схема{i}.biser")))?;
        }
        let first = d.path().join("Схема4.biser");
        recent.remember(first.clone())?;
        let mut loaded = Recent::load(path.clone())?;
        assert_eq!(loaded.paths.len(), 8);
        assert_eq!(loaded.paths.first(), Some(&first));
        assert_eq!(loaded.paths.iter().filter(|p| **p == first).count(), 1);
        loaded.clear()?;
        assert!(Recent::load(path)?.paths.is_empty());
        Ok(())
    }
}
