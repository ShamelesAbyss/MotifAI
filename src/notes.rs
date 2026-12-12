//! Transactional, data-only note editing shared by the workbench and its checks.
use anyhow::{Context, Result};

use crate::{
    audio::RATE,
    score::{Note, Score},
};

pub enum NoteEdit {
    Insert(Note),
    Replace { index: usize, note: Note },
    Remove { index: usize },
}

pub fn apply(score: &Score, track: usize, edit: NoteEdit) -> Result<(Score, Option<usize>)> {
    let mut next = score.clone();
    let notes = &mut next
        .tracks
        .get_mut(track)
        .context("unknown note track")?
        .notes;
    let selected = match edit {
        NoteEdit::Insert(note) => {
            notes.push(note);
            Some(notes.len() - 1)
        }
        NoteEdit::Replace { index, note } => {
            *notes
                .get_mut(index)
                .context("the selected note no longer exists")? = note;
            Some(index)
        }
        NoteEdit::Remove { index } => {
            notes
                .get(index)
                .context("the selected note no longer exists")?;
            notes.remove(index);
            None
        }
    };
    next.render_constraints(RATE)?;
    Ok((next, selected))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::parse_score;

    #[test]
    fn note_edits_are_precise_and_do_not_mutate_input_or_other_tracks() {
        let score = parse_score(include_bytes!("../examples/scores/afterglow.json")).unwrap();
        let mut note = score.tracks[0].notes[0].clone();
        note.midi += 2;
        note.velocity = 96;
        note.tick += 1;
        let (edited, selected) = apply(
            &score,
            0,
            NoteEdit::Replace {
                index: 0,
                note: note.clone(),
            },
        )
        .unwrap();
        assert_eq!(selected, Some(0));
        assert_eq!(edited.tracks[0].notes[0], note);
        assert_eq!(edited.tracks[1..], score.tracks[1..]);
        assert_ne!(score.tracks[0].notes[0], note);
        let (extra, slot) = apply(&edited, 0, NoteEdit::Insert(note)).unwrap();
        let (removed, slot_after_remove) = apply(
            &extra,
            0,
            NoteEdit::Remove {
                index: slot.unwrap(),
            },
        )
        .unwrap();
        assert_eq!(removed, edited);
        assert_eq!(slot_after_remove, None);
    }

    #[test]
    fn rejects_out_of_bounds_and_stale_indexes_atomically() {
        let score = parse_score(include_bytes!("../examples/scores/afterglow.json")).unwrap();
        let mut note = score.tracks[0].notes[0].clone();
        note.tick = score.length_ticks;
        assert!(apply(&score, 0, NoteEdit::Insert(note)).is_err());
        assert!(apply(&score, 0, NoteEdit::Remove { index: usize::MAX }).is_err());
        assert!(apply(&score, usize::MAX, NoteEdit::Remove { index: 0 }).is_err());
    }
}
