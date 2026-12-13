//! Portable, versioned local project snapshots. No implicit writes.
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::{
    audio::{read_bounded, RATE},
    score::Score,
};

const MAX_BYTES: u64 = 768 * 1024;
const FORMAT: &str = "euphonia-project";
static NONCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    format: String,
    version: u8,
    pub title: String,
    pub selected_track: usize,
    pub groove_seed: u64,
    pub score: Score,
}

impl Project {
    pub fn new(
        title: String,
        selected_track: usize,
        groove_seed: u64,
        score: Score,
    ) -> Result<Self> {
        let project = Self {
            format: FORMAT.into(),
            version: 1,
            title,
            selected_track,
            groove_seed,
            score,
        };
        project.validate()?;
        Ok(project)
    }

    pub(crate) fn validate(&self) -> Result<()> {
        ensure!(
            self.format == FORMAT && self.version == 1,
            "unsupported Euphonia project format or version"
        );
        ensure!(
            !self.title.trim().is_empty()
                && self.title.len() <= 160
                && !self.title.chars().any(char::is_control),
            "project title must be 1–160 bytes without control characters"
        );
        self.score.render_constraints(RATE)?;
        ensure!(
            self.selected_track < self.score.tracks.len(),
            "project selection is outside the score"
        );
        Ok(())
    }

    pub fn open(path: &Path) -> Result<Self> {
        let bytes = read_bounded(path, MAX_BYTES)?;
        let project: Self =
            serde_json::from_slice(&bytes).context("invalid Euphonia project JSON")?;
        project.validate()?;
        Ok(project)
    }

    /// Flush a staging file then publish a new hard link. This neither
    /// overwrites an existing snapshot nor exposes an incomplete target file.
    pub fn save_new(&self, target: &Path) -> Result<()> {
        self.validate()?;
        ensure!(target.file_name().is_some(), "enter a project filename");
        let bytes = serde_json::to_vec_pretty(self)?;
        ensure!(
            bytes.len() as u64 <= MAX_BYTES,
            "project exceeds the size limit"
        );
        save_snapshot_bytes(target, &bytes)
    }
}

pub(crate) fn save_snapshot_bytes(target: &Path, bytes: &[u8]) -> Result<()> {
    ensure!(target.file_name().is_some(), "enter a snapshot filename");
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut attempts = 0;
    let stage = loop {
        let name = format!(
            ".euphonia-stage-{}-{}",
            std::process::id(),
            NONCE.fetch_add(1, Ordering::Relaxed)
        );
        let dir = parent.join(name);
        match fs::create_dir(&dir) {
            Ok(()) => break dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempts < 31 => {
                attempts += 1
            }
            Err(e) => return Err(e).context("prepare a project snapshot beside the destination"),
        }
    };
    let data = stage.join("snapshot.json");
    let result = (|| -> Result<()> {
        let mut tmp = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&data)?;
        tmp.write_all(bytes)?;
        tmp.sync_all()?;
        drop(tmp);
        fs::hard_link(&data, target).with_context(|| {
                format!("publish {} without overwriting; choose a new filename on a filesystem supporting hard links", target.display())
            })?;
        Ok(())
    })();
    // An interruption may leave only a hidden staging copy. No recursive removal.
    let _ = fs::remove_file(&data);
    let _ = fs::remove_dir(&stage);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            for name in ["arc.euphonia.json", "invalid.json"] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }
    fn scratch() -> Scratch {
        let path = std::env::temp_dir().join(format!(
            "motif-project-{}-{}",
            std::process::id(),
            NONCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Scratch(path)
    }
    fn afterglow() -> Project {
        let score =
            crate::audio::parse_score(include_bytes!("../examples/scores/afterglow.json")).unwrap();
        Project::new("An amber reprise".into(), 2, 7311, score).unwrap()
    }

    #[test]
    fn restores_title_score_selection_seed_and_does_not_overwrite() {
        let tmp = scratch();
        let path = tmp.0.join("arc.euphonia.json");
        let project = afterglow();
        project.save_new(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let mut restored = Project::open(&path).unwrap();
        assert_eq!(restored.title, project.title);
        assert_eq!(restored.selected_track, 2);
        assert_eq!(restored.groove_seed, 7311);
        assert_eq!(
            serde_json::to_vec(&restored.score).unwrap(),
            serde_json::to_vec(&project.score).unwrap()
        );
        restored.title = "Do not replace".into();
        assert!(restored.save_new(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 1);
    }

    #[test]
    fn concurrent_saves_publish_one_whole_snapshot() {
        let tmp = scratch();
        let path = tmp.0.join("arc.euphonia.json");
        let first = afterglow();
        let mut second = first.clone();
        second.title = "Afterglow alternate".into();
        let (one, two) = std::thread::scope(|scope| {
            let a = scope.spawn(|| first.save_new(&path).is_ok());
            let b = scope.spawn(|| second.save_new(&path).is_ok());
            (a.join().unwrap(), b.join().unwrap())
        });
        assert_ne!(one, two);
        assert_eq!(
            Project::open(&path).unwrap().title,
            if one { first.title } else { second.title },
        );
        assert_eq!(fs::read_dir(&tmp.0).unwrap().count(), 1);
    }

    #[test]
    fn rejects_corrupt_unknown_and_inconsistent_project_data() {
        let tmp = scratch();
        let path = tmp.0.join("invalid.json");
        let mut data = serde_json::to_value(afterglow()).unwrap();
        for (key, invalid) in [
            ("version", serde_json::json!(2)),
            ("selected_track", serde_json::json!(140)),
            ("title", serde_json::json!("\n")),
        ] {
            let old = data[key].clone();
            data[key] = invalid;
            fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
            assert!(Project::open(&path).is_err());
            data[key] = old;
        }
        fs::write(&path, b"{").unwrap();
        assert!(Project::open(&path).is_err());
    }
}
