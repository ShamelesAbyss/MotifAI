//! Offline evidence for original MotifAI audio. No terminal, JS, model, device,
//! or network is initialized by this executable.
use std::{env, fs::OpenOptions, io::{Read, Write}, path::Path};

use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;

#[path = "motif_audio/score.rs"]
mod score;

const MAX_SCORE_BYTES: u64 = 512 * 1024;

const RATE: u32 = 48_000;
const MAX_WAV_BYTES: u64 = 64 * 1024 * 1024;
const TAU: f64 = std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, Serialize)]
struct ChannelEvidence {
    peak: f64,
    rms: f64,
    dc: f64,
    clipped_samples: u64,
}

#[derive(Debug, Serialize)]
struct AudioEvidence {
    sample_rate: u32,
    frames: u64,
    duration_seconds: f64,
    quiet_frame_fraction: f64,
    quiet_threshold_dbfs: f64,
    channels: Vec<ChannelEvidence>,
    stereo_correlation: Option<f64>,
}

#[derive(Default, Clone, Copy)]
struct Running {
    peak: f64,
    sum: f64,
    squares: f64,
    clips: u64,
}

fn inspect(bytes: &[u8]) -> Result<AudioEvidence> {
    ensure!(bytes.len() as u64 <= MAX_WAV_BYTES, "WAV exceeds the inspection size limit");
    ensure!(bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE", "expected a RIFF/WAVE file");
    let limit = usize::try_from(le_u32(&bytes[4..8])).context("invalid RIFF length")?.checked_add(8).context("invalid RIFF length")?;
    ensure!(limit == bytes.len(), "RIFF length does not match the file");
    let (mut position, mut format, mut data) = (12, None, None);
    while position < limit {
        ensure!(limit - position >= 8, "truncated WAV chunk header");
        let id = &bytes[position..position + 4];
        let length = le_u32(&bytes[position + 4..position + 8]) as usize;
        let start = position + 8;
        let end = start.checked_add(length).context("invalid WAV chunk size")?;
        ensure!(end <= limit, "truncated WAV chunk");
        match id {
            b"fmt " => ensure!(format.replace(&bytes[start..end]).is_none(), "duplicate WAV format"),
            b"data" => ensure!(data.replace(&bytes[start..end]).is_none(), "duplicate WAV audio"),
            _ => {}
        }
        position = end.checked_add(length % 2).context("invalid WAV padding")?;
        ensure!(position <= limit, "missing WAV chunk padding");
    }
    let f = format.context("missing WAV format")?;
    let pcm = data.context("missing WAV audio")?;
    ensure!(f.len() >= 16 && le_u16(&f[..2]) == 1 && le_u16(&f[14..16]) == 16, "only signed PCM16 WAV is supported");
    let count = usize::from(le_u16(&f[2..4]));
    let rate = le_u32(&f[4..8]);
    ensure!((1..=2).contains(&count) && (8_000..=192_000).contains(&rate), "unsupported channel count or sample rate");
    let stride = count * 2;
    ensure!(usize::from(le_u16(&f[12..14])) == stride && le_u32(&f[8..12]) == rate * stride as u32, "inconsistent PCM format");
    ensure!(!pcm.is_empty() && pcm.len() % stride == 0, "expected complete, nonempty audio frames");
    let frames = (pcm.len() / stride) as u64;
    let n = frames as f64;
    let mut running = [Running::default(); 2];
    let mut cross = 0.0;
    let mut quiet = 0_u64;
    for frame in pcm.chunks_exact(stride) {
        let mut samples = [0.0_f64; 2];
        for (channel, pair) in frame.chunks_exact(2).enumerate() {
            let value = i16::from_le_bytes([pair[0], pair[1]]);
            let normal = f64::from(value) / 32768.0;
            samples[channel] = normal;
            let r = &mut running[channel];
            r.peak = r.peak.max(normal.abs());
            r.sum += normal;
            r.squares += normal * normal;
            r.clips += u64::from(value == i16::MIN || value == i16::MAX);
        }
        cross += samples[0] * samples[1];
        quiet += u64::from(samples.iter().all(|s| s.abs() <= 0.001));
    }
    let a = running[0];
    let b = running[1];
    let denominator = ((a.squares - a.sum.powi(2) / n).max(0.0) * (b.squares - b.sum.powi(2) / n).max(0.0)).sqrt();
    Ok(AudioEvidence {
        sample_rate: rate,
        frames,
        duration_seconds: n / f64::from(rate),
        quiet_frame_fraction: quiet as f64 / n,
        quiet_threshold_dbfs: -60.0,
        channels: running[..count].iter().map(|r| ChannelEvidence {
            peak: r.peak,
            rms: (r.squares / n).sqrt(),
            dc: r.sum / n,
            clipped_samples: r.clips,
        }).collect(),
        stereo_correlation: (count == 2 && denominator > 0.0)
            .then(|| ((cross - a.sum * b.sum / n) / denominator).clamp(-1.0, 1.0)),
    })
}

fn le_u16(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

fn le_u32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn wav_stereo(frames: impl IntoIterator<Item = [i16; 2]>) -> Vec<u8> {
    let mut pcm = Vec::new();
    for frame in frames {
        for value in frame {
            pcm.extend(value.to_le_bytes());
        }
    }
    let length = pcm.len() as u32; // internal bounded original fixtures only
    let mut wav = Vec::with_capacity(44 + pcm.len());
    wav.extend(b"RIFF");
    wav.extend((36 + length).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((4 * RATE).to_le_bytes());
    wav.extend(4_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(length.to_le_bytes());
    wav.extend(pcm);
    wav
}

fn fixture() -> Vec<u8> {
    const NOTES: [(f64, f64, f64); 6] = [
        (0.00, 261.626, -0.65),
        (0.24, 311.127, 0.65),
        (0.48, 391.995, -0.25),
        (0.72, 466.164, 0.45),
        (0.96, 523.251, -0.50),
        (1.18, 391.995, 0.30),
    ];
    wav_stereo((0..2 * RATE).map(|sample| {
        let t = f64::from(sample) / f64::from(RATE);
        let mut channels = [0.0_f64; 2];
        for (start, hz, pan) in NOTES {
            let age = t - start;
            if !(0.0..0.70).contains(&age) {
                continue;
            }
            let envelope = (age / 0.014).min(1.0) * (1.0 - age / 0.70).powi(2);
            let phase = TAU * hz * age;
            let voice = 0.23 * envelope * (phase.sin() + 0.22 * (phase * 2.0).sin() + 0.08 * (phase * 3.0).sin());
            channels[0] += voice * ((1.0 - pan) * 0.5).sqrt();
            channels[1] += voice * ((1.0 + pan) * 0.5).sqrt();
        }
        channels.map(|s| (s.clamp(-1.0, 1.0) * 32767.0).round() as i16)
    }))
}

fn read_bounded(path: &Path, cap: u64) -> Result<Vec<u8>> {
    // Reject special files before open; verify again on the opened handle.
    ensure!(std::fs::metadata(path)?.is_file(), "expected a regular input file");
    let file = std::fs::File::open(path).with_context(|| format!("open {}", path.display()))?;
    let meta = file.metadata()?;
    ensure!(meta.is_file() && meta.len() <= cap, "input is not a regular file or exceeds the size limit");
    let mut bytes = Vec::new();
    file.take(cap + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= cap, "input exceeds the size limit");
    Ok(bytes)
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut output = OpenOptions::new().write(true).create_new(true).open(path)
        .with_context(|| format!("create {} without replacing existing files", path.display()))?;
    output.write_all(bytes)?;
    output.sync_all()?;
    Ok(())
}

const HELP: &str = "motif-audio render-fixture OUTPUT.wav\n\
motif-audio inspect INPUT.wav\n\
motif-audio render-score SCORE.json OUTPUT.wav\n\
motif-audio render-track SCORE.json TRACK OUTPUT.wav\n\
motif-audio export-midi SCORE.json OUTPUT.mid\n\
motif-audio vary-score SCORE.json TRACK SEED OUTPUT.json";

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let report = match args.as_slice() {
        [command] if command == "--help" || command == "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        [command, path] if command == "render-fixture" => {
            let bytes = fixture();
            let evidence = inspect(&bytes)?;
            write_new(Path::new(path), &bytes)?;
            serde_json::to_value(evidence)?
        }
        [command, path] if command == "inspect" => {
            serde_json::to_value(inspect(&read_bounded(Path::new(path), MAX_WAV_BYTES)?)?)?
        }
        [command, source, path] if command == "render-score" => {
            render_score(Path::new(source), Path::new(path), None)?
        }
        [command, source, name, path] if command == "render-track" => {
            render_score(Path::new(source), Path::new(path), Some(name.to_str().context("track name must be valid UTF-8")?))?
        }
        [command, source, output] if command == "export-midi" => {
            let bytes = read_score(Path::new(source))?.to_midi(RATE)?;
            write_new(Path::new(output), &bytes)?;
            serde_json::json!({"format": 1, "bytes": bytes.len()})
        }
        [command, source, name, seed, output] if command == "vary-score" => {
            let name = name.to_str().context("track name must be valid UTF-8")?;
            let seed = seed.to_str().context("seed must be an unsigned integer")?.parse::<u64>()?;
            let mut score = read_score(Path::new(source))?;
            let changed = score.vary_track(name, seed, RATE)?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&score)?)?;
            serde_json::json!({"track": name, "seed": seed, "notes_varied": changed})
        }
        _ => bail!("usage:\n{HELP}"),
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn read_score(source: &Path) -> Result<score::Score> {
    serde_json::from_slice(&read_bounded(source, MAX_SCORE_BYTES)?).context("invalid Motif Score JSON")
}

fn render_score(source: &Path, output: &Path, solo: Option<&str>) -> Result<serde_json::Value> {
    let score = read_score(source)?;
    let rendered = score.render(RATE, solo)?;
    let wav = wav_stereo(rendered.pcm);
    let evidence = inspect(&wav)?;
    write_new(output, &wav)?;
    Ok(serde_json::json!({
        "track": solo,
        "over_range_samples": rendered.over_range_samples,
        "audio": evidence,
    }))
}

fn main() -> Result<()> {
    run()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_fixture_is_reproducible_audible_and_unclipped() {
        let bytes = fixture();
        assert_eq!(bytes, fixture());
        let report = inspect(&bytes).unwrap();
        assert_eq!(report.frames, u64::from(2 * RATE));
        assert_eq!(report.duration_seconds, 2.0);
        assert!(report.quiet_frame_fraction < 0.5);
        assert!(report.channels.iter().all(|c| c.rms > 0.02 && c.peak < 0.9 && c.clipped_samples == 0));
        assert!(report.stereo_correlation.unwrap() < 0.99);
    }

    #[test]
    fn silence_and_full_scale_are_distinct() {
        let zero = inspect(&wav_stereo([[0; 2]; 64])).unwrap();
        assert_eq!(zero.quiet_frame_fraction, 1.0);
        assert_eq!(zero.stereo_correlation, None);
        let clipped = inspect(&wav_stereo([[i16::MIN, i16::MAX]; 64])).unwrap();
        assert_eq!(clipped.quiet_frame_fraction, 0.0);
        assert!(clipped.channels.iter().all(|c| c.clipped_samples == 64));
    }

    #[test]
    fn signed_stereo_correlation_matches_inverse_signal() {
        let w = wav_stereo([[1000, -1000], [-1000, 1000], [2000, -2000]]);
        assert!((inspect(&w).unwrap().stereo_correlation.unwrap() + 1.0).abs() < 1e-12);
    }

    #[test]
    fn rejects_truncated_and_partial_frames() {
        let mut w = wav_stereo([[100, 200]; 8]);
        w.pop();
        assert!(inspect(&w).is_err());
        w.push(0); // the odd data chunk has padding but is not frame aligned
        w[4..8].copy_from_slice(&68_u32.to_le_bytes());
        w[40..44].copy_from_slice(&31_u32.to_le_bytes());
        assert!(inspect(&w).is_err());
    }
}
