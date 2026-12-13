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

## Afterglow: editable note scores and individual tracks

[Afterglow](../examples/scores/afterglow.json) is an original four-bar miniature. Glass leads with shifting eight-note figures, Reed holds the harmony, and Tide anchors the bass.

```sh
cargo run --locked --release --bin motif-audio -- render-score examples/scores/afterglow.json afterglow.wav
cargo run --locked --release --bin motif-audio -- render-track examples/scores/afterglow.json Glass afterglow-glass.wav
```

Motif Score JSON v1 is data, not Strudel or runnable code. It supports an integer BPM, 960 ticks per quarter note, a fixed playback length, and up to 16 named tracks. Instruments are `sine`, `glass`, and `reed`; track gain is 0–100 and pan −100 to +100. Notes use integer start ticks, positive durations, MIDI pitch 0–127 and velocity 1–127. Unknown fields, unsupported versions, duplicate track names, over-budget scores, and out-of-range events are errors. Bounds: 30 seconds, 2,048 notes, 8 million total note frames and 512 KiB source.

Note starts and ends are rounded to the nearest frame using integer arithmetic. Isolated tracks keep the full score length and original pan, with no normalization; they line up with exported mixes. The report shows above-full-scale samples separately from PCM samples at the rail. Exports require new filenames. No external instrument assets, model calls, generated JavaScript or playback devices are used. This does not yet translate Strudel. Listening previews and comparison measurements from locked CI are available under the exact workflow run’s artifacts, not as an official release.

## Counterpoint: portable MIDI and reproducible groove variants

```sh
cargo run --locked --release --bin motif-audio -- export-midi examples/scores/afterglow.json afterglow.mid
cargo run --locked --release --bin motif-audio -- vary-score examples/scores/afterglow.json Glass 7301 afterglow-variation.json
cargo run --locked --release --bin motif-audio -- render-score afterglow-variation.json afterglow-variation.wav
```

MIDI export writes a format-1 SMF with a conductor tempo track and one track per instrument. It retains note timing, velocities, track names and approximations for General MIDI instrument, volume and pan; playback timbre will depend on the instrument used by your DAW and will not necessarily match MotifAI's synthesis. MIDI channel ten is reserved; export supports at most 15 melodic tracks. Overlapping occurrences of the same pitch on a track fail explicitly rather than silently cutting the wrong note. The native WAV renderer can still render those overlaps. [MIDI Association specifications](https://midi.org/specifications) provide the interchange reference.

Groove variation works on one named track only. It adjusts near-grid timing and velocity on notes contained in a single beat, keeps pitches, durations and unaffected tracks intact, and does not shift notes into same-pitch collisions. A seed reproduces edits without a model or audio feedback loop. The original score is never overwritten. The workflow compares both variations with the same seed, validates their rendered lengths and separately checks MIDI structure. This is a controllable variation tool, not a claim of improved taste or trained musical intelligence.

## Spectral Desk: native visual workspace

The optional eframe/WGPU desktop binary uses the same validated Rust note model and PCM/MIDI exporter as the CLI. It loads the built-in Afterglow score and displays its tracks over a piano roll. You can select a note's track, adjust tempo, gain and pan, load a local Motif Score JSON file, edit and validate source, branch a seeded groove, and export a new score, MIDI, mix or selected stem. WAV rendering runs off the UI thread and the last render displays measured peaks and clipping. The Windows preview can also start and stop a rendered WAV through system WinMM playback. Linux opens a selected WAV in a system player. This is buffered preview playback, with no low-latency or hardware stability claim. The native desk does not execute Strudel. The optional Local Composer only contacts loopback after an explicit request; the score editor, exports and evidence tools work offline. The previous terminal and browser workflow remains separate and is still selected by the default Cargo command.

```sh
cargo run --locked --release --features native-studio --bin motif-studio
```

Linux needs X11 (or XWayland); Windows uses a supported WGPU adapter. CI verifies the actual native process on both systems and qualifies the opening window separately from offline rendering. Software graphics results do not establish performance on a physical GPU. This is development work, not an official release.

### Distribution and evidence

The v8.0.0-alpha.1 Windows engineering preview contains separate native Studio, offline audio CLI and legacy terminal executables beside the rulebook, examples, original assets and third-party notices. The Windows workflow opens the exact executable extracted from the ZIP, renders a fixture and captures its actual WGPU surface; Linux captures its own surface under Xvfb. Package and per-file checksums identify the tested bytes. Hosted graphics and offline PCM checks do not establish physical audio output, RTX performance or a full interactive session. No official tag or release is created.

## Prism Listening: from a score to observable sound

```sh
cargo run --locked --release --bin motif-audio -- analyze afterglow.wav
```

The analyzer reads bounded PCM16 WAV through the existing decoder. It produces up to 176 min/max envelope points per channel over the entire waveform, plus approximate spectral power from at most twelve evenly placed 2,048-point Hann-windowed FFTs. The spectrum taps signal at representative windows rather than analyzing every moment. It removes local DC, sums power separately across channels, and reports aggregate bands, a spectral centroid and a strongest bin (neither is a claim about the fundamental pitch). Silence reports no peak. The workbench draws the envelope and spectral evidence after generating any mix or solo, including a true Afterglow render in the captured preview. No metric scores artistic quality. Onset, meter, local LLM feedback, and physical audio verification remain separate work.

The [first qualified Windows preview](https://github.com/ShamelesAbyss/MotifAI/actions/runs/49025720921/artifacts/16638807906) is commit `fe343102f26aa828b1556986ef156abdc33de521`; its portable ZIP SHA-256 is `24fe33c27c139194ca4c9be0293bb8b2f27544e80d7928a7f8a1d15e4a80ffec`. The first Windows screenshot in the README is actual WGPU output from that same build. Subsequent waveform screenshots are labeled separately; this is still not an official release.

## Listening Lab: compare four takes without choosing for the composer

```sh
cargo run --locked --release --bin motif-audio -- compare-score examples/scores/afterglow.json Glass 7301
```

The lab renders the current mix and three seeded groove variations of one named track. Each take is measured from rendered PCM: peak, RMS, crest factor, spectral centroid, strongest FFT bin and over-range samples. It advises if the mix clips or peaks above a −3 dBFS review target, but never changes gain or ranks musical quality. Identical inputs and seeds repeat inside a build; it does not claim cross-platform bit identity.

In Spectral Desk, **Compare groove takes** works on a snapshot off the render thread. **Cancel comparison** stops between takes. If the source changed, stale results cannot be used. **Use take** applies the selected groove to the in-memory editor only; audio rendering and file exports remain explicit. Adopt a take, render to a new filename, then preview on Windows or open the WAV in your own player. It does not call Ollama, write Engram memory, or pretend to have trained on the result.


## Local Composer: a model proposes, the renderer verifies

Open **Local Composer** in the studio header. Start Ollama independently, supply an exact installed model name and enter a brief, for example: “Four bars in A minor. A rising glass motif, a small rest before each answer, and a return to the original motif.” Nothing connects on startup. A request sends only that brief, model name and the arrangement schema to the local Ollama generate endpoint. The studio does not download models, send the open score, read its paths, save the prompt to Engram, follow redirects or use a proxy. Use a locally installed model rather than a cloud-backed Ollama model if your brief must stay on the machine; the studio cannot control an independently configured Ollama server.

The schema describes four to eight 4/4 bars: a scale, tempo, one chord and eight melody slots per bar, including explicit rests. The studio converts a validated plan into a deterministic three-track score with a Glass melody, Reed triads and Tide bass. Unknown fields, missing melody, invalid notes, incomplete output and oversized responses are rejected. A completed request only displays a draft summary. **Replace editor with draft** is a separate action after reviewing that summary; it changes the in-memory score only. Save existing unsaved edits before replacing them. WAV, stems, MIDI and Listening Lab use the existing offline paths after adoption.

Tests exercise a mock loopback server, HTTP/schema boundaries, pitch and timing, and real WAV synthesis and MIDI output from a fixture. Those tests establish the request and score contract, not the reliability or taste of any actual model. A separate real-model smoke is recorded below; it does not make real-model behavior a CI guarantee. See Ollama's [structured outputs](https://docs.ollama.com/capabilities/structured-outputs) and [Generate API](https://docs.ollama.com/api/generate).


## Keepsake: portable project snapshots

In the native workbench, open **Project…**, name the arrangement, enter a new snapshot filename and click **Save new snapshot**. A snapshot includes the validated score, project title, active track and groove seed. To continue that arrangement later, open the same file from **Project…**. Opening it replaces the in-memory editor only after the entire file validates. A malformed, oversized or newer-format file leaves the current work intact. No prompt, audio binaries, credentials or external paths are included.

A save flushes a complete staging file beside the destination before publishing under the requested name without replacing existing data. This works on filesystems that support hard links, such as normal NTFS and Linux volumes; use one of those when saving to removable media fails. A process interruption before publication can leave a hidden `.euphonia-stage-*` folder; the `snapshot.json` inside may be recoverable by opening it after validation. Previous snapshots are never altered. There is no automatic save, historical revision pruning or guarantee against hardware power loss.

CLI access to the optional, unchanged loopback composer is also available for a repeatable real-model check, once an installed local Ollama model has been selected:

```sh
motif-audio compose-local YOUR_LOCAL_MODEL brief.txt draft.json
motif-audio render-score draft.json draft.wav
motif-audio analyze draft.wav
```

The CLI exports only a new file. Using these commands does not download a model or run generated code.

### Real-model evidence: Quiet Orbit

On December 12, 2026, in an isolated Linux x86-64 CPU environment, the actual MotifAI CLI sent its standard schema to Ollama 0.40.7 with cloud access disabled. The locally installed `qwen2.5:0.5b` model had Ollama ID `a8b0c5157701` and GGUF SHA-256 `c5396e06af294bd101b30dce59131a76d2b773e76950acc870eda801d3ab0515`. The request asked for four bars at 112 BPM in A minor (MIDI tonic 57), a rising glass motif, and rests before each answer.

The resulting [Quiet Orbit score](../examples/scores/quiet-orbit.json) contains a 32-note Glass melody, 12 Reed harmony notes and 8 Tide bass notes. It preserved four bars, the tempo and the requested A-minor scale, but supplied notes in all 32 melody slots, omitting the requested rests. That's a real limitation of this trial, not a successful instruction-following check. The render was 411,429 stereo frames at 48 kHz with no clipping or above-range samples, and the format-1 MIDI was 620 bytes. The exact sample WAV, not bundled with the repo, had SHA-256 `fb60e331b04cc06f04b3d32f694fcfa1377c9dabcb35a1095ab340a25476833d`. No physical listening, repeatability of model generation, Windows model trial or artistic assessment is implied. CI renders the preserved score without installing Ollama, downloading weights or rerunning stochastic inference.


## Mosaic I · Resonance Bridge

From **Local Composer**, **Audition draft in Strudel** hands the generated draft to the browser before replacing anything in the studio. Or edit the draft, take it through Listening Lab, then choose **Strudel…** to open, copy or export the current arrangement. A short export opens in the Strudel REPL via its score fragment. Long exports are copied to the clipboard for explicit paste. The user starts playback. Copy and export are offline; opening the REPL uses the Strudel website and its code can read the supplied fragment. The source brief is never included.

```sh
motif-audio export-strudel examples/scores/quiet-orbit.json nocturne quiet-orbit.strudel
```

The exporter validates music data first, separates overlapping notes into voices, then emits weighted rests and note segments with aligned gain values. One cycle is the whole score. No note rounding or quantization is introduced. **Clear**, **Nocturne** and **Pulse** change the synth, envelope, filter and room where appropriate, not MIDI pitches, timing, panning or the velocity-based dynamics. The native synths and Strudel synths are not sonically identical. The code has no user strings, script imports or model-provided JavaScript; existing Strudel terminal generation is unchanged. Arbitrary Strudel import is not implemented.

The CI-only check uses the official Strudel 1.3.0 core, mini parser and transpiler, pinned in its separate npm lockfile. It evaluates only deterministic code emitted from known repository fixtures. It queries two cycles of both fixtures in all three palettes, checking exact tick alignment, pitch, overlap, pan and dynamics (624 events total). The Node check does not start speakers or measure the browser audio output. Test packages are not bundled with MotifAI. References: [mini-notation](https://strudel.cc/learn/mini-notation/), [synths](https://strudel.cc/learn/synths/), [effects](https://strudel.cc/learn/effects/).


## Mosaic II · Form and motion

**Mosaic form** in Local Composer is an opt-in alternative to Quick sketch. It asks an installed local Ollama model for two six-note motifs, eight harmonic roots, a mode and tempo, and three bounded musical choices: groove, development, and contrast character. The Rust arranger builds an eight-bar piece: opening, developed statement, contrasting statement and return. Lift raises the original in-scale, Mirror reflects its contour, and Echo shifts alternate onsets. Swing and Lilt delay selected offbeats without quantizing the rest of the score. A separately panned counterline answers selected bars. Intimate reduces contrast bass activity; Bloom spreads extended chord voices; Drive changes the bass rhythm and shortens the lead articulation. The first returning bar quotes the original motif, and the final bar uses a tonic chord and note with a short breath before the whole piece loops.

The model does not choose arbitrary instruments, code, effects commands or file paths. The arranger deliberately makes structural guarantees the model does not have to follow consistently. The model's selection of notes, key and settings can still miss the user's prompt. Save, edit, compare, render or audition the result through the existing studio, and choose a Strudel palette separately. Quick sketch is unchanged.

```sh
motif-audio arrange-mosaic examples/scores/mosaic-violet-hour.plan.json violet-hour.json
motif-audio export-strudel violet-hour.json nocturne violet-hour.strudel
motif-audio render-score violet-hour.json violet-hour.wav
motif-audio compose-mosaic YOUR_LOCAL_MODEL brief.txt my-mosaic.json
```

The checked-in **Violet Hour** plan is an authored engineering and musical fixture, not model output. CI tests its exact rest positions, section contrast, return, render length and clipping; it also compares events with the official Strudel pattern runtime. The live synth palette changes sound design without changing the score. This is an eight-bar form, not unrestricted composition or arbitrary Strudel import.


**Amethyst Return** is a separate real-model trial using Ollama 0.40.7 and the same isolated CPU-only `qwen2.5:0.5b` checkpoint as Quiet Orbit. It rendered 822,857 stereo frames at 48 kHz, zero above-range samples, and exported a 1,159-byte type-1 MIDI file. The brief requested 112 BPM in A minor, a mirrored development, a busier contrast and a lilting return. The score keeps 112 BPM and the returning contour; the model lifted instead of mirroring, and chose the same six-note contour for the contrast lead. The contrast still has a faster bass figure, staggered extended chord notes and an answering part. That's an observed distinction between model choices and the arranger's guarantees, not an instruction-following guarantee. The exact [validated score](../examples/scores/mosaic-amethyst-return.json) is the evidence fixture; the native WAV SHA-256 was `7d0d39868a2c4dac72b33ceb7daa68ccbd09e5405b5e6428635cfb0f1fda1bff`. No artistic ranking or Windows audio device result is inferred.

### Strudel Web Audio qualification

The checked-in browser probe takes the Amethyst Return fixture through MotifAI's exact Strudel exporter, the official Strudel transpiler/pattern runtime, and SuperDough 1.4.0 in Chrome for Testing headless 145.0.7632.6. It schedules one full cycle into a 48 kHz stereo OfflineAudioContext, with time for effect tails. No speaker, public REPL page, network-loaded sample, audio worklet or physical Windows playback was involved. Fresh page contexts isolate the mixes; timed reverb can vary between runs.

```sh
npm ci --prefix scripts/strudel-audio-check --ignore-scripts --no-audit --no-fund
MOTIF_CHROME_EXECUTABLE=/absolute/path/to/chrome node scripts/strudel-audio-check/run.mjs target/release/motif-audio
```

One recorded Linux run rendered 102 events and 870,858 frames per palette. Maximum absolute amplitude by palette was Clear 0.0764, Nocturne 0.0869, Pulse 0.0781. Each stereo buffer was non-silent and contained no samples at or above full scale. This confirms audio was synthesized by the browser engine from the real exported pattern, not subjective quality or operating-system device compatibility. The probe and its packages are not part of the portable app.


## Mosaic III · Touch the score

Open the built-in **Amethyst Return** demo without Ollama, or load a score from JSON. Click a note in the piano roll to open its controls: start and length in ticks, MIDI pitch, and velocity. **Apply note** validates the requested edit before changing the arrangement. **Add note** starts at the end of the selection (or at tick zero); **Remove note** removes only the selected note. **Undo note edit** restores the previous arrangement only while that edit is still the last change. Pending raw JSON must be applied before editing visually. No action writes to the source file. Save a new snapshot or export the revised arrangement directly to Strudel, WAV or MIDI.

The Windows and Linux native-package smoke modifies exactly one note, validates its isolation, rolls it back, then asks the packaged CLI to export the edited score to Strudel. The startup sample remains Afterglow. The Windows ZIP also includes the tested Mosaic plan and generated Amethyst Return score.

### Alpha.2 CPU regression comparison

Compared the immediate pre-edit commit `26883bb` against review build `23542cb`, using locked optimized CLI binaries in the same isolated Linux x86-64 cloud VM (AMD EPYC 9V74 host model). One warmup per build and score; 12 timed pairs with alternating build order; fresh temporary WAVs. The result includes CLI startup and local file I/O, not speakers. Output WAV hashes matched before and after for each identical input.

| Fixture | Render median before → after | Analyze median before → after |
| --- | ---: | ---: |
| Afterglow, 500,870 frames | 72.04 → 71.10 ms | 7.91 → 7.97 ms |
| Amethyst Return, 822,857 frames | 116.79 → 117.96 ms | 10.60 → 11.06 ms |

The observed medians were close. The short run had noisy tails (the 12-sample p95 is the sample maximum), so it does not establish an optimization win or an absence of all regression. [Comparison script](../scripts/compare_render.py) reproduces the same method with your own binaries. No GPU DSP was involved; the UI renderer uses WGPU, while CPU synthesis keeps the audio pipeline portable. Physical RTX 4070, interactive latency, and audio-device benchmarks were not measured.

### Connected architecture

```mermaid
flowchart LR
    Brief[Explicit local prompt] --> Ollama[Loopback Ollama]
    Ollama --> Plan[Bounded note or Mosaic plan]
    Plan --> Score[Validated shared Rust score]
    Editor[Native note editor] <--> Score
    Project[Versioned project snapshots] <--> Score
    Score --> CPU[CPU PCM mix and stems]
    Score --> MIDI[MIDI export]
    CPU --> Evidence[Waveform, spectral view and take comparison]
    Score --> Code[Deterministic Strudel source]
    Code --> Browser[User-initiated live coding in Strudel]
    Terminal[Original Rust terminal workflows] --> Browser
```

Only the browser executes the Strudel interchange script. The native editor works from bounded data and does not interpret arbitrary Strudel input. The bounded return path below imports only explicit native snapshots or static note text; there is no general inverse for Strudel programs.


### Windows visual qualification

The first Alpha.2 Windows capture exposed a startup theme mismatch on a light-system runner: pale text and bright panels around the dark roll. The studio now explicitly selects its configured dark style instead of styling whichever desktop theme happens to be active during startup. The real framebuffer capture also rejects a washed-out background, so the native window and portable package cannot pass the screenshot gate with that regression. This change affects UI colors, not notes, project data or audio output.

## Mosaic · Reprise: bring the notes back into the studio

**Strudel… → Save round-trip .strudel** exports a local, editable score snapshot
alongside valid playable Strudel text. Reopen it with **Validate import**, review
its tempo and track/note counts, then explicitly replace the in-memory editor.
The snapshot retains track names, instruments, gain, pan, velocity, overlaps,
silence and exact note timing. The importer regenerates the expected Strudel
code from the checked score and refuses any mismatch; it cannot silently
ignore edits made to the Strudel text. This is a consistency check, not a
signature. Snapshot comments contain the full score, not encrypted data.
**Copy code**, **Open in Strudel**, and the ordinary export keep their previous
behavior and do not include this private score metadata.

The offline static importer also accepts simple hand-edited patterns such as
[Returning Light](../examples/strudel/returning-light.strudel). Declare a cycle
with `setcpm(BPM * 960 / LENGTH_IN_TICKS)`, then write
`note("60@2 ~ 67")` or a `stack(...)` of up to 16 note voices. Supported tokens
are MIDI pitches 0–127, a rest `~`, and positive integer weights `@n`. Segments
divide that voice's cycle by relative weight. Each boundary must land on an
exact native tick; the importer refuses to round. Static import uses centered
sine tracks (gain 50, velocity 100), so it preserves rhythm and pitch, not
Strudel's timbre. Sample playback, effects, arbitrary JavaScript, nested
mini-notation, and generative transforms are not imported. No script or network
request runs during validation or import. Original files are never changed.

```sh
motif-audio export-strudel-snapshot examples/scores/afterglow.json nocturne afterglow-reprise.strudel
motif-audio import-strudel afterglow-reprise.strudel restored.json
motif-audio import-strudel examples/strudel/returning-light.strudel returning-light.json
motif-audio render-score returning-light.json returning-light.wav
```

### Mosaic Scenes: take a section without losing the song

In the Strudel panel, enable **Use only a bar range**, enter inclusive bar numbers, and render a section WAV or export the same excerpt to Strudel. The source score and project snapshots stay unchanged. Section WAVs include the selected bars in the filename and never overwrite an existing file. A held note that crosses either boundary is clipped; touching the first boundary starts a fresh synth attack, so the result is a score-domain excerpt rather than a cut from a recording. Selecting through the last bar preserves its original partial length and silence.

The same crop is available without the desktop or a model:

```sh
motif-audio extract-bars examples/scores/mosaic-amethyst-return.json 5 6 amethyst-contrast.json
motif-audio render-score amethyst-contrast.json amethyst-contrast.wav
motif-audio export-strudel-snapshot amethyst-contrast.json nocturne amethyst-contrast.strudel
```

**Mosaic Arc:** Choose **original**, **build**, **recede**, or **swell** beside the bar range. The selected curve is baked into the excerpt’s note velocities and carried into native WAV, Strudel gain and round-trip files. It keeps pitches, rhythm, mix and the source score intact. The curves soften note attacks toward 55% of their original velocity at their quiet end; they are not waveform fades or extra gain. Curve-specific output names let you audition each version side by side.

```sh
motif-audio shape-bars examples/scores/mosaic-amethyst-return.json 5 6 build amethyst-build.json
motif-audio render-score amethyst-build.json amethyst-build.wav
```

**Mosaic A/B:** Select a non-original section curve and choose **Render A/B WAV**. Hear the untouched excerpt first, then 0.4 seconds of silence and the shaped take. Both passes keep their original gain; there is no normalization or crossfade. The CLI prints actual per-take peak/RMS/clipping and the exact frame where the second take starts; it writes one new WAV without touching the project.

```sh
motif-audio audition-bars examples/scores/mosaic-amethyst-return.json 5 6 swell amethyst-comparison.wav
```

**Mosaic Relay:** Turn on **Append another range** to audition a short arrangement in a different order, with a separate dynamics curve for each phrase. The second phrase starts on a quarter-note boundary; **Leave one beat between** adds one silent beat after that alignment. This is a score arrangement, not a waveform crossfade. Relay outputs preserve the source score and carry the same timing into WAV and Strudel snapshots. The total is still subject to the standard 30-second and polyphony limits. A/B auditions are for a single section.

```sh
motif-audio relay-bars examples/scores/mosaic-amethyst-return.json 5-6:build 1-2:swell breath amethyst-relay.json
motif-audio render-score amethyst-relay.json amethyst-relay.wav
```

**Relay sketches:** Use **Editable Relay sketch** in the Strudel panel to save a new local `.relay.json`. It embeds the original score, mixer and editor context plus the two range selections, curves and join. Reopen it with **Open Relay sketch in editor** to keep editing those choices instead of working from a flattened result. Opening deliberately replaces the editor after validation, but does not alter any saved file. Sketches contain your editable original score, so share them only when intended.

```sh
motif-audio save-relay-sketch examples/scores/mosaic-amethyst-return.json 5-6:build 1-2:swell breath amethyst.relay.json
motif-audio resolve-relay-sketch amethyst.relay.json amethyst-arranged.json
```

**Mosaic Antiphon** writes a quiet, separately editable answer track instead of doubling the melody. It reflects the recent call into the selected major or natural-minor scale, then places replies only in genuine rests on the selected monophonic track, with breathing room on both sides. Overlapping or too-busy melodies are rejected rather than rewritten. The tonal center is explicit (0=C, 9=A); the tool does not guess a key or promise chord-by-chord consonance. The included *Night Dialogue* study supplies four deliberately spaced A-minor calls.

```sh
motif-audio answer-melody examples/scores/night-dialogue.json Call 9 minor night-answer.json
motif-audio render-score night-answer.json night-answer.wav
motif-audio export-strudel-snapshot night-answer.json nocturne night-answer.strudel
```

In Studio, select a monophonic track and open **Antiphon…**. Set the key and choose **Preview notes** to see the reply count without touching the editor. **Render preview WAV** auditions the proposed mix without adopting it. **Add as editable track** makes the reply part of the current editor score; use normal project saving or Strudel export to keep it. Changing the score, selected track, tonic or mode invalidates the staged preview. To try the included study, load `examples/scores/night-dialogue.json` and choose the Call track in A minor.

**Mosaic Voices:** Pick **mirror** to invert the source contour, **echo** to keep its direction where the scale permits, or **resolve** to steer each reply toward the chosen tonic. All three share the same reply timing and rests, so comparison isolates the contour. Mirror remains the default and reproduces the original Night Dialogue. The Studio preview file names include the style, and changing styles invalidates a previously staged reply.

```sh
motif-audio answer-melody examples/scores/night-dialogue.json Call 9 minor resolve night-resolve.json
```

**Mosaic Anchor** lets a named backing track guide a reply. At each answer onset, it finds the in-key notes actually sounding in that guide and selects the nearest matching pitch class in the reply register. If the guide is resting or has no in-key pitch at that instant, the original reply note is retained. The CLI reports how many notes were supported. It never edits the source, infers chord labels, or promises consonance across later harmony changes. With an active guide, guide tones take precedence over Resolve's unaccompanied tonic ending.

```sh
motif-audio answer-harmony examples/scores/night-dialogue.json Call "Night bed" 9 minor mirror night-guided.json
motif-audio render-score night-guided.json night-guided.wav
```
