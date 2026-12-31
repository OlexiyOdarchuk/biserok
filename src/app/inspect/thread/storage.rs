use crate::{editor::Editor, route::Route};
use std::{
    fs,
    io::{self, Read},
    path::Path,
};

const LIMIT: u64 = 8 * 1024 * 1024;

pub(super) fn save(path: &Path, route: &Route) -> io::Result<()> {
    if route.steps.is_empty() || !route.proposal.is_empty() {
        return Err(io::Error::other("Збережіть завершений перехід"));
    }
    let bytes = serde_json::to_vec(&(route.segments(), route.current().map(|(i, _, _)| i)))?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::other("Завеликий маршрут"));
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    crate::project::write_atomic(path, &bytes)
}

pub(super) fn load(path: &Path, e: &Editor) -> io::Result<Option<Route>> {
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err),
    };
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::other("Завеликий маршрут"));
    }
    let (segments, cursor): (_, Option<usize>) = serde_json::from_slice(&bytes)?;
    let mut route = Route::restore(e, segments)
        .ok_or_else(|| io::Error::other("Маршрут не відповідає схемі"))?;
    if let Some(i) = cursor {
        if i >= route.steps.len() {
            return Err(io::Error::other("Невідомий крок маршруту"));
        }
        route.seek(i);
    }
    Ok(Some(route))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::guide::bookmarks::Bookmarks, pattern::Grid};

    fn sample() -> Editor {
        let mut e = Editor::demo();
        e.draft = Grid::Free(5, 1);
        e.create();
        e.stroke([(0, 0), (1, 0), (2, 0), (4, 0)], Some(0), None);
        e.finish_stroke();
        e
    }

    #[test]
    fn restart_preserves_confirmed_segments_and_scopes_them_to_one_saved_drawing() -> io::Result<()>
    {
        let dir = tempfile::tempdir()?;
        let mut b = Bookmarks::open(dir.path().join("bookmarks.json"))?;
        let file = dir.path().join("Ружа.biser");
        assert!(b.route_path().is_none());
        b.bind(&file, b"first");
        let path = b
            .route_path()
            .ok_or_else(|| io::Error::other("missing path"))?;
        assert!(!path.to_string_lossy().contains("Ружа"));
        let e = sample();
        let mut r = Route::new(&e);
        r.pick(&e, (0, 0));
        r.pick(&e, (2, 0));
        r.accept();
        r.pick(&e, (1, 0));
        r.seek(2);
        save(&path, &r)?;
        r.edit();
        r.pick(&e, (2, 0));
        r.pick(&e, (0, 0));
        assert!(save(&path, &r).is_err());
        let mut restored = load(&path, &e)?.ok_or_else(|| io::Error::other("missing route"))?;
        assert_eq!(restored.steps, [(0, 0), (1, 0), (2, 0), (1, 0)]);
        assert_eq!(restored.repeats(), 1);
        assert_eq!(restored.current(), Some((2, (2, 0), 1)));
        restored.edit();
        restored.undo();
        restored.undo();
        assert_eq!(restored.steps, [(0, 0)]);
        b.bind(&file, b"second");
        assert_ne!(b.route_path().as_ref(), Some(&path));
        b.bind(&dir.path().join("other.biser"), b"first");
        assert_ne!(b.route_path().as_ref(), Some(&path));
        b.unbind();
        assert!(b.route_path().is_none());
        Ok(())
    }

    #[test]
    fn corrupt_or_unpainted_steps_do_not_yield_a_partial_walk() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("route.json");
        let e = sample();
        assert!(load(&path, &e)?.is_none());
        for data in [
            "{",
            "[]",
            "[[]]",
            "[[[0,0],[2,0]]]",
            "[[[0,0]],[[1,0],[2,0],[3,0]]]",
            "[[[1,0]],[[1,0]]]",
            "[[[0,0]],[[2147483647,0]]]",
        ] {
            fs::write(&path, format!("[{data},null]"))?;
            assert!(load(&path, &e).is_err(), "{data}");
        }
        fs::write(&path, "[[[[0,0]]],1]")?;
        assert!(load(&path, &e).is_err());
        fs::File::create(&path)?.set_len(LIMIT + 1)?;
        assert!(load(&path, &e).is_err());
        Ok(())
    }
}
