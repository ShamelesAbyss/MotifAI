//! Loopback-only, opt-in Ollama composition. Model output is data, never code.
use std::time::Duration;

use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use serde_json::json;

use crate::{
    audio::RATE,
    score::{Instrument, Note, Score, Track},
};

const ENDPOINT: &str = "http://127.0.0.1:11434/api/generate";
const MAX_BODY: usize = 32 * 1024;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    bpm: u16,
    tonic: u8,
    mode: Mode,
    bars: Vec<Bar>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Bar {
    chord_degree: u8,
    melody: Vec<i8>,
    accent: u8,
}

#[derive(Deserialize)]
struct Reply {
    response: String,
    done: bool,
}

fn schema() -> serde_json::Value {
    json!({
        "type":"object", "additionalProperties":false,
        "required":["bpm","tonic","mode","bars"],
        "properties":{
            "bpm":{"type":"integer","minimum":80,"maximum":160},
            "tonic":{"type":"integer","minimum":48,"maximum":59},
            "mode":{"type":"string","enum":["major","minor"]},
            "bars":{"type":"array","minItems":4,"maxItems":8,"items":{
                "type":"object","additionalProperties":false,
                "required":["chord_degree","melody","accent"],
                "properties":{
                    "chord_degree":{"type":"integer","minimum":0,"maximum":6},
                    "melody":{"type":"array","minItems":8,"maxItems":8,
                        "items":{"type":"integer","minimum":-1,"maximum":13}},
                    "accent":{"type":"integer","minimum":50,"maximum":100}
                }
            }}
        }
    })
}

pub async fn compose(model: &str, brief: &str) -> Result<Score> {
    compose_at(ENDPOINT, model, brief).await
}

pub async fn compose_mosaic(model: &str, brief: &str) -> Result<Score> {
    let response = request_plan(
        ENDPOINT,
        model,
        brief,
        crate::mosaic::SYSTEM,
        crate::mosaic::schema(),
    )
    .await?;
    crate::mosaic::arrange(&response)
}

async fn compose_at(endpoint: &str, model: &str, brief: &str) -> Result<Score> {
    let response = request_plan(endpoint, model, brief,
        "Produce a diatonic 4/4 instrumental draft using the supplied JSON schema. Tonic is a MIDI note from 48 to 59. Write 4 to 8 bars. Each bar has one diatonic triad (zero-based chord degree) and eight eighth-note melody slots: -1 rests, 0 to 13 ascending scale degrees starting one octave above tonic. Accent is velocity. Use recurring phrases with variation. Do not emit code or prose.",
        schema()).await?;
    convert(&response)
}

async fn request_plan(
    endpoint: &str,
    model: &str,
    brief: &str,
    system: &str,
    schema: serde_json::Value,
) -> Result<String> {
    let model = model.trim();
    let brief = brief.trim();
    ensure!(
        !model.is_empty() && model.len() <= 100 && !model.chars().any(char::is_control),
        "enter a valid local model name (up to 100 bytes)"
    );
    ensure!(
        !brief.is_empty() && brief.len() <= 2000,
        "enter a composition brief (up to 2,000 bytes)"
    );
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(3))
        .timeout(Duration::from_secs(90))
        .build()?;
    let mut response = client
        .post(endpoint)
        .json(&json!({
            "model": model,
            "system": system,
            "prompt": brief,
            "stream": false,
            "format": schema,
            "options": {"num_predict": 1024, "temperature": 0.6}
        }))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                anyhow::anyhow!("local Ollama request timed out")
            } else {
                anyhow::anyhow!("could not reach local Ollama; start it and check the local model")
            }
        })?;
    let status = response.status();
    if !status.is_success() {
        let guidance = if status == reqwest::StatusCode::NOT_FOUND {
            "check the exact installed model name"
        } else if status.is_server_error() {
            "check the local Ollama server and inference logs"
        } else {
            "the request was not accepted"
        };
        anyhow::bail!("local Ollama returned HTTP {status}; {guidance}");
    }
    ensure!(
        response
            .content_length()
            .is_none_or(|n| n <= MAX_BODY as u64),
        "local response exceeds the size limit"
    );
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .context("reading local Ollama response")?
    {
        ensure!(
            chunk.len() <= MAX_BODY - bytes.len(),
            "local response exceeds the size limit"
        );
        bytes.extend_from_slice(&chunk);
    }
    let reply: Reply = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("invalid local Ollama response"))?;
    ensure!(reply.done, "local Ollama did not complete the plan");
    Ok(reply.response)
}

fn convert(input: &str) -> Result<Score> {
    let plan: Plan = serde_json::from_str(input)
        .map_err(|_| anyhow::anyhow!("the model did not return the required score plan"))?;
    ensure!(
        (80..=160).contains(&plan.bpm) && (48..=59).contains(&plan.tonic),
        "invalid plan tempo or tonic"
    );
    ensure!(
        (4..=8).contains(&plan.bars.len()),
        "plan must have four to eight bars"
    );
    let steps = match plan.mode {
        Mode::Major => [0, 2, 4, 5, 7, 9, 11],
        Mode::Minor => [0, 2, 3, 5, 7, 8, 10],
    };
    let pitch = |base: u8, degree: u8| base + 12 * (degree / 7) + steps[(degree % 7) as usize];
    let mut melody = Vec::new();
    let mut harmony = Vec::new();
    let mut bass = Vec::new();
    for (i, bar) in plan.bars.iter().enumerate() {
        ensure!(
            bar.chord_degree <= 6
                && bar.melody.len() == 8
                && bar.melody.iter().all(|d| (-1..=13).contains(d))
                && (50..=100).contains(&bar.accent),
            "invalid notes, chord or accent in bar {}",
            i + 1
        );
        let start = i as u32 * 3840;
        for (slot, &degree) in bar.melody.iter().enumerate() {
            if degree >= 0 {
                melody.push(Note {
                    tick: start + slot as u32 * 480,
                    length: 416,
                    midi: pitch(plan.tonic + 12, degree as u8),
                    velocity: bar.accent - if slot % 2 == 0 { 0 } else { 9 },
                });
            }
        }
        for interval in [0, 2, 4] {
            harmony.push(Note {
                tick: start,
                length: 3580,
                midi: pitch(plan.tonic, bar.chord_degree + interval),
                velocity: bar.accent - 16,
            });
        }
        for offset in [0, 1920] {
            bass.push(Note {
                tick: start + offset,
                length: 1450,
                midi: pitch(plan.tonic - 12, bar.chord_degree),
                velocity: bar.accent - 7,
            });
        }
    }
    ensure!(!melody.is_empty(), "local plan has no melody");
    let track = |name: &str, instrument, gain, pan, notes| Track {
        name: name.into(),
        instrument,
        gain,
        pan,
        notes,
    };
    let score = Score {
        version: 1,
        bpm: plan.bpm,
        length_ticks: plan.bars.len() as u32 * 3840,
        tracks: vec![
            track("Glass melody", Instrument::Glass, 38, -18, melody),
            track("Reed harmony", Instrument::Reed, 22, 16, harmony),
            track("Tide bass", Instrument::Sine, 30, 0, bass),
        ],
    };
    score.render_constraints(RATE)?;
    Ok(score)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn fixture() -> serde_json::Value {
        let bar = json!({"chord_degree":0,"melody":[0,-1,2,4,7,-1,4,2],"accent":80});
        json!({"bpm":120,"tonic":48,"mode":"minor","bars":[bar,bar,bar,bar]})
    }

    #[test]
    fn plan_renders_and_exports_without_executing_code() {
        let score = convert(&fixture().to_string()).unwrap();
        assert_eq!(score.tracks[0].notes[1].midi, 63);
        assert_eq!(score.tracks[0].notes[1].tick, 960);
        assert_eq!(score.render(RATE, None).unwrap().pcm.len(), 384_000);
        assert!(score.to_midi(RATE).unwrap().starts_with(b"MThd"));
    }

    #[test]
    fn rejects_unknown_fields_range_errors_and_empty_melody() {
        let mut plan = fixture();
        plan["script"] = json!("alert(1)");
        assert!(convert(&plan.to_string()).is_err());
        let mut plan = fixture();
        plan["bars"][0]["melody"][0] = json!(14);
        assert!(convert(&plan.to_string()).is_err());
        for bar in plan["bars"].as_array_mut().unwrap() {
            bar["melody"] = json!([-1, -1, -1, -1, -1, -1, -1, -1]);
        }
        assert!(convert(&plan.to_string()).is_err());
    }

    async fn mock(
        status: &str,
        body: &str,
        extra_header: &str,
    ) -> (String, tokio::task::JoinHandle<()>) {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/api/generate", socket.local_addr().unwrap());
        let response = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra_header}\r\n{body}", body.len());
        let job = tokio::spawn(async move {
            let (mut tcp, _) = socket.accept().await.unwrap();
            let mut data = Vec::new();
            loop {
                let mut chunk = [0; 2048];
                let n = tcp.read(&mut chunk).await.unwrap();
                assert!(n > 0);
                data.extend_from_slice(&chunk[..n]);
                if let Some(i) = data.windows(4).position(|s| s == b"\r\n\r\n") {
                    let header = std::str::from_utf8(&data[..i]).unwrap();
                    assert!(header.starts_with("POST /api/generate HTTP/1.1"));
                    let size: usize = header
                        .lines()
                        .find_map(|line| {
                            let (key, value) = line.split_once(':')?;
                            key.eq_ignore_ascii_case("content-length")
                                .then(|| value.trim().parse().unwrap())
                        })
                        .unwrap();
                    if data.len() >= i + 4 + size {
                        let req: serde_json::Value =
                            serde_json::from_slice(&data[i + 4..i + 4 + size]).unwrap();
                        assert_eq!(req["stream"], false);
                        assert_eq!(req["format"]["type"], "object");
                        assert_eq!(req["model"], "fixture");
                        assert_eq!(req["prompt"], "quiet study");
                        break;
                    }
                }
            }
            let sent = tcp.write_all(response.as_bytes()).await;
            if response.len() <= MAX_BODY {
                sent.unwrap();
            }
        });
        (endpoint, job)
    }

    #[tokio::test]
    async fn loopback_mock_checks_contract_and_refuses_redirects_or_oversize() {
        let good = json!({"done":true,"response":fixture().to_string()}).to_string();
        for (status, body, header, accept) in [
            ("200 OK", good, String::new(), true),
            (
                "200 OK",
                json!({"done":false,"response":fixture().to_string()}).to_string(),
                String::new(),
                false,
            ),
            (
                "307 Temporary Redirect",
                String::new(),
                "Location: http://192.0.2.1/\r\n".into(),
                false,
            ),
            ("200 OK", " ".repeat(MAX_BODY + 1), String::new(), false),
        ] {
            let (endpoint, job) = mock(status, &body, &header).await;
            assert_eq!(
                compose_at(&endpoint, "fixture", "quiet study")
                    .await
                    .is_ok(),
                accept
            );
            job.await.unwrap();
        }
    }
}
