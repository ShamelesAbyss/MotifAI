//! Sample-exact comparison: unmodified excerpt, silence, shaped excerpt.
use crate::{
    audio::{inspect, wav_stereo, AudioEvidence, RATE},
    scenes::{self, Dynamics},
    score::Score,
};
use anyhow::{ensure, Result};
use serde::Serialize;

pub const GAP_FRAMES: usize = RATE as usize * 2 / 5;

#[derive(Serialize)]
pub struct Comparison {
    pub first_bar: u32,
    pub last_bar: u32,
    pub curve: &'static str,
    pub second_start_frame: usize,
    pub gap_frames: usize,
    pub original: AudioEvidence,
    pub shaped: AudioEvidence,
    pub original_over_range_samples: u64,
    pub shaped_over_range_samples: u64,
}

pub fn render(
    source: &Score,
    first: u32,
    last: u32,
    dynamics: Dynamics,
) -> Result<(Vec<u8>, Comparison)> {
    ensure!(
        dynamics != Dynamics::Original,
        "choose build, recede, or swell for the second take"
    );
    let original = scenes::excerpt(source, first, last)?.render(RATE, None)?;
    let shaped = scenes::perform(source, first, last, dynamics)?.render(RATE, None)?;
    ensure!(
        original.pcm.len() == shaped.pcm.len(),
        "takes are not time-aligned"
    );
    let report = Comparison {
        first_bar: first,
        last_bar: last,
        curve: dynamics.label(),
        second_start_frame: original.pcm.len() + GAP_FRAMES,
        gap_frames: GAP_FRAMES,
        original: inspect(&wav_stereo(original.pcm.iter().copied()))?,
        shaped: inspect(&wav_stereo(shaped.pcm.iter().copied()))?,
        original_over_range_samples: original.over_range_samples,
        shaped_over_range_samples: shaped.over_range_samples,
    };
    let joined = wav_stereo(
        original
            .pcm
            .into_iter()
            .chain(std::iter::repeat_n([0; 2], GAP_FRAMES))
            .chain(shaped.pcm),
    );
    Ok((joined, report))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{parse_pcm, parse_score};

    #[test]
    fn takes_remain_sample_exact_with_a_measured_silent_gap() {
        let source = parse_score(include_bytes!(
            "../examples/scores/mosaic-amethyst-return.json"
        ))
        .unwrap();
        let backup = source.clone();
        let (bytes, r) = render(&source, 5, 6, Dynamics::Swell).unwrap();
        let (rate, channels, pcm) = parse_pcm(&bytes).unwrap();
        assert_eq!(
            (rate, channels, r.original.frames, r.shaped.frames),
            (48000, 2, 205714, 205714)
        );
        let raw = |profile| {
            let s = scenes::perform(&source, 5, 6, profile).unwrap();
            wav_stereo(s.render(RATE, None).unwrap().pcm)
        };
        let original = raw(Dynamics::Original);
        let shaped = raw(Dynamics::Swell);
        let first_end = r.original.frames as usize * 4;
        let second_start = r.second_start_frame * 4;
        assert_eq!(&pcm[..first_end], parse_pcm(&original).unwrap().2);
        assert_eq!(pcm[first_end..second_start].len(), 19200 * 4);
        assert!(pcm[first_end..second_start].iter().all(|b| *b == 0));
        assert_eq!(&pcm[second_start..], parse_pcm(&shaped).unwrap().2);
        assert_ne!(original, shaped);
        assert_eq!(source, backup);
        assert!(render(&source, 5, 6, Dynamics::Original).is_err());
    }
}
