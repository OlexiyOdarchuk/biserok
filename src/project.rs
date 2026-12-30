use crate::{
    editor::Editor,
    pattern::{Grid, Point},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    path::Path,
};
pub const PALETTE: [[u8; 3]; 8] = [
    [150, 52, 81],
    [222, 63, 53],
    [233, 168, 59],
    [40, 115, 92],
    [54, 100, 164],
    [117, 78, 137],
    [42, 37, 42],
    [255, 255, 255],
];
#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Sample {
    pub x: i32,
    pub y: i32,
}
#[derive(Serialize, Deserialize, PartialEq, Clone, Copy)]
pub struct Sizing {
    pub mesh: Sample,
    pub loom: Sample,
    pub target: i32,
    pub clasp: i32,
}

impl Default for Sizing {
    fn default() -> Self {
        Self {
            mesh: Sample { x: 120, y: 90 },
            loom: Sample { x: 15, y: 20 },
            target: 3600,
            clasp: 200,
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct Project {
    version: u32,
    grid: Grid,
    beads: Vec<(Point, usize)>,
    sizing: Sizing,
    curved: bool,
}
impl Project {
    pub fn capture(editor: &Editor, sizing: &Sizing, curved: bool) -> Self {
        Self {
            version: 1,
            grid: editor.grid().clone(),
            beads: editor.colors().iter().map(|(&p, &c)| (p, c)).collect(),
            sizing: *sizing,
            curved,
        }
    }
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }
    fn open(self) -> io::Result<(Editor, Sizing, bool)> {
        let invalid = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Пошкоджена схема або невідома версія файлу",
            )
        };
        let s = self.sizing;
        if self.version != 1
            || !(0..=100000).contains(&s.clasp)
            || [s.target, s.mesh.x, s.mesh.y, s.loom.x, s.loom.y]
                .into_iter()
                .any(|n| !(1..=100000).contains(&n))
        {
            return Err(invalid());
        }
        let points = self.grid.points();
        if points.is_empty() {
            return Err(invalid());
        }
        let mut colors = BTreeMap::new();
        for (p, c) in self.beads {
            if c >= PALETTE.len() || !points.contains(&p) || colors.insert(p, c).is_some() {
                return Err(invalid());
            }
        }
        Ok((
            Editor::from_drawing(self.grid, points, colors),
            s,
            self.curved,
        ))
    }
}
pub fn load(path: &Path) -> io::Result<(Editor, Sizing, bool)> {
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Завеликий файл"));
    }
    serde_json::from_slice::<Project>(&bytes)?.open()
}
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn previous_windows_project_round_trip() -> io::Result<()> {
        let (editor, sizing, arc) = load(Path::new("tests/fixtures/windows-0.1.0.biser"))?;
        assert_eq!(editor.points().len(), 373);
        assert_eq!(editor.colors().len(), 312);
        let bytes = Project::capture(&editor, &sizing, arc).encode()?;
        let (loaded, _, _) = serde_json::from_slice::<Project>(&bytes)?.open()?;
        assert_eq!(loaded.colors(), editor.colors());
        Ok(())
    }
    #[test]
    fn round_trip_and_replace() -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let path = folder.path().join("Моя силянка.biser");
        let mut e = Editor::demo();
        let s = Sizing {
            target: 4110,
            ..Sizing::default()
        };
        let mut p = Project::capture(&e, &s, true);
        write_atomic(&path, &p.encode()?)?;
        let (loaded, measure, arc) = load(&path)?;
        assert_eq!(loaded.colors(), e.colors());
        assert!(measure == s && arc);
        e.draft = Grid::Loom(6, 1);
        e.create();
        e.stroke([(3, 0)], Some(4), None);
        p = Project::capture(&e, &s, false);
        write_atomic(&path, &p.encode()?)?;
        let (loaded, _, arc) = load(&path)?;
        assert_eq!(loaded.colors(), e.colors());
        assert!(!arc);
        assert!(write_atomic(folder.path(), b"bad").is_err());
        assert!(load(&path).is_ok());
        Ok(())
    }
    #[test]
    fn invalid_projects_are_rejected() {
        let project = || Project::capture(&Editor::demo(), &Sizing::default(), false);
        let mut p = project();
        p.version = 2;
        assert!(p.open().is_err());
        let mut p = project();
        p.beads.push(((0, 3), 1));
        assert!(p.open().is_err());
        let mut p = project();
        p.beads.push(((-1, 2), 3));
        assert!(p.open().is_err());
        let mut p = project();
        p.beads = vec![((0, 3), 8)];
        assert!(p.open().is_err());
        let mut p = project();
        p.sizing.mesh.x = 0;
        assert!(p.open().is_err());
    }
}
