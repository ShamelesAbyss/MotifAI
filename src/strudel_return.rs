//! A bounded data-only return path from Strudel into an editable native score.
use anyhow::{bail, ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::{
    audio::{parse_score, RATE},
    score::{Instrument, Note, Score, Track},
    strudel_bridge::{export, Palette},
};

pub const MAX_IMPORT_BYTES: usize = 512 * 1024;
const HEADER: &str = "// MotifAI round-trip v1 ";
const MAX_VOICES: usize = 16;
const MAX_SEGMENTS: usize = 4096;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    MotifSnapshot,
    StaticNotes,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Self::MotifSnapshot => "exact Motif snapshot",
            Self::StaticNotes => "static Strudel notes",
        }
    }
}

/// Include the exact native score only in an explicitly requested local export.
/// The plain browser/export path remains free of private track labels.
pub fn export_snapshot(score: &Score, palette: Palette) -> Result<String> {
    let script = export(score, palette)?;
    let json = serde_json::to_vec(score)?;
    let file = format!(
        "{HEADER}{} {}\n{script}",
        palette.label().to_ascii_lowercase(),
        STANDARD.encode(json)
    );
    ensure!(
        file.len() <= MAX_IMPORT_BYTES,
        "round-trip file exceeds import size limit"
    );
    Ok(file)
}

pub fn import(input: &[u8]) -> Result<(Score, Origin)> {
    ensure!(
        input.len() <= MAX_IMPORT_BYTES,
        "Strudel import exceeds 512 KiB"
    );
    let raw = std::str::from_utf8(input).context("Strudel file must be valid UTF-8")?;
    let normalized = raw.replace("\r\n", "\n");
    let source = normalized.strip_prefix('\u{feff}').unwrap_or(&normalized);
    if let Some(header) = source.strip_prefix(HEADER) {
        let (meta, code) = header.split_once('\n').context("missing snapshot source")?;
        let (palette, payload) = meta.split_once(' ').context("invalid snapshot header")?;
        let palette = Palette::parse(palette)?;
        let bytes = STANDARD.decode(payload).context("invalid embedded score")?;
        let score = parse_score(&bytes).context("invalid embedded Motif score")?;
        ensure!(
            code.strip_suffix('\n').unwrap_or(code)
                == export(&score, palette)?.trim_end_matches('\n'),
            "Strudel code differs from the embedded score; import the matching original snapshot or use the static note subset"
        );
        return Ok((score, Origin::MotifSnapshot));
    }
    Ok((import_static(source)?, Origin::StaticNotes))
}

fn take<'a>(input: &mut &'a str, prefix: &str) -> Result<()> {
    *input = input
        .trim_start()
        .strip_prefix(prefix)
        .with_context(|| format!("expected {prefix:?} in the static Strudel subset"))?;
    Ok(())
}

fn number<T: std::str::FromStr>(input: &mut &str) -> Result<T> {
    let s = input.trim_start();
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    ensure!(n > 0 && n <= 10, "expected a bounded unsigned integer");
    *input = &s[n..];
    s[..n]
        .parse()
        .map_err(|_| anyhow::anyhow!("integer out of range"))
}

fn note_voice(input: &mut &str, length_ticks: u32, total: &mut usize) -> Result<Vec<Note>> {
    take(input, "note")?;
    take(input, "(")?;
    take(input, "\"")?;
    let (mini, tail) = input.split_once('"').context("unterminated note literal")?;
    *input = tail;
    take(input, ")")?;

    let mut segments = Vec::new();
    let mut weights = 0u64;
    for token in mini.split_ascii_whitespace() {
        *total += 1;
        ensure!(*total <= MAX_SEGMENTS, "too many static pattern segments");
        let (pitch, weight) = if let Some((pitch, weight)) = token.split_once('@') {
            ensure!(
                !weight.is_empty()
                    && weight.len() <= 6
                    && weight.bytes().all(|b| b.is_ascii_digit()),
                "expected a positive integer weight after @"
            );
            (pitch, weight.parse::<u32>()?)
        } else {
            (token, 1)
        };
        ensure!(weight > 0, "segment weights must be positive");
        let midi = if pitch == "~" {
            None
        } else {
            ensure!(
                !pitch.is_empty() && pitch.len() <= 3 && pitch.bytes().all(|b| b.is_ascii_digit()),
                "expected MIDI pitch 0–127 or a rest (~); nested or dynamic patterns are unsupported"
            );
            let midi = pitch.parse::<u8>()?;
            ensure!(midi <= 127, "MIDI pitch must be 0–127");
            Some(midi)
        };
        segments.push((midi, u64::from(weight)));
        weights += u64::from(weight);
    }
    ensure!(weights > 0, "empty note literal");
    let end = u64::from(length_ticks);
    let mut offset = 0;
    let mut notes = Vec::new();
    for (pitch, weight) in segments {
        let next = offset + weight;
        let start_num = offset * end;
        let end_num = next * end;
        // Keep exported rhythmic boundaries exact; reject rather than quantize.
        ensure!(
            start_num.is_multiple_of(weights) && end_num.is_multiple_of(weights),
            "a static pattern boundary falls between native score ticks"
        );
        if let Some(midi) = pitch {
            notes.push(Note {
                tick: (start_num / weights) as u32,
                length: ((end_num - start_num) / weights) as u32,
                midi,
                velocity: 100,
            });
        }
        offset = next;
    }
    Ok(notes)
}

fn import_static(mut input: &str) -> Result<Score> {
    take(&mut input, "setcpm")?;
    take(&mut input, "(")?;
    let bpm = number::<u16>(&mut input)?;
    take(&mut input, "*")?;
    ensure!(
        number::<u32>(&mut input)? == 960,
        "static import requires 960 ticks per quarter note"
    );
    take(&mut input, "/")?;
    let length_ticks = number::<u32>(&mut input)?;
    take(&mut input, ")")?;
    ensure!(
        (30..=300).contains(&bpm) && (1..=144_000).contains(&length_ticks),
        "static import requires 30–300 BPM and a positive, bounded cycle"
    );
    if let Some(rest) = input.trim_start().strip_prefix(';') {
        input = rest;
    }
    let mut tracks = Vec::new();
    let mut total = 0;
    let stacked = if let Some(rest) = input.trim_start().strip_prefix("stack") {
        input = rest;
        take(&mut input, "(")?;
        true
    } else {
        false
    };
    loop {
        ensure!(tracks.len() < MAX_VOICES, "too many static voices");
        let notes = note_voice(&mut input, length_ticks, &mut total)?;
        tracks.push(Track {
            name: format!("Strudel voice {}", tracks.len() + 1),
            instrument: Instrument::Sine,
            gain: 50,
            pan: 0,
            notes,
        });
        if !stacked {
            break;
        }
        if let Some(rest) = input.trim_start().strip_prefix(',') {
            input = rest;
        } else {
            take(&mut input, ")")?;
            break;
        }
    }
    let rest = input.trim();
    if !rest.is_empty() && rest != ";" {
        bail!("unexpected Strudel code after the static pattern; no script was executed");
    }
    let score = Score {
        version: 1,
        bpm,
        length_ticks,
        tracks,
    };
    score.render_constraints(RATE)?;
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restores_exact_named_score_including_unsorted_overlaps_and_muted_tracks() {
        let mut score = parse_score(include_bytes!("../examples/scores/quiet-orbit.json")).unwrap();
        score.tracks[0].name = "Glass / 琴".to_owned();
        score.tracks[0].notes.reverse();
        score.tracks[1].gain = 0;
        score.tracks[2].notes.clear();
        for palette in Palette::ALL {
            let code = export_snapshot(&score, palette)
                .unwrap()
                .replace('\n', "\r\n");
            assert_eq!(
                import(code.as_bytes()).unwrap(),
                (score.clone(), Origin::MotifSnapshot)
            );
        }
    }

    #[test]
    fn exact_snapshot_rejects_stale_metadata_and_appended_code() {
        let score = parse_score(include_bytes!("../examples/scores/quiet-orbit.json")).unwrap();
        let source = export_snapshot(&score, Palette::Pulse).unwrap();
        assert!(import(source.replace("setcpm(112", "setcpm(113").as_bytes()).is_err());
        assert!(import(format!("{source}fetch('https://example.invalid')\n").as_bytes()).is_err());
        assert!(import(&vec![b' '; MAX_IMPORT_BYTES + 1]).is_err());
    }

    #[test]
    fn static_weighted_rests_and_concurrent_voices_have_exact_ticks() {
        let source = b"setcpm(120 * 960 / 3840)\nstack(note(\"60@2 ~ 67\"), note(\"~ 48@3\"))";
        let (s, origin) = import(source).unwrap();
        assert_eq!(origin, Origin::StaticNotes);
        assert_eq!((s.bpm, s.length_ticks, s.tracks.len()), (120, 3840, 2));
        assert_eq!(
            s.tracks[0]
                .notes
                .iter()
                .map(|n| (n.tick, n.length, n.midi))
                .collect::<Vec<_>>(),
            vec![(0, 1920, 60), (2880, 960, 67)]
        );
        assert_eq!(
            (s.tracks[1].notes[0].tick, s.tracks[1].notes[0].length),
            (960, 2880)
        );
        assert!(s
            .render(RATE, None)
            .unwrap()
            .pcm
            .iter()
            .any(|frame| *frame != [0, 0]));
    }

    #[test]
    fn rejects_unrepresentable_timing_and_out_of_subset_code() {
        for code in [
            "setcpm(120*960/10) note(\"60 61 62\")",
            "setcpm(120*960/3840) note(\"60@0\")",
            "setcpm(120*960/3840) note(\"[60 62]\")",
            "setcpm(120*960/3840) note(\"128\")",
            "setcpm(120*960/3840) note(\"60\").fast(2)",
            "setcpm(120*960/3840) note(window.location.href)",
            "setcpm(120*960/3840) note(\"60\") /* trailing */",
        ] {
            assert!(import(code.as_bytes()).is_err(), "accepted {code}");
        }
    }
}
