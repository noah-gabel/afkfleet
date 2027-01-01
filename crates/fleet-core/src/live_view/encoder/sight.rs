//! What the viewers have of a section, and what of it there is to tell.

use chrono::{DateTime, Utc};

use super::super::area::Cell;
use super::super::caps::HIDE_AFTER;
use super::super::space::{Bits, Mask};
use super::is_due;

/// What the viewers have of a section.
#[derive(Default)]
pub(super) struct Sight {
    /// The cells whose blocks they may have. Every other one is hidden to them.
    shown: Mask,
    /// The blocks that changed since, hidden ones too.
    changed: Mask,
    /// Since when some of `shown` isn't to be seen any more.
    dark: Option<DateTime<Utc>>,
    /// Whether there may be something to tell.
    stirred: bool,
}

/// What a message told of a section: cells of which the viewers may have any block that was
/// there, if it's lost.
pub(super) struct Shown(Mask);

impl Sight {
    /// The viewers are told the whole section, as far as it's `seen`.
    pub(super) const fn whole(seen: Mask) -> Self {
        Self {
            shown: seen,
            changed: Mask::None,
            dark: None,
            stirred: false,
        }
    }

    /// The block in `cell` changes.
    pub(super) fn mark(&mut self, cell: Cell) {
        self.changed.add(cell);
        self.stirred = true;
    }

    /// Other cells may be seen than before.
    pub(super) const fn stir(&mut self) {
        self.stirred = true;
    }

    /// Whether [`due`](Self::due) may find something.
    pub(super) fn is_stirred(&self, now: DateTime<Utc>) -> bool {
        self.stirred
            || self
                .dark
                .is_some_and(|since| is_due(Some(since), now, HIDE_AFTER))
    }

    /// The cells to tell now, of which these are `seen`: those that came to light, and those
    /// that changed in it. What went dark is frozen at once, whatever happens there, and hidden
    /// only after [`HIDE_AFTER`].
    pub(super) fn due(&mut self, seen: &Mask, now: DateTime<Utc>) -> Option<Bits> {
        let dark = Mask::from_words(|index| self.shown.word(index) & !seen.word(index));
        let hides = if dark.is_none() {
            self.dark = None;
            false
        } else {
            let since = *self.dark.get_or_insert(now);
            is_due(Some(since), now, HIDE_AFTER)
        };
        let due = Bits::from_words(|index| {
            let (seen, shown) = (seen.word(index), self.shown.word(index));
            let told = seen & (!shown | self.changed.word(index));
            if hides { told | (shown & !seen) } else { told }
        });
        if due.count() > 0 {
            return Some(due);
        }
        self.stirred = false;
        None
    }

    /// The viewers were told the cells `due`, or all of them where it's `None`.
    pub(super) fn tell(&mut self, due: Option<&Bits>, seen: Mask) -> Shown {
        let Some(due) = due else {
            let before = core::mem::replace(self, Self::whole(seen));
            let shown = |index| before.shown.word(index) | self.shown.word(index);
            return Shown(Mask::from_words(shown));
        };
        self.shown = Mask::from_words(|index| {
            let (due, seen) = (due.word(index), seen.word(index));
            (self.shown.word(index) | due & seen) & !(due & !seen)
        });
        // What changed in the dark is still to tell, should it come to light again.
        self.changed = Mask::from_words(|index| self.changed.word(index) & !seen.word(index));
        self.stirred = false;
        if Mask::from_words(|index| self.shown.word(index) & !seen.word(index)).is_none() {
            self.dark = None;
        }
        Shown(Mask::of(due.clone()))
    }

    /// The message that told it never went out.
    pub(super) fn undo(&mut self, told: &Shown) {
        for cells in [&mut self.shown, &mut self.changed] {
            *cells = Mask::from_words(|index| cells.word(index) | told.0.word(index));
        }
        self.stirred = true;
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    fn now(millis: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_000_000, 0).unwrap() + TimeDelta::milliseconds(millis)
    }

    /// The first so many cells of a layer.
    fn first(count: u32) -> Mask {
        Mask::from_words(|word| if word == 0 { (1 << count) - 1 } else { 0 })
    }

    fn cell(index: u16) -> Cell {
        Cell::new(index).unwrap()
    }

    fn cells(due: Option<&Bits>) -> Vec<u16> {
        due.into_iter()
            .flat_map(Bits::cells)
            .map(Cell::get)
            .collect()
    }

    /// What's due is told at once.
    fn told(sight: &mut Sight, seen: &Mask, at: i64) -> Vec<u16> {
        let due = sight.due(seen, now(at));
        if let Some(due) = &due {
            let _ = sight.tell(Some(due), seen.clone());
        }
        cells(due.as_ref())
    }

    #[test]
    fn what_changed_and_what_came_to_light_is_due_once() {
        let mut sight = Sight::whole(first(4));
        assert!(!sight.is_stirred(now(0)));

        for index in [2, 2, 9] {
            sight.mark(cell(index));
        }
        sight.stir();
        assert!(sight.is_stirred(now(0)));

        assert_eq!(told(&mut sight, &first(6), 0), [2, 4, 5]);
        assert!(!sight.is_stirred(now(0)));
        // The change of a block that was hidden then is no news once it's seen: the block is.
        assert_eq!(told(&mut sight, &first(6), 0), [0; 0]);
        assert_eq!(told(&mut sight, &first(10), 0), [6, 7, 8, 9]);
    }

    #[test]
    fn what_went_dark_stays_as_it_was_and_is_hidden_later() {
        let hide = i64::try_from(HIDE_AFTER.as_millis()).unwrap();
        let mut sight = Sight::whole(first(4));
        sight.stir();
        assert_eq!(told(&mut sight, &first(2), 0), [0; 0]);
        sight.mark(cell(3));
        assert_eq!(told(&mut sight, &first(2), hide - 1), [0; 0]);
        assert!(!sight.is_stirred(now(hide - 1)) && sight.is_stirred(now(hide)));

        // In time again: what changed there is told now.
        sight.stir();
        assert_eq!(told(&mut sight, &first(4), hide - 1), [3]);
        assert!(!sight.is_stirred(now(hide)));

        sight.stir();
        assert_eq!(told(&mut sight, &first(2), hide), [0; 0]);
        sight.mark(cell(3));
        assert_eq!(told(&mut sight, &first(2), 2 * hide), [2, 3]);
        assert!(!sight.is_stirred(now(3 * hide)));
        assert_eq!(told(&mut sight, &first(4), 2 * hide), [2, 3]);
    }

    /// What changed in the dark isn't forgotten when something else of the section is told.
    #[test]
    fn what_changed_in_the_dark_is_told_when_light_is_back_in_time() {
        let mut sight = Sight::whole(first(4));
        sight.mark(cell(3));
        sight.mark(cell(0));
        assert_eq!(told(&mut sight, &first(2), 0), [0]);

        sight.stir();
        assert_eq!(told(&mut sight, &first(4), 1000), [3]);
        sight.stir();
        assert_eq!(told(&mut sight, &first(4), 2000), [0; 0]);
    }

    /// Whatever a lost message told, the viewers may have what was there before, or nothing.
    #[test]
    fn what_a_lost_message_told_is_due_again() {
        let mut sight = Sight::whole(first(2));
        sight.mark(cell(0));
        sight.stir();
        let due = sight.due(&first(3), now(0)).unwrap();
        let lost = sight.tell(Some(&due), first(3));
        sight.undo(&lost);

        assert_eq!(told(&mut sight, &first(3), 0), [0, 2]);

        // A whole section: also what it hid.
        let lost = sight.tell(None, first(1));
        sight.undo(&lost);
        assert_eq!(told(&mut sight, &first(1), 0), [0]);
        let hide = i64::try_from(HIDE_AFTER.as_millis()).unwrap();
        assert_eq!(told(&mut sight, &first(1), hide), [1, 2]);
    }
}
