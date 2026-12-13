//! Self-contained editable Relay recipes, with no external file references.
use crate::{
    audio::read_bounded,
    project::{save_snapshot_bytes, Project},
    relay::{join, Phrase, Relay, Transition},
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

const FORMAT: &str = "mosaic-relay-1";
const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sketch {
    format: String,
    project: Project,
    first: Phrase,
    second: Phrase,
    transition: Transition,
}

impl Sketch {
    pub fn new(
        project: Project,
        first: Phrase,
        second: Phrase,
        transition: Transition,
    ) -> Result<Self> {
        let value = Self {
            format: FORMAT.into(),
            project,
            first,
            second,
            transition,
        };
        value.resolve()?;
        Ok(value)
    }

    pub fn resolve(&self) -> Result<Relay> {
        ensure!(
            self.format == FORMAT,
            "unsupported Mosaic Relay sketch format"
        );
        self.project.validate()?;
        join(
            &self.project.score,
            self.first,
            self.second,
            self.transition,
        )
    }

    pub fn into_parts(self) -> (Project, Phrase, Phrase, Transition) {
        (self.project, self.first, self.second, self.transition)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let bytes = read_bounded(path, MAX_BYTES)?;
        let sketch: Self =
            serde_json::from_slice(&bytes).context("invalid Mosaic Relay sketch JSON")?;
        sketch.resolve()?;
        Ok(sketch)
    }

    pub fn save_new(&self, out: &Path) -> Result<()> {
        self.resolve()?;
        let bytes = serde_json::to_vec_pretty(self)?;
        ensure!(bytes.len() as u64 <= MAX_BYTES, "sketch exceeds 1 MiB");
        save_snapshot_bytes(out, &bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::parse_score;
    use std::{
        fs,
        sync::atomic::{AtomicUsize, Ordering},
    };
    static ID: AtomicUsize = AtomicUsize::new(0);

    #[test]
    fn self_contained_and_atomic_sketch_roundtrip() {
        let root = std::env::temp_dir().join(format!(
            "motif-sketch-test-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let path = root.join("fresh.relay.json");
        let damaged = root.join("damaged.json");
        let original = parse_score(include_bytes!(
            "../examples/scores/mosaic-amethyst-return.json"
        ))
        .unwrap();
        let a = Phrase::parse("5-6:build").unwrap();
        let b = Phrase::parse("1-2:swell").unwrap();
        let project = Project::new("Amethyst Study".into(), 2, 81, original.clone()).unwrap();
        let sketch = Sketch::new(project, a, b, Transition::Breath).unwrap();
        let expected = sketch.resolve().unwrap();
        sketch.save_new(&path).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(sketch.save_new(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let reopened = Sketch::open(&path).unwrap();
        assert_eq!(reopened.resolve().unwrap().score, expected.score);
        let (project, first, second, transition) = reopened.into_parts();
        assert_eq!((first, second, transition), (a, b, Transition::Breath));
        assert_eq!(project.score, original);
        assert_eq!((project.selected_track, project.groove_seed), (2, 81));
        let mut broken: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        broken["second"]["first"] = 0.into();
        fs::write(&damaged, serde_json::to_vec(&broken).unwrap()).unwrap();
        assert!(Sketch::open(&damaged).is_err());
        broken["format"] = "unknown".into();
        fs::write(&damaged, serde_json::to_vec(&broken).unwrap()).unwrap();
        assert!(Sketch::open(&damaged).is_err());
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_file(path).unwrap();
        fs::remove_file(damaged).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
