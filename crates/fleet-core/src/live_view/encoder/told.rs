//! What a picture was told of things with a key: entities by their number, block entities by
//! their block.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Utc};

use super::super::caps::HIDE_AFTER;
use super::{Listed, is_due};

/// The things the viewers of a picture have, each as it was told last.
pub(super) struct Told<K, V>(BTreeMap<K, Held<V>>);

struct Held<V> {
    /// `None` where a message about it was lost: the viewers have an older one.
    value: Option<V>,
    /// When it was told last, in messages.
    turn: u64,
    /// Since when it isn't to be seen any more where the viewers have it.
    dark: Option<DateTime<Utc>>,
}

/// What a message told, so that it can be told again if it never went out.
pub(super) struct Undo<K> {
    gone: Vec<K>,
    new: Vec<K>,
    again: Vec<K>,
}

impl<K: Ord + Copy, V: PartialEq> Told<K, V> {
    pub(super) const fn new() -> Self {
        Self(BTreeMap::new())
    }

    pub(super) fn clear(&mut self) {
        self.0.clear();
    }

    /// What was told of `key`, if the viewers have exactly that.
    pub(super) fn get(&self, key: K) -> Option<&V> {
        self.0.get(&key)?.value.as_ref()
    }

    /// What the viewers have and is to be taken from them: what isn't among those `there`. But
    /// where the place they have it at isn't `seen` any more, that it's gone isn't to be seen
    /// either: there it stays as it was for [`HIDE_AFTER`], while there's room for it among the
    /// `most` a picture holds.
    pub(super) fn gone(
        &mut self,
        there: &[(K, V)],
        most: usize,
        now: DateTime<Utc>,
        seen: impl Fn(&V) -> bool,
    ) -> Vec<K> {
        let keys: BTreeSet<K> = there.iter().map(|(key, _)| *key).collect();
        let mut room = most.saturating_sub(keys.len());
        let mut gone = Vec::new();
        for (key, held) in &mut self.0 {
            if keys.contains(key) {
                held.dark = None;
                continue;
            }
            let hidden = held.value.as_ref().is_some_and(|value| !seen(value));
            let since = held.dark.get_or_insert(now);
            if hidden && room > 0 && !is_due(Some(*since), now, HIDE_AFTER) {
                room -= 1;
            } else {
                gone.push(*key);
            }
        }
        gone
    }

    /// What of `now` the viewers don't have as it is: what waits longest first, so that nothing
    /// waits forever behind things that change all the time. Among equals `now`'s order stays.
    pub(super) fn changed<'a>(&self, now: &'a [(K, V)]) -> Vec<&'a (K, V)> {
        let mut changed: Vec<(u64, &(K, V))> = now
            .iter()
            .filter_map(|one| match self.0.get(&one.0) {
                Some(held) if held.value.as_ref() == Some(&one.1) => None,
                Some(held) => Some((held.turn, one)),
                None => Some((0, one)),
            })
            .collect();
        changed.sort_by_key(|(turn, _)| *turn);
        changed.into_iter().map(|(_, one)| one).collect()
    }

    /// Notes what a message tells.
    pub(super) fn tell(&mut self, gone: Vec<K>, told: Vec<(K, V)>, turn: u64) -> Undo<K> {
        for key in &gone {
            self.0.remove(key);
        }
        let (mut new, mut again) = (Vec::new(), Vec::new());
        for (key, value) in told {
            let value = Some(value);
            let dark = None;
            match self.0.insert(key, Held { value, turn, dark }) {
                Some(_) => again.push(key),
                None => new.push(key),
            }
        }
        Undo { gone, new, again }
    }

    /// Takes back what a lost message told. Lost messages are taken back the last one first: so
    /// the keys are the viewers' own again.
    pub(super) fn undo(&mut self, undo: Undo<K>) {
        for key in undo.new {
            self.0.remove(&key);
        }
        for key in undo.gone.into_iter().chain(undo.again) {
            let turn = self.0.get(&key).map_or(0, |held| held.turn);
            let (value, dark) = (None, None);
            self.0.insert(key, Held { value, turn, dark });
        }
    }
}

/// The `most` nearest of what was `listed` and is `seen`, each key once, the nearest first; and
/// how many more there are.
pub(super) fn nearest<K: Ord + Copy, V>(
    listed: Listed<V>,
    most: usize,
    key: impl Fn(&V) -> K,
    seen: impl Fn(&V) -> bool,
    square: impl Fn(&V) -> f64,
) -> (Vec<(K, V)>, u32) {
    let seen = listed.list.into_iter().filter(|one| seen(one));
    let mut near: Vec<(f64, K, V)> = seen.map(|one| (square(&one), key(&one), one)).collect();
    near.sort_by(|(a, one, _), (b, other, _)| a.total_cmp(b).then(one.cmp(other)));
    let mut known = BTreeSet::new();
    near.retain(|(_, key, _)| known.insert(*key));
    let more = u32::try_from(near.len().saturating_sub(most)).unwrap_or(u32::MAX);
    near.truncate(most);
    let near = near.into_iter().map(|(_, key, one)| (key, one)).collect();
    (near, listed.left_out.saturating_add(more))
}

#[cfg(test)]
mod tests {
    use chrono::TimeDelta;

    use super::*;

    fn now(millis: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_000_000, 0).unwrap() + TimeDelta::milliseconds(millis)
    }

    /// Things by their number, each at a place of which those below 10 are seen.
    fn told(things: &[(i32, i32)]) -> Told<i32, i32> {
        let mut told = Told::new();
        let _ = told.tell(Vec::new(), things.to_vec(), 1);
        told
    }

    fn seen(place: i32) -> bool {
        place < 10
    }

    #[test]
    fn what_left_a_place_that_is_seen_goes_at_once_and_elsewhere_later() {
        let hide = i64::try_from(HIDE_AFTER.as_millis()).unwrap();
        let mut told = told(&[(1, 5), (2, 15), (3, 5), (4, 15)]);
        let there = [(3, 5), (4, 5)];

        assert_eq!(told.gone(&there, 9, now(0), |at| seen(*at)), [1]);
        assert_eq!(told.gone(&there, 9, now(hide - 1), |at| seen(*at)), [1]);
        assert_eq!(told.gone(&there, 9, now(hide), |at| seen(*at)), [1, 2]);

        // Seen in between, it counts from anew.
        assert_eq!(told.gone(&[(2, 15)], 9, now(hide), |at| seen(*at)), [1, 3]);
        let _ = told.tell(vec![1, 3], Vec::new(), 2);
        assert_eq!(told.gone(&[], 9, now(hide + 1), |at| seen(*at)), [0; 0]);
    }

    /// Those that are there come first; and of what a lost message told nobody knows where the
    /// viewers have it.
    #[test]
    fn only_so_many_stay_as_they_were() {
        let mut told = told(&[(1, 15), (2, 15), (3, 15)]);
        assert_eq!(told.gone(&[(4, 5), (5, 5)], 4, now(0), |at| seen(*at)), [3]);
        assert_eq!(
            told.gone(&[(4, 5), (5, 5)], 1, now(0), |at| seen(*at)),
            [1, 2, 3]
        );

        let lost = told.tell(Vec::new(), vec![(2, 16)], 2);
        told.undo(lost);
        assert_eq!(told.gone(&[], 4, now(0), |at| seen(*at)), [2]);
    }

    /// The place counts, not what the reader listed: one that isn't seen isn't even counted.
    #[test]
    fn the_nearest_are_those_that_are_seen() {
        let listed = Listed {
            list: vec![(1, 30), (2, 3), (3, 1), (2, 2), (4, 9)],
            left_out: 5,
        };
        let key = |one: &(i32, i32)| one.0;
        let square = |one: &(i32, i32)| f64::from(one.1);
        let (near, left_out) = nearest(listed, 2, key, |one| seen(one.1), square);

        assert_eq!(near, [(3, (3, 1)), (2, (2, 2))]);
        assert_eq!(left_out, 6);
    }
}
