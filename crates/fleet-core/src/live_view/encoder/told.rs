//! What a picture was told of things with a key: entities by their number, block entities by
//! their block.

use std::collections::{BTreeMap, BTreeSet};

use super::super::area::InView;
use super::Listed;

/// The things the viewers of a picture have, each as it was told last.
pub(super) struct Told<K, V>(BTreeMap<K, Held<V>>);

struct Held<V> {
    /// `None` where a message about it was lost: the viewers have an older one.
    value: Option<V>,
    /// When it was told last, in messages.
    turn: u64,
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

    /// What the viewers have and `now` doesn't.
    pub(super) fn gone(&self, now: &[(K, V)]) -> Vec<K> {
        let there: BTreeSet<K> = now.iter().map(|(key, _)| *key).collect();
        let held = self.0.keys().copied();
        held.filter(|key| !there.contains(key)).collect()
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
            match self.0.insert(key, Held { value, turn }) {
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
            self.0.insert(key, Held { value: None, turn });
        }
    }
}

/// The `most` nearest of what was `listed` and is shown, each key once, the nearest first; and
/// how many more there are, those at a height that isn't shown among them.
pub(super) fn nearest<K: Ord + Copy, V>(
    listed: Listed<V>,
    most: usize,
    key: impl Fn(&V) -> K,
    view: impl Fn(&V) -> InView,
    square: impl Fn(&V) -> f64,
) -> (Vec<(K, V)>, u32) {
    let (mut near, mut cut) = (Vec::<(f64, K, V)>::new(), BTreeSet::new());
    for one in listed.list {
        match view(&one) {
            InView::Shown => near.push((square(&one), key(&one), one)),
            InView::Cut => {
                cut.insert(key(&one));
            }
            InView::Outside => {}
        }
    }
    near.sort_by(|(a, one, _), (b, other, _)| a.total_cmp(b).then(one.cmp(other)));
    let mut known = BTreeSet::new();
    near.retain(|(_, key, _)| known.insert(*key));
    let more = near.len().saturating_sub(most) + cut.len();
    let more = u32::try_from(more).unwrap_or(u32::MAX);
    near.truncate(most);
    let near = near.into_iter().map(|(_, key, one)| (key, one)).collect();
    (near, listed.left_out.saturating_add(more))
}
