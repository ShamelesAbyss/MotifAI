//! Bounded musical form. Model choices are compiled into score events, never evaluated.
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    audio::RATE,
    score::{Instrument, Note, Score, Track},
};

pub const SYSTEM: &str = "Compose an eight-bar A A-prime B A-return instrumental plan in 4/4. Return only the supplied JSON format. Give the opening and contrasting motifs six zero-based scale degrees from 0 to 8. Supply eight zero-based chord roots from 0 to 6. Use one harmonic root per bar, aim for a clear return to the tonic. Choose the development (lift the motif, mirror the intervals, or echo its rhythm), groove, and contrast energy. Rust supplies octave voicing, spaces, counterlines, dynamics and a resolved closing phrase.";

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Major,
    Minor,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Groove {
    Straight,
    Swing,
    Lilt,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Development {
    Lift,
    Mirror,
    Echo,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Contrast {
    Intimate,
    Bloom,
    Drive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    bpm: u16,
    tonic: u8,
    mode: Mode,
    motif: [u8; 6],
    contrast_motif: [u8; 6],
    harmony: [u8; 8],
    development: Development,
    groove: Groove,
    contrast: Contrast,
}

pub fn schema() -> Value {
    let int = |min: u8, max: u8| json!({"type":"integer", "minimum":min, "maximum":max});
    let series = |count: usize, max: u8| json!({"type":"array","minItems":count,"maxItems":count,"items":int(0,max)});
    json!({
        "type":"object", "additionalProperties":false,
        "required":["bpm","tonic","mode","motif","contrast_motif","harmony","development","groove","contrast"],
        "properties":{
            "bpm":int(80,160), "tonic":int(48,59),
            "mode":{"type":"string","enum":["major","minor"]},
            "motif":series(6,8), "contrast_motif":series(6,8),
            "harmony":series(8,6),
            "development":{"type":"string","enum":["lift","mirror","echo"]},
            "groove":{"type":"string","enum":["straight","swing","lilt"]},
            "contrast":{"type":"string","enum":["intimate","bloom","drive"]}
        }
    })
}

const BAR: u32 = 3840;
const ONSETS: [u32; 6] = [0, 480, 1440, 1920, 2640, 3360];
const ACCENT: [u8; 6] = [10, 0, 3, 7, 0, 4];
const ENVELOPES: [[u8; 4]; 3] = [[56, 67, 54, 62], [59, 72, 87, 66], [65, 79, 90, 72]];

fn make_note(tick: u32, length: u32, midi: u8, velocity: u8) -> Note {
    Note {
        tick,
        length,
        midi,
        velocity,
    }
}

fn track(name: &str, instrument: Instrument, gain: u8, pan: i8, notes: Vec<Note>) -> Track {
    Track {
        name: name.into(),
        instrument,
        gain,
        pan,
        notes,
    }
}

pub fn arrange(source: &str) -> Result<Score> {
    ensure!(source.len() <= 8192, "Mosaic plan exceeds 8 KiB");
    let p: Plan = serde_json::from_str(source).context("invalid Mosaic plan")?;
    ensure!(
        (80..=160).contains(&p.bpm) && (48..=59).contains(&p.tonic),
        "invalid Mosaic tempo or tonic"
    );
    ensure!(
        p.motif.iter().chain(&p.contrast_motif).all(|n| *n <= 8)
            && p.harmony.iter().all(|n| *n <= 6),
        "Mosaic plan contains an invalid scale degree"
    );

    let steps = match p.mode {
        Mode::Major => [0, 2, 4, 5, 7, 9, 11],
        Mode::Minor => [0, 2, 3, 5, 7, 8, 10],
    };
    let pitch = |root: u8, degree: u8| root + 12 * (degree / 7) + steps[(degree % 7) as usize];
    let motion = match p.contrast {
        Contrast::Intimate => 0,
        Contrast::Bloom => 1,
        Contrast::Drive => 2,
    };
    let timing = match p.groove {
        Groove::Straight => [0, 0, 0, 0, 0, 0],
        Groove::Swing => [0, 112, 112, 0, 0, 112],
        Groove::Lilt => [0, 42, 78, 0, 46, 70],
    };
    let mirror_floor = *p.motif.iter().min().unwrap();
    let mirror_ceiling = *p.motif.iter().max().unwrap();
    let mut lead = Vec::new();
    let mut answer = Vec::new();
    let mut chords = Vec::new();
    let mut bass = Vec::new();
    for (bar, &requested_root) in p.harmony.iter().enumerate() {
        let start = bar as u32 * BAR;
        let scene = bar / 2;
        let level = ENVELOPES[motion][scene];
        // The closing bar is always tonic. Other harmonic choices are the model’s.
        let root = if bar == 7 { 0 } else { requested_root };
        let source = if scene == 2 {
            &p.contrast_motif
        } else {
            &p.motif
        };
        let echo = scene == 1 && matches!(p.development, Development::Echo);
        for (i, &degree) in source.iter().enumerate() {
            // A′ transforms the opening, B contrasts it, and A-return restores it.
            let degree = match (scene, p.development) {
                (1, Development::Lift) => degree + 2,
                (1, Development::Mirror) => mirror_floor + mirror_ceiling - degree,
                _ => degree,
            };
            if bar == 7 && i == 5 {
                // Deliberate resolution with a true silence before the loop.
                lead.push(make_note(start + 3000, 590, p.tonic + 12, level + 8));
                break;
            }
            let shift = if echo && i % 2 == 1 { 88 } else { 0 };
            let onset = ONSETS[i] + timing[i] + shift;
            let articulation = if i == 4 {
                250
            } else if scene == 2 && motion == 2 {
                235
            } else {
                300
            };
            lead.push(make_note(
                start + onset,
                articulation.min(BAR - onset),
                pitch(p.tonic + 12, degree),
                level + ACCENT[i],
            ));
        }

        // Warm sustained harmony opens the piece; a staggered upper voice
        // blooms in the contrast instead of just raising the master volume.
        for interval in 0..if scene == 2 && motion != 0 { 4 } else { 3 } {
            let degree = root + interval * 2;
            let spread = if scene == 2 && motion != 0 {
                u32::from(interval) * 84
            } else {
                0
            };
            chords.push(make_note(
                start + spread,
                if bar == 7 { 3250 } else { 3550 - spread },
                pitch(p.tonic, degree),
                level - 25,
            ));
        }
        let bass_groove: &[(u32, u32, u8)] = if bar == 7 {
            &[(0, 2850, 0)]
        } else if scene == 2 && motion == 2 {
            &[(0, 780, 0), (1200, 500, 2), (1920, 650, 0), (2880, 600, 4)]
        } else if scene == 2 && motion == 0 {
            &[(0, 2500, 0)]
        } else {
            &[(0, 1420, 0), (1920, 1240, 4)]
        };
        for &(onset, length, interval) in bass_groove {
            bass.push(make_note(
                start + onset,
                length,
                pitch(p.tonic - 12, root + interval),
                level - 9,
            ));
        }
        if (2..7).contains(&bar) && (bar % 2 == 1 || scene == 2) {
            for (i, onset) in [1040, 2250, 3080].into_iter().enumerate() {
                answer.push(make_note(
                    start + onset,
                    260 + 60 * i as u32,
                    pitch(p.tonic + 19, root + 2 * i as u8),
                    level - 26,
                ));
            }
        }
    }

    let score = Score {
        version: 1,
        bpm: p.bpm,
        length_ticks: BAR * 8,
        tracks: vec![
            track("Prism lead", Instrument::Glass, 36, -20, lead),
            track("Afterimage", Instrument::Glass, 15, 32, answer),
            track("Velvet harmony", Instrument::Reed, 21, 14, chords),
            track("Tide bass", Instrument::Sine, 28, 0, bass),
        ],
    };
    score.render_constraints(RATE)?;
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        serde_json::from_str(include_str!(
            "../examples/scores/mosaic-violet-hour.plan.json"
        ))
        .unwrap()
    }

    #[test]
    fn motif_returns_and_contrast_changes_texture_not_just_volume() {
        let score = arrange(&fixture().to_string()).unwrap();
        assert_eq!(score.length_ticks, 8 * BAR);
        let lead = &score.tracks[0].notes;
        let trace = |bar: u32| {
            lead.iter()
                .filter(|n| n.tick / BAR == bar)
                .map(|n| (n.tick % BAR, n.midi))
                .collect::<Vec<_>>()
        };
        assert_eq!(trace(0), trace(6));
        assert_ne!(trace(0), trace(2));
        assert_ne!(trace(0), trace(4));
        assert_eq!(
            score.tracks[2]
                .notes
                .iter()
                .filter(|n| n.tick / BAR == 4)
                .count(),
            4
        );
        assert_eq!(
            score.tracks[3]
                .notes
                .iter()
                .filter(|n| n.tick / BAR == 4)
                .count(),
            4
        );
        assert_eq!(lead.last().unwrap().midi, 69);
        assert!(lead.last().unwrap().tick + lead.last().unwrap().length < score.length_ticks);
        assert_eq!(score.render(RATE, None).unwrap().over_range_samples, 0);
        assert!(score.to_midi(RATE).is_ok());
    }

    #[test]
    fn validates_dimension_ranges_unknown_fields_and_repeats() {
        let mut input = fixture();
        let first = arrange(&input.to_string()).unwrap();
        assert_eq!(
            serde_json::to_vec(&first).unwrap(),
            serde_json::to_vec(&arrange(&input.to_string()).unwrap()).unwrap()
        );
        input["harmony"][2] = json!(7);
        assert!(arrange(&input.to_string()).is_err());
        input = fixture();
        input["motif"] = json!([1, 5, 2]);
        assert!(arrange(&input.to_string()).is_err());
        input = fixture();
        input["javascript"] = json!("not music");
        assert!(arrange(&input.to_string()).is_err());
    }
}
