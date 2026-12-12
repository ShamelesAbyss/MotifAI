//! An offline audition study. Measurements describe audio, not musical merit.
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{ensure, Result};
use serde::Serialize;

use crate::{
    audio::{wav_stereo, RATE},
    score::Score,
    spectral::observe,
};

pub const VARIANTS: usize = 3;
const TARGET_PEAK: f64 = 0.707945784; // −3 dBFS, an advisory target only.

#[derive(Debug, Serialize)]
pub struct Take {
    pub seed: Option<u64>,
    pub notes_varied: usize,
    pub strongest_bin_hz: Option<f64>,
    pub centroid_hz: Option<f64>,
    pub peak_dbfs: Option<f64>,
    pub rms_dbfs: Option<f64>,
    pub crest_db: Option<f64>,
    pub clipped_samples: u64,
    pub over_range_samples: u64,
    pub headroom_advice: Option<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Study {
    pub track: String,
    pub takes: Vec<Take>,
    pub ranking: &'static str,
}

fn dbfs(amplitude: f64) -> Option<f64> {
    (amplitude > 0.0).then(|| 20.0 * amplitude.log10())
}

fn measure(score: &Score, seed: Option<u64>, notes_varied: usize) -> Result<Take> {
    let rendered = score.render(RATE, None)?;
    let observation = observe(&wav_stereo(rendered.pcm))?;
    let level = observation.level;
    let peak = level.channels.iter().map(|c| c.peak).fold(0.0, f64::max);
    let rms = (level.channels.iter().map(|c| c.rms * c.rms).sum::<f64>()
        / level.channels.len() as f64)
        .sqrt();
    let clipped_samples = level.channels.iter().map(|c| c.clipped_samples).sum();
    let headroom_advice = if rendered.over_range_samples > 0 {
        Some("The mix exceeded full scale before WAV encoding. Lower track gains and render again.")
    } else if peak > TARGET_PEAK {
        Some("The mix peaks above the −3 dBFS review target. Consider more headroom before adding effects.")
    } else {
        None
    };
    Ok(Take {
        seed,
        notes_varied,
        strongest_bin_hz: observation.strongest_bin_hz,
        centroid_hz: observation.centroid_hz,
        peak_dbfs: dbfs(peak),
        rms_dbfs: dbfs(rms),
        crest_db: (rms > 0.0).then(|| 20.0 * (peak / rms).log10()),
        clipped_samples,
        over_range_samples: rendered.over_range_samples,
        headroom_advice,
    })
}

/// Study the source and three reproducible variants. Never changes the source.
pub fn compare(score: &Score, track: &str, seed: u64, stop: &AtomicBool) -> Result<Study> {
    ensure!(
        score.tracks.iter().any(|t| t.name == track),
        "unknown track {track:?}"
    );
    ensure!(!stop.load(Ordering::Relaxed), "comparison cancelled");
    let mut takes = Vec::with_capacity(VARIANTS + 1);
    takes.push(measure(score, None, 0)?);
    for offset in 0..VARIANTS as u64 {
        ensure!(!stop.load(Ordering::Relaxed), "comparison cancelled");
        let seed = seed.wrapping_add(offset);
        let mut take = score.clone();
        let changed = take.vary_track(track, seed, RATE)?;
        takes.push(measure(&take, Some(seed), changed)?);
    }
    ensure!(!stop.load(Ordering::Relaxed), "comparison cancelled");
    Ok(Study {
        track: track.to_owned(),
        takes,
        ranking: "Not ranked. Compare the measurements, then decide what sounds best.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::parse_score;

    fn source() -> Score {
        parse_score(
            br#"{"version":1,"bpm":120,"length_ticks":1920,"tracks":[
          {"name":"lead","instrument":"sine","gain":25,"pan":0,"notes":[
            {"tick":240,"length":480,"midi":69,"velocity":110}]}
        ]}"#,
        )
        .unwrap()
    }

    #[test]
    fn measured_baseline_and_variants_are_repeatable_without_source_changes() {
        let score = source();
        let before = serde_json::to_vec(&score).unwrap();
        let stop = AtomicBool::new(false);
        let a = compare(&score, "lead", u64::MAX, &stop).unwrap();
        let b = compare(&score, "lead", u64::MAX, &stop).unwrap();
        assert_eq!(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap()
        );
        assert_eq!(before, serde_json::to_vec(&score).unwrap());
        assert_eq!(
            a.takes.iter().map(|t| t.seed).collect::<Vec<_>>(),
            vec![None, Some(u64::MAX), Some(0), Some(1)]
        );
        assert!(a
            .takes
            .iter()
            .all(|t| t.peak_dbfs.unwrap() < -3.0 && t.headroom_advice.is_none()));
    }

    #[test]
    fn cancellation_and_unknown_tracks_fail_without_rendering() {
        assert!(compare(&source(), "lead", 7, &AtomicBool::new(true))
            .unwrap_err()
            .to_string()
            .contains("cancelled"));
        assert!(compare(&source(), "nope", 7, &AtomicBool::new(false)).is_err());
    }
}
