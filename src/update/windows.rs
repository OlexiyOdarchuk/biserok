use super::{candidate, verified};
use crate::app::UpdateEvent;
use std::{
    env, fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

const KEY: &[u8; 32] = include_bytes!("../../packaging/windows/release.pub");
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const BASE: &str = "https://github.com/OlexiyOdarchuk/biserok/releases";
const MAX: u64 = 128 * 1024 * 1024;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn cache() -> Option<PathBuf> {
    Some(
        PathBuf::from(env::var_os("LOCALAPPDATA")?)
            .join("BiserOK")
            .join("versions"),
    )
}

fn trusted(dir: &Path, version: &str) -> Result<bool> {
    let mut bytes = Vec::new();
    fs::File::open(dir.join("BiserOK.exe"))?
        .take(MAX + 1)
        .read_to_end(&mut bytes)?;
    let mut sig = Vec::new();
    fs::File::open(dir.join("BiserOK.sig"))?
        .take(65)
        .read_to_end(&mut sig)?;
    Ok(bytes.len() as u64 <= MAX && verified(KEY, version, &bytes, &sig))
}

// Always keep the portable executable as the offline fallback.
pub fn launch_cached() -> bool {
    let Some(root) = cache() else { return false };
    let Ok(entries) = fs::read_dir(root) else {
        return false;
    };
    let mut versions: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let version = candidate(entry.file_name().to_str()?, CURRENT)?;
            Some((version, entry.path()))
        })
        .collect();
    versions.sort_unstable();
    for (version, path) in versions.into_iter().rev() {
        if matches!(trusted(&path, &version.to_string()), Ok(true))
            && Command::new(path.join("BiserOK.exe")).spawn().is_ok()
        {
            return true;
        }
    }
    false
}

fn fetch(agent: &ureq::Agent, url: String, limit: u64) -> Result<Vec<u8>> {
    let mut response = agent.get(url).call()?;
    Ok(response
        .body_mut()
        .with_config()
        .limit(limit)
        .read_to_vec()?)
}

fn check(report: impl Fn(UpdateEvent)) -> Result<Option<String>> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .build()
        .into();
    let raw = fetch(
        &agent,
        format!("{BASE}/latest/download/BiserOK.version"),
        128,
    )?;
    let Some(next) = candidate(std::str::from_utf8(&raw)?.trim(), CURRENT) else {
        return Ok(None);
    };
    let version = next.to_string();
    let url = format!("{BASE}/download/v{version}");
    report(UpdateEvent::Progress {
        version: version.clone(),
        bytes: 0,
        total: None,
    });
    let sig = fetch(&agent, format!("{url}/BiserOK.sig"), 64)?;
    let mut response = agent.get(format!("{url}/BiserOK.exe")).call()?;
    let total = response.body().content_length();
    let exe = super::read_package(response.body_mut().as_reader(), MAX, total, |bytes| {
        report(UpdateEvent::Progress {
            version: version.clone(),
            bytes,
            total,
        });
    })?;
    report(UpdateEvent::Verifying(version.clone()));
    if !verified(KEY, &version, &exe, &sig) {
        return Err("untrusted package".into());
    }
    let root = cache().ok_or("missing LOCALAPPDATA")?;
    fs::create_dir_all(&root)?;
    let dest = root.join(&version);
    let stage = tempfile::tempdir_in(&root)?;
    fs::write(stage.path().join("BiserOK.sig"), sig)?;
    fs::write(stage.path().join("BiserOK.exe"), exe)?;
    if let Err(error) = fs::rename(stage.path(), &dest)
        && !matches!(trusted(&dest, &version), Ok(true))
    {
        return Err(error.into());
    }
    Ok(Some(version))
}

pub fn start(ctx: eframe::egui::Context) -> crate::app::UpdateWorker {
    let (tx, rx) = std::sync::mpsc::channel();
    let _worker = std::thread::Builder::new()
        .name("updates".into())
        .spawn(move || {
            let report = |event| {
                if tx.send(event).is_ok() {
                    ctx.request_repaint();
                }
            };
            let status = check(report).map_err(|error| error.to_string());
            report(UpdateEvent::Finished(status));
        });
    rx
}
