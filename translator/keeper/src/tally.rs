//! What was held back, counted: the first line of a kind is told at once, by the kind's name alone,
//! and all of them once an hour, with how many there were. Both name so many kinds and no more.

use std::collections::{BTreeMap, BTreeSet};

use crate::lines::{Held, Level};
use crate::say::{Part, Said};

/// How many kinds one report names, and how many firsts one start tells. There are more names than
/// that, and only a translator in deep trouble has so many at once, or one that was taken over.
const NAMED: usize = 40;

/// The counts since the last report, and what has been told since the start.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    counts: BTreeMap<Held, u64>,
    told: BTreeSet<Held>,
}

impl Tally {
    /// Counts one line. Answers what to say of it: something the first time a loud kind comes, and
    /// nothing after that. After [`NAMED`] kinds it says once that the others are only counted.
    pub(crate) fn add(&mut self, held: Held) -> Option<Said> {
        let count = self.counts.entry(held).or_default();
        *count = count.saturating_add(1);
        if held.level == Level::Info || self.told.len() > NAMED || !self.told.insert(held) {
            return None;
        }
        if self.told.len() > NAMED {
            return Some(Said::text(
                Level::Warn,
                "held back, more kinds than are told one by one: the others are only counted",
            ));
        }
        let mut parts = vec![Part::Text("held back, the first of its kind: ")];
        parts.extend(named(held));
        Some(Said::new(held.level, parts))
    }

    /// What came since the last report, the loud kinds by name and the most frequent first, and
    /// begins anew. Nothing where nothing came.
    pub(crate) fn report(&mut self) -> Vec<Said> {
        let counts = std::mem::take(&mut self.counts);
        let sum = |loud: bool| {
            counts
                .iter()
                .filter(|(held, _)| (held.level != Level::Info) == loud)
                .fold(0_u64, |sum, (_, count)| sum.saturating_add(*count))
        };
        let (loud, notes) = (sum(true), sum(false));
        if loud == 0 && notes == 0 {
            return Vec::new();
        }
        let mut said = vec![Said::new(
            Level::Info,
            vec![
                Part::Text("held back since the last report: warnings="),
                Part::Count(loud),
                Part::Text(" notes="),
                Part::Count(notes),
            ],
        )];
        let mut kinds: Vec<(Held, u64)> = counts
            .into_iter()
            .filter(|(held, _)| held.level != Level::Info)
            .collect();
        kinds.sort_by_key(|(held, count)| (std::cmp::Reverse(*count), *held));
        let left = kinds.len().saturating_sub(NAMED);
        for (held, count) in kinds.into_iter().take(NAMED) {
            let mut parts = vec![Part::Count(count), Part::Text(" times: ")];
            parts.extend(named(held));
            said.push(Said::new(held.level, parts));
        }
        if left > 0 {
            said.push(Said::new(
                Level::Warn,
                vec![
                    Part::Text("kinds that aren't named here: "),
                    Part::Count(u64::try_from(left).unwrap_or(u64::MAX)),
                ],
            ));
        }
        said
    }
}

/// The kind's name, with the fault's behind it.
fn named(held: Held) -> impl Iterator<Item = Part> {
    let fault = held
        .fault
        .map(|fault| [Part::Text(" ("), Part::Text(fault), Part::Text(")")]);
    std::iter::once(Part::Text(held.kind)).chain(fault.into_iter().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn warning(kind: &'static str) -> Held {
        Held {
            level: Level::Warn,
            kind,
            fault: None,
        }
    }

    const NOTE: Held = Held {
        level: Level::Info,
        kind: "note",
        fault: None,
    };

    fn lines(said: &[Said]) -> Vec<String> {
        said.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_first_of_a_loud_kind_is_told_at_once_and_the_next_ones_are_counted() {
        let mut tally = Tally::default();
        let fault = Held {
            level: Level::Error,
            kind: "unknown sound",
            fault: Some("ConnectException"),
        };

        assert_eq!(
            tally.add(warning("unknown sound")).unwrap().to_string(),
            "WARN held back, the first of its kind: unknown sound"
        );
        assert_eq!(tally.add(warning("unknown sound")), None);
        assert_eq!(
            tally.add(fault).unwrap().to_string(),
            "ERROR held back, the first of its kind: unknown sound (ConnectException)"
        );
        assert_eq!(tally.add(NOTE), None);
    }

    #[test]
    fn so_many_kinds_are_told_one_by_one_in_one_start_and_the_others_by_the_report_alone() {
        let mut tally = Tally::default();
        let mut kinds: Vec<_> = crate::kinds::tests::lines("")
            .map(|(_, name, _)| name)
            .collect();
        kinds.sort_unstable();
        kinds.dedup();

        let told: Vec<_> = kinds
            .iter()
            .filter_map(|name| tally.add(warning(name)))
            .collect();

        assert_eq!(told.len(), NAMED + 1);
        assert_eq!(
            told.last().unwrap().to_string(),
            "WARN held back, more kinds than are told one by one: the others are only counted"
        );
        // Also once a report has begun the counts anew.
        tally.report();
        assert_eq!(tally.add(warning("one more kind")), None);
        assert_eq!(
            lines(&tally.report()),
            [
                "INFO held back since the last report: warnings=1 notes=0",
                "WARN 1 times: one more kind",
            ]
        );
    }

    #[test]
    fn a_report_names_the_loud_kinds_the_most_frequent_first_and_begins_anew() {
        let mut tally = Tally::default();
        for kind in ["unknown sound", "unknown particle", "unknown particle"] {
            tally.add(warning(kind));
        }
        for _ in 0..5 {
            tally.add(NOTE);
        }

        assert_eq!(
            lines(&tally.report()),
            [
                "INFO held back since the last report: warnings=3 notes=5",
                "WARN 2 times: unknown particle",
                "WARN 1 times: unknown sound",
            ]
        );
        assert_eq!(lines(&tally.report()), Vec::<String>::new());
        assert_eq!(tally.add(warning("unknown sound")), None, "told before");
        assert_eq!(
            lines(&tally.report()),
            [
                "INFO held back since the last report: warnings=1 notes=0",
                "WARN 1 times: unknown sound",
            ]
        );
    }

    #[test]
    fn a_report_names_so_many_kinds_and_says_how_many_it_left_out() {
        let mut tally = Tally::default();
        for (_, name, _) in crate::kinds::tests::lines("") {
            tally.add(warning(name));
        }
        let kinds = tally.counts.len();
        assert!(kinds > NAMED, "{kinds}");

        let said = lines(&tally.report());

        assert_eq!(said.len(), NAMED + 2);
        assert_eq!(
            said.last().unwrap(),
            &format!("WARN kinds that aren't named here: {}", kinds - NAMED)
        );
    }
}
