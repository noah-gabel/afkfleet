//! How much memory the files parsed for one pack take up.
//!
//! Parsed, a file can take many times its size: `{}` is two bytes in a list
//! and a whole entry of it in memory. And it stays until the pack is done,
//! since other states need it too. So what's bounded isn't each list in each
//! file but the memory of all of them together, whatever it's spent on
//! ([`Limits::kept`]).
//!
//! **Whoever adds a field with a list or a text to what's kept adds it to
//! its type's `size`.**

use crate::limits::Limits;
use crate::zip::Fault;

/// The most a block of memory takes beside its content: what the allocator
/// writes before it and rounds it up by, on Windows and on Linux.
const BLOCK: usize = 32;

/// What a parsed file takes up, gathered while walking over all it keeps.
#[derive(Debug)]
pub(crate) struct Size {
    bytes: usize,
    /// The bytes of its longest text.
    longest: usize,
    /// What's gone through for each state of a block, at worst: a
    /// property's possible values, one by one, and each list of conditions.
    pub(crate) conditions: usize,
}

impl Size {
    /// Of a file parsed into a `T` that is shared, without what the `T`
    /// holds elsewhere.
    pub(crate) const fn of<T>() -> Self {
        Self {
            // Before what's shared stand the two counts of who shares it.
            bytes: size_of::<T>() + 2 * size_of::<usize>() + BLOCK,
            longest: 0,
            conditions: 0,
        }
    }

    /// Adds a list, without what its entries hold elsewhere.
    pub(crate) const fn list<T>(&mut self, list: &[T]) {
        if !list.is_empty() {
            self.bytes += size_of_val(list) + BLOCK;
        }
    }

    pub(crate) fn text(&mut self, text: &str) {
        self.list(text.as_bytes());
        self.longest = self.longest.max(text.len());
    }

    /// Takes the file's memory from `room`, which is what one pack may still
    /// keep, unless it's more than that or the file passes a bound of its own.
    pub(crate) fn fit(&self, limits: &Limits, room: &mut usize) -> Result<(), Fault> {
        if self.longest > limits.name || self.conditions > limits.conditions {
            return Err(Fault::OverABound);
        }
        *room = room.checked_sub(self.bytes).ok_or(Fault::OverABound)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(size: &Size) -> usize {
        let mut room = usize::MAX;
        size.fit(&Limits::SHIPPED, &mut room).unwrap();
        usize::MAX - room
    }

    #[test]
    fn a_size_is_all_that_was_added_with_what_each_block_of_memory_takes() {
        // The file itself, shared: two counts of eight bytes before its own eight.
        let mut size = Size::of::<u64>();
        assert_eq!(bytes(&size), 8 + 2 * size_of::<usize>() + 32);
        let empty = bytes(&size);

        size.list::<u64>(&[]);
        size.text("");
        assert_eq!(bytes(&size), empty);

        size.list(&[1_u64, 2, 3]);
        size.text("four");
        assert_eq!(bytes(&size), empty + 24 + 32 + 4 + 32);
    }

    #[test]
    fn a_file_that_doesnt_fit_takes_no_room() {
        let size = Size::of::<u64>();
        let mut room = bytes(&size) - 1;

        assert_eq!(
            size.fit(&Limits::SHIPPED, &mut room),
            Err(Fault::OverABound)
        );
        assert_eq!(room, bytes(&size) - 1);
        room += 1;
        assert_eq!(size.fit(&Limits::SHIPPED, &mut room), Ok(()));
        assert_eq!(room, 0);
    }

    #[test]
    fn the_longest_text_counts_wherever_it_stands() {
        let limits = Limits {
            name: 3,
            ..Limits::SHIPPED
        };
        let fits = |texts: [&str; 3]| {
            let mut size = Size::of::<u64>();
            for text in texts {
                size.text(text);
            }
            size.fit(&limits, &mut { usize::MAX }).is_ok()
        };

        assert!(fits(["abc", "", "abc"]));
        assert!(!fits(["abcd", "a", "a"]));
        assert!(!fits(["a", "a", "abcd"]));
    }
}
