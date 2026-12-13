//! A bounded, offline call-and-response voice derived from real melodic rests.
use crate::{
    audio::RATE,
    score::{Instrument, Note, Score, Track},
};
use anyhow::{ensure, Context, Result};

const SLOT: u32 = 480;
const LENGTH: u32 = 316;
const BREATH: u32 = 120;
const MAJOR: [i16; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [i16; 7] = [0, 2, 3, 5, 7, 8, 10];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Major,
    Minor,
}
impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Major => "major",
            Self::Minor => "minor",
        }
    }

    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "major" => Ok(Self::Major),
            "minor" => Ok(Self::Minor),
            _ => anyhow::bail!("answer mode must be major or minor"),
        }
    }
}

fn scale_pitch(raw: i16, tonic: u8, mode: Mode) -> u8 {
    let pattern = match mode {
        Mode::Major => MAJOR,
        Mode::Minor => MINOR,
    };
    let center = 48 + (raw - 48).rem_euclid(12);
    // Stay in a compact register around the requested reflected pitch. A tie
    // resolves downward, independent of input track order.
    let target = [center, center + 12, center + 24]
        .into_iter()
        .min_by_key(|n| (n - raw).abs())
        .unwrap()
        .clamp(48, 72);
    (48i16..=72)
        .filter(|n| pattern.contains(&(*n - i16::from(tonic)).rem_euclid(12)))
        .min_by_key(|n| ((n - target).abs(), *n))
        .expect("two full octaves") as u8
}

pub struct Answer {
    pub score: Score,
    pub phrases: usize,
    pub notes: usize,
}

/// Place a compact reflection of the recent call only in the selected voice's
/// observable rests. This is modal voice generation, not inferred harmony.
pub fn derive(source: &Score, melody: &str, tonic: u8, mode: Mode) -> Result<Answer> {
    source.validate(RATE)?;
    ensure!(tonic <= 11, "tonic must be a MIDI pitch class 0–11");
    ensure!(
        source.tracks.len() < 16,
        "no track slot available for the answer"
    );
    let track = source
        .tracks
        .iter()
        .find(|t| t.name == melody)
        .context("melody track not found")?;
    ensure!(
        !source.tracks.iter().any(|t| t.name == "Antiphon"),
        "score already has an Antiphon track"
    );
    let mut call: Vec<_> = track.notes.iter().collect();
    call.sort_by_key(|n| n.tick);
    ensure!(!call.is_empty(), "melody track has no notes");
    ensure!(
        call.windows(2)
            .all(|pair| pair[0].tick + pair[0].length <= pair[1].tick),
        "choose a monophonic melody track without overlapping notes"
    );
    let mut answer = Vec::new();
    let mut phrase_start = 0;
    let mut phrases = 0;
    for (i, end_note) in call.iter().enumerate() {
        let end = end_note.tick + end_note.length;
        let next = call.get(i + 1).map_or(source.length_ticks, |n| n.tick);
        if next - end < SLOT * 2 {
            continue;
        }
        let start = (end + BREATH).div_ceil(SLOT) * SLOT;
        let first_of_echo = phrase_start.max(i.saturating_sub(2));
        let recent = &call[first_of_echo..=i];
        // Two- or three-note calls reflect their contour in a lower register.
        // A one-note call answers with a neighbor rather than a duplicate.
        let mut pitched = Vec::with_capacity(3);
        let pivot = i16::from(end_note.midi) - 12;
        for n in recent {
            let reflected = pivot + i16::from(recent[0].midi) - i16::from(n.midi);
            pitched.push((
                scale_pitch(reflected, tonic, mode),
                (u16::from(n.velocity) * 3 / 4) as u8,
            ));
        }
        if pitched.len() == 1 {
            pitched.push((scale_pitch(pivot - 2, tonic, mode), end_note.velocity / 2));
        }
        // Reserve a breath at both ends and require room for a phrase, not a stray note.
        if start + SLOT + LENGTH + BREATH <= next {
            for (j, (midi, velocity)) in pitched.into_iter().enumerate() {
                let tick = start + u32::try_from(j)? * SLOT;
                if tick + LENGTH + BREATH > next {
                    break;
                }
                answer.push(Note {
                    tick,
                    length: LENGTH,
                    midi,
                    velocity: velocity.max(1),
                });
            }
            phrases += 1;
        }
        phrase_start = i + 1;
    }
    ensure!(
        !answer.is_empty(),
        "no complete reply fits the melody's rests"
    );
    let notes = answer.len();
    let mut score = source.clone();
    score.tracks.push(Track {
        name: "Antiphon".into(),
        instrument: Instrument::Glass,
        gain: 24,
        pan: 28,
        notes: answer,
    });
    score
        .validate(RATE)
        .context("answer exceeds the score or render budget")?;
    Ok(Answer {
        score,
        phrases,
        notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::parse_score, strudel_bridge::Palette, strudel_return};

    #[test]
    fn real_example_preserves_original_and_only_answers_in_rests() {
        let source = parse_score(include_bytes!("../examples/scores/night-dialogue.json")).unwrap();
        let result = derive(&source, "Call", 9, Mode::Minor).unwrap();
        assert_eq!((result.phrases, result.notes), (4, 12));
        assert_eq!(&result.score.tracks[..source.tracks.len()], &source.tracks);
        let reply = result.score.tracks.last().unwrap();
        for n in &reply.notes {
            assert!((48..=72).contains(&n.midi));
            assert!(MINOR.contains(&(i16::from(n.midi) - 9).rem_euclid(12)));
            assert!(source.tracks[0]
                .notes
                .iter()
                .all(|a| n.tick >= a.tick + a.length || n.tick + n.length <= a.tick));
        }
        assert_eq!(reply.notes[0].tick, 1920);
        let code = strudel_return::export_snapshot(&result.score, Palette::Nocturne).unwrap();
        assert_eq!(
            strudel_return::import(code.as_bytes()).unwrap().0,
            result.score
        );
        assert_eq!(
            result.score.render(RATE, None).unwrap().over_range_samples,
            0
        );
        assert_eq!(
            derive(&source, "Call", 9, Mode::Minor).unwrap().score,
            result.score
        );
    }

    #[test]
    fn refuses_overlap_and_missing_or_invalid_inputs() {
        let mut s = parse_score(include_bytes!("../examples/scores/night-dialogue.json")).unwrap();
        assert!(derive(&s, "missing", 9, Mode::Minor).is_err());
        assert!(derive(&s, "Call", 12, Mode::Major).is_err());
        s.tracks[0].notes[1].tick = s.tracks[0].notes[0].tick;
        assert!(derive(&s, "Call", 9, Mode::Minor).is_err());
    }
}
