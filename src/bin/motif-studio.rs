//! Euphonia's native desktop score workbench. It runs no generated scripts.
use std::{
    env,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Duration,
};

use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use strudel_forge::{
    audio::{inspect, parse_score, read_bounded, wav_stereo, write_new, RATE},
    listening::{compare, Study},
    local_composer::{compose, compose_mosaic},
    notes::{apply as apply_note_edit, NoteEdit},
    project::Project,
    score::{Note, Score},
    spectral::{observe, Observation},
    strudel_bridge::{export as export_strudel, Palette as StrudelPalette},
    strudel_return::{export_snapshot, import as import_strudel, Origin, MAX_IMPORT_BYTES},
};

const AFTERGLOW: &str = include_str!("../../examples/scores/afterglow.json");
const AMETHYST: &str = include_str!("../../examples/scores/mosaic-amethyst-return.json");
const INK: Color32 = Color32::from_rgb(12, 12, 23);
const PANEL: Color32 = Color32::from_rgb(22, 22, 38);
const LINE: Color32 = Color32::from_rgb(51, 47, 72);
const TEXT: Color32 = Color32::from_rgb(227, 220, 244);
const VIOLET: Color32 = Color32::from_rgb(186, 154, 255);
const CYAN: Color32 = Color32::from_rgb(104, 219, 228);
const AMBER: Color32 = Color32::from_rgb(247, 184, 128);
const PALETTE: [Color32; 3] = [VIOLET, CYAN, AMBER];

const STRUDEL_REPL: &str = "https://strudel.cc/";

fn open_strudel(ctx: &egui::Context, code: String) -> Result<String> {
    // The user explicitly chose a browser handoff. Large scores use the
    // clipboard to avoid browser/Windows URL length limitations.
    let encoded = STANDARD
        .encode(code.as_bytes())
        .replace('+', "%2B")
        .replace('/', "%2F")
        .replace('=', "%3D");
    if encoded.len() <= 5_500 && open::that(format!("{STRUDEL_REPL}#{encoded}")).is_ok() {
        return Ok("Opened the arrangement in Strudel. Press Play in the browser.".into());
    }
    ctx.copy_text(code);
    open::that(STRUDEL_REPL).context("code copied, but could not open the Strudel REPL")?;
    Ok("Code copied. Paste it into Strudel and press Play.".into())
}

fn strudel_palette(ui: &mut egui::Ui, palette: &mut StrudelPalette) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Live mix");
        for option in StrudelPalette::ALL {
            ui.selectable_value(palette, option, option.label());
        }
    });
}

struct PendingStudy {
    snapshot: String,
    cancel: Arc<AtomicBool>,
    result: mpsc::Receiver<Result<Study, String>>,
}

#[derive(Default)]
struct LocalComposer {
    open: bool,
    strudel_palette: StrudelPalette,
    mosaic: bool,
    result_mosaic: bool,
    model: String,
    brief: String,
    status: String,
    pending: Option<mpsc::Receiver<Result<Score, String>>>,
    result: Option<Score>,
}

impl LocalComposer {
    fn start(&mut self) -> Result<()> {
        let (model, brief, mosaic) = (self.model.clone(), self.brief.clone(), self.mosaic);
        let (send, recv) = mpsc::channel();
        std::thread::Builder::new()
            .name("local-composer".into())
            .spawn(move || {
                let result = (|| -> Result<Score> {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()?;
                    if mosaic {
                        rt.block_on(compose_mosaic(&model, &brief))
                    } else {
                        rt.block_on(compose(&model, &brief))
                    }
                })()
                .map_err(|e| format!("{e:#}"));
                let _ = send.send(result);
            })?;
        self.result = None;
        self.result_mosaic = mosaic;
        self.pending = Some(recv);
        self.status = "Waiting for local Ollama (up to 90 seconds).".into();
        Ok(())
    }

    fn panel(&mut self, ctx: &egui::Context) -> Option<Score> {
        if let Some(pending) = &self.pending {
            match pending.try_recv() {
                Ok(Ok(score)) => {
                    self.status = format!(
                        "Validated draft: {} bars at {} BPM. Your score is unchanged.",
                        score.length_ticks / 3840,
                        score.bpm
                    );
                    self.result = Some(score);
                    self.pending = None;
                }
                Ok(Err(error)) => {
                    self.status = error;
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.status = "Local composition worker stopped.".into();
                    self.pending = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(175))
                }
            }
        }
        if !self.open {
            return None;
        }
        let mut open = self.open;
        let mut adopt = false;
        egui::Window::new("Local Composer").open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.label("Optional: enter an installed Ollama model and ask for a 4–8 bar arrangement. MotifAI sends only your brief and the model name to Ollama on this PC. Pick a local model, not a cloud-backed model, to keep the brief on this machine.");
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                ui.label("Installed model name");
                ui.add(egui::TextEdit::singleline(&mut self.model).char_limit(100).hint_text("Exact model:tag"));
                ui.horizontal_wrapped(|ui| {
                    ui.label("Form");
                    ui.selectable_value(&mut self.mosaic, false, "Quick sketch");
                    ui.selectable_value(&mut self.mosaic, true, "Mosaic form");
                });
                if self.mosaic {
                    ui.small("Eight bars: opening motif, development, contrast, and return.");
                }
                ui.label("Composition brief");
                ui.add(egui::TextEdit::multiline(&mut self.brief).char_limit(2000).desired_rows(3));
                if ui.button("Request local draft").clicked() {
                    if let Err(error) = self.start() {
                        self.status = format!("{error:#}");
                    }
                }
            });
            ui.label(&self.status);
            if let Some(score) = &self.result {
                if self.result_mosaic {
                    ui.small("1–2 Opening  ·  3–4 Development  ·  5–6 Contrast  ·  7–8 Return");
                }
                for track in &score.tracks {
                    ui.label(format!("{}: {} notes", track.name, track.notes.len()));
                }
                strudel_palette(ui, &mut self.strudel_palette);
                if ui.button("Audition draft in Strudel").clicked() {
                    self.status = export_strudel(score, self.strudel_palette)
                        .and_then(|code| open_strudel(ctx, code))
                        .unwrap_or_else(|e| format!("{e:#}"));
                }
                ui.small("This loads the draft into the editor. Save any unsaved work first. No files are overwritten.");
                adopt = ui.button("Replace editor with draft").clicked();
            }
        });
        self.open = open;
        if adopt {
            self.open = false;
            self.result.take()
        } else {
            None
        }
    }
}

struct NoteFocus {
    track: usize,
    index: usize,
    original: Note,
    draft: Note,
}

struct NoteUndo {
    score: Score,
    after: Score,
    track: usize,
    index: Option<usize>,
}

struct StagedAnswer {
    draft: String,
    selected: usize,
    tonic: u8,
    mode: strudel_forge::antiphon::Mode,
    style: strudel_forge::antiphon::Style,
    answer: strudel_forge::antiphon::Answer,
}

struct Studio {
    score: Score,
    composer: LocalComposer,
    project_open: bool,
    strudel_open: bool,
    antiphon_open: bool,
    antiphon_tonic: u8,
    antiphon_mode: strudel_forge::antiphon::Mode,
    antiphon_style: strudel_forge::antiphon::Style,
    antiphon_pending: Option<StagedAnswer>,
    strudel_palette: StrudelPalette,
    strudel_path: String,
    strudel_pending: Option<(Score, Origin)>,
    scene_active: bool,
    scene_first: u32,
    scene_last: u32,
    scene_dynamics: strudel_forge::scenes::Dynamics,
    relay_active: bool,
    relay_first: u32,
    relay_last: u32,
    relay_dynamics: strudel_forge::scenes::Dynamics,
    relay_breath: bool,
    relay_sketch_path: String,
    project_path: String,
    project_title: String,
    draft: String,
    source_path: String,
    output_path: String,
    status: String,
    selected: usize,
    note_focus: Option<NoteFocus>,
    note_undo: Option<NoteUndo>,
    seed: u64,
    show_code: bool,
    result: Option<mpsc::Receiver<Result<(PathBuf, Observation), String>>>,
    pending_study: Option<PendingStudy>,
    study: Option<(String, Study)>,
    last_wav: Option<PathBuf>,
    last_audio: Option<Observation>,
    smoke_frames: Option<u8>,
    capture_path: Option<PathBuf>,
}

impl Studio {
    fn new(smoke: bool) -> Result<Self> {
        Ok(Self {
            score: parse_score(AFTERGLOW.as_bytes())?,
            composer: LocalComposer::default(),
            project_open: false,
            strudel_open: false,
            antiphon_open: false,
            antiphon_tonic: 9,
            antiphon_mode: strudel_forge::antiphon::Mode::Minor,
            antiphon_style: strudel_forge::antiphon::Style::Mirror,
            antiphon_pending: None,
            strudel_palette: StrudelPalette::default(),
            strudel_path: String::new(),
            strudel_pending: None,
            scene_active: false,
            scene_first: 1,
            scene_last: 2,
            scene_dynamics: Default::default(),
            relay_active: false,
            relay_first: 1,
            relay_last: 2,
            relay_dynamics: Default::default(),
            relay_breath: false,
            relay_sketch_path: String::new(),
            project_path: String::new(),
            project_title: "Afterglow".into(),
            draft: AFTERGLOW.into(),
            source_path: String::new(),
            output_path: "afterglow-preview".into(),
            status: "Afterglow is loaded. Select a track or edit its score.".into(),
            selected: 0,
            note_focus: None,
            note_undo: None,
            seed: 7301,
            show_code: false,
            result: None,
            pending_study: None,
            study: None,
            last_wav: None,
            last_audio: None,
            smoke_frames: smoke.then_some(0),
            capture_path: None,
        })
    }

    fn focus_note(&mut self, track: usize, index: usize) {
        self.selected = track;
        self.note_focus = self.score.tracks[track]
            .notes
            .get(index)
            .map(|note| NoteFocus {
                track,
                index,
                original: note.clone(),
                draft: note.clone(),
            });
    }

    fn commit_note(&mut self, edit: NoteEdit) -> Result<()> {
        ensure!(
            parse_score(self.draft.as_bytes())? == self.score,
            "Apply your pending JSON changes before editing notes."
        );
        let previous_index = self
            .note_focus
            .as_ref()
            .filter(|n| n.track == self.selected)
            .map(|n| n.index);
        let (after, selected) = apply_note_edit(&self.score, self.selected, edit)?;
        let draft = serde_json::to_string_pretty(&after)?;
        self.note_undo = Some(NoteUndo {
            score: std::mem::replace(&mut self.score, after.clone()),
            after,
            track: self.selected,
            index: previous_index,
        });
        self.draft = draft;
        self.note_focus = None;
        if let Some(selected) = selected {
            self.focus_note(self.selected, selected);
        }
        Ok(())
    }

    fn undo_note(&mut self) -> Result<()> {
        let undo = self.note_undo.as_ref().context("No note edit to undo.")?;
        ensure!(
            self.score == undo.after && parse_score(self.draft.as_bytes())? == undo.after,
            "The arrangement changed after that edit. Undo would discard those changes."
        );
        let draft = serde_json::to_string_pretty(&undo.score)?;
        let undo = self.note_undo.take().expect("undo was checked above");
        self.score = undo.score;
        self.draft = draft;
        self.selected = undo.track;
        self.note_focus = None;
        if let Some(index) = undo.index {
            self.focus_note(self.selected, index);
        }
        Ok(())
    }

    fn note_panel(&mut self, ui: &mut egui::Ui) {
        if self.note_focus.as_ref().is_some_and(|n| {
            n.track != self.selected
                || self.score.tracks[n.track].notes.get(n.index) != Some(&n.original)
        }) {
            self.note_focus = None;
        }
        let mut edit = None;
        let mut undo = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("NOTE EDITOR")
                    .strong()
                    .monospace()
                    .color(CYAN),
            );
            if let Some(n) = &mut self.note_focus {
                let last = self.score.length_ticks - 1;
                ui.add(
                    egui::DragValue::new(&mut n.draft.midi)
                        .range(0..=127)
                        .prefix("MIDI "),
                );
                ui.add(
                    egui::DragValue::new(&mut n.draft.tick)
                        .range(0..=last)
                        .prefix("Start "),
                );
                ui.add(
                    egui::DragValue::new(&mut n.draft.length)
                        .range(1..=last + 1)
                        .prefix("Length "),
                );
                ui.add(
                    egui::DragValue::new(&mut n.draft.velocity)
                        .range(1..=127)
                        .prefix("Velocity "),
                );
                if ui
                    .add_enabled(n.original != n.draft, egui::Button::new("Apply note"))
                    .clicked()
                {
                    edit = Some(NoteEdit::Replace {
                        index: n.index,
                        note: n.draft.clone(),
                    });
                }
                if ui.button("Remove note").clicked() {
                    edit = Some(NoteEdit::Remove { index: n.index });
                }
            } else {
                ui.small("Click a note above to edit its pitch, timing or velocity.");
            }
            if ui.button("Add note").clicked() {
                let tick = self.note_focus.as_ref().map_or(0, |n| {
                    (n.original.tick + n.original.length).min(self.score.length_ticks - 1)
                });
                let midi = self.note_focus.as_ref().map_or(60, |n| n.original.midi);
                edit = Some(NoteEdit::Insert(Note {
                    tick,
                    length: 480.min(self.score.length_ticks - tick),
                    midi,
                    velocity: 72,
                }));
            }
            undo = ui
                .add_enabled(
                    self.note_undo
                        .as_ref()
                        .is_some_and(|n| n.after == self.score),
                    egui::Button::new("Undo note edit"),
                )
                .clicked();
        });
        if let Some(edit) = edit {
            self.status = self.commit_note(edit).map_or_else(
                |e| format!("{e:#}"),
                |_| "Note updated. Your source file is unchanged.".into(),
            );
        } else if undo {
            self.status = self
                .undo_note()
                .map_or_else(|e| format!("{e:#}"), |_| "Undid the last note edit.".into());
        }
    }

    fn stage_strudel(&mut self, path: &Path) -> Result<()> {
        self.strudel_pending = None;
        let bytes = read_bounded(path, MAX_IMPORT_BYTES as u64)?;
        self.strudel_pending = Some(import_strudel(&bytes)?);
        Ok(())
    }

    fn adopt_strudel(&mut self) -> Result<()> {
        let (score, _) = self
            .strudel_pending
            .as_ref()
            .context("no validated import")?;
        let draft = serde_json::to_string_pretty(score)?;
        let (score, _) = self.strudel_pending.take().context("no validated import")?;
        #[cfg(target_os = "windows")]
        if self.last_wav.is_some() {
            playback::stop();
        }
        self.last_wav = None;
        self.last_audio = None;
        self.study = None;
        self.note_focus = None;
        self.note_undo = None;
        self.selected = 0;
        self.draft = draft;
        self.score = score;
        Ok(())
    }

    fn relay_settings(
        &self,
    ) -> (
        strudel_forge::relay::Phrase,
        strudel_forge::relay::Phrase,
        strudel_forge::relay::Transition,
    ) {
        use strudel_forge::relay::{Phrase, Transition};
        let first = Phrase {
            first: self.scene_first,
            last: self.scene_last,
            dynamics: self.scene_dynamics,
        };
        let second = Phrase {
            first: self.relay_first,
            last: self.relay_last,
            dynamics: self.relay_dynamics,
        };
        (
            first,
            second,
            if self.relay_breath {
                Transition::Breath
            } else {
                Transition::Tight
            },
        )
    }

    fn save_relay_sketch(&self, path: &Path) -> Result<()> {
        let score = parse_score(self.draft.as_bytes())?;
        let selected = self.selected.min(score.tracks.len() - 1);
        let project = Project::new(self.project_title.trim().into(), selected, self.seed, score)?;
        let (first, second, transition) = self.relay_settings();
        strudel_forge::sketch::Sketch::new(project, first, second, transition)?.save_new(path)
    }

    fn open_relay_sketch(&mut self, path: &Path) -> Result<()> {
        ensure!(
            self.result.is_none()
                && self.pending_study.is_none()
                && self.composer.pending.is_none(),
            "wait until the current render, comparison or composition finishes"
        );
        let (project, first, second, transition) =
            strudel_forge::sketch::Sketch::open(path)?.into_parts();
        let draft = serde_json::to_string_pretty(&project.score)?;
        #[cfg(target_os = "windows")]
        if self.last_wav.is_some() {
            playback::stop();
        }
        self.last_wav = None;
        self.last_audio = None;
        self.study = None;
        self.note_focus = None;
        self.note_undo = None;
        self.strudel_pending = None;
        self.project_title = project.title;
        self.score = project.score;
        self.draft = draft;
        self.selected = project.selected_track;
        self.seed = project.groove_seed;
        self.scene_active = true;
        self.relay_active = true;
        self.scene_first = first.first;
        self.scene_last = first.last;
        self.scene_dynamics = first.dynamics;
        self.relay_first = second.first;
        self.relay_last = second.last;
        self.relay_dynamics = second.dynamics;
        self.relay_breath = transition == strudel_forge::relay::Transition::Breath;
        Ok(())
    }

    fn performance_score(&self) -> Result<Score> {
        let score = parse_score(self.draft.as_bytes())?;
        if self.scene_active && self.relay_active {
            let (first, second, transition) = self.relay_settings();
            Ok(strudel_forge::relay::join(&score, first, second, transition)?.score)
        } else if self.scene_active {
            strudel_forge::scenes::perform(
                &score,
                self.scene_first,
                self.scene_last,
                self.scene_dynamics,
            )
        } else {
            Ok(score)
        }
    }

    fn performance_output(&self, extension: &str) -> Result<PathBuf> {
        let path = self.output(extension)?;
        if self.scene_active && self.relay_active {
            Ok(path.with_extension(format!(
                "relay-{}-{}-{}-into-{}-{}-{}-{}.{extension}",
                self.scene_first,
                self.scene_last,
                self.scene_dynamics.label(),
                self.relay_first,
                self.relay_last,
                self.relay_dynamics.label(),
                if self.relay_breath { "breath" } else { "tight" }
            )))
        } else if self.scene_active {
            Ok(path.with_extension(format!(
                "bars-{}-{}-{}.{extension}",
                self.scene_first,
                self.scene_last,
                self.scene_dynamics.label()
            )))
        } else {
            Ok(path)
        }
    }

    fn launch_scene_render(&mut self) -> Result<()> {
        let score = self.performance_score()?;
        let path = self.performance_output("wav")?;
        self.queue_render(score, None, path);
        Ok(())
    }

    fn launch_ab_render(&mut self) -> Result<()> {
        self.queue_ab_render(self.performance_output("ab.wav")?)
    }

    fn queue_ab_render(&mut self, path: PathBuf) -> Result<()> {
        let score = parse_score(self.draft.as_bytes())?;
        let (first, last, curve) = (self.scene_first, self.scene_last, self.scene_dynamics);
        let (tx, rx) = mpsc::channel();
        self.result = Some(rx);
        self.status = "Rendering A/B: original, short pause, then shaped.".into();
        std::thread::spawn(move || {
            let task = || -> Result<(PathBuf, Observation)> {
                let (bytes, _) = strudel_forge::audition::render(&score, first, last, curve)?;
                let observed = observe(&bytes)?;
                write_new(&path, &bytes)?;
                Ok((path, observed))
            };
            let _ = tx.send(task().map_err(|e| format!("{e:#}")));
        });
        Ok(())
    }

    fn stage_answer(&mut self) -> Result<()> {
        self.antiphon_pending = None;
        let source = parse_score(self.draft.as_bytes())?;
        let track = source
            .tracks
            .get(self.selected)
            .context("choose a melody track first")?;
        let answer = strudel_forge::antiphon::derive_with_style(
            &source,
            &track.name,
            self.antiphon_tonic,
            self.antiphon_mode,
            self.antiphon_style,
        )?;
        self.antiphon_pending = Some(StagedAnswer {
            draft: self.draft.clone(),
            selected: self.selected,
            tonic: self.antiphon_tonic,
            mode: self.antiphon_mode,
            style: self.antiphon_style,
            answer,
        });
        Ok(())
    }

    fn current_answer(&self) -> Result<&StagedAnswer> {
        let candidate = self
            .antiphon_pending
            .as_ref()
            .context("preview an answering voice first")?;
        ensure!(
            candidate.draft == self.draft
                && candidate.selected == self.selected
                && candidate.tonic == self.antiphon_tonic
                && candidate.mode == self.antiphon_mode
                && candidate.style == self.antiphon_style,
            "the score, source track, key or style changed; preview again"
        );
        Ok(candidate)
    }

    fn adopt_answer(&mut self) -> Result<()> {
        ensure!(
            self.result.is_none()
                && self.pending_study.is_none()
                && self.composer.pending.is_none(),
            "wait for the current render, comparison or composition"
        );
        let draft = serde_json::to_string_pretty(&self.current_answer()?.answer.score)?;
        let answer = self
            .antiphon_pending
            .take()
            .context("preview an answering voice first")?
            .answer;
        #[cfg(target_os = "windows")]
        if self.last_wav.is_some() {
            playback::stop();
        }
        self.last_wav = None;
        self.last_audio = None;
        self.study = None;
        self.strudel_pending = None;
        self.note_focus = None;
        self.note_undo = None;
        self.score = answer.score;
        self.draft = draft;
        self.selected = self.score.tracks.len() - 1;
        Ok(())
    }

    fn antiphon_panel(&mut self, ctx: &egui::Context) {
        if !self.antiphon_open {
            return;
        }
        use strudel_forge::antiphon::{Mode, Style};
        const PITCH_CLASSES: [&str; 12] = [
            "C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B",
        ];
        let mut open = self.antiphon_open;
        egui::Window::new("Mosaic Antiphon").open(&mut open).default_width(430.0).show(ctx, |ui| {
            let track = self.score.tracks.get(self.selected).map_or("None", |t| t.name.as_str());
            ui.label(format!("Selected melody: {track}"));
            ui.small("Choose an explicit key. The reply stays in gaps in the selected melody; it doesn't infer the chords.");
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("antiphon-tonic").selected_text(PITCH_CLASSES[usize::from(self.antiphon_tonic)]).show_ui(ui, |ui| {
                    for (i, key) in PITCH_CLASSES.iter().enumerate() {
                        ui.selectable_value(&mut self.antiphon_tonic,i as u8,*key);
                    }
                });
                egui::ComboBox::from_id_salt("antiphon-mode").selected_text(self.antiphon_mode.label()).show_ui(ui, |ui| {
                    for mode in [Mode::Major, Mode::Minor] {
                        ui.selectable_value(&mut self.antiphon_mode,mode,mode.label());
                    }
                });
                egui::ComboBox::from_id_salt("antiphon-style").selected_text(self.antiphon_style.label()).show_ui(ui, |ui| {
                    for style in Style::ALL {
                        ui.selectable_value(&mut self.antiphon_style,style,style.label());
                    }
                });
                if ui.button("Preview notes").clicked() {
                    self.status = self.stage_answer().map_or_else(|e| format!("{e:#}"), |_| "Answer staged. The editor is unchanged.".into());
                }
            });
            if let Ok(staged) = self.current_answer() {
                ui.label(format!("{} replies · {} notes",staged.answer.phrases,staged.answer.notes));
                let ready = self.result.is_none() && self.pending_study.is_none() && self.composer.pending.is_none();
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(ready,egui::Button::new("Render preview WAV")).clicked() {
                        let result = (|| -> Result<()> {
                            let score = self.current_answer()?.answer.score.clone();
                            let path = self.output(&format!("antiphon-{}.wav",self.antiphon_style.label()))?;
                            self.queue_render(score,None,path);
                            Ok(())
                        })();
                        if let Err(e) = result { self.status = format!("{e:#}"); }
                    }
                    if ui.add_enabled(ready,egui::Button::new("Add as editable track")).clicked() {
                        self.status = self.adopt_answer().map_or_else(|e| format!("{e:#}"), |_| "Answer added. The original tracks are unchanged.".into());
                    }
                });
            } else if self.antiphon_pending.is_some() {
                ui.small("The score, source track, key or style changed. Preview again.");
            }
            ui.label(&self.status);
        });
        self.antiphon_open = open;
    }

    fn strudel_panel(&mut self, ctx: &egui::Context) {
        if !self.strudel_open {
            return;
        }
        let mut open = self.strudel_open;
        egui::Window::new("Strudel performance").open(&mut open).default_width(440.0).show(ctx, |ui| {
            ui.label("Take this score into live coding. Palettes change the Strudel synths and effects, not the notes or timing.");
            strudel_palette(ui, &mut self.strudel_palette);
            ui.small("Opening Strudel uses its website. Copy and export work offline. MotifAI never runs the generated code.");
            ui.checkbox(&mut self.scene_active, "Use only a bar range");
            if self.scene_active {
                let bars = self.score.length_ticks.div_ceil(strudel_forge::scenes::TICKS_PER_BAR);
                self.scene_first = self.scene_first.clamp(1, bars);
                self.scene_last = self.scene_last.clamp(self.scene_first, bars);
                ui.checkbox(&mut self.relay_active, "Append another range");
                if self.relay_active {
                    self.relay_first = self.relay_first.clamp(1, bars);
                    self.relay_last = self.relay_last.clamp(self.relay_first, bars);
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Then play bars");
                        ui.add(egui::DragValue::new(&mut self.relay_first).range(1..=bars));
                        ui.label("to");
                        ui.add(egui::DragValue::new(&mut self.relay_last).range(self.relay_first..=bars.max(self.relay_first)));
                        egui::ComboBox::from_id_salt("relay-dynamics").selected_text(self.relay_dynamics.label()).show_ui(ui, |ui| {
                            for curve in strudel_forge::scenes::Dynamics::ALL {
                                ui.selectable_value(&mut self.relay_dynamics, curve, curve.label());
                            }
                        });
                        ui.checkbox(&mut self.relay_breath, "Leave one beat between");
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("First bar");
                    ui.add(egui::DragValue::new(&mut self.scene_first).range(1..=bars));
                    ui.label("Last bar");
                    ui.add(egui::DragValue::new(&mut self.scene_last).range(self.scene_first..=bars.max(self.scene_first)));
                    ui.label("Dynamics");
                    egui::ComboBox::from_id_salt("scene-dynamics").selected_text(self.scene_dynamics.label()).show_ui(ui, |ui| {
                        for curve in strudel_forge::scenes::Dynamics::ALL {
                            ui.selectable_value(&mut self.scene_dynamics, curve, curve.label());
                        }
                    });
                    if ui.add_enabled(self.result.is_none(), egui::Button::new(if self.relay_active { "Render relay WAV" } else { "Render section WAV" })).clicked() {
                        if let Err(e) = self.launch_scene_render() {
                            self.status = format!("{e:#}");
                        }
                    }
                    let enabled = self.result.is_none() && !self.relay_active
                        && self.scene_dynamics != strudel_forge::scenes::Dynamics::Original;
                    if ui.add_enabled(enabled, egui::Button::new("Render A/B WAV"))
                        .on_hover_text("Original first, 0.4-second gap, then the chosen curve.")
                        .clicked()
                    {
                        if let Err(e) = self.launch_ab_render() {
                            self.status = format!("{e:#}");
                        }
                    }
                });
                ui.small("Section export leaves the editor unchanged. Held notes retrigger at the excerpt edge. A dynamics curve changes note attacks, not pitches or timing.");
            }
            ui.horizontal_wrapped(|ui| {
                for (id, label) in [(0, "Open in Strudel"), (1, "Copy code"), (2, "Export .strudel"), (3, "Save round-trip .strudel")] {
                    if ui.button(label).clicked() {
                        let result = (|| -> Result<String> {
                            let score = self.performance_score()?;
                            let code = if id == 3 {
                                export_snapshot(&score, self.strudel_palette)?
                            } else {
                                export_strudel(&score, self.strudel_palette)?
                            };
                            match id {
                                0 => open_strudel(ctx, code),
                                1 => {
                                    ctx.copy_text(code);
                                    Ok("Strudel code copied. Your arrangement is unchanged.".into())
                                }
                                _ => {
                                    let path = self.performance_output("strudel")?;
                                    write_new(&path, code.as_bytes())?;
                                    Ok(format!("Saved {}", path.display()))
                                }
                            }
                        })();
                        self.status = result.unwrap_or_else(|e| format!("{e:#}"));
                    }
                }
            });
            ui.separator();
            ui.small("Round-trip files embed the editable score or selected section, including track names. Keep them local unless you intend to share that data.");
            ui.collapsing("Editable Relay sketch", |ui| {
                ui.small("A sketch keeps the original score, both ranges, and their dynamics. Opening it replaces the editor, not any file.");
                ui.label("Local .relay.json path");
                ui.text_edit_singleline(&mut self.relay_sketch_path);
                let path = PathBuf::from(self.relay_sketch_path.trim());
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(self.scene_active && self.relay_active, egui::Button::new("Save new Relay sketch")).clicked() {
                        self.status = self.save_relay_sketch(&path).map_or_else(|e| format!("{e:#}"), |_| "Saved a new editable sketch.".into());
                    }
                    if ui.add_enabled(self.result.is_none() && self.pending_study.is_none() && self.composer.pending.is_none(), egui::Button::new("Open Relay sketch in editor")).clicked() {
                        self.status = self.open_relay_sketch(&path).map_or_else(|e| format!("{e:#}"), |_| "Original score and Relay settings restored.".into());
                    }
                });
            });
            ui.separator();
            ui.label("Import local Strudel file");
            if ui.text_edit_singleline(&mut self.strudel_path).changed() {
                self.strudel_pending = None;
            }
            if ui.button("Validate import").clicked() {
                let path = PathBuf::from(self.strudel_path.trim());
                self.status = self.stage_strudel(&path).map_or_else(
                    |error| format!("Could not import: {error:#}"),
                    |_| "Import validated. Your editor is unchanged.".into(),
                );
            }
            if let Some((score, origin)) = &self.strudel_pending {
                ui.label(format!("{} · {} BPM · {} tracks · {} notes",
                    origin.label(), score.bpm, score.tracks.len(),
                    score.tracks.iter().map(|track| track.notes.len()).sum::<usize>()));
                ui.small("Save your current score first if you want to keep unsaved edits.");
                if ui.add_enabled(self.result.is_none() && self.pending_study.is_none(),
                    egui::Button::new("Replace editor with validated import")).clicked() {
                    self.status = self.adopt_strudel().map_or_else(
                        |error| format!("Could not load import: {error:#}"),
                        |_| "Imported into the editor. No source file was changed.".into(),
                    );
                }
            }
            ui.label(&self.status);
        });
        self.strudel_open = open;
    }

    fn project_panel(&mut self, ctx: &egui::Context) {
        if !self.project_open {
            return;
        }
        let mut open = self.project_open;
        egui::Window::new("Project snapshots").open(&mut open).default_width(420.0).show(ctx, |ui| {
            ui.label("Save the score, selected track and groove seed in one portable snapshot. To make a new revision, choose a new filename.");
            ui.label("Snapshot path (e.g. Afterglow-02.euphonia.json)");
            ui.text_edit_singleline(&mut self.project_path);
            ui.label("Project title");
            ui.text_edit_singleline(&mut self.project_title);
            if ui.button("Save new snapshot").clicked() {
                let result = (|| -> Result<()> {
                    let score = parse_score(self.draft.as_bytes())?;
                    let selected = self.selected.min(score.tracks.len() - 1);
                    let project = Project::new(self.project_title.trim().into(), selected, self.seed, score)?;
                    project.save_new(Path::new(self.project_path.trim()))
                })();
                self.status = result.map_or_else(|e| format!("{e:#}"), |_| "Snapshot saved without changing existing files.".into());
            }
            ui.separator();
            ui.small("Opening a snapshot replaces unsaved editor changes. It does not modify any file.");
            if ui.add_enabled(self.result.is_none() && self.pending_study.is_none(),
                egui::Button::new("Open snapshot in editor")).clicked() {
                let result = (|| -> Result<()> {
                    let project = Project::open(Path::new(self.project_path.trim()))?;
                    let draft = serde_json::to_string_pretty(&project.score)?;
                    #[cfg(target_os = "windows")]
                    if self.last_wav.is_some() {
                        playback::stop();
                    }
                    self.last_wav = None;
                    self.last_audio = None;
                    self.study = None;
                    self.project_title = project.title;
                    self.score = project.score;
                    self.note_focus = None;
                    self.note_undo = None;
                    self.draft = draft;
                    self.selected = project.selected_track;
                    self.seed = project.groove_seed;
                    Ok(())
                })();
                self.status = result.map_or_else(|e| format!("{e:#}"), |_| "Score, track and seed restored.".into());
            }
            ui.label(&self.status);
        });
        self.project_open = open;
    }

    fn apply(&mut self) -> Result<()> {
        let score = parse_score(self.draft.as_bytes())?;
        if score != self.score {
            self.note_focus = None;
            self.note_undo = None;
        }
        self.score = score;
        self.selected = self.selected.min(self.score.tracks.len() - 1);
        Ok(())
    }

    fn load(&mut self) -> Result<()> {
        let input = read_bounded(Path::new(self.source_path.trim()), 512 * 1024)?;
        let text = String::from_utf8(input).context("score is not UTF-8")?;
        let score = parse_score(text.as_bytes())?;
        self.draft = text;
        self.score = score;
        self.note_focus = None;
        self.note_undo = None;
        self.selected = 0;
        Ok(())
    }

    fn sync_editor(&mut self) -> Result<()> {
        self.draft = serde_json::to_string_pretty(&self.score)?;
        Ok(())
    }

    fn vary(&mut self) -> Result<String> {
        self.apply()?;
        let track = self.score.tracks[self.selected].name.clone();
        let count = self.score.vary_track(&track, self.seed, RATE)?;
        self.sync_editor()?;
        Ok(format!(
            "{track}: varied {count} notes. Save a new score to keep this take."
        ))
    }

    fn save(&mut self, kind: &str) -> Result<String> {
        self.apply()?;
        let path = self.output(kind)?;
        let bytes = match kind {
            "json" => serde_json::to_vec_pretty(&self.score)?,
            "mid" => self.score.to_midi(RATE)?,
            _ => anyhow::bail!("unsupported export format"),
        };
        write_new(&path, &bytes)?;
        Ok(format!("Saved {}", path.display()))
    }

    fn output(&self, extension: &str) -> Result<PathBuf> {
        let raw = self.output_path.trim();
        ensure!(!raw.is_empty(), "enter an output base path first");
        Ok(Path::new(raw).with_extension(extension))
    }

    fn launch_render(&mut self, solo: bool) -> Result<()> {
        self.apply()?;
        let path = self.output("wav")?;
        let name = solo.then(|| self.score.tracks[self.selected].name.clone());
        self.queue_render(self.score.clone(), name, path);
        Ok(())
    }

    fn queue_render(&mut self, score: Score, name: Option<String>, path: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.result = Some(rx);
        self.status = "Rendering a score snapshot…".into();
        std::thread::spawn(move || {
            let task = || -> Result<(PathBuf, Observation)> {
                let pcm = score.render(RATE, name.as_deref())?.pcm;
                let bytes = wav_stereo(pcm);
                let evidence = observe(&bytes)?;
                write_new(&path, &bytes)?;
                Ok((path, evidence))
            };
            let _ = tx.send(task().map_err(|e| format!("{e:#}")));
        });
    }

    fn poll_render(&mut self, ctx: &egui::Context) {
        if let Some(receiver) = &self.result {
            match receiver.try_recv() {
                Ok(Ok((path, audio))) => {
                    self.status = format!("Rendered {}", path.display());
                    self.last_wav = Some(path);
                    self.last_audio = Some(audio);
                    self.result = None;
                }
                Ok(Err(error)) => {
                    self.status = error;
                    self.result = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.status = "Audio worker stopped before delivering a result.".into();
                    self.result = None;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(50))
                }
            }
        }
    }

    fn start_study(&mut self) -> Result<()> {
        self.apply()?;
        let score = self.score.clone();
        let track = score.tracks[self.selected].name.clone();
        let snapshot = self.draft.clone();
        let seed = self.seed;
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let (tx, result) = mpsc::channel();
        self.study = None;
        self.pending_study = Some(PendingStudy {
            snapshot,
            cancel,
            result,
        });
        self.status = format!("Measuring the original and three {track} groove takes…");
        std::thread::spawn(move || {
            let _ = tx.send(compare(&score, &track, seed, &stop).map_err(|e| format!("{e:#}")));
        });
        Ok(())
    }

    fn poll_study(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.pending_study.take() else {
            return;
        };
        match pending.result.try_recv() {
            Ok(Ok(study))
                if !pending.cancel.load(Ordering::Relaxed) && self.draft == pending.snapshot =>
            {
                self.status = "Listening study ready. Nothing was changed.".into();
                self.study = Some((pending.snapshot, study));
            }
            Ok(Ok(_)) => {
                self.status =
                    "Comparison discarded because it was cancelled or the score changed.".into()
            }
            Ok(Err(error)) => self.status = error,
            Err(mpsc::TryRecvError::Disconnected) => {
                self.status = "The listening worker stopped unexpectedly.".into()
            }
            Err(mpsc::TryRecvError::Empty) => {
                self.pending_study = Some(pending);
                ctx.request_repaint_after(Duration::from_millis(50));
            }
        }
    }

    fn listening_panel(&mut self, ui: &mut egui::Ui) {
        let mut adopt = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.pending_study.is_none(),
                    egui::Button::new("Compare groove takes"),
                )
                .clicked()
            {
                if let Err(e) = self.start_study() {
                    self.status = format!("{e:#}");
                }
            }
            if let Some(pending) = &self.pending_study {
                if ui.button("Cancel comparison").clicked() {
                    pending.cancel.store(true, Ordering::Relaxed);
                    self.status = "Stopping after the current render…".into();
                }
            }
        });
        if let Some((snapshot, study)) = &self.study {
            if snapshot != &self.draft {
                self.study = None;
                return;
            }
            ui.label(
                RichText::new(format!("LISTENING STUDY · {}", study.track))
                    .monospace()
                    .color(CYAN),
            );
            ui.small(study.ranking);
            egui::Grid::new("listening-study-grid")
                .striped(true)
                .show(ui, |ui| {
                    for heading in [
                        "Take",
                        "Notes varied",
                        "Peak (dBFS)",
                        "Centroid (Hz)",
                        "Over-range",
                        "",
                    ] {
                        ui.strong(heading);
                    }
                    ui.end_row();
                    for take in &study.takes {
                        ui.label(
                            take.seed
                                .map_or_else(|| "Original".into(), |seed| seed.to_string()),
                        );
                        ui.label(take.notes_varied.to_string());
                        ui.label(
                            take.peak_dbfs
                                .map_or_else(|| "silent".into(), |n| format!("{n:.1}")),
                        );
                        ui.label(
                            take.centroid_hz
                                .map_or_else(|| "—".into(), |n| format!("{n:.0}")),
                        );
                        let over = ui.label(take.over_range_samples.to_string());
                        if let Some(advice) = take.headroom_advice {
                            over.on_hover_text(advice);
                        }
                        if let Some(seed) = take.seed {
                            if ui.button("Use take").clicked() {
                                adopt = Some((study.track.clone(), seed));
                            }
                        } else {
                            ui.label("Source");
                        }
                        ui.end_row();
                    }
                });
        }
        if let Some((track, seed)) = adopt {
            let result = (|| -> Result<()> {
                self.apply()?;
                self.score.vary_track(&track, seed, RATE)?;
                self.sync_editor()
            })();
            self.study = None;
            self.status = result.map_or_else(
                |e| format!("{e:#}"),
                |_| format!("Take {seed} loaded in the editor. The source file was not changed."),
            );
        }
    }

    fn capture_frame(&mut self, ctx: &egui::Context) {
        let image = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let (Some(path), Some(image)) = (&self.capture_path, image) {
            match save_capture(path, &image) {
                Ok(()) => println!("MOTIF_CAPTURE={}x{}", image.size[0], image.size[1]),
                Err(error) => eprintln!("MOTIF_CAPTURE_ERROR={error:#}"),
            }
            self.capture_path = None;
            self.smoke_frames = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        let available = ui.available_width();
        let (canvas, _) = ui.allocate_exact_size(Vec2::new(available, 265.0), Sense::hover());
        let p = ui.painter_at(canvas);
        p.rect_filled(canvas, 9.0, INK);
        let plot = canvas.shrink2(Vec2::new(14.0, 13.0));
        let plot = Rect::from_min_max(Pos2::new(plot.left() + 27.0, plot.top() + 18.0), plot.max);
        let scale_x =
            |tick: u32| plot.left() + plot.width() * tick as f32 / self.score.length_ticks as f32;
        let (mut low, mut high) = (127_u8, 0_u8);
        for note in self.score.tracks.iter().flat_map(|t| &t.notes) {
            low = low.min(note.midi);
            high = high.max(note.midi);
        }
        if high < low {
            (low, high) = (48, 72);
        }
        low = low.saturating_sub(2);
        high = high.saturating_add(2).min(127);
        let step = plot.height() / f32::from(high - low + 1);
        for key in low..=high {
            let y = plot.bottom() - f32::from(key - low) * step;
            if key % 12 == 0 {
                p.line_segment(
                    [Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)],
                    Stroke::new(1.0_f32, LINE),
                );
                p.text(
                    Pos2::new(plot.left() - 8.0, y),
                    egui::Align2::RIGHT_CENTER,
                    format!("C{}", i32::from(key / 12) - 1),
                    FontId::monospace(10.0),
                    TEXT,
                );
            }
        }
        for beat in (0..=self.score.length_ticks).step_by(960) {
            let x = scale_x(beat);
            let bar = beat % 3840 == 0;
            p.line_segment(
                [Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())],
                Stroke::new(if bar { 1.5_f32 } else { 0.5_f32 }, LINE),
            );
            if bar && x + 38.0 < plot.right() {
                p.text(
                    Pos2::new(x + 3.0, plot.top() - 6.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("{:02}", beat / 3840 + 1),
                    FontId::monospace(11.0),
                    CYAN,
                );
            }
        }
        let mut pick = None;
        for (i, track) in self.score.tracks.iter().enumerate() {
            let color = PALETTE[i % PALETTE.len()];
            for (j, note) in track.notes.iter().enumerate() {
                let y = plot.bottom() - f32::from(note.midi - low) * step;
                let start = scale_x(note.tick);
                let end = scale_x(note.tick + note.length).max(start + 1.0);
                let rect = Rect::from_min_max(Pos2::new(start, y - step * 0.85), Pos2::new(end, y));
                p.rect_filled(
                    rect,
                    2.0,
                    if i == self.selected {
                        color
                    } else {
                        color.gamma_multiply(0.55)
                    },
                );
                let r = ui.interact(rect, ui.id().with(("note", i, j)), Sense::click());
                if self
                    .note_focus
                    .as_ref()
                    .is_some_and(|n| n.track == i && n.index == j)
                {
                    p.rect_stroke(
                        rect.expand(1.5),
                        2.0,
                        Stroke::new(1.6_f32, TEXT),
                        egui::StrokeKind::Outside,
                    );
                }
                if r.clicked() {
                    pick = Some((i, j));
                }
                r.on_hover_text(format!(
                    "{} · MIDI {} · velocity {} · tick {}",
                    track.name, note.midi, note.velocity, note.tick
                ));
            }
        }
        if let Some((track, index)) = pick {
            self.focus_note(track, index);
        }
    }
}

impl eframe::App for Studio {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll_render(ctx);
        self.poll_study(ctx);
        self.project_panel(ctx);
        self.strudel_panel(ctx);
        self.antiphon_panel(ctx);
        if let Some(score) = self.composer.panel(ctx) {
            match serde_json::to_string_pretty(&score) {
                Ok(draft) => {
                    self.draft = draft;
                    self.score = score;
                    self.note_focus = None;
                    self.note_undo = None;
                    self.selected = 0;
                    self.status = "Local draft loaded in the editor. No files were changed.".into();
                }
                Err(e) => self.status = format!("Could not load local draft: {e:#}"),
            }
        }
        if self.capture_path.is_some() {
            self.capture_frame(ctx);
        }
        egui::TopBottomPanel::top("header")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("MOTIF").size(26.0).strong().color(TEXT));
                    ui.label(RichText::new("EUPHONIA").size(15.0).strong().color(VIOLET));
                    ui.separator();
                    ui.label(
                        RichText::new("NATIVE SCORE WORKBENCH")
                            .monospace()
                            .color(CYAN),
                    );
                    if ui.button("Strudel…").clicked() {
                        self.strudel_open = true;
                    }
                    if ui.button("Antiphon…").clicked() {
                        self.antiphon_open = true;
                    }
                    if ui.button("Project…").clicked() {
                        self.project_open = true;
                    }
                    if ui.button("Local Composer…").clicked() {
                        self.composer.open = true;
                    }
                });
            });
        egui::SidePanel::left("tracks")
            .default_width(214.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.label(RichText::new("TRACKS").strong().monospace().color(CYAN));
                for (i, track) in self.score.tracks.iter().enumerate() {
                    let text =
                        RichText::new(format!("{}  ·  {} notes", track.name, track.notes.len()))
                            .color(PALETTE[i % PALETTE.len()]);
                    ui.selectable_value(&mut self.selected, i, text);
                }
                ui.separator();
                let mut bpm = self.score.bpm;
                let mut gain = self.score.tracks[self.selected].gain;
                let mut pan = self.score.tracks[self.selected].pan;
                let tempo = ui
                    .add(egui::Slider::new(&mut bpm, 30..=300).text("BPM"))
                    .changed();
                let level = ui
                    .add(egui::Slider::new(&mut gain, 0..=100).text("Gain"))
                    .changed();
                let balance = ui
                    .add(egui::Slider::new(&mut pan, -100..=100).text("Pan"))
                    .changed();
                if tempo || level || balance {
                    let result = (|| -> Result<()> {
                        self.apply()?;
                        let mut next = self.score.clone();
                        if tempo {
                            next.bpm = bpm;
                        }
                        if level {
                            next.tracks[self.selected].gain = gain;
                        }
                        if balance {
                            next.tracks[self.selected].pan = pan;
                        }
                        next.render_constraints(RATE)?;
                        self.score = next;
                        self.sync_editor()
                    })();
                    self.status = result
                        .map_or_else(|e| format!("{e:#}"), |_| "Score controls updated.".into());
                }
                ui.separator();
                ui.add(egui::DragValue::new(&mut self.seed).prefix("Seed "));
                if ui.button("Vary selected track").clicked() {
                    self.status = self.vary().unwrap_or_else(|e| format!("{e:#}"));
                }
                ui.add_space(8.0);
                ui.small(
                    "Short notes vary inside their beat. Pitches and other tracks stay intact.",
                );
            });
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(10))
            .show(ctx, |ui| {
                ui.label(&self.status);
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading(RichText::new("Arrangement").color(TEXT).strong());
                ui.label(format!(
                    "{} BPM  /  {} TRACKS  /  OFFLINE",
                    self.score.bpm,
                    self.score.tracks.len()
                ));
                ui.add_space(7.0);
                self.timeline(ui);
                self.note_panel(ui);
                ui.add_space(7.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label("Score file");
                    ui.text_edit_singleline(&mut self.source_path);
                    if ui.button("Load JSON").clicked() {
                        self.status = self
                            .load()
                            .map_or_else(|e| format!("{e:#}"), |_| "Loaded local score.".into());
                    }
                    if ui
                        .button("Open Amethyst demo")
                        .on_hover_text(
                            "Replaces the in-memory arrangement. Save any unsaved work first.",
                        )
                        .clicked()
                    {
                        self.status = match parse_score(AMETHYST.as_bytes()) {
                            Ok(score) => {
                                self.score = score;
                                self.draft = AMETHYST.into();
                                self.selected = 0;
                                self.note_focus = None;
                                self.note_undo = None;
                                self.project_title = "Amethyst Return".into();
                                self.output_path = "amethyst-return-preview".into();
                                "Amethyst Return loaded. No files were changed.".into()
                            }
                            Err(error) => format!("{error:#}"),
                        };
                    }
                    ui.toggle_value(&mut self.show_code, "JSON editor");
                });
                if self.show_code {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.draft)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(9)
                            .desired_width(f32::INFINITY),
                    );
                    if ui.button("Validate and apply JSON").clicked() {
                        self.status = self
                            .apply()
                            .map_or_else(|e| format!("{e:#}"), |_| "Score validated.".into());
                    }
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Output base path");
                    ui.text_edit_singleline(&mut self.output_path);
                    for (label, kind) in [("Save JSON copy", "json"), ("Export MIDI", "mid")] {
                        if ui.button(label).clicked() {
                            self.status = self.save(kind).unwrap_or_else(|e| format!("{e:#}"));
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (label, solo) in [("Render mix WAV", false), ("Render selected WAV", true)]
                    {
                        if ui
                            .add_enabled(self.result.is_none(), egui::Button::new(label))
                            .clicked()
                        {
                            if let Err(e) = self.launch_render(solo) {
                                self.status = format!("{e:#}");
                            }
                        }
                    }
                    if let Some(path) = &self.last_wav {
                        #[cfg(windows)]
                        if ui.button("Preview in MotifAI").clicked() {
                            self.status = playback::play(path).map_or_else(
                                |e| format!("{e:#}"),
                                |_| "Playback accepted by Windows audio.".into(),
                            );
                        }
                        if ui.button("Open WAV in player").clicked() {
                            if let Err(e) = open::that(path) {
                                self.status = format!("Could not open the system player: {e}");
                            }
                        }
                    }
                });
                #[cfg(windows)]
                if self.last_wav.is_some() && ui.button("Stop playback").clicked() {
                    playback::stop();
                    self.status = "Playback stopped.".into();
                }
                ui.separator();
                self.listening_panel(ui);
                if let Some(observation) = &self.last_audio {
                    let audio = &observation.level;
                    ui.add_space(8.0);
                    let clips: u64 = audio.channels.iter().map(|c| c.clipped_samples).sum();
                    ui.label(
                        RichText::new(format!(
                            "{:.2}s  /  {} Hz  /  {} clipped samples",
                            audio.duration_seconds, audio.sample_rate, clips
                        ))
                        .monospace()
                        .color(CYAN),
                    );
                    draw_observation(ui, observation);
                    for (index, channel) in audio.channels.iter().enumerate() {
                        ui.add(
                            egui::ProgressBar::new(channel.peak as f32)
                                .desired_width(185.0)
                                .text(format!(
                                    "{} peak {:.3}",
                                    if index == 0 { "L" } else { "R" },
                                    channel.peak
                                )),
                        );
                    }
                }
            });
        });
        if let Some(frames) = self.smoke_frames.as_mut() {
            *frames += 1;
            if self.capture_path.is_some() && *frames == 8 {
                println!("MOTIF_WINDOW_SMOKE_FRAMES={frames}");
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
                ctx.request_repaint_after(Duration::from_millis(40));
            } else if (self.capture_path.is_none() && *frames == 8) || *frames >= 100 {
                println!("MOTIF_WINDOW_SMOKE_FRAMES={frames}");
                self.smoke_frames = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint_after(Duration::from_millis(40));
            }
        }
    }
}

fn draw_observation(ui: &mut egui::Ui, evidence: &Observation) {
    let (canvas, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 112.0), Sense::hover());
    let p = ui.painter_at(canvas);
    p.rect_filled(canvas, 9.0, INK);
    let plot = canvas.shrink2(Vec2::new(12.0, 7.0));
    let h = plot.height() / evidence.waveform.len() as f32;
    for (channel, points) in evidence.waveform.iter().enumerate() {
        let center = plot.top() + (channel as f32 + 0.5) * h;
        p.line_segment(
            [
                Pos2::new(plot.left(), center),
                Pos2::new(plot.right(), center),
            ],
            Stroke::new(1.0_f32, LINE),
        );
        let color = if channel == 0 { VIOLET } else { CYAN };
        for (i, a) in points.iter().enumerate() {
            let x = plot.left()
                + plot.width() * i as f32 / (points.len().saturating_sub(1)).max(1) as f32;
            let y0 = center - a.max * 0.45 * h;
            let y1 = (center - a.min * 0.45 * h).max(y0 + 1.0);
            p.line_segment(
                [Pos2::new(x, y0), Pos2::new(x, y1)],
                Stroke::new(1.0_f32, color),
            );
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Spectral power");
        for band in &evidence.bands {
            ui.label(
                RichText::new(format!(
                    "{:.0}–{:.0} Hz: {:.1}%",
                    band.low_hz,
                    band.high_hz,
                    100.0 * band.power_fraction
                ))
                .small()
                .color(AMBER),
            );
        }
    });
    if let Some(centroid) = evidence.centroid_hz {
        ui.small(format!(
            "Spectral centroid {:.0} Hz · {} sampled windows · not a pitch or quality score",
            centroid, evidence.spectral_windows
        ));
    } else {
        ui.small("No non-DC signal in the sampled spectrum.");
    }
}

fn save_capture(path: &Path, image: &egui::ColorImage) -> Result<()> {
    let dark = image
        .pixels
        .iter()
        .filter(|p| p.r() < 90 && p.g() < 90 && p.b() < 100)
        .count();
    ensure!(
        dark * 100 >= image.pixels.len() * 80,
        "workbench capture did not retain the dark studio theme"
    );
    let [width, height] = image.size;
    ensure!(
        width > 0 && height > 0 && width <= 4096 && height <= 4096,
        "invalid capture dimensions"
    );
    ensure!(image.pixels.len() == width * height, "invalid capture data");
    let bytes: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|pixel| pixel.to_array())
        .collect();
    let mut data = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut data, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&bytes)?;
        writer.finish()?;
    }
    write_new(path, &data)
}

#[cfg(windows)]
mod playback {
    use anyhow::{ensure, Result};
    use std::{ffi::c_void, os::windows::ffi::OsStrExt, path::Path};

    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundW(sound: *const u16, module: *mut c_void, flags: u32) -> i32;
    }

    pub fn play(path: &Path) -> Result<()> {
        let path = path.canonicalize()?;
        let mut wide: Vec<_> = path.as_os_str().encode_wide().collect();
        ensure!(!wide.contains(&0), "invalid WAV path");
        wide.push(0);
        // SND_FILENAME | SND_NODEFAULT | SND_ASYNC. The OS reads a file, not a
        // borrowed memory waveform. The wide path stays valid for this call.
        let played = unsafe { PlaySoundW(wide.as_ptr(), std::ptr::null_mut(), 0x0002_0003) };
        ensure!(played != 0, "Windows audio did not accept the preview");
        Ok(())
    }

    pub fn stop() {
        // A null sound parameter stops sounds started by this function.
        unsafe { PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0) };
    }
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [command, input, output] = args.as_slice() {
        if command == "--verify-strudel-import" {
            let mut studio = Studio::new(false)?;
            let editor_before = studio.score.clone();
            studio.stage_strudel(Path::new(input))?;
            ensure!(
                studio.score == editor_before,
                "validation changed the editor"
            );
            studio.adopt_strudel()?;
            ensure!(
                studio.strudel_pending.is_none(),
                "validated input was not consumed"
            );
            ensure!(
                parse_score(studio.draft.as_bytes())? == studio.score,
                "editor text is stale"
            );
            write_new(Path::new(output), studio.draft.as_bytes())?;
            println!("MOTIF_STRUDEL_IMPORT_VERIFIED=1");
            return Ok(());
        }
    }
    if let [command, output] = args.as_slice() {
        if command == "--verify-scene" || command == "--verify-scene-build" {
            let mut studio = Studio::new(false)?;
            let original = studio.score.clone();
            studio.scene_active = true;
            studio.scene_first = 2;
            studio.scene_last = 2;
            if command == "--verify-scene-build" {
                studio.scene_dynamics = strudel_forge::scenes::Dynamics::Build;
            }
            let excerpt = studio.performance_score()?;
            ensure!(
                excerpt.length_ticks == 3840 && studio.score == original,
                "section projection did not preserve the source score"
            );
            let code = export_snapshot(&excerpt, studio.strudel_palette)?;
            write_new(Path::new(output), code.as_bytes())?;
            println!("MOTIF_SCENE_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-antiphon" || command == "--verify-antiphon-resolve" {
            let mut studio = Studio::new(false)?;
            let raw = include_str!("../../examples/scores/night-dialogue.json");
            let original = parse_score(raw.as_bytes())?;
            studio.score = original.clone();
            studio.draft = raw.into();
            studio.stage_answer()?;
            ensure!(
                studio.score == original && studio.draft == raw,
                "preview changed editor"
            );
            studio.antiphon_tonic = 10;
            ensure!(
                studio.adopt_answer().is_err() && studio.score == original,
                "stale answer was adopted"
            );
            studio.antiphon_tonic = 9;
            studio.stage_answer()?;
            studio.antiphon_style = strudel_forge::antiphon::Style::Echo;
            ensure!(
                studio.adopt_answer().is_err(),
                "stale answer style was adopted"
            );
            studio.antiphon_style = if command == "--verify-antiphon-resolve" {
                strudel_forge::antiphon::Style::Resolve
            } else {
                strudel_forge::antiphon::Style::Mirror
            };
            studio.stage_answer()?;
            studio.adopt_answer()?;
            ensure!(
                &studio.score.tracks[..original.tracks.len()] == original.tracks.as_slice()
                    && studio.selected == original.tracks.len(),
                "answer changed original tracks"
            );
            write_new(Path::new(output), studio.draft.as_bytes())?;
            println!("MOTIF_ANTIPHON_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-relay-sketch" {
            let mut studio = Studio::new(false)?;
            studio.scene_active = true;
            studio.relay_active = true;
            studio.scene_first = 2;
            studio.scene_last = 2;
            studio.scene_dynamics = strudel_forge::scenes::Dynamics::Build;
            studio.relay_first = 1;
            studio.relay_last = 1;
            studio.relay_dynamics = strudel_forge::scenes::Dynamics::Swell;
            studio.relay_breath = true;
            studio.selected = 2;
            studio.seed = 7311;
            let source = studio.score.clone();
            let expected = studio.performance_score()?;
            let path = Path::new(output);
            studio.save_relay_sketch(path)?;
            let mut reopened = Studio::new(false)?;
            reopened.open_relay_sketch(path)?;
            ensure!(
                reopened.score == source
                    && reopened.performance_score()? == expected
                    && reopened.selected == 2
                    && reopened.seed == 7311,
                "sketch did not restore the exact edit state"
            );
            println!("MOTIF_RELAY_SKETCH_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-relay" {
            let mut studio = Studio::new(false)?;
            let original = studio.score.clone();
            studio.scene_active = true;
            studio.scene_first = 2;
            studio.scene_last = 2;
            studio.scene_dynamics = strudel_forge::scenes::Dynamics::Build;
            studio.relay_active = true;
            studio.relay_first = 1;
            studio.relay_last = 1;
            studio.relay_dynamics = strudel_forge::scenes::Dynamics::Swell;
            studio.relay_breath = true;
            let performance = studio.performance_score()?;
            ensure!(
                performance.length_ticks == 8640 && studio.score == original,
                "relay changed source or timing"
            );
            let code = export_snapshot(&performance, studio.strudel_palette)?;
            write_new(Path::new(output), code.as_bytes())?;
            println!("MOTIF_RELAY_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-audition" {
            use std::time::Duration;
            let mut studio = Studio::new(false)?;
            let original = studio.score.clone();
            studio.scene_active = true;
            studio.scene_first = 2;
            studio.scene_last = 2;
            studio.scene_dynamics = strudel_forge::scenes::Dynamics::Build;
            studio.queue_ab_render(PathBuf::from(output))?;
            let (path, _) = studio
                .result
                .take()
                .context("missing render worker")?
                .recv_timeout(Duration::from_secs(20))?
                .map_err(anyhow::Error::msg)?;
            ensure!(studio.score == original, "audition changed the editor");
            ensure!(
                path == PathBuf::from(output),
                "unexpected audition output path"
            );
            println!("MOTIF_AUDITION_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-note-edit" {
            let mut studio = Studio::new(false)?;
            let original = studio.score.clone();
            studio.focus_note(0, 0);
            let mut shifted = original.tracks[0].notes[0].clone();
            shifted.midi += 2;
            shifted.tick += 7;
            shifted.velocity = 96;
            studio.commit_note(NoteEdit::Replace {
                index: 0,
                note: shifted,
            })?;
            let changed = studio.draft.clone();
            ensure!(
                studio.score.tracks[1..] == original.tracks[1..],
                "another track was changed"
            );
            studio.undo_note()?;
            ensure!(
                studio.score == original,
                "undo did not restore the original arrangement"
            );
            write_new(Path::new(output), changed.as_bytes())?;
            println!("MOTIF_NOTE_EDIT_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-project-snapshot" {
            let studio = Studio::new(false)?;
            let project = Project::new("Afterglow revision".to_owned(), 2, 7311, studio.score)?;
            let path = Path::new(output);
            project.save_new(path)?;
            let restored = Project::open(path)?;
            ensure!(
                restored.title == project.title
                    && restored.selected_track == 2
                    && restored.groove_seed == 7311
                    && serde_json::to_vec(&restored.score)? == serde_json::to_vec(&project.score)?,
                "project did not round-trip"
            );
            println!("MOTIF_PROJECT_SNAPSHOT_VERIFIED=1");
            return Ok(());
        }
        if command == "--verify-offline" {
            let mut studio = Studio::new(false)?;
            let count = studio.score.vary_track("Glass", 7301, RATE)?;
            ensure!(count > 0, "expected a nonempty variant");
            let pcm = studio.score.render(RATE, None)?.pcm;
            let wav = wav_stereo(pcm);
            let evidence = inspect(&wav)?;
            ensure!(
                evidence.frames == 500_870
                    && evidence.channels.iter().all(|c| c.clipped_samples == 0),
                "fixture failed audio verification"
            );
            write_new(Path::new(output), &wav)?;
            println!("MOTIF_OFFLINE_VERIFIED=500870");
            return Ok(());
        }
    }
    let capture = match args.as_slice() {
        [command, output] if command == "--capture-window" => Some(PathBuf::from(output)),
        _ => None,
    };
    let smoke = capture.is_some() || matches!(args.as_slice(), [arg] if arg == "--smoke-window");
    ensure!(
        args.is_empty() || smoke,
        "usage: motif-studio [--smoke-window | --verify-offline OUTPUT.wav | --verify-project-snapshot OUTPUT.json | --verify-note-edit OUTPUT.json | --verify-scene OUTPUT.strudel | --verify-scene-build OUTPUT.strudel | --verify-audition OUTPUT.wav | --verify-relay OUTPUT.strudel | --verify-relay-sketch OUTPUT.relay.json | --verify-antiphon OUTPUT.json | --verify-antiphon-resolve OUTPUT.json | --verify-strudel-import INPUT.strudel OUTPUT.json | --capture-window OUTPUT.png]"
    );
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 730.0])
            .with_min_inner_size([820.0, 535.0]),
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    if smoke {
        let mut setup = eframe::egui_wgpu::WgpuSetupCreateNew::default();
        setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
            let compatible =
                |adapter: &&wgpu::Adapter| surface.is_none_or(|s| adapter.is_surface_supported(s));
            adapters
                .iter()
                .filter(compatible)
                .find(|adapter| adapter.get_info().device_type == wgpu::DeviceType::Cpu)
                .or_else(|| adapters.iter().find(compatible))
                .cloned()
                .ok_or_else(|| "no compatible adapter for the native smoke window".to_string())
        }));
        options.wgpu_options.wgpu_setup = setup.into();
    }
    eframe::run_native(
        "MotifAI · Euphonia",
        options,
        Box::new(move |cc| {
            let mut style = egui::Visuals::dark();
            style.panel_fill = PANEL;
            style.window_fill = INK;
            style.override_text_color = Some(TEXT);
            style.selection.bg_fill = Color32::from_rgb(80, 56, 122);
            // Setting only the active visuals can paint the startup theme
            // while eframe subsequently switches to the desktop system theme.
            cc.egui_ctx.set_visuals_of(egui::Theme::Dark, style);
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            if smoke {
                if let Some(state) = &cc.wgpu_render_state {
                    let adapter = state.adapter.get_info();
                    println!(
                        "MOTIF_ADAPTER={:?} | {:?} | {}",
                        adapter.backend, adapter.device_type, adapter.name
                    );
                }
            }
            let mut studio = Studio::new(smoke)?;
            if capture.is_some() {
                studio.focus_note(0, 0);
                let render = studio.score.render(RATE, None)?;
                studio.last_audio = Some(observe(&wav_stereo(render.pcm))?);
                studio.study = Some((
                    studio.draft.clone(),
                    compare(&studio.score, "Glass", 7301, &AtomicBool::new(false))?,
                ));
                studio.status =
                    "Showing the built-in Afterglow render. No files or audio devices were opened."
                        .into();
            }
            studio.capture_path = capture;
            Ok(Box::new(studio))
        }),
    )
    .map_err(|error| anyhow::anyhow!(error.to_string()))
}
