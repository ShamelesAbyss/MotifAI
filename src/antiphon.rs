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

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Style {
    #[default]
    Mirror,
    Echo,
    Resolve,
}

impl Style {
    pub const ALL: [Self; 3] = [Self::Mirror, Self::Echo, Self::Resolve];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mirror => "mirror",
            Self::Echo => "echo",
            Self::Resolve => "resolve",
        }
    }

    pub fn parse(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|s| s.label() == name)
            .context("answer style must be mirror, echo, or resolve")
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
    derive_with_style(source, melody, tonic, mode, Style::Mirror)
}

pub fn derive_with_style(
    source: &Score,
    melody: &str,
    tonic: u8,
    mode: Mode,
    style: Style,
) -> Result<Answer> {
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
            let delta = i16::from(n.midi) - i16::from(recent[0].midi);
            let target = pivot
                + if style == Style::Mirror {
                    -delta
                } else {
                    delta
                };
            pitched.push((
                scale_pitch(target, tonic, mode),
                (u16::from(n.velocity) * 3 / 4) as u8,
            ));
        }
        if pitched.len() == 1 {
            pitched.push((scale_pitch(pivot - 2, tonic, mode), end_note.velocity / 2));
        }
        // Reserve a breath at both ends and require room for a phrase, not a stray note.
        if start + SLOT + LENGTH + BREATH <= next {
            let capacity = 1 + (next - start - LENGTH - BREATH) / SLOT;
            pitched.truncate(capacity as usize);
            if style == Style::Resolve {
                // Revoice the fitting notes along scale pitches toward the
                // nearest tonic, including when a rest fits only two notes.
                let opening = i16::from(pitched[0].0);
                let tonic_pitch = (48i16..=72)
                    .filter(|n| n.rem_euclid(12) == i16::from(tonic))
                    .min_by_key(|n| ((n - opening).abs(), *n))
                    .expect("two full octaves");
                let last = (pitched.len() - 1) as i16;
                for (step, (midi, _)) in pitched.iter_mut().enumerate() {
                    let target = opening + (tonic_pitch - opening) * step as i16 / last;
                    *midi = scale_pitch(target, tonic, mode);
                }
            }
            for (j, (midi, velocity)) in pitched.into_iter().enumerate() {
                answer.push(Note {
                    tick: start + u32::try_from(j)? * SLOT,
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

pub struct GuidedAnswer {
    pub answer: Answer,
    pub guided_notes: usize,
    pub unsupported_notes: usize,
}

/// Map the candidate notes to the nearest in-key pitch class explicitly
/// sounding in a chosen guide track at onset. Does not infer chords.
pub fn derive_with_guide(
    source: &Score,
    melody: &str,
    guide: &str,
    tonic: u8,
    mode: Mode,
    style: Style,
) -> Result<GuidedAnswer> {
    ensure!(
        melody != guide,
        "choose a guide track different from the melody"
    );
    let mut answer = derive_with_style(source, melody, tonic, mode, style)?;
    let support = source
        .tracks
        .iter()
        .find(|t| t.name == guide)
        .context("guide track not found")?;
    ensure!(
        support.gain > 0 && !support.notes.is_empty(),
        "guide track is silent"
    );
    let pattern = match mode {
        Mode::Major => MAJOR,
        Mode::Minor => MINOR,
    };
    let mut guided_notes = 0;
    let mut unsupported_notes = 0;
    let generated = answer.score.tracks.last_mut().expect("derived reply track");
    for n in &mut generated.notes {
        let mut active = [false; 12];
        for guide_note in &support.notes {
            if guide_note.tick <= n.tick && n.tick < guide_note.tick + guide_note.length {
                active[usize::from(guide_note.midi % 12)] = true;
            }
        }
        let nearest = (48u8..=72)
            .filter(|midi| {
                active[usize::from(midi % 12)]
                    && pattern.contains(&(i16::from(*midi) - i16::from(tonic)).rem_euclid(12))
            })
            .min_by_key(|midi| (midi.abs_diff(n.midi), *midi));
        if let Some(midi) = nearest {
            n.midi = midi;
            guided_notes += 1;
        } else {
            unsupported_notes += 1;
        }
    }
    ensure!(
        guided_notes > 0,
        "no reply onset has a sounding in-key guide note"
    );
    answer.score.validate(RATE)?;
    Ok(GuidedAnswer {
        answer,
        guided_notes,
        unsupported_notes,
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
    fn styles_change_contour_but_not_rhythm_and_resolve_to_the_tonic() {
        let s = parse_score(include_bytes!("../examples/scores/night-dialogue.json")).unwrap();
        let all =
            Style::ALL.map(|style| derive_with_style(&s, "Call", 9, Mode::Minor, style).unwrap());
        let lines = all
            .each_ref()
            .map(|a| &a.score.tracks.last().unwrap().notes);
        let grid = |line: &[Note]| line.iter().map(|n| (n.tick, n.length)).collect::<Vec<_>>();
        assert_eq!(grid(lines[0]), grid(lines[1]));
        assert_eq!(grid(lines[0]), grid(lines[2]));
        assert_ne!(lines[0], lines[1]);
        assert_ne!(lines[1], lines[2]);
        assert!(lines[2]
            .chunks_exact(3)
            .all(|phrase| phrase.last().unwrap().midi % 12 == 9));
        assert!(Style::parse("arbitrary").is_err());
    }

    #[test]
    fn guide_cues_only_active_in_scale_notes_without_changing_the_rhythm() {
        let s = parse_score(include_bytes!("../examples/scores/night-dialogue.json")).unwrap();
        let guided =
            derive_with_guide(&s, "Call", "Night bed", 9, Mode::Minor, Style::Mirror).unwrap();
        assert_eq!((guided.guided_notes, guided.unsupported_notes), (12, 0));
        assert_eq!(&guided.answer.score.tracks[..2], s.tracks.as_slice());
        let original = derive(&s, "Call", 9, Mode::Minor).unwrap();
        let response = &guided.answer.score.tracks[2].notes;
        for (n, before) in response.iter().zip(&original.score.tracks[2].notes) {
            assert_eq!(
                (n.tick, n.length, n.velocity),
                (before.tick, before.length, before.velocity)
            );
            assert!(s.tracks[1].notes.iter().any(|g| g.tick <= n.tick
                && n.tick < g.tick + g.length
                && g.midi % 12 == n.midi % 12));
        }
        assert_ne!(response, &original.score.tracks[2].notes);
        let mut partial = s.clone();
        partial.tracks[1].notes.retain(|n| n.tick == 0);
        let p = derive_with_guide(&partial, "Call", "Night bed", 9, Mode::Minor, Style::Mirror)
            .unwrap();
        assert_eq!((p.guided_notes, p.unsupported_notes), (3, 9));
        assert_eq!(
            &p.answer.score.tracks[2].notes[3..],
            &original.score.tracks[2].notes[3..]
        );
        assert!(derive_with_guide(&s, "Call", "Call", 9, Mode::Minor, Style::Mirror).is_err());
        partial.tracks[1].gain = 0;
        assert!(
            derive_with_guide(&partial, "Call", "Night bed", 9, Mode::Minor, Style::Mirror)
                .is_err()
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
