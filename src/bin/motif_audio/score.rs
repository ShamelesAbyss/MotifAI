//! Bounded Motif Score v1: data only, with no JavaScript, samples or network.
use std::f64::consts::TAU;

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

#[path = "midi.rs"]
mod midi;

const PPQ: u64 = 960;
const MAX_NOTES: usize = 2_048;
const MAX_DURATION_SECONDS: u64 = 30;
const MAX_VOICE_FRAMES: u64 = 8_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Score {
    pub version: u8,
    pub bpm: u16,
    pub length_ticks: u32,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub name: String,
    pub(crate) instrument: Instrument,
    pub gain: u8,
    pub pan: i8,
    pub notes: Vec<Note>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Instrument {
    Sine,
    Glass,
    Reed,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    pub tick: u32,
    pub length: u32,
    pub midi: u8,
    pub velocity: u8,
}

pub struct Rendered {
    pub pcm: Vec<[i16; 2]>,
    pub over_range_samples: u64,
}

fn frame_at(tick: u32, bpm: u16, rate: u32) -> u64 {
    let denominator = u64::from(bpm) * PPQ;
    (u64::from(tick) * u64::from(rate) * 60 + denominator / 2) / denominator
}

impl Score {
    pub(crate) fn validate(&self, rate: u32) -> Result<u64> {
        ensure!((8_000..=96_000).contains(&rate), "unsupported render rate");
        ensure!(
            self.version == 1,
            "unsupported Motif Score version {}",
            self.version
        );
        ensure!((30..=300).contains(&self.bpm), "bpm must be 30–300");
        ensure!(
            (1..=16).contains(&self.tracks.len()),
            "expected 1–16 tracks"
        );
        let length = frame_at(self.length_ticks, self.bpm, rate);
        ensure!(
            (1..=u64::from(rate) * MAX_DURATION_SECONDS).contains(&length),
            "score must render to between one frame and 30 seconds"
        );

        let (mut notes, mut voice_frames) = (0, 0);
        for (i, track) in self.tracks.iter().enumerate() {
            ensure!(
                !track.name.trim().is_empty()
                    && track.name.len() <= 80
                    && !track.name.chars().any(char::is_control),
                "invalid track name"
            );
            ensure!(
                !self.tracks[..i]
                    .iter()
                    .any(|previous| previous.name == track.name),
                "duplicate track name {:?}",
                track.name
            );
            ensure!(
                track.gain <= 100 && (-100..=100).contains(&track.pan),
                "invalid gain or pan for {:?}",
                track.name
            );
            notes += track.notes.len();
            ensure!(notes <= MAX_NOTES, "score has more than {MAX_NOTES} notes");
            for note in &track.notes {
                ensure!(
                    note.midi <= 127 && (1..=127).contains(&note.velocity),
                    "invalid MIDI note or velocity in {:?}",
                    track.name
                );
                let end = note
                    .tick
                    .checked_add(note.length)
                    .context("note end overflow")?;
                ensure!(
                    note.length > 0 && end <= self.length_ticks,
                    "note outside the score in {:?}",
                    track.name
                );
                let stop = frame_at(end, self.bpm, rate);
                let start = frame_at(note.tick, self.bpm, rate);
                ensure!(stop > start, "note shorter than one frame");
                voice_frames += stop - start;
                ensure!(
                    voice_frames <= MAX_VOICE_FRAMES,
                    "score exceeds the polyphonic render budget"
                );
            }
        }
        Ok(length)
    }

    pub fn render_constraints(&self, rate: u32) -> Result<()> {
        self.validate(rate).map(|_| ())
    }

    pub fn to_midi(&self, rate: u32) -> Result<Vec<u8>> {
        midi::encode(self, rate)
    }

    pub fn vary_track(&mut self, name: &str, seed: u64, rate: u32) -> Result<usize> {
        self.validate(rate)?;
        let track = self
            .tracks
            .iter_mut()
            .find(|track| track.name == name)
            .context("unknown track")?;
        let mut rng = seed;
        let mut changed = 0;
        for i in 0..track.notes.len() {
            let original = &track.notes[i];
            let beat_tick = PPQ as u32;
            let start = original.tick;
            let end = start + original.length;
            let cell_start = start / beat_tick * beat_tick;
            let cell_end = (cell_start + beat_tick).min(self.length_ticks);
            // These are local groove changes, never a rewrite of sustained harmony.
            if end > cell_end || original.length >= beat_tick {
                continue;
            }
            let offset = (next(&mut rng) % 121) as i64 - 60;
            let velocity_shift = (next(&mut rng) % 17) as i16 - 8;
            let candidate = (i64::from(start) + offset)
                .clamp(i64::from(cell_start), i64::from(cell_end - original.length))
                as u32;
            let collision = track.notes.iter().enumerate().any(|(j, n)| {
                j != i
                    && n.midi == original.midi
                    && candidate < n.tick + n.length
                    && n.tick < candidate + original.length
            });
            let note = &mut track.notes[i];
            let tick = if collision { start } else { candidate };
            let velocity = (i16::from(note.velocity) + velocity_shift).clamp(1, 127) as u8;
            changed += usize::from(tick != note.tick || velocity != note.velocity);
            note.tick = tick;
            note.velocity = velocity;
        }
        self.validate(rate)?;
        Ok(changed)
    }

    pub fn render(&self, rate: u32, solo: Option<&str>) -> Result<Rendered> {
        let length = self.validate(rate)?;
        if let Some(name) = solo {
            ensure!(
                self.tracks.iter().any(|t| t.name == name),
                "unknown track {name:?}"
            );
        }

        let mut mix = vec![[0.0_f32; 2]; length as usize];
        for track in self
            .tracks
            .iter()
            .filter(|t| solo.is_none_or(|s| s == t.name))
        {
            let pan = f64::from(track.pan) / 100.0;
            let left = ((1.0 - pan) * 0.5).sqrt();
            let right = ((1.0 + pan) * 0.5).sqrt();
            for note in &track.notes {
                let start = frame_at(note.tick, self.bpm, rate) as usize;
                let end = frame_at(note.tick + note.length, self.bpm, rate) as usize;
                let duration = end - start;
                let hz = 440.0 * 2.0_f64.powf((f64::from(note.midi) - 69.0) / 12.0);
                let gain = (f64::from(track.gain) / 100.0) * (f64::from(note.velocity) / 127.0);
                let phase_step = TAU * hz / f64::from(rate);
                let attack = (rate as usize / 125).min(duration / 4).max(1);
                let release = (rate as usize / 18).min(duration / 3).max(1);
                let partials: &[(f64, f64)] = match track.instrument {
                    Instrument::Sine => &[(1.0, 1.0)],
                    Instrument::Glass => &[(1.0, 0.74), (2.0, 0.19), (3.0, 0.07)],
                    Instrument::Reed => &[(1.0, 0.75), (3.0, 0.18), (5.0, 0.07)],
                };
                let nyquist = f64::from(rate) * 0.5;
                for (frame, pair) in mix[start..end].iter_mut().enumerate() {
                    let env = (frame as f64 / attack as f64).min(1.0)
                        * ((duration - 1 - frame) as f64 / release as f64).min(1.0);
                    let phase = phase_step * frame as f64;
                    let v = partials
                        .iter()
                        .filter(|&&(h, _)| hz * h < nyquist)
                        .map(|&(h, weight)| (phase * h).sin() * weight)
                        .sum::<f64>()
                        * gain
                        * env;
                    pair[0] += (v * left) as f32;
                    pair[1] += (v * right) as f32;
                }
            }
        }
        let mut over_range_samples = 0;
        let pcm = mix
            .into_iter()
            .map(|frame| {
                frame.map(|v| {
                    over_range_samples += u64::from(v.abs() > 1.0);
                    if v <= -1.0 {
                        i16::MIN
                    } else {
                        (v.min(1.0) * 32767.0).round() as i16
                    }
                })
            })
            .collect();
        Ok(Rendered {
            pcm,
            over_range_samples,
        })
    }
}

fn next(state: &mut u64) -> u64 {
    // SplitMix64. Specified wrapping arithmetic keeps variants reproducible.
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut v = *state;
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    v ^ (v >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score() -> Score {
        serde_json::from_str(
            r#"{
          "version":1,"bpm":120,"length_ticks":1920,"tracks":[
           {"name":"lead","instrument":"glass","gain":40,"pan":-100,
            "notes":[{"tick":960,"length":480,"midi":69,"velocity":105}]},
           {"name":"pad","instrument":"reed","gain":25,"pan":100,
            "notes":[{"tick":0,"length":480,"midi":45,"velocity":90}]}
          ]
        }"#,
        )
        .unwrap()
    }

    #[test]
    fn frame_exact_start_and_end_and_stem_alignment() {
        let score = score();
        let all = score.render(48_000, None).unwrap();
        let solo = score.render(48_000, Some("lead")).unwrap();
        assert_eq!(solo.pcm.len(), 48_000);
        assert_eq!(all.pcm.len(), solo.pcm.len());
        assert_eq!(all.over_range_samples, 0);
        assert!(solo.pcm[..24_000].iter().all(|&s| s == [0, 0]));
        assert!(solo.pcm[24_000..36_000].iter().any(|&s| s[0] != 0));
        assert!(solo.pcm.iter().all(|&s| s[1] == 0));
        assert!(solo.pcm[36_000..].iter().all(|&s| s == [0, 0]));
        assert!(all.pcm[..12_000].iter().any(|&s| s[1] != 0));
        assert_eq!(all.pcm, score.render(48_000, None).unwrap().pcm);
    }

    #[test]
    fn rejects_unbounded_work_and_unknown_fields() {
        let mut score = score();
        assert!(score.render(48_000, Some("missing")).is_err());
        score.tracks[1].notes[0].length = u32::MAX;
        score.tracks[1].notes[0].tick = 1;
        assert!(score.render(48_000, None).is_err());
        score.length_ticks = u32::MAX;
        assert!(score.render(48_000, None).is_err());
        assert!(serde_json::from_str::<Note>(
            r#"{"tick":0,"length":100,"midi":40,"velocity":90,"javascript":"x"}"#
        )
        .is_err());
    }

    #[test]
    fn groove_variant_is_reproducible_and_preserves_other_tracks_and_harmony() {
        let mut left = score();
        let mut right = score();
        let original = score();
        assert_eq!(left.vary_track("lead", 31, 48_000).unwrap(), 1);
        assert_eq!(
            left.vary_track("missing", 31, 48_000)
                .unwrap_err()
                .to_string(),
            "unknown track"
        );
        right.vary_track("lead", 31, 48_000).unwrap();
        assert_eq!(
            serde_json::to_string(&left).unwrap(),
            serde_json::to_string(&right).unwrap()
        );
        assert_eq!(
            serde_json::to_string(&left.tracks[1]).unwrap(),
            serde_json::to_string(&original.tracks[1]).unwrap()
        );
        let note = &left.tracks[0].notes[0];
        assert_eq!(note.midi, original.tracks[0].notes[0].midi);
        assert_eq!(note.length, original.tracks[0].notes[0].length);
        assert_eq!(
            note.tick / PPQ as u32,
            original.tracks[0].notes[0].tick / PPQ as u32
        );
        assert_eq!(left.length_ticks, original.length_ticks);
    }

    #[test]
    fn reports_mix_overload_without_hidden_normalization() {
        let mut score = score();
        let track = &mut score.tracks[0];
        track.gain = 100;
        track.instrument = Instrument::Sine;
        track.notes.extend((0..8).map(|_| Note {
            tick: 960,
            length: 480,
            midi: 69,
            velocity: 127,
        }));
        let result = score.render(48_000, None).unwrap();
        assert!(result.over_range_samples > 0);
        assert!(result
            .pcm
            .iter()
            .any(|p| p[0] == i16::MAX || p[0] == i16::MIN));
    }
}
