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
pub const PALETTE: [[u8; 3]; 24] = [
    [150, 52, 81],
    [222, 63, 53],
    [233, 168, 59],
    [40, 115, 92],
    [54, 100, 164],
    [117, 78, 137],
    [42, 37, 42],
    [255, 255, 255],
    [247, 203, 207],
    [235, 114, 155],
    [184, 35, 108],
    [106, 17, 42],
    [251, 239, 202],
    [242, 133, 39],
    [163, 89, 44],
    [93, 59, 50],
    [161, 207, 93],
    [46, 154, 102],
    [58, 182, 182],
    [21, 73, 75],
    [163, 211, 245],
    [61, 145, 223],
    [28, 44, 105],
    [182, 151, 210],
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    strands: Vec<(i32, u16)>,
    grid: Grid,
    beads: Vec<(Point, usize)>,
    sizing: Sizing,
    curved: bool,
}
impl Project {
    pub fn capture(editor: &Editor, sizing: &Sizing, curved: bool) -> Self {
        Self {
            version: if !editor.grid().needs_v2()
                && editor.strands().is_empty()
                && editor.colors().values().all(|&i| i < 8)
            {
                1
            } else {
                2
            },
            strands: editor.strands().iter().map(|(&x, &n)| (x, n)).collect(),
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
        if !(1..=2).contains(&self.version)
            || (self.version == 1 && (!self.strands.is_empty() || self.grid.needs_v2()))
            || !(0..=100000).contains(&s.clasp)
            || [s.target, s.mesh.x, s.mesh.y, s.loom.x, s.loom.y]
                .into_iter()
                .any(|n| !(1..=100000).contains(&n))
        {
            return Err(invalid());
        }
        let mut points = self.grid.points();
        let mut strands = BTreeMap::new();
        for (x, count) in self.strands {
            if !matches!(self.grid, Grid::Tiers(..)) || strands.insert(x, count).is_some() {
                return Err(invalid());
            }
        }
        if !crate::pattern::attach(&mut points, &strands) {
            return Err(invalid());
        }
        if points.is_empty() {
            return Err(invalid());
        }
        let mut colors = BTreeMap::new();
        for (p, c) in self.beads {
            if (self.version == 1 && c >= 8)
                || c >= PALETTE.len()
                || !points.contains(&p)
                || colors.insert(p, c).is_some()
            {
                return Err(invalid());
            }
        }
        Ok((
            Editor::from_drawing(self.grid, points, colors, strands),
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
    fn new_features_only_require_v2_when_used() -> io::Result<()> {
        let mut e = Editor::demo();
        assert_eq!(Project::capture(&e, &Sizing::default(), false).version, 1);
        assert!(e.add_strand((crate::pattern::HALF, 24), 3, 23));
        let p = Project::capture(&e, &Sizing::default(), true);
        assert_eq!(p.version, 2);
        let (loaded, _, _) = serde_json::from_slice::<Project>(&p.encode()?)?.open()?;
        assert_eq!(loaded.points(), e.points());
        assert_eq!(loaded.colors(), e.colors());
        let mut invalid = p;
        invalid.strands = vec![(-1, 4)];
        assert!(invalid.open().is_err());
        Ok(())
    }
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
        p.version = 3;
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
