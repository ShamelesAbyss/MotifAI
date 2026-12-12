# Euphonia engineering ledger

## Soundcheck: a measurable first signal

Source baseline: `b5e1f98a7204373ea3d2a930c10c62f763ee1aa3` (Cargo package 7.3.0). [Unchanged application baseline CI](https://github.com/ShamelesAbyss/MotifAI/actions/runs/49012670603) tests and builds the locked workspace on Windows and Linux; it records actual toolchain details and enforces the exact permanent memorial bytes. No source, configuration or dependency changed for that initial check.

### Audit map

- `main.rs` owns the Ratatui state, Ollama discovery/generation, local browser bridge, runtime handshake, history and export. This is the compatibility boundary; `cargo run` must keep opening the original terminal app.
- `recipe_engine.rs` assembles and budgets prompts with model and task profiles. `orchestrator.rs` handles musical intent, scale hints and edit/runtime repair decisions. Neither renders audio.
- `strudel_ast.rs` implements lexical preflight and narrow deterministic repairs. The loopback Studio can report REPL evaluation separately, using pinned Strudel from a CDN; neither confirms an audible waveform. Do not move untrusted JavaScript into a native host or grant the native audio path access to the bridge.
- `composition_blueprints.rs` and `strudel_knowledge.rs` retrieve curated architectural and production context. The Golden Scorebook is a separate local, opt-in source, not training.
- `sonic_intelligence.rs`, `engram_planner.rs` and `memory_review.rs` own local evidence, request-time ranking and opt-in feedback. Future audio observations need explicit provenance; they are not preferences without feedback.
- Source history and the current WAV work are independent. Existing Strudel export collision handling, atomic project saves, runtime asset licensing and offline distribution are follow-on work.

### Soundcheck tools

```sh
cargo run --locked --release --bin motif-audio -- render-fixture glass-chime.wav
cargo run --locked --release --bin motif-audio -- inspect glass-chime.wav
```

The original fixture uses six overlapping panned, enveloped additive notes and produces two seconds of stereo PCM16 at 48 kHz. The analysis reads at most 64 MiB of mono/stereo PCM16 RIFF audio and reports peak, RMS, DC offset, counts of saturated samples, near-silence at −60 dBFS, and centered stereo correlation (null if undefined). Integer saturation is evidence of hitting full-scale PCM, not proof of where clipping occurred upstream. The renderer refuses to overwrite any existing output. No devices, model calls, external samples, browser code or downloads are involved. Neither a non-silent waveform nor this fixture establishes artistic quality, Strudel rendering, or physical playback.

### Next gates

1. Record actual Windows/Linux test counts and fixture levels from exact-commit CI.
2. Build a bounded, inspectable note-event score and native renderer with frame-accurate scheduling and an honest Strudel subset boundary. Verify timing and reject unsupported syntax rather than playing an incorrect translation.
3. Build non-destructive project saves, then a creative workbench on top of tested transport and score contracts. Compare offline render performance separately from physical playback and model inference.
