//! The targets over what a Minecraft server sends (P18.21, ADR-0064): a
//! packet's bytes, through azalea's reader and fleet-mc's own, and azalea's
//! identifier, which is unsafe code since the pinned commit.
//!
//! A packet has no property of its own here but the one every target has: no
//! panic, and nothing `AddressSanitizer` reports. fleet-mc's `fuzzing` module
//! says how both provoke a fault in what identifiers share.

use std::panic::{catch_unwind, resume_unwind};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use fleet_mc::fuzzing::{
    Named, PACKET_STACK, Phase, any_identifier, compare, identifier, read_packet,
};

use crate::{halves, lossy};

/// The longest text azalea makes an identifier of, in bytes.
const IDENTIFIER_BYTES: usize = 32_767;

/// The namespace of an identifier that names none.
const DEFAULT_NAMESPACE: &str = "minecraft";

/// One packet, in the state its first byte picks, read by azalea and then by
/// what a session reads of it, on a thread with a session's stack.
pub fn minecraft_packet(data: &[u8]) {
    thread_local! {
        static READER: Reader = Reader::start(read_packet);
    }
    if let Some((phase, packet)) = data.split_first() {
        READER.with(|reader| reader.read(phase_of(*phase), packet));
    }
}

/// A thread with the stack a session reads its packets on, which reads one
/// after another: azalea reads a text in a text by recursion, and a thread
/// for each packet would cost more than reading it.
struct Reader {
    packets: SyncSender<(Phase, Vec<u8>)>,
    /// How each reading ended.
    ends: Receiver<thread::Result<()>>,
}

impl Reader {
    /// Starts the thread, which reads each packet with `read` and ends when
    /// the reader is gone.
    fn start(read: fn(Phase, &[u8]) -> bool) -> Self {
        let (packets, asked) = sync_channel::<(Phase, Vec<u8>)>(1);
        let (ended, ends) = sync_channel(1);
        let started = thread::Builder::new()
            .stack_size(PACKET_STACK)
            .spawn(move || {
                for (phase, packet) in asked {
                    let end = catch_unwind(|| {
                        read(phase, &packet);
                    });
                    if ended.send(end).is_err() {
                        break;
                    }
                }
            });
        assert!(started.is_ok(), "no thread to read packets on");
        Self { packets, ends }
    }

    /// Reads one packet and waits for it; a panic of the reading goes on
    /// here.
    fn read(&self, phase: Phase, packet: &[u8]) {
        let asked = self.packets.send((phase, packet.to_vec()));
        assert!(asked.is_ok(), "the reading thread is gone");
        let end = self.ends.recv();
        assert!(end.is_ok(), "the reading thread is gone");
        if let Ok(Err(panic)) = end {
            resume_unwind(panic);
        }
    }
}

/// The state a packet's first byte picks.
const fn phase_of(byte: u8) -> Phase {
    match byte % 3 {
        0 => Phase::Login,
        1 => Phase::Configuration,
        _ => Phase::Game,
    }
}

/// The first byte that picks `phase`.
const fn byte_of(phase: Phase) -> u8 {
    match phase {
        Phase::Login => 0,
        Phase::Configuration => 1,
        Phase::Game => 2,
    }
}

/// Two texts, cut at the first zero byte, as azalea's identifiers: each is
/// taken and read as Minecraft has it, whatever was copied and dropped
/// before, and two compare as what they name does.
///
/// # Panics
/// When one of these doesn't hold.
pub fn minecraft_identifier(data: &[u8]) {
    let (one, other) = halves(data);
    let (one, other) = (lossy(one), lossy(other));

    for text in [&one, &other] {
        let (namespace, path) = parts(text);
        let named = identifier(text);
        assert_eq!(
            named.is_some(),
            text.len() <= IDENTIFIER_BYTES && is_namespace(namespace) && is_path(path),
            "which texts are identifiers: {text:?}"
        );
        if let Some(named) = named {
            holds(&named, namespace, path);
        }
        // Where azalea takes any text, as a tag's in a registry.
        let any = any_identifier(text);
        if text.len() <= IDENTIFIER_BYTES {
            holds(&any, namespace, path);
        } else {
            holds(&any, DEFAULT_NAMESPACE, "");
        }
    }

    if let (Some(first), Some(second)) = (identifier(&one), identifier(&other)) {
        let same = first.whole == second.whole;
        let compared = compare(&one, &other);
        assert_eq!(compared.equal, same, "{one:?} and {other:?}");
        assert_eq!(
            compared.order,
            first.whole.cmp(&second.whole),
            "their order"
        );
        assert!(compared.same_hash || !same, "equal ones hash the same");
    }
}

/// `named` says `namespace` and `path`, and every copy of it is the same.
fn holds(named: &Named, namespace: &str, path: &str) {
    assert_eq!(named.namespace, namespace, "the namespace");
    assert_eq!(named.path, path, "the path");
    assert_eq!(named.whole, format!("{namespace}:{path}"), "the whole");
    assert!(named.copies_equal, "a copy equals what it was made from");
}

/// The namespace and the path of `text`: cut at its first colon, and the
/// default namespace without one or with nothing before it.
fn parts(text: &str) -> (&str, &str) {
    match text.split_once(':') {
        Some(("", path)) => (DEFAULT_NAMESPACE, path),
        Some(parts) => parts,
        None => (DEFAULT_NAMESPACE, text),
    }
}

/// Whether Minecraft takes `text` as a namespace.
fn is_namespace(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte != b'/' && is_path_byte(byte))
}

/// Whether Minecraft takes `text` as a path.
fn is_path(text: &str) -> bool {
    text.bytes().all(is_path_byte)
}

const fn is_path_byte(byte: u8) -> bool {
    matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-' | b'.' | b'/')
}

/// The seeds of the target `name`; `None` for a name that isn't one of this
/// module's.
pub(crate) fn seeds(name: &str) -> Option<Vec<Vec<u8>>> {
    match name {
        "minecraft_packet" => Some(
            fleet_mc::fuzzing::seeds()
                .into_iter()
                .map(|(phase, packet)| [&[byte_of(phase)][..], &packet].concat())
                .collect(),
        ),
        "minecraft_identifier" => Some(
            [
                &b"minecraft:stone\0stone"[..],
                b"example:a/b\0example:a.b",
                b":stone\0stone:",
                b"\0:",
                b"#minecraft:enchantable/sword\0Not One",
            ]
            .map(<[u8]>::to_vec)
            .to_vec(),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::panic::AssertUnwindSafe;

    use super::*;

    #[test]
    fn a_seeds_first_byte_picks_its_own_state() {
        for phase in [Phase::Login, Phase::Configuration, Phase::Game] {
            assert_eq!(phase_of(byte_of(phase)), phase);
        }
    }

    /// Every panic of a reading fails the target, and the reader goes on.
    #[test]
    fn a_reading_that_panics_fails_the_target_each_time() {
        let reader = Reader::start(|_, packet| {
            assert!(packet.is_empty(), "a packet that breaks it");
            true
        });

        for _ in 0..2 {
            let read = catch_unwind(AssertUnwindSafe(|| reader.read(Phase::Game, &[1])));
            assert!(read.is_err());
            reader.read(Phase::Game, &[]);
        }
    }

    #[test]
    fn a_name_that_isnt_what_the_text_says_fails() {
        let right = Named {
            namespace: "example".to_owned(),
            path: "a".to_owned(),
            whole: "example:a".to_owned(),
            copies_equal: true,
        };
        holds(&right, "example", "a");

        for wrong in [
            Named {
                namespace: "minecraft".to_owned(),
                ..right.clone()
            },
            Named {
                path: "b".to_owned(),
                ..right.clone()
            },
            Named {
                whole: "a".to_owned(),
                ..right.clone()
            },
            Named {
                copies_equal: false,
                ..right.clone()
            },
        ] {
            let held = catch_unwind(|| holds(&wrong, "example", "a"));
            assert!(held.is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn an_identifier_is_cut_at_its_first_colon() {
        assert_eq!(parts("example:a:b"), ("example", "a:b"));
        assert_eq!(parts("stone"), ("minecraft", "stone"));
        assert_eq!(parts(":stone"), ("minecraft", "stone"));
        assert_eq!(parts("stone:"), ("stone", ""));
    }

    #[test]
    fn a_text_longer_than_an_identifier_holds_too() {
        for length in [IDENTIFIER_BYTES, IDENTIFIER_BYTES + 1] {
            minecraft_identifier("a".repeat(length).as_bytes());
        }
    }
}
