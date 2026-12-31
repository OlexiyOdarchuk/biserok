use crate::palette::{PALETTE, Palette};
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
    palette: Palette,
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
            version: 3,
            palette: editor.palette().clone(),
            strands: editor.strands().iter().map(|(&x, &n)| (x, n)).collect(),
            grid: editor.grid().clone(),
            beads: editor.colors().iter().map(|(&p, &c)| (p, c)).collect(),
            sizing: *sizing,
            curved,
        }
    }
    pub fn selection(editor: &Editor, motif: &crate::motif::Motif) -> io::Result<Self> {
        let mut project = Self::capture(editor, &Sizing::default(), false);
        project
            .beads
            .retain(|(p, c)| motif.source().get(p) == Some(c));
        if project.beads.is_empty() || project.beads.len() != motif.source().len() {
            return Err(io::Error::other("Виділіть мотив ще раз"));
        }
        Ok(project)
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
        if self.version != 3
            || self.palette.0.iter().any(|s| !s.valid())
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
            if c >= PALETTE.len() || !points.contains(&p) || colors.insert(p, c).is_some() {
                return Err(invalid());
            }
        }
        Ok((
            Editor::from_drawing(self.grid, points, colors, strands, self.palette),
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
    #[derive(Deserialize)]
    struct Header {
        version: u32,
    }
    let header: Header = serde_json::from_slice(&bytes)?;
    if header.version != 3 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "Формат .biser v{} не підтримується. Відкрийте схему у форматі v3.",
                header.version
            ),
        ));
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
    fn different_tier_widths_keep_their_origin_after_saving() -> io::Result<()> {
        use crate::pattern::{HALF, Tier};
        let mut e = Editor::demo();
        e.draft = Grid::Tiers(
            3,
            vec![
                Tier::new(7, 0),
                Tier {
                    pairs: 1,
                    ..Tier::new(9, 2)
                },
                Tier {
                    pairs: -1,
                    ..Tier::new(5, 1)
                },
            ],
        );
        e.create();
        assert!(e.add_strand((5 * HALF, 23), 2, 9));
        e.mirror = true;
        e.stroke([(HALF, 9)], Some(8), None);
        assert_eq!(e.colors().get(&(9 * HALF, 9)), Some(&8));
        let data = Project::capture(&e, &Sizing::default(), true).encode()?;
        let (loaded, _, arc) = serde_json::from_slice::<Project>(&data)?.open()?;
        assert!(arc && loaded.grid() == e.grid());
        assert_eq!(loaded.points(), e.points());
        assert_eq!(loaded.colors(), e.colors());
        assert_eq!(loaded.strands(), e.strands());
        Ok(())
    }
    #[test]
    fn custom_palette_round_trips_and_undo_restores_defaults() -> io::Result<()> {
        let mut e = Editor::demo();
        let custom = crate::palette::Swatch {
            rgb: [0, 128, 255],
            code: "Ч-073".into(),
        };
        assert!(e.set_swatch(0, custom.clone()));
        assert!(!e.set_swatch(0, custom.clone()));
        assert!(!e.set_swatch(24, custom.clone()));
        let p = Project::capture(&e, &Sizing::default(), false);
        assert_eq!(p.version, 3);
        let (mut loaded, _, _) = serde_json::from_slice::<Project>(&p.encode()?)?.open()?;
        assert_eq!(loaded.palette().0.first(), Some(&custom));
        loaded.undo();
        assert_eq!(loaded.revision, 0);
        e.undo();
        assert_eq!(Project::capture(&e, &Sizing::default(), false).version, 3);
        e.redo();
        assert_eq!(e.palette().0.first(), Some(&custom));
        let mut invalid = p;
        invalid.version = 2;
        assert!(invalid.open().is_err());
        Ok(())
    }
    #[test]
    fn replace_all_is_one_undo_step() {
        let mut e = Editor::demo();
        let original = e.colors().clone();
        assert!(!e.replace_color(0, 24));
        assert!(!e.replace_color(0, 0));
        assert!(e.replace_color(0, 23));
        assert!(e.colors().values().all(|&i| i != 0));
        assert_eq!(e.colors().len(), original.len());
        e.undo();
        assert_eq!(e.colors(), &original);
    }
    #[test]
    fn strands_round_trip() -> io::Result<()> {
        let mut e = Editor::demo();
        assert_eq!(Project::capture(&e, &Sizing::default(), false).version, 3);
        assert!(e.add_strand((crate::pattern::HALF, 24), 3, 23));
        let p = Project::capture(&e, &Sizing::default(), true);
        assert_eq!(p.version, 3);
        let (loaded, _, _) = serde_json::from_slice::<Project>(&p.encode()?)?.open()?;
        assert_eq!(loaded.points(), e.points());
        assert_eq!(loaded.colors(), e.colors());
        let mut invalid = p;
        invalid.strands = vec![(-1, 4)];
        assert!(invalid.open().is_err());
        Ok(())
    }
    #[test]
    fn reject_other_formats_without_touching_file() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("draft.biser");
        for version in [1, 2, 4] {
            let bytes = format!(r#"{{"version":{version}}}"#);
            write_atomic(&path, bytes.as_bytes())?;
            assert!(load(&path).is_err_and(|e| e.kind() == io::ErrorKind::Unsupported));
            assert_eq!(std::fs::read_to_string(&path)?, bytes);
        }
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
        p.version = 4;
        assert!(p.open().is_err());
        let mut p = project();
        p.beads.push(((0, 3), 1));
        assert!(p.open().is_err());
        let mut p = project();
        p.beads.push(((-1, 2), 3));
        assert!(p.open().is_err());
        let mut p = project();
        p.beads = vec![((0, 3), 24)];
        assert!(p.open().is_err());
        let mut p = project();
        p.sizing.mesh.x = 0;
        assert!(p.open().is_err());
    }
}
