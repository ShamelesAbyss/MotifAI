<div align="center">

<img src="assets/brand/motifai-hero.svg" alt="MOTIFAI — Compose beyond the template. From musical intent to executable sound." width="100%"/>

# MotifAI

**A local-AI composition forge for executable music.**

[![Source](https://img.shields.io/badge/source-v8.1.0-a88aff?style=flat-square)](Cargo.toml)
[![Release](https://img.shields.io/github/v/release/ShamelesAbyss/MotifAI?style=flat-square&color=64e3f5&label=published%20release)](https://github.com/ShamelesAbyss/MotifAI/releases)
[![Rust](https://img.shields.io/badge/Rust-native-ffb86b?style=flat-square&logo=rust&logoColor=white)](Cargo.toml)
[![Ollama](https://img.shields.io/badge/inference-Ollama-a88aff?style=flat-square)](https://ollama.com/)
[![Strudel](https://img.shields.io/badge/runtime-Strudel%201.3.0-64e3f5?style=flat-square)](https://strudel.cc/)
[![MIT](https://img.shields.io/badge/license-MIT-ffb86b?style=flat-square)](LICENSE)

[Launch](#get-motifai) · [Studio](#the-visual-studio) · [Palette](#master-composition--performance-palette) · [Engram](#engram--sonic-intelligence) · [Controls](#controls) · [Engineering](#architecture)

</div>

**Describe a musical world. Shape it through code. Hear what survives.**

MotifAI turns a musical brief and style DNA into executable Strudel JavaScript using compatible text-generation models served by local Ollama. Its Rust terminal orchestrator compiles context-aware requests, streams candidate scores, checks source structure, coordinates browser runtime evaluation and supports subsequent edits and evolution. The human composer remains the final authority on what sounds good.

This is not an audio diffusion model, a DAW replacement or a service that trains its own LLM. MotifAI produces editable live-coding scores; Strudel provides the musical runtime.

> **Euphonia / Counterpoint (v8.1.0):** [Windows x64 portable ZIP, checksums, and release notes](https://github.com/ShamelesAbyss/MotifAI/releases/tag/v8.1.0). The original terminal workflow and prior releases remain available.

*Brand illustrations are conceptual artwork, not recorded sound or benchmark telemetry.*

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## Get MotifAI

Install [Rust](https://rustup.rs/) and [Ollama](https://ollama.com/download), and ensure Ollama is running. A browser is needed for the embedded Studio; the pinned Strudel REPL loads from a CDN.

```sh
ollama pull qwen2.5-coder:14b
git clone https://github.com/ShamelesAbyss/MotifAI.git
cd MotifAI
cargo run --release
```

If Ollama is not already running, start it with `ollama serve` in a separate terminal. Run from the cloned project so the bundled rulebook and knowledge assets remain available. A stable Rust toolchain is required; the Windows x64 portable ZIP is available from GitHub Releases.

The default model is `qwen2.5-coder:14b`. Choose compatible discovered text-generation models with `Ctrl+M`; embedding-only models are excluded. Smaller models may be preferable on memory-constrained machines. Model size alone does not predict VRAM usage or output quality.

### Euphonia: native score workbench

From a source checkout, run:

```sh
cargo run --locked --release --features native-studio --bin motif-studio
```

Spectral Desk opens the original **Afterglow** demo in a native piano roll. Edit the score, vary a track, export MIDI, or render a full mix and aligned WAV stems without Ollama or Strudel. Windows can send rendered WAV files to its default audio output directly; the terminal and browser Strudel workflow is unchanged. **Listening Lab** compares four groove takes with measured audio, and the optional **Local Composer** can propose a new score through an installed local Ollama model. **Mosaic** turns prompts into eight-bar arrangements with a developed motif, contrast and return. Click notes to edit them in the piano roll, then open the result in Strudel for live coding. Mosaic Reprise can preview and restore native score snapshots and import a restricted subset of static Strudel notes without executing the imported code. The original terminal workflow is still included. See [Euphonia's engineering ledger](docs/EUPHONIA.md) for precise boundaries. The [CPU comparison](docs/EUPHONIA.md#alpha2-cpu-regression-comparison) measured similar render medians on the same Linux VM and identical PCM output; physical-device performance is not claimed.

<p align="center"><img src="assets/screenshots/motifai-spectral-desk-windows-alpha.png" alt="MotifAI Spectral Desk on Windows with Afterglow in a three-track piano roll" width="100%"/></p>

**Counterpoint adds phrase-level editing and a second voice.** Extract bars without changing the source, shape and compare dynamics, save editable two-phrase Relay sketches, or preview a melodic reply before adding it as its own track. The offline CLI can also guide replies from a backing track. [See the new workflows](docs/EUPHONIA.md#mosaic-scenes-take-a-section-without-losing-the-song).

*Actual Windows capture from the v8.0.0-alpha.1 engineering preview; hosted DirectX 12 software graphics, not a physical GPU benchmark.*

### First composition

1. Enter your musical vision in pane 1, for example: *A slow cinematic ambient piece with a recurring four-note motif, evolving pads, a sparse pulse and an intimate ending.*
2. Use pane 2 for genre, sound palette, production direction or an optional public reference URL.
3. Press `Ctrl+G` or `F5`. Watch the streamed Strudel code in pane 3.
4. Open the local Studio with `Ctrl+L`, then press `Ctrl+Enter` in the browser to audition.
5. Refine the brief and press `Ctrl+E` to evolve or edit the active score. Save with `Ctrl+S`.

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## The Visual Studio

The embedded browser workspace runs at [127.0.0.1:7777/studio](http://127.0.0.1:7777/studio), with an editable score, interactive sliders, visualizers, theme controls and runtime status. It loads the pinned `@strudel/repl@1.3.0` package. The screenshots below are existing repository captures, retained with their original version labels.

<p align="center"><img src="assets/screenshots/motifai-studio-live-controls.png" alt="MotifAI v7.0.0 embedded Visual Studio, runtime status, live controls and Strudel score" width="100%"/></p>

*Embedded Visual Studio · v7.0.0.*

<p align="center"><img src="assets/screenshots/motifai-studio-wide-code-view.png" alt="MotifAI v7.0.0 wide Studio editor with a multi-section Strudel composition" width="100%"/></p>

*Wide score editor · v7.0.0.*

<details>
<summary>Terminal composition workflow (v6.11.0 capture)</summary>

<img src="assets/screenshots/motifai-terminal-composition-session.png" alt="Terminal UI displaying Musical Vision, Style DNA and a streaming Strudel score" width="100%"/>

The terminal remains the control surface: a three-pane workspace for brief, style context and score.

</details>

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## Master Composition & Performance Palette

<img src="assets/brand/motifai-palette.svg" alt="65 composition architectures, 31 instrument role palettes, 13 production palettes and 11 visual telemetry families" width="100%"/>

The checked-in [composition archive](knowledge/composition_blueprints.json) contains 65 flexible musical architecture seeds, supported by instrument, production and visual palettes. It provides guidance, not prerecorded music or mandatory arrangements.

| Mode | Behavior |
|---|---|
| **Smart Auto** | Selects a relevant flexible blueprint when the request warrants it; falls back to free-form if no suitable match exists. |
| **Free-Form** | Disables blueprint/palette injection; normal technical rules and any separately enabled references remain applicable. |
| **Pinned Blueprint** | Select a particular architecture with `Ctrl+P` or an inline `blueprint:` request. |

[Browse the complete Master Palette index](knowledge/MASTER_PALETTE_INDEX.md).

### Four creative work modes

| Mode | Intent |
|---|---|
| New Composition | Build a new arrangement from the brief. |
| Targeted Edit | Make the requested localized changes while preserving unrelated working material. |
| Composition Evolution | Develop the motifs, structure, rhythm, harmony or timbre of the current piece. |
| Technical Repair | Focus on the confirmed defect using a compact corrective request. |

These modes guide the local model; they do not guarantee every generated edit will preserve every musical detail.

### Production intelligence and references

The curated [Strudel production library](knowledge/strudel_production_library.json) contains 31 technique cards. Retrieval can select up to three relevant cards based on musical intent and current technical errors. The [rulebook](strudel_rules.md) supplies required technical context.

Golden Scorebook is separate: add your own reference scores to `knowledge/golden_tracks/` (create the folder if needed). Use `Ctrl+B` to browse, pin up to two tracks, or use weighted rotation. Golden Track injection is **off by default**; pinning a track enables it. Use references you have the right to use.

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## From intent to audition

<img src="assets/brand/motifai-pipeline.svg" alt="Musical brief, recipe compilation, Ollama generation, lexical preflight, embedded REPL and audition; bounded repairs and opt-in feedback" width="100%"/>

The recipe compiler selects task-aware inference profiles from Ollama model metadata, slices the rulebook, sanitizes untrusted context and budgets the complete request. It trims optional context and reports an actionable error if required material cannot fit. NDJSON streaming exposes generation throughput. Reported Ollama prompt-token counts are logged alongside conservative local token estimates when available.

The candidate is extracted and checked, then can be evaluated in the browser runtime. Confirmed failures can enter a bounded repair loop (up to five generation attempts) using the error and failed candidate rather than blindly rebuilding the entire composition.

<img src="assets/brand/motifai-evidence.svg" alt="Static preflight, runtime evaluation, and human audition are distinct evidence stages" width="100%"/>

| Stage | What it establishes |
|---|---|
| **Lexical preflight** | Source checks include delimiters, mini-notation, tempo, wired sliders and active stems. Despite its compatibility name, `strudel_ast.rs` is not a full JavaScript AST parser. |
| **Embedded runtime** | The pinned REPL reports whether `setCode()` and `evaluate()` succeed. Missing or unavailable runtime remains unverified. |
| **Human audition** | Press `Ctrl+Enter` and listen; use explicit feedback to record preferences. Evaluation alone does not establish audible output or musical quality. |

Preflight can apply narrow deterministic repairs, such as normalizing standalone weighted filter cutoffs and string-labeled slider syntax. It is not a co-composer and does not automatically rewrite melodies.

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## Engram & Sonic Intelligence

**Memory is evidence, not instruction.**

Sonic Intelligence stores composition observations, diagnostics and explicit feedback in local `motif_memory.json`. Engram is a separate, pure request-time planner that decides which supported findings are relevant enough to include in one request. It does not train model weights or store model chain-of-thought.

| Gate | Requirement |
|---|---|
| Musical preference | Provenance, non-heuristic and non-descriptive finding, at least two explicit signals, approval rate ≥75% or ≤25%. |
| Technical warning | Non-heuristic AST or runtime diagnostic with at least two recorded failures. |
| Relevance | Match the current musical vision/style; exclude the full existing score from the search query. |
| Budget | Maximum eight notes, four per category, 240 characters each; 1.5% of context bounded to 192–512 estimated tokens. |
| Ranking | Relevance, confidence, evidence consistency, epistemic status and recency (180-day half-life); deterministic tie-breaking. |

### v7.3.0: close the feedback loop

Open **Engram Memory Review** with `Ctrl+K` to inspect eligible, relevant and selected findings, estimated token costs, and whether the compiler included or trimmed the advisory. Use Up/Down then `Y` or `N` to rate an eligible individual finding. Whole-score `Ctrl+Y` and `Ctrl+N` are separate feedback actions.

Memory Advisory starts **OFF**; `Ctrl+A` explicitly enables injection. The planner may produce a local preview while injection remains disabled. Repeated runtime failures are retained with their diagnostics, becoming retrievable once the evidence threshold is met.

See [Engram and runtime engineering notes](docs/ARCHITECTURE.md) and the [detailed operator reference](docs/OPERATOR.md).

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## Controls

| Key | Action |
|---|---|
| `Tab` | Cycle the three terminal panes |
| `Ctrl+G` / `F5` | Compose |
| `Ctrl+E` | Evolve or edit the active score |
| `Ctrl+Z` / `Ctrl+U` | Undo / redo score history |
| `Esc` | Close overlay, cancel generation or exit when idle |
| `Ctrl+P` | Master Palette overlay |
| `Ctrl+B` / `Ctrl+T` / `Ctrl+R` | Golden Scorebook / toggle injection / rescan |
| `Ctrl+A` / `Ctrl+K` | Memory Advisory toggle / Engram Review |
| `Ctrl+L` | Open embedded local Studio |
| `Ctrl+O` | Open active score on public Strudel.cc |
| Arrow keys (score pane) | Scroll score or nudge tempo |
| `Ctrl+Y` / `Ctrl+N` | Like / revise active composition |
| `Ctrl+S` | Save score and timestamped archive |
| `Ctrl+M` | Cycle discovered local models |
| `Ctrl+Enter` (browser) | Audition in Strudel |

The session history retains up to 32 snapshots. Saving writes `masterpiece.strudel.js` and a generation/timestamp-named score in `exports/`; the archive naming uses second-level timestamps, so multiple saves of the same generation within one second can target the same filename.

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## Configuration

| Environment variable | Purpose |
|---|---|
| `STRUDEL_MODEL` | Preferred startup model; default `qwen2.5-coder:14b` |
| `MOTIFAI_COMPOSITION_BLUEPRINT` | `auto`, `off`, or a blueprint ID |
| `MOTIFAI_NUM_CTX` | Context override: 4096–131072, clamped to supported limits |
| `MOTIFAI_NUM_PREDICT` | Output override: 512–32768 or `-1` |
| `MOTIFAI_STRUDEL_RULES` | Alternate required rulebook path |
| `MOTIFAI_STRUDEL_KNOWLEDGE` | Alternate production-knowledge JSON |
| `MOTIFAI_COMPOSITION_BLUEPRINTS` | Alternate palette archive JSON |

Model-dependent context, output caps and thinking policies are resolved per task. The automatic context policy is capped at 32768 and bounded by available model metadata. Token estimates are conservative character-based approximations, not exact model tokenization. Hardware requirements depend on model, quantization, context and offloading.

### Local-first, not strictly offline

Inference uses the local Ollama endpoint. The local Studio listens on loopback and uses Base64 editor hydration, candidate-linked token-checked runtime reports and client heartbeat tracking. Optional public web reference fetching applies a 256 KiB body cap, redirect revalidation, public-address checks and DNS pinning. These are defensive measures, not a complete sandbox or security certification.

The embedded runtime loads from unpkg, Strudel may request remote assets, and public Strudel.cc opens an external site with the score. Generated JavaScript executes in the browser runtime; review untrusted scores and references. Avoid confidential material if using public playback or optional web sources.

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

## Architecture

| Module | Responsibility |
|---|---|
| [main](src/main.rs) | Terminal UI, Ollama streaming, generation/repair loop, browser bridge, exports |
| [orchestrator](src/orchestrator.rs) | Work modes, harmonic context and existing-score inspection |
| [recipe_engine](src/recipe_engine.rs) | Prompt recipes, context budgets, task-aware sampling and rulebook slices |
| [composition_blueprints](src/composition_blueprints.rs) | Curated architecture selection and palette retrieval |
| [strudel_knowledge](src/strudel_knowledge.rs) | Curated syntax/DSP library validation and retrieval |
| [strudel_ast](src/strudel_ast.rs) | Conservative source extraction, healing and lexical preflight |
| [sonic_intelligence](src/sonic_intelligence.rs) | Durable experiment outcomes, provenance and feedback |
| [engram_planner](src/engram_planner.rs) / [memory_review](src/memory_review.rs) | Evidence ranking, prompt budgeting and user-visible memory review |

### Validation

```sh
cargo check --locked
cargo test --locked
cargo run --release
```

Static source inspection found 125 Rust test declarations across the nine modules at the audited v7.3.0 revision. This is a declaration count, not a newly executed passing-test result. The published v7.2.0 release reports 123 tests passed. No GitHub Actions workflow is checked in at the audited revision. Real playback and model quality still need local browser/model validation.

### Documentation

| Reference | Contents |
|---|---|
| [Architecture and audit](docs/ARCHITECTURE.md) | Runtime boundaries, verification, memory and engineering findings |
| [Operator reference](docs/OPERATOR.md) | Detailed workflows, inference settings and overlay controls |
| [Brand identity](docs/BRAND.md) | Design tokens, graphical assets and usage rules |
| [Master Palette](knowledge/MASTER_PALETTE_INDEX.md) | Complete architecture archive |
| [Strudel rulebook](strudel_rules.md) | Required technical guidance |
| [Releases](https://github.com/ShamelesAbyss/MotifAI/releases) | Published version history |

Built by [ShamelesAbyss](https://github.com/ShamelesAbyss). Distributed under the [MIT License](LICENSE). MotifAI integrates the separate [Ollama](https://ollama.com/) and [Strudel](https://strudel.cc/) projects; their own licenses and terms apply.

<p align="center"><img src="assets/brand/motifai-divider.svg" alt="" width="100%"/></p>

<div align="center">

<picture>
  <source media="(prefers-color-scheme: light)" srcset="assets/brand/motifai-logo-light.svg"/>
  <img src="assets/brand/motifai-logo-dark.svg" alt="MotifAI — Compose beyond the template" width="360"/>
</picture>

*Every composition is a hypothesis. Every audition is a discovery.*

</div>

## In Loving Memory of Ashlan Haley Rapponotti

June 21, 2003 – November 13, 2026

For the beautiful woman who listened to my passions, believed in me, and made my world a happier place simply by being part of it.

Every creation, every discovery, and every milestone reached carries a piece of my heart dedicated to you.

Forever loved. Forever missed. Forever remembered. 💜
