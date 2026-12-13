//! Stitch two non-destructive excerpts on a quarter-note boundary.
use crate::{
    audio::RATE,
    scenes::{self, Dynamics},
    score::Score,
};
use anyhow::{Context, Result};

const BEAT: u32 = 960;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Phrase {
    pub first: u32,
    pub last: u32,
    pub dynamics: Dynamics,
}

impl Phrase {
    pub fn parse(spec: &str) -> Result<Self> {
        let (bars, curve) = spec.split_once(':').context("expected FIRST-LAST:CURVE")?;
        let (first, last) = bars.split_once('-').context("expected FIRST-LAST:CURVE")?;
        Ok(Self {
            first: first.parse()?,
            last: last.parse()?,
            dynamics: Dynamics::parse(curve)?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Transition {
    Tight,
    Breath,
}

impl Transition {
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "tight" => Ok(Self::Tight),
            "breath" => Ok(Self::Breath),
            _ => anyhow::bail!("transition must be tight or breath"),
        }
    }
}

pub struct Relay {
    pub score: Score,
    pub second_start_tick: u32,
    pub transition_ticks: u32,
}

pub fn join(
    source: &Score,
    first: Phrase,
    second: Phrase,
    transition: Transition,
) -> Result<Relay> {
    let mut a = scenes::perform(source, first.first, first.last, first.dynamics)?;
    let b = scenes::perform(source, second.first, second.last, second.dynamics)?;
    let a_length = a.length_ticks;
    let start = a_length.div_ceil(BEAT) * BEAT
        + if transition == Transition::Breath {
            BEAT
        } else {
            0
        };
    for (left, right) in a.tracks.iter_mut().zip(b.tracks) {
        left.notes.extend(right.notes.into_iter().map(|mut n| {
            n.tick += start;
            n
        }));
    }
    a.length_ticks = start + b.length_ticks;
    a.validate(RATE)
        .context("combined performance exceeds the score limits")?;
    Ok(Relay {
        score: a,
        second_start_tick: start,
        transition_ticks: start - a_length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{audio::parse_score, strudel_bridge::Palette, strudel_return};

    #[test]
    fn reordered_phrases_and_breath_keep_exact_timing_and_routing() {
        let source = parse_score(include_bytes!(
            "../examples/scores/mosaic-amethyst-return.json"
        ))
        .unwrap();
        let original = source.clone();
        let a = Phrase::parse("5-6:build").unwrap();
        let b = Phrase::parse("1-2:swell").unwrap();
        let relay = join(&source, a, b, Transition::Breath).unwrap();
        assert_eq!(
            (
                relay.second_start_tick,
                relay.transition_ticks,
                relay.score.length_ticks
            ),
            (8640, 960, 16320)
        );
        let x = scenes::perform(&source, 5, 6, Dynamics::Build).unwrap();
        let y = scenes::perform(&source, 1, 2, Dynamics::Swell).unwrap();
        for ((track, left), right) in relay.score.tracks.iter().zip(&x.tracks).zip(&y.tracks) {
            assert_eq!(
                (&track.name, track.gain, track.pan, track.instrument),
                (&left.name, left.gain, left.pan, left.instrument)
            );
            assert_eq!(&track.notes[..left.notes.len()], &left.notes);
            let mut pulled = track.notes[left.notes.len()..].to_vec();
            for n in &mut pulled {
                n.tick -= relay.second_start_tick;
            }
            assert_eq!(pulled, right.notes);
        }
        assert_eq!(source, original);
        assert_eq!(
            join(&source, a, b, Transition::Tight)
                .unwrap()
                .second_start_tick,
            7680
        );
        let encoded = strudel_return::export_snapshot(&relay.score, Palette::Nocturne).unwrap();
        assert_eq!(
            strudel_return::import(encoded.as_bytes()).unwrap().0,
            relay.score
        );
        let rendered = relay.score.render(RATE, None).unwrap();
        assert_eq!(rendered.over_range_samples, 0);
        let whole = Phrase::parse("1-8:original").unwrap();
        assert!(join(&source, whole, whole, Transition::Tight).is_err());
    }

    #[test]
    fn partial_final_bar_is_padded_and_bad_specs_are_rejected() {
        let mut source = parse_score(include_bytes!(
            "../examples/scores/mosaic-amethyst-return.json"
        ))
        .unwrap();
        source.length_ticks = 4_100;
        for track in &mut source.tracks {
            track.notes.clear();
        }
        let p = Phrase::parse("2-2:original").unwrap();
        let q = Phrase::parse("1-1:original").unwrap();
        let r = join(&source, p, q, Transition::Tight).unwrap();
        assert_eq!(
            (
                r.second_start_tick,
                r.transition_ticks,
                r.score.length_ticks
            ),
            (960, 700, 4800)
        );
        assert!(Phrase::parse("1-2:dynamic-code").is_err());
        assert!(Transition::parse("arbitrary").is_err());
        assert!(join(
            &source,
            Phrase::parse("0-9:build").unwrap(),
            q,
            Transition::Tight
        )
        .is_err());
    }
}
