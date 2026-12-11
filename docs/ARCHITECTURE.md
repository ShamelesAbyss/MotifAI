# MotifAI / Architecture and source audit

Baseline: [29d6ac9](https://github.com/ShamelesAbyss/MotifAI/commit/29d6ac9997fba62e4a366ed1e17424d692b5199e), v7.3.0. Static inspection of nine Rust modules, checked-in knowledge inventories, manifest, repository tree and release metadata. This is not a runtime, audio-quality or security certification.

## Request lifecycle

1. The Ratatui/Crossterm terminal collects the user's brief, style and active score. The orchestrator determines work mode and harmonic context.
2. The recipe compiler reads the mandatory rulebook, chooses task-aware model settings, slices relevant domains and bounds optional material. Curated palette, production references, Golden Scorebook and Engram have separate policies.
3. Local Ollama (`127.0.0.1:11434`) provides model discovery and streamed candidate generation over NDJSON. The compiler compares approximate input costs against effective context and output budget.
4. Source is extracted and narrowly healed; lexical preflight rejects recognized defects. The compatibility function name `validate_strudel_ast` does not imply a real JS AST parser.
5. The loopback browser bridge (`127.0.0.1:7777`) sends candidate IDs and code to a pinned Strudel REPL loaded from unpkg. It receives candidate-specific, token-checked reports, tracks recent clients, and bounds the wait. Unavailable runtime is a distinct result; successful evaluation does not prove audible output.
6. A failed candidate may be repaired for up to five generation attempts. Accepted score snapshots support undo/redo (32-entry cap), and explicit audition/feedback is separate from technical validation.

## Memory

Sonic Intelligence owns persistence (schema v4; maximum 200 experiments, 500 knowledge entries and 100 profile events). It uses temp-file writes, sync and replacement logic, preserves corrupt files where possible, and blocks persistence when encountering unsupported future schema versions. Engram ranks existing findings without changing model weights or the storage schema. Preference eligibility requires at least two decisive explicit signals, provenance and non-heuristic/non-descriptive evidence; repeated technical warnings require two AST/runtime failures. Recency half-life: 180 days. Budget: eight notes, four/category, 240 characters/note and 192–512 estimated tokens. The review overlay separates finding-specific feedback from whole-track approval and shows delivery status.

## Static audit results

| Check | Result |
|---|---|
| Cargo package / app | `strudel-forge` v7.3.0, Rust 2021; APP_VERSION matches |
| Published release | v7.2.0; no attached binaries at audit |
| Palette archive | 65 blueprints, 31 instrument palettes, 13 production palettes, 11 visual palettes |
| Production knowledge | 31 technique entries; 14 research-source entries |
| Test declarations | main 12; orchestrator 19; recipe_engine 18; engram_planner 9; sonic_intelligence 11; strudel_ast 34; strudel_knowledge 12; composition_blueprints 10; memory_review 0 (125 total) |
| CI workflows | None checked in at baseline |
| Existing screenshots | Three historical captures, retained without relabeling as v7.3.0 |
| License | MIT; original license retained |

## Engineering boundaries and recommended work

- Publish a v7.3.0 release if desired; keep source and release status separate until then.
- Add CI for locked builds, tests and formatting; add memory-review overlay tests and browser integration coverage.
- Ensure runtime verification remains separate from actual audio audition. A browser evaluation may succeed without audible output.
- Local inference does not imply offline or fully sandboxed execution: the pinned REPL and optional samples/reference retrieval can use networks. Consider vendoring audited runtime assets for an explicitly offline build.
- Reference-fetching defenses include public address checks, DNS pinning, redirect checks, bounded response size and untrusted context treatment. This audit does not establish immunity to all network or prompt-injection risks.
- Score exports use generation and whole-second timestamps; add a collision-safe suffix and exclusive creation if strictly non-overwriting exports are required.
- Preserve the mandatory rulebook and curated knowledge assets alongside the source. A missing rulebook is a generation error; token estimates are approximate and context support varies by model.

No Rust code, dependencies, runtime assets, knowledge files, release tags or published release metadata were changed by the branding update.
