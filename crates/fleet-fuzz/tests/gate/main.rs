//! What a gate reads and decides, over its public API: what must hold for
//! whatever a server or the translator sends (ADR-0067, C1).
//!
//! The two fuzz targets' bodies (`fleet_fuzz::gate`) over made-up
//! descriptions from seeded randomness: mostly right ones, which bytes drawn
//! by chance never are. A failure names its seed.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

mod made_up;

use fleet_agent::gate::answer::Answer;
use fleet_agent::gate::limits::Limits;
use fleet_agent::gate::offer::Offer;
use fleet_fuzz::gate::{gate_answer, gate_offer};

use made_up::MadeUp;

/// How many descriptions each property is tried on.
const SEEDS: u64 = 3_000;

/// How many of `SEEDS` made-up texts `make` builds are taken by `is_read`,
/// after `body` held for each.
fn hold(body: fn(&[u8]), make: fn(&mut MadeUp) -> Vec<u8>, is_read: fn(&[u8]) -> bool) -> usize {
    (0..SEEDS)
        .filter(|seed| {
            let text = make(&mut MadeUp::new(*seed));
            let held = std::panic::catch_unwind(|| body(&text));
            assert!(held.is_ok(), "seed {seed}: {}", text.escape_ascii());
            is_read(&text)
        })
        .count()
}

fn is_answer(text: &[u8]) -> bool {
    Answer::read(text, &Limits::default()).is_ok()
}

fn is_offer(text: &[u8]) -> bool {
    Offer::read(text, &Limits::default()).is_ok()
}

#[test]
fn a_written_answer_names_no_address_but_ours() {
    let read = hold(gate_answer, MadeUp::answer, is_answer);

    // Enough are read that it says something.
    assert!(read > 1_000, "{read} of {SEEDS} were read");
}

#[test]
fn an_offer_goes_on_without_an_address_and_with_the_logins_own_lines() {
    let read = hold(gate_offer, MadeUp::offer, is_offer);

    assert!(read > 1_000, "{read} of {SEEDS} were read");
}

/// Texts with a byte changed, cut or put twice somewhere.
#[test]
fn damaged_texts_break_no_rule() {
    hold(gate_answer, MadeUp::damaged_answer, is_answer);
    hold(gate_offer, MadeUp::damaged_offer, is_offer);
}

/// Whatever arrives, an answer body may be handed an offer and the reverse.
#[test]
fn a_text_of_the_other_kind_breaks_no_rule() {
    hold(gate_answer, MadeUp::offer, is_answer);
    hold(gate_offer, MadeUp::answer, is_offer);
}
