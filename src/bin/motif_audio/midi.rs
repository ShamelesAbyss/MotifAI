//! Standard MIDI File (SMF) format 1 export for the native note score.
use anyhow::{ensure, Context, Result};

use super::{Instrument, Score, PPQ};

pub(super) fn encode(score: &Score, rate: u32) -> Result<Vec<u8>> {
    score.validate(rate)?;
    ensure!(
        score.tracks.len() <= 15,
        "MIDI export supports 15 melodic tracks (channel 10 is reserved)"
    );
    let mut file = Vec::new();
    file.extend(b"MThd");
    file.extend(6_u32.to_be_bytes());
    file.extend(1_u16.to_be_bytes());
    file.extend(((score.tracks.len() + 1) as u16).to_be_bytes());
    file.extend((PPQ as u16).to_be_bytes());

    let micros = (60_000_000 + u32::from(score.bpm) / 2) / u32::from(score.bpm);
    let tempo = micros.to_be_bytes();
    let mut conductor = vec![0, 0xff, 0x51, 3, tempo[1], tempo[2], tempo[3]];
    end_track(&mut conductor, score.length_ticks)?;
    chunk(&mut file, &conductor)?;

    for (index, track) in score.tracks.iter().enumerate() {
        // Channel 10 (index 9) is conventionally used for percussion.
        let channel = (index + usize::from(index >= 9)) as u8;
        let mut events = Vec::with_capacity(track.notes.len() * 2);
        for note in &track.notes {
            events.push((note.tick, true, note.midi, note.velocity));
            events.push((note.tick + note.length, false, note.midi, 0));
        }
        // At the same tick a note-off must precede a retrigger of the same pitch.
        events.sort_unstable();
        let mut data = vec![0, 0xff, 0x03];
        vlq(&mut data, track.name.len() as u32)?;
        data.extend(track.name.as_bytes());
        let program = match track.instrument {
            Instrument::Sine => 80, // GM lead; not a native synth timbre promise.
            Instrument::Glass => 9, // Glockenspiel.
            Instrument::Reed => 20, // Reed organ.
        };
        let volume = (u16::from(track.gain) * 127 + 50) / 100;
        let pan = ((i16::from(track.pan) + 100) * 127 + 100) / 200;
        data.extend([0, 0xc0 | channel, program]);
        data.extend([0, 0xb0 | channel, 7, volume as u8]);
        data.extend([0, 0xb0 | channel, 10, pan as u8]);
        let mut last_tick = 0;
        let mut sounding = [false; 128];
        for (tick, on, key, velocity) in events {
            let active = &mut sounding[usize::from(key)];
            ensure!(
                !on || !*active,
                "overlapping MIDI pitch {key} in {:?}; shorten one of the notes before export",
                track.name
            );
            *active = on;
            vlq(&mut data, tick - last_tick)?;
            data.extend([(if on { 0x90 } else { 0x80 }) | channel, key, velocity]);
            last_tick = tick;
        }
        end_track(&mut data, score.length_ticks - last_tick)?;
        chunk(&mut file, &data)?;
    }
    Ok(file)
}

fn chunk(file: &mut Vec<u8>, data: &[u8]) -> Result<()> {
    let length = u32::try_from(data.len()).context("MIDI track too large")?;
    file.extend(b"MTrk");
    file.extend(length.to_be_bytes());
    file.extend(data);
    Ok(())
}

fn end_track(track: &mut Vec<u8>, tail: u32) -> Result<()> {
    vlq(track, tail)?;
    track.extend([0xff, 0x2f, 0]);
    Ok(())
}

fn vlq(output: &mut Vec<u8>, mut value: u32) -> Result<()> {
    ensure!(
        value <= 0x0fff_ffff,
        "MIDI delta exceeds the four-byte limit"
    );
    let mut encoded = [0; 4];
    let mut first = 3;
    encoded[first] = (value & 127) as u8;
    while {
        value >>= 7;
        value != 0
    } {
        first -= 1;
        encoded[first] = ((value & 127) as u8) | 128;
    }
    output.extend(&encoded[first..]);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::Note;

    fn score() -> Score {
        serde_json::from_str(
            r#"{"version":1,"bpm":120,"length_ticks":1920,"tracks":[
            {"name":"Bells","instrument":"glass","gain":30,"pan":0,
              "notes":[{"tick":0,"length":960,"midi":69,"velocity":95},
                       {"tick":960,"length":480,"midi":69,"velocity":88}]}]}"#,
        )
        .unwrap()
    }

    #[test]
    fn type_one_header_timing_and_retrigger_are_correct() {
        let b = encode(&score(), 48_000).unwrap();
        assert_eq!(&b[..14], b"MThd\0\0\0\x06\0\x01\0\x02\x03\xc0");
        assert!(b.windows(6).any(|v| v == [0xff, 0x51, 3, 0x07, 0xa1, 0x20]));
        assert!(b.windows(6).any(|v| v == [0x80, 69, 0, 0, 0x90, 69]));
        assert_eq!(&b[b.len() - 5..], &[0x83, 0x60, 0xff, 0x2f, 0]);
    }

    #[test]
    fn rejects_ambiguous_same_pitch_overlap() {
        let mut s = score();
        s.tracks[0].notes.push(Note {
            tick: 240,
            length: 480,
            midi: 69,
            velocity: 70,
        });
        assert!(encode(&s, 48_000)
            .unwrap_err()
            .to_string()
            .contains("overlapping MIDI pitch"));
    }

    #[test]
    fn variable_length_values_round_at_byte_boundary() {
        let mut b = Vec::new();
        for n in [0, 127, 128, 16_383, 16_384] {
            vlq(&mut b, n).unwrap();
        }
        assert_eq!(b, [0, 127, 129, 0, 255, 127, 129, 128, 0]);
        assert!(vlq(&mut b, 0x1000_0000).is_err());
    }
}
