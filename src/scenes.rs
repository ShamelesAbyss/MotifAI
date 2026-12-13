//! Non-destructive, score-domain excerpts. Does not lose the source or run code.
use crate::{audio::RATE, score::Score};
use anyhow::{ensure, Result};

pub const TICKS_PER_BAR: u32 = 3840;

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
