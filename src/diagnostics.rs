//! A bounded, local event log. Do not pass filenames or document contents.
use std::{
    collections::VecDeque,
    fs,
    io::{self, Read, Write},
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

const LIMIT: usize = 200;
static LOG: OnceLock<Mutex<Journal>> = OnceLock::new();

#[derive(Default)]
struct Journal {
    path: Option<PathBuf>,
    lines: VecDeque<String>,
    failed: bool,
}
fn stamp() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
impl Journal {
    fn open(path: PathBuf) -> Self {
        let mut log = Self {
            path: Some(path.clone()),
            ..Self::default()
        };
        match fs::File::open(path) {
            Ok(mut f) => {
                let mut bytes = Vec::new();
                if Read::by_ref(&mut f)
                    .take(65536)
                    .read_to_end(&mut bytes)
                    .is_ok()
                {
                    for line in String::from_utf8_lossy(&bytes).lines().rev().take(LIMIT) {
                        log.lines.push_front(line.chars().take(240).collect());
                    }
                } else {
                    log.failed = true;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => log.failed = true,
        }
        log
    }
    fn record(&mut self, msg: &str) {
        self.lines.push_back(format!("{}  {}", stamp(), msg));
        if self.lines.len() > LIMIT {
            self.lines.pop_front();
        }
        if let Some(path) = &self.path {
            let result = if fs::metadata(path).is_ok_and(|m| m.len() > 48 * 1024) {
                fs::write(path, self.body())
            } else {
                fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .and_then(|mut f| writeln!(f, "{}  {}", stamp(), msg))
            };
            self.failed = result.is_err();
        }
    }
    fn body(&self) -> String {
        self.lines
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join("\n")
            + "\n"
    }
    fn text(&self) -> String {
        format!(
            "БісерОК {} · {} {} · Unix UTC{}\n{}",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            if self.failed || self.path.is_none() {
                " · лише пам’ять"
            } else {
                ""
            },
            self.body()
        )
    }
    fn clear(&mut self) -> io::Result<()> {
        if let Some(path) = &self.path {
            fs::write(path, [])?;
        }
        self.lines.clear();
        Ok(())
    }
}
pub fn folder() -> Option<PathBuf> {
    let d = directories::ProjectDirs::from("", "BiserOK", "BiserOK")?;
    fs::create_dir_all(d.data_local_dir()).ok()?;
    Some(d.data_local_dir().to_owned())
}
pub fn start() {
    let journal = folder()
        .map(|dir| Journal::open(dir.join("events.log")))
        .unwrap_or_default();
    if LOG.set(Mutex::new(journal)).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(mut log) = LOG.get().and_then(|l| l.try_lock().ok()) {
            let location = info
                .location()
                .map(|l| {
                    let file = l.file().rsplit(['/', '\\']).next().unwrap_or_default();
                    format!("{}:{}", file, l.line())
                })
                .unwrap_or_default();
            log.record(&format!("Аварійне завершення {location}"));
        }
        previous(info);
    }));
    record(concat!("Запуск ", env!("CARGO_PKG_VERSION")));
}
pub fn record(event: &'static str) {
    if let Some(mut log) = LOG.get().and_then(|l| l.lock().ok()) {
        log.record(event);
    }
}
pub fn error(kind: io::ErrorKind) {
    if let Some(mut log) = LOG.get().and_then(|l| l.lock().ok()) {
        log.record(&format!("Помилка {kind:?}"));
    }
}
pub fn text() -> String {
    LOG.get()
        .and_then(|l| l.lock().ok())
        .map(|l| l.text())
        .unwrap_or_default()
}
pub fn clear() -> io::Result<()> {
    if let Some(mut log) = LOG.get().and_then(|l| l.lock().ok()) {
        log.clear()?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_keeps_recent_events_and_discard_works() -> std::io::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("diagnostics.log");
        let mut trace = Journal::open(file.clone());
        for _ in 0..300 {
            trace.record("edit");
        }
        trace.record("save");
        let mut restored = Journal::open(file.clone());
        assert!(restored.text().contains("save"));
        assert!(restored.text().lines().count() <= 201);
        restored.clear()?;
        assert!(!Journal::open(file).text().contains("save"));
        Ok(())
    }
}
