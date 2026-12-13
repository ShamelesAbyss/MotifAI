//! Non-destructive, score-domain excerpts. Does not lose the source or run code.
use crate::{audio::RATE, score::Score};
use anyhow::{ensure, Result};

pub const TICKS_PER_BAR: u32 = 3840;

/// A velocity contour baked into a copy, not a waveform fade. All curves
/// stay at or below the original velocities to preserve mix headroom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dynamics {
    #[default]
    Original,
    Build,
    Recede,
    Swell,
}

impl Dynamics {
    pub const ALL: [Self; 4] = [Self::Original, Self::Build, Self::Recede, Self::Swell];

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Build => "build",
            Self::Recede => "recede",
            Self::Swell => "swell",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|d| d.label() == value)
            .ok_or_else(|| anyhow::anyhow!("choose original, build, recede, or swell"))
    }

    fn velocity(self, velocity: u8, at: u32, length: u32) -> u8 {
        let length = u64::from(length.max(1));
        let pos = u64::from(at).min(length);
        let weight = match self {
            Self::Original => return velocity,
            Self::Build => pos,
            Self::Recede => length - pos,
            Self::Swell => 2 * pos.min(length - pos),
        };
        let scale = 55 * length + 45 * weight;
        ((u64::from(velocity) * scale + 50 * length) / (100 * length)).max(1) as u8
    }
}

/// Crop and then shape dynamics using onset positions relative to the excerpt.
pub fn perform(source: &Score, first: u32, last: u32, dynamics: Dynamics) -> Result<Score> {
    let mut result = excerpt(source, first, last)?;
    for track in &mut result.tracks {
        for note in &mut track.notes {
            note.velocity = dynamics.velocity(note.velocity, note.tick, result.length_ticks);
        }
    }
    Ok(result)
}

/// Select inclusive 1-based bar numbers on the score's 4/4 grid.
/// A held note crossing either bound is clipped. At the new start, synthesis
/// starts a fresh envelope; this is not a byte slice of an already-rendered WAV.
pub fn excerpt(source: &Score, first: u32, last: u32) -> Result<Score> {
    source.validate(RATE)?;
    let bars = source.length_ticks.div_ceil(TICKS_PER_BAR);
    ensure!(
        first > 0 && first <= last && last <= bars,
        "choose bars 1–{bars} in ascending order"
    );
    let start = (first - 1) * TICKS_PER_BAR;
    let end = (last * TICKS_PER_BAR).min(source.length_ticks);
    let mut result = source.clone();
    result.length_ticks = end - start;
    for track in &mut result.tracks {
        track.notes.retain_mut(|note| {
            let left = note.tick.max(start);
            let right = (note.tick + note.length).min(end);
            if left >= right {
                return false;
            }
            note.tick = left - start;
            note.length = right - left;
            true
        });
    }
    result.validate(RATE)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{score::Note, strudel_bridge::Palette, strudel_return};

    #[test]
    fn clips_both_edges_and_preserves_mixer_timing_and_source() {
        let plan = include_str!("../examples/scores/mosaic-violet-hour.plan.json");
        let mut score = crate::mosaic::arrange(plan).unwrap();
        score.tracks[0].notes = vec![
            Note {
                tick: 3600,
                length: 480,
                midi: 57,
                velocity: 90,
            },
            Note {
                tick: 4400,
                length: 120,
                midi: 61,
                velocity: 80,
            },
            Note {
                tick: 7530,
                length: 320,
                midi: 64,
                velocity: 77,
            },
            Note {
                tick: 7680,
                length: 100,
                midi: 69,
                velocity: 70,
            },
        ];
        let original = score.clone();
        let scene = excerpt(&score, 2, 2).unwrap();
        assert_eq!(score, original);
        assert_eq!(scene.length_ticks, 3840);
        assert_eq!(scene.bpm, original.bpm);
        assert_eq!(
            scene.tracks[0]
                .notes
                .iter()
                .map(|n| (n.tick, n.length, n.midi, n.velocity))
                .collect::<Vec<_>>(),
            [(0, 240, 57, 90), (560, 120, 61, 80), (3690, 150, 64, 77)],
        );
        for (a, b) in scene.tracks.iter().zip(&score.tracks) {
            assert_eq!(
                (&a.name, a.instrument, a.pan, a.gain),
                (&b.name, b.instrument, b.pan, b.gain)
            );
        }
        let data = strudel_return::export_snapshot(&scene, Palette::Nocturne).unwrap();
        assert_eq!(strudel_return::import(data.as_bytes()).unwrap().0, scene);
        assert_eq!(excerpt(&score, 1, 8).unwrap(), original);
        for (a, b) in [(0, 1), (3, 2), (1, u32::MAX)] {
            assert!(excerpt(&score, a, b).is_err());
        }
    }

    #[test]
    fn arc_shapes_onsets_without_moving_notes_or_changing_the_mix() {
        assert_eq!(Dynamics::Swell.velocity(100, 0, 100), 55);
        assert_eq!(Dynamics::Swell.velocity(100, 50, 100), 100);
        assert_eq!(Dynamics::Swell.velocity(100, 100, 100), 55);
        assert_eq!(Dynamics::Build.velocity(100, 25, 100), 66);
        assert_eq!(Dynamics::Recede.velocity(100, 25, 100), 89);
        assert_eq!(Dynamics::Build.velocity(1, 0, 1), 1);
        assert!(Dynamics::parse("fade").is_err());
        let score = crate::mosaic::arrange(include_str!(
            "../examples/scores/mosaic-violet-hour.plan.json"
        ))
        .unwrap();
        let original = excerpt(&score, 5, 6).unwrap();
        assert_eq!(perform(&score, 5, 6, Dynamics::Original).unwrap(), original);
        for curve in [Dynamics::Build, Dynamics::Recede, Dynamics::Swell] {
            let shaped = perform(&score, 5, 6, curve).unwrap();
            let mut restored = shaped.clone();
            for (new, old) in restored.tracks.iter_mut().zip(&original.tracks) {
                for (n, o) in new.notes.iter_mut().zip(&old.notes) {
                    assert!((1..=o.velocity).contains(&n.velocity));
                    n.velocity = o.velocity;
                }
            }
            assert_eq!(restored, original);
            assert_ne!(shaped, original);
            let data = strudel_return::export_snapshot(&shaped, Palette::Nocturne).unwrap();
            assert_eq!(strudel_return::import(data.as_bytes()).unwrap().0, shaped);
            let audio = shaped.render(RATE, None).unwrap();
            assert_eq!(
                audio.pcm.len(),
                original.render(RATE, None).unwrap().pcm.len()
            );
            assert_eq!(audio.over_range_samples, 0);
        }
    }

    #[test]
    fn partial_final_bar_and_empty_tracks_preserve_silence() {
        let mut s = crate::mosaic::arrange(include_str!(
            "../examples/scores/mosaic-violet-hour.plan.json"
        ))
        .unwrap();
        s.length_ticks = 4000;
        for t in &mut s.tracks {
            t.notes.clear();
        }
        let part = excerpt(&s, 2, 2).unwrap();
        assert_eq!(part.length_ticks, 160);
        let render = part.render(RATE, None).unwrap();
        assert!(!render.pcm.is_empty() && render.pcm.iter().all(|f| *f == [0, 0]));
    }
}
