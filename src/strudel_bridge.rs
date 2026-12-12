//! Deterministic Strudel export. Only validated notes and fixed controls become code.
use std::fmt::Write;

use anyhow::{bail, Result};

use crate::{
    audio::RATE,
    score::{Instrument, Note, Score},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Palette {
    #[default]
    Clear,
    Nocturne,
    Pulse,
}

impl Palette {
    pub const ALL: [Self; 3] = [Self::Clear, Self::Nocturne, Self::Pulse];

    pub fn label(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Nocturne => "Nocturne",
            Self::Pulse => "Pulse",
        }
    }

    pub fn parse(input: &str) -> Result<Self> {
        match input {
            "clear" => Ok(Self::Clear),
            "nocturne" => Ok(Self::Nocturne),
            "pulse" => Ok(Self::Pulse),
            _ => bail!("choose clear, nocturne or pulse"),
        }
    }

    fn synth(self, instrument: Instrument) -> (&'static str, &'static str) {
        use Instrument::*;
        match (self, instrument) {
            (Self::Clear, Sine) => ("sine", ".attack(0.008).release(0.04)"),
            (Self::Clear, Glass) => ("triangle", ".attack(0.008).release(0.08).lpf(3600)"),
            (Self::Clear, Reed) => ("triangle", ".attack(0.018).release(0.07).lpf(2200)"),
            (Self::Nocturne, Sine) => ("sine", ".attack(0.03).release(0.16).lpf(1200)"),
            (Self::Nocturne, Glass) => ("sine", ".attack(0.012).release(0.26).room(0.46)"),
            (Self::Nocturne, Reed) => (
                "triangle",
                ".attack(0.05).release(0.2).lpf(1400).room(0.32)",
            ),
            (Self::Pulse, Sine) => ("triangle", ".attack(0.008).release(0.035).lpf(850)"),
            (Self::Pulse, Glass) => ("square", ".attack(0.006).release(0.06).lpf(2400)"),
            (Self::Pulse, Reed) => ("sawtooth", ".attack(0.016).release(0.05).lpf(1400)"),
        }
    }
}

fn gcd(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn voice_patterns(notes: &[&Note], length: u32, gain: u8) -> (String, String) {
    let mut segments = Vec::with_capacity(notes.len() * 2 + 1);
    let mut cursor = 0;
    for note in notes {
        if cursor < note.tick {
            segments.push((note.tick - cursor, None));
        }
        segments.push((note.length, Some(*note)));
        cursor = note.tick + note.length;
    }
    if cursor < length {
        segments.push((length - cursor, None));
    }
    let divisor = segments.iter().map(|s| s.0).fold(0, gcd).max(1);
    let mut pitches = Vec::with_capacity(segments.len());
    let mut dynamics = Vec::with_capacity(segments.len());
    for (ticks, note) in segments {
        let weight = ticks / divisor;
        let duration = if weight == 1 {
            String::new()
        } else {
            format!("@{weight}")
        };
        if let Some(note) = note {
            pitches.push(format!("{}{duration}", note.midi));
            // Leave room for the synth mix without hidden normalization.
            let level = f64::from(gain) * f64::from(note.velocity) / (100.0 * 127.0) * 0.48;
            dynamics.push(format!("{level:.5}{duration}"));
        } else {
            pitches.push(format!("~{duration}"));
            dynamics.push(format!("~{duration}"));
        }
    }
    (pitches.join(" "), dynamics.join(" "))
}

/// Each output cycle is one complete source score, not one bar. Voice partitioning
/// retains overlapping notes and uses identical weighted mini rhythms for gain.
pub fn export(score: &Score, palette: Palette) -> Result<String> {
    score.render_constraints(RATE)?;
    let mut output = format!(
        "// MotifAI → Strudel · {} palette\n// Each cycle is the full arrangement. Edit freely in Strudel.\nsetcpm({} * 960 / {})\n\n",
        palette.label(), score.bpm, score.length_ticks
    );
    let mut track_names = Vec::new();
    for (i, track) in score.tracks.iter().enumerate() {
        if track.notes.is_empty() {
            continue;
        }
        let mut ordered: Vec<_> = track.notes.iter().collect();
        ordered.sort_by_key(|n| (n.tick, n.midi, n.length, n.velocity));
        let mut voices: Vec<(u32, Vec<&Note>)> = Vec::new();
        for note in ordered {
            if let Some((end, notes)) = voices.iter_mut().find(|(end, _)| *end <= note.tick) {
                notes.push(note);
                *end = note.tick + note.length;
            } else {
                voices.push((note.tick + note.length, vec![note]));
            }
        }
        let id = format!("track{}", i + 1);
        let (synth, shaping) = palette.synth(track.instrument);
        let pan = (100.0 + f64::from(track.pan)) / 200.0;
        writeln!(output, "const {id} = stack(")?;
        for (_, notes) in voices {
            let (pitches, dynamics) = voice_patterns(&notes, score.length_ticks, track.gain);
            writeln!(
                output,
                "  note(\"{pitches}\").s(\"{synth}\").gain(\"{dynamics}\").pan({pan:.3}).clip(1){shaping},"
            )?;
        }
        writeln!(output, ")\n")?;
        track_names.push(id);
    }
    if track_names.is_empty() {
        output.push_str("silence\n");
    } else {
        writeln!(output, "stack({})", track_names.join(", "))?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::parse_score;

    #[test]
    fn overlap_tails_and_rest_positions_are_preserved() {
        let long = Note {
            tick: 100,
            length: 400,
            midi: 60,
            velocity: 80,
        };
        let answer = Note {
            tick: 800,
            length: 150,
            midi: 74,
            velocity: 127,
        };
        assert_eq!(
            voice_patterns(&[&long, &answer], 1000, 100),
            (
                "~@2 60@8 ~@6 74@3 ~".into(),
                "~@2 0.30236@8 ~@6 0.48000@3 ~".into()
            )
        );
        let score = parse_score(include_bytes!("../examples/scores/quiet-orbit.json")).unwrap();
        let code = export(&score, Palette::Clear).unwrap();
        assert!(code.contains("setcpm(112 * 960 / 15360)"));
        let chords = code
            .split("const track2")
            .nth(1)
            .unwrap()
            .split("const track3")
            .next()
            .unwrap();
        assert_eq!(chords.matches("note(").count(), 3);
        assert!(code.ends_with("stack(track1, track2, track3)\n"));
    }

    #[test]
    fn palette_changes_fx_not_pitch_and_untrusted_labels_never_enter_code() {
        let mut score = parse_score(include_bytes!("../examples/scores/quiet-orbit.json")).unwrap();
        let clear = export(&score, Palette::Clear).unwrap();
        score.tracks[0].name = "bad \" ); fetch('outside');".into();
        assert_eq!(export(&score, Palette::Clear).unwrap(), clear);
        let dark = export(&score, Palette::Nocturne).unwrap();
        let pitches = |code: &str| {
            code.lines()
                .filter_map(|s| s.split_once("note(\""))
                .map(|(_, s)| s.split_once('"').unwrap().0.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(pitches(&clear), pitches(&dark));
        assert!(dark.contains(".room(0.46)"));
        for track in &mut score.tracks {
            track.notes.clear();
        }
        assert!(export(&score, Palette::Pulse)
            .unwrap()
            .ends_with("silence\n"));
    }
}
