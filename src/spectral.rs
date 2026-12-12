//! Bounded waveform and windowed spectral measurements of decoded audio.
use std::f64::consts::TAU;

use anyhow::Result;
use serde::Serialize;

use crate::audio::{parse_pcm, AudioEvidence};

const FFT_SIZE: usize = 2048;
const MAX_WINDOWS: usize = 12;
const ENVELOPE_POINTS: usize = 176;
const BAND_EDGES: [f64; 6] = [60.0, 250.0, 1000.0, 4000.0, 10000.0, 20000.0];

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Envelope {
    pub min: f32,
    pub max: f32,
}

#[derive(Debug, Serialize)]
pub struct Band {
    pub low_hz: f64,
    pub high_hz: f64,
    pub power_fraction: f64,
}

#[derive(Debug, Serialize)]
pub struct Observation {
    pub level: AudioEvidence,
    pub waveform: Vec<Vec<Envelope>>,
    pub bands: Vec<Band>,
    pub centroid_hz: Option<f64>,
    pub strongest_bin_hz: Option<f64>,
    pub fft_size: usize,
    pub spectral_windows: usize,
}

pub fn observe(bytes: &[u8]) -> Result<Observation> {
    let (rate, channels, pcm) = parse_pcm(bytes)?;
    let level = crate::audio::inspect(bytes)?;
    let stride = channels * 2;
    let frames = pcm.len() / stride;
    let sample = |frame: usize, channel: usize| {
        let at = frame * stride + channel * 2;
        f64::from(i16::from_le_bytes([pcm[at], pcm[at + 1]])) / 32768.0
    };
    let num_points = frames.min(ENVELOPE_POINTS);
    let mut waveform = vec![vec![Envelope::default(); num_points]; channels];
    for (c, envelopes) in waveform.iter_mut().enumerate() {
        for (i, point) in envelopes.iter_mut().enumerate() {
            let begin = (i as u64 * frames as u64 / num_points as u64) as usize;
            let end = ((i + 1) as u64 * frames as u64 / num_points as u64) as usize;
            let mut bounds = (1.0_f32, -1.0_f32);
            for f in begin..end {
                let s = sample(f, c) as f32;
                bounds = (bounds.0.min(s), bounds.1.max(s));
            }
            *point = Envelope {
                min: bounds.0,
                max: bounds.1,
            };
        }
    }

    let windows = frames.div_ceil(FFT_SIZE).min(MAX_WINDOWS);
    let window_len = FFT_SIZE.min(frames);
    let mut aggregate = vec![0.0; FFT_SIZE / 2 + 1];
    let mut work = [(0.0, 0.0); FFT_SIZE];
    for i in 0..windows {
        let begin = if windows > 1 {
            i * (frames - window_len) / (windows - 1)
        } else {
            0
        };
        for c in 0..channels {
            let avg =
                (0..window_len).map(|k| sample(begin + k, c)).sum::<f64>() / window_len as f64;
            work.fill((0.0, 0.0));
            for (k, point) in work[..window_len].iter_mut().enumerate() {
                let taper = if window_len <= 2 {
                    1.0
                } else {
                    (1.0 - (TAU * k as f64 / (window_len - 1) as f64).cos()) * 0.5
                };
                point.0 = (sample(begin + k, c) - avg) * taper;
            }
            fft(&mut work);
            // Sum channel power, not channel amplitudes, so opposite-polarity
            // channels do not cancel in the analysis.
            for (k, energy) in aggregate.iter_mut().enumerate().skip(1) {
                let (real, imaginary) = work[k];
                let factor = if k == FFT_SIZE / 2 { 1.0 } else { 2.0 };
                *energy += factor * (real * real + imaginary * imaginary);
            }
        }
    }
    let nyquist = f64::from(rate) / 2.0;
    let mut bands = Vec::new();
    let mut low = 0.0;
    for high in BAND_EDGES.into_iter().chain([nyquist]) {
        let high = high.min(nyquist);
        if high > low {
            bands.push(Band {
                low_hz: low,
                high_hz: high,
                power_fraction: 0.0,
            });
            low = high;
        }
    }
    let total = aggregate.iter().sum::<f64>();
    let mut moment = 0.0;
    let mut strongest = (0.0, 0.0);
    if total > 0.0 {
        for (k, power) in aggregate.into_iter().enumerate().skip(1) {
            let hz = f64::from(rate) * k as f64 / FFT_SIZE as f64;
            let fraction = power / total;
            if let Some(band) = bands
                .iter_mut()
                .find(|b| hz >= b.low_hz && (hz < b.high_hz || b.high_hz == nyquist))
            {
                band.power_fraction += fraction;
            }
            moment += hz * fraction;
            if power > strongest.0 {
                strongest = (power, hz);
            }
        }
    }
    Ok(Observation {
        level,
        waveform,
        bands,
        centroid_hz: (total > 0.0).then_some(moment),
        strongest_bin_hz: (total > 0.0).then_some(strongest.1),
        fft_size: FFT_SIZE,
        spectral_windows: windows,
    })
}

// In-place radix-2 FFT. Twiddles are prepared once per stage.
fn fft(values: &mut [(f64, f64); FFT_SIZE]) {
    for i in 1..FFT_SIZE {
        let j = i.reverse_bits() >> (usize::BITS - FFT_SIZE.trailing_zeros());
        if i < j {
            values.swap(i, j);
        }
    }
    let mut span = 2;
    while span <= FFT_SIZE {
        let half = span / 2;
        let delta = -TAU / span as f64;
        let (step_im, step_re) = delta.sin_cos();
        for items in values.chunks_exact_mut(span) {
            let (mut wr, mut wi) = (1.0, 0.0);
            for j in 0..half {
                let (ar, ai) = items[j];
                let (br, bi) = items[j + half];
                let (tr, ti) = (wr * br - wi * bi, wr * bi + wi * br);
                items[j] = (ar + tr, ai + ti);
                items[j + half] = (ar - tr, ai - ti);
                (wr, wi) = (wr * step_re - wi * step_im, wr * step_im + wi * step_re);
            }
        }
        span *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{wav_stereo, RATE};

    #[test]
    fn measures_a_bin_centered_tone_without_stereo_cancellation() {
        let wav = wav_stereo((0..8192).map(|i| {
            let a = ((TAU * 20.0 * i as f64 / FFT_SIZE as f64).sin() * 12000.0) as i16;
            [a, -a]
        }));
        let o = observe(&wav).unwrap();
        assert_eq!(o.strongest_bin_hz, Some(468.75));
        assert!((o.centroid_hz.unwrap() - 468.75).abs() < 1.0);
        assert!(
            o.bands
                .iter()
                .find(|b| b.low_hz == 250.0)
                .unwrap()
                .power_fraction
                > 0.98
        );
        assert!((o.bands.iter().map(|b| b.power_fraction).sum::<f64>() - 1.0).abs() < 1e-9);
        assert!(o.waveform[0].iter().any(|p| p.min < -0.3 && p.max > 0.3));
        assert_eq!(o.level.sample_rate, RATE);
    }

    #[test]
    fn silence_does_not_invent_a_dominant_frequency() {
        let wav = wav_stereo([[0; 2]; 9]);
        let o = observe(&wav).unwrap();
        assert_eq!(o.strongest_bin_hz, None);
        assert_eq!(o.centroid_hz, None);
        assert_eq!(o.spectral_windows, 1);
        assert!(o.bands.iter().all(|b| b.power_fraction == 0.0));
    }

    #[test]
    fn rejects_invalid_sources_through_shared_parser() {
        assert!(observe(b"not RIFF").is_err());
    }
}
