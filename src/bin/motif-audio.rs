use anyhow::{bail, Context, Result};
use std::{env, path::Path};
use strudel_forge::audio::{
    fixture, inspect, read_bounded, read_score, wav_stereo, write_new, MAX_WAV_BYTES, RATE,
};

const HELP: &str = "motif-audio render-fixture OUTPUT.wav\n\
motif-audio inspect INPUT.wav\n\
motif-audio analyze INPUT.wav\n\
motif-audio render-score SCORE.json OUTPUT.wav\n\
motif-audio render-track SCORE.json TRACK OUTPUT.wav\n\
motif-audio export-midi SCORE.json OUTPUT.mid\n\
motif-audio vary-score SCORE.json TRACK SEED OUTPUT.json\n\
motif-audio compare-score SCORE.json TRACK SEED\n\
motif-audio compose-local MODEL BRIEF.txt OUTPUT.json\n\
motif-audio export-strudel SCORE.json PALETTE OUTPUT.strudel\n\
motif-audio export-strudel-snapshot SCORE.json PALETTE OUTPUT.strudel\n\
motif-audio import-strudel INPUT.strudel OUTPUT.json\n\
motif-audio extract-bars SCORE.json FIRST LAST OUTPUT.json\n\
motif-audio shape-bars SCORE.json FIRST LAST CURVE OUTPUT.json\n\
motif-audio audition-bars SCORE.json FIRST LAST CURVE OUTPUT.wav\n\
motif-audio relay-bars SCORE.json A_FIRST-A_LAST:CURVE B_FIRST-B_LAST:CURVE tight|breath OUTPUT.json\n\
motif-audio save-relay-sketch SCORE.json FIRST-LAST:CURVE FIRST-LAST:CURVE tight|breath OUTPUT.relay.json\n\
motif-audio resolve-relay-sketch INPUT.relay.json OUTPUT.json\n\
motif-audio answer-melody SCORE.json TRACK TONIC_PITCH_CLASS major|minor [mirror|echo|resolve] OUTPUT.json\n\
motif-audio answer-harmony SCORE.json MELODY GUIDE TONIC major|minor STYLE OUTPUT.json\n\
motif-audio arrange-mosaic PLAN.json OUTPUT.json\n\
motif-audio compose-mosaic MODEL BRIEF.txt OUTPUT.json";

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
        [command, path] if command == "analyze" => serde_json::to_value(
            strudel_forge::spectral::observe(&read_bounded(Path::new(path), MAX_WAV_BYTES)?)?,
        )?,
        [command, source, path] if command == "render-score" => {
            render_score(Path::new(source), Path::new(path), None)?
        }
        [command, source, name, path] if command == "render-track" => render_score(
            Path::new(source),
            Path::new(path),
            Some(name.to_str().context("track name must be valid UTF-8")?),
        )?,
        [command, source, output] if command == "export-midi" => {
            let bytes = read_score(Path::new(source))?.to_midi(RATE)?;
            write_new(Path::new(output), &bytes)?;
            serde_json::json!({"format": 1, "bytes": bytes.len()})
        }
        [command, source, name, seed] if command == "compare-score" => {
            let track = name.to_str().context("track name must be valid UTF-8")?;
            let seed = seed
                .to_str()
                .context("seed must be an unsigned integer")?
                .parse::<u64>()?;
            let score = read_score(Path::new(source))?;
            serde_json::to_value(strudel_forge::listening::compare(
                &score,
                track,
                seed,
                &std::sync::atomic::AtomicBool::new(false),
            )?)?
        }
        [command, source, palette, output] if command == "export-strudel" => {
            use strudel_forge::strudel_bridge::{export, Palette};
            let palette = Palette::parse(palette.to_str().context("invalid palette name")?)?;
            let score = read_score(Path::new(source))?;
            let code = export(&score, palette)?;
            write_new(Path::new(output), code.as_bytes())?;
            serde_json::json!({"palette": palette.label(), "bytes": code.len()})
        }
        [command, source, palette, output] if command == "export-strudel-snapshot" => {
            use strudel_forge::{strudel_bridge::Palette, strudel_return::export_snapshot};
            let palette = Palette::parse(palette.to_str().context("invalid palette name")?)?;
            let score = read_score(Path::new(source))?;
            let code = export_snapshot(&score, palette)?;
            write_new(Path::new(output), code.as_bytes())?;
            serde_json::json!({"palette": palette.label(), "bytes": code.len()})
        }
        [command, source, output] if command == "import-strudel" => {
            use strudel_forge::strudel_return::{import, MAX_IMPORT_BYTES};
            let input = read_bounded(Path::new(source), MAX_IMPORT_BYTES as u64)?;
            let (score, origin) = import(&input)?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&score)?)?;
            serde_json::json!({"origin": origin.label(), "bpm": score.bpm, "tracks": score.tracks.len()})
        }
        [command, source, first, last, output] if command == "extract-bars" => {
            let parse = |v: &std::ffi::OsStr| -> Result<u32> {
                Ok(v.to_str()
                    .context("bar must be a positive integer")?
                    .parse()?)
            };
            let (first, last) = (parse(first)?, parse(last)?);
            let source = read_score(Path::new(source))?;
            let scene = strudel_forge::scenes::excerpt(&source, first, last)?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&scene)?)?;
            serde_json::json!({"first":first,"last":last,"ticks":scene.length_ticks,"bpm":scene.bpm})
        }
        [command, source, first, last, curve, output] if command == "shape-bars" => {
            use strudel_forge::scenes::{perform, Dynamics};
            let parse = |v: &std::ffi::OsStr| -> Result<u32> {
                Ok(v.to_str()
                    .context("bar must be a positive integer")?
                    .parse()?)
            };
            let (first, last) = (parse(first)?, parse(last)?);
            let curve = Dynamics::parse(curve.to_str().context("invalid curve name")?)?;
            let source = read_score(Path::new(source))?;
            let scene = perform(&source, first, last, curve)?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&scene)?)?;
            serde_json::json!({"first":first,"last":last,"curve":curve.label(),"ticks":scene.length_ticks,"bpm":scene.bpm})
        }
        [command, source, first, last, curve, output] if command == "audition-bars" => {
            let parse = |v: &std::ffi::OsStr| -> Result<u32> {
                Ok(v.to_str()
                    .context("bar must be a positive integer")?
                    .parse()?)
            };
            let dynamics = strudel_forge::scenes::Dynamics::parse(
                curve.to_str().context("invalid curve name")?,
            )?;
            let score = read_score(Path::new(source))?;
            let (wave, report) =
                strudel_forge::audition::render(&score, parse(first)?, parse(last)?, dynamics)?;
            write_new(Path::new(output), &wave)?;
            serde_json::to_value(report)?
        }
        [command, source, first, second, transition, output] if command == "relay-bars" => {
            use strudel_forge::relay::{join, Phrase, Transition};
            let phrase = |v: &std::ffi::OsStr| {
                Phrase::parse(v.to_str().context("invalid phrase specification")?)
            };
            let source = read_score(Path::new(source))?;
            let transition = Transition::parse(transition.to_str().context("invalid transition")?)?;
            let relay = join(&source, phrase(first)?, phrase(second)?, transition)?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&relay.score)?)?;
            serde_json::json!({"second_start_tick": relay.second_start_tick, "transition_ticks": relay.transition_ticks, "bpm":relay.score.bpm})
        }
        [command, source, first, second, transition, output] if command == "save-relay-sketch" => {
            use strudel_forge::{
                project::Project,
                relay::{Phrase, Transition},
                sketch::Sketch,
            };
            let path = Path::new(output);
            let phrase = |v: &std::ffi::OsStr| {
                Phrase::parse(v.to_str().context("invalid phrase specification")?)
            };
            let transition = Transition::parse(transition.to_str().context("invalid transition")?)?;
            let source = read_score(Path::new(source))?;
            let project = Project::new("Relay sketch".into(), 0, 7301, source)?;
            Sketch::new(project, phrase(first)?, phrase(second)?, transition)?.save_new(path)?;
            serde_json::json!({"format":"mosaic-relay-1"})
        }
        [command, source, output] if command == "resolve-relay-sketch" => {
            let relay = strudel_forge::sketch::Sketch::open(Path::new(source))?.resolve()?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&relay.score)?)?;
            serde_json::json!({"second_start_tick": relay.second_start_tick, "transition_ticks": relay.transition_ticks, "bpm":relay.score.bpm})
        }
        [command, source, track, tonic, mode, tail @ ..] if command == "answer-melody" => {
            use strudel_forge::antiphon::{derive_with_style, Mode, Style};
            let (style, output) = match tail {
                [output] => (Style::Mirror, output),
                [style, output] => (
                    Style::parse(style.to_str().context("invalid answer style")?)?,
                    output,
                ),
                _ => bail!("expected output path and optional mirror, echo, or resolve"),
            };
            let score = read_score(Path::new(source))?;
            let track = track.to_str().context("track name must be valid UTF-8")?;
            let tonic = tonic
                .to_str()
                .context("invalid tonic pitch class")?
                .parse()?;
            let mode = Mode::parse(mode.to_str().context("invalid mode")?)?;
            let answer = derive_with_style(&score, track, tonic, mode, style)?;
            write_new(
                Path::new(output),
                &serde_json::to_vec_pretty(&answer.score)?,
            )?;
            serde_json::json!({"phrases":answer.phrases,"notes":answer.notes,"bpm":answer.score.bpm})
        }
        [command, source, melody, guide, tonic, mode, style, output]
            if command == "answer-harmony" =>
        {
            use strudel_forge::antiphon::{derive_with_guide, Mode, Style};
            let name = |v: &std::ffi::OsStr| -> Result<String> {
                Ok(v.to_str().context("expected UTF-8 argument")?.to_owned())
            };
            let source = read_score(Path::new(source))?;
            let result = derive_with_guide(
                &source,
                &name(melody)?,
                &name(guide)?,
                name(tonic)?.parse()?,
                Mode::parse(&name(mode)?)?,
                Style::parse(&name(style)?)?,
            )?;
            write_new(
                Path::new(output),
                &serde_json::to_vec_pretty(&result.answer.score)?,
            )?;
            serde_json::json!({"phrases":result.answer.phrases,"notes":result.answer.notes,
                "guided_notes":result.guided_notes,"unsupported_notes":result.unsupported_notes})
        }
        [command, plan, output] if command == "arrange-mosaic" => {
            let plan = String::from_utf8(read_bounded(Path::new(plan), 8192)?)
                .context("plan must be valid UTF-8")?;
            let score = strudel_forge::mosaic::arrange(&plan)?;
            write_new(Path::new(output), &serde_json::to_vec_pretty(&score)?)?;
            serde_json::json!({"bars": 8, "bpm": score.bpm, "tracks": score.tracks.len()})
        }
        [command, model, brief, output]
            if command == "compose-local" || command == "compose-mosaic" =>
        {
            let model = model.to_str().context("model name must be valid UTF-8")?;
            let brief = String::from_utf8(read_bounded(Path::new(brief), 2_000)?)
                .context("brief must be valid UTF-8")?;
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            let score = if command == "compose-mosaic" {
                runtime.block_on(strudel_forge::local_composer::compose_mosaic(model, &brief))?
            } else {
                runtime.block_on(strudel_forge::local_composer::compose(model, &brief))?
            };
            write_new(Path::new(output), &serde_json::to_vec_pretty(&score)?)?;
            serde_json::json!({"bars": score.length_ticks / 3840, "bpm": score.bpm,
                "tracks": score.tracks.len()})
        }
        [command, source, name, seed, output] if command == "vary-score" => {
            let name = name.to_str().context("track name must be valid UTF-8")?;
            let seed = seed
                .to_str()
                .context("seed must be an unsigned integer")?
                .parse::<u64>()?;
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
