//! The two fuzz targets' bodies: plain functions over bytes that panic when a
//! rule breaks, over the public API alone. They wait here for `fleet-fuzz`,
//! whose bodies are library code: so no `unwrap`, `expect` or `panic!`.

use std::collections::BTreeSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use fleet_agent::gate::address::{AddressRules, Judged, Ours, Target};
use fleet_agent::gate::answer::{Answer, Relay};
use fleet_agent::gate::limits::Limits;
use fleet_agent::gate::offer::Offer;
use fleet_core::net::{AddressClass, PrivateTargets, TargetPolicy, classify};
use secrecy::ExposeSecret as _;

/// Where the gate of this test listens.
const AGENT: IpAddr = IpAddr::V4(Ipv4Addr::new(172, 30, 9, 2));

/// The translator beside it.
const TRANSLATOR: IpAddr = IpAddr::V4(Ipv4Addr::new(172, 30, 9, 3));

/// A server on a public address, and one on the listed private network.
const SERVERS: [IpAddr; 2] = [
    IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
    IpAddr::V4(Ipv4Addr::new(10, 0, 0, 7)),
];

/// What a line of a written answer may begin with.
const ANSWERS_LINES: [&str; 18] = [
    "v=0",
    "o=- 1 1 IN IP4 0.0.0.0",
    "s=-",
    "t=0 0",
    "a=group:BUNDLE ",
    "a=ice-lite",
    "m=application 9 UDP/DTLS/SCTP webrtc-datachannel",
    "c=IN IP4 0.0.0.0",
    "a=mid:",
    "a=setup:",
    "a=ice-ufrag:",
    "a=ice-pwd:",
    "a=ice-options:",
    "a=fingerprint:",
    "a=sctp-port:",
    "a=max-message-size:",
    "a=candidate:",
    "a=end-of-candidates",
];

/// The attributes an offer may go on with. An address of the translator's
/// could stand in any other.
const OFFERS_ATTRIBUTES: [&str; 13] = [
    "group",
    "msid-semantic",
    "ice-options",
    "ice-lite",
    "ice-ufrag",
    "ice-pwd",
    "fingerprint",
    "identity",
    "setup",
    "mid",
    "sctp-port",
    "max-message-size",
    "end-of-candidates",
];

/// The most bytes of an offer that are the gate's own words.
const OFFERS_OWN_WORDS: usize = 256;

/// The login's lines, which go to the server as they came.
const THE_LOGINS: [&str; 2] = ["a=identity:", "a=fingerprint:"];

/// A policy that allows public addresses and `10.0.0.0/8`, and the network
/// that the agent and the translator are on.
fn policy() -> Option<TargetPolicy> {
    let listed = ["10.0.0.0/8", "172.16.0.0/12"].map(|network| network.parse().ok());
    Some(TargetPolicy::Checked {
        private: PrivateTargets::try_new(listed.into_iter().flatten().collect()).ok()?,
        public: true,
    })
}

/// The gate's rules under `policy`.
fn rules(policy: &TargetPolicy) -> Option<AddressRules> {
    let ours = Ours {
        agent: AGENT,
        translator: TRANSLATOR,
    };
    AddressRules::try_new(policy.clone(), ours).ok()
}

/// `gate_answer`: whatever a server answers, only addresses that may be
/// dialled are, and the translator gets none but the gate's.
pub(crate) fn gate_answer(data: &[u8]) {
    let limits = Limits::default();
    let answer = match Answer::read(data, &limits) {
        Ok(answer) => answer,
        Err(refusal) => {
            let _ = format!("{refusal} {refusal:?}");
            return;
        }
    };
    let candidates = answer.candidates();
    assert!(candidates.len() <= limits.named_addresses);
    let made = policy().and_then(|policy| rules(&policy).map(|rules| (policy, rules)));
    assert!(made.is_some(), "the rules can be made");
    for ((policy, rules), reached) in made.iter().flat_map(|it| SERVERS.map(|at| (it, at))) {
        let relays = match rules.judge(candidates, reached, &limits) {
            Ok(judged) => {
                assert_eq!(judged.tally.named(), candidates.len());
                dialled(&judged, policy, reached, &limits)
            }
            Err(left) => {
                assert_eq!(left.tally.named(), candidates.len());
                assert_eq!(left.tally.kept, 0);
                let _ = left.to_string();
                Vec::new()
            }
        };
        written(&answer, &relays, &limits);
    }
}

/// Holds what `judged` leaves to dial, asking `policy` itself about each, and
/// gives each a port of the gate's.
fn dialled(judged: &Judged, policy: &TargetPolicy, reached: IpAddr, limits: &Limits) -> Vec<Relay> {
    let targets = &judged.targets;
    assert!((1..=limits.relays).contains(&targets.len()));
    assert_eq!(judged.tally.kept, targets.len());
    let distinct: BTreeSet<SocketAddr> = targets.iter().map(Target::socket).collect();
    assert_eq!(distinct.len(), targets.len());
    assert!(targets.is_sorted_by(|one, next| one.priority() >= next.priority()));
    let server_is_public = classify(reached) == AddressClass::Public;
    for target in targets {
        let socket = target.socket();
        assert_ne!(socket.port(), 0);
        assert!(![AGENT, TRANSLATOR].contains(&socket.ip()));
        let is_private = matches!(classify(socket.ip()), AddressClass::Private(_));
        assert!(
            policy.check(socket.ip()).is_ok() && !(server_is_public && is_private),
            "an address the server may not name"
        );
    }
    targets
        .iter()
        .zip(51_000..)
        .map(|(target, port)| Relay {
            priority: target.priority(),
            address: SocketAddr::new(AGENT, port),
        })
        .collect()
}

/// Holds the text the translator gets.
fn written(answer: &Answer, relays: &[Relay], limits: &Limits) {
    let text = answer.written(relays);
    assert!(text.starts_with("v=0\r\n") && text.ends_with("\r\n"));
    let lines: Vec<&str> = text.split_terminator("\r\n").collect();
    for line in &lines {
        assert!(!line.contains(char::is_control));
        assert!(ANSWERS_LINES.iter().any(|known| line.starts_with(known)));
    }
    let named: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with("a=candidate:"))
        .map(|line| (*line).to_owned())
        .collect();
    let ours: Vec<String> = relays
        .iter()
        .zip(1..)
        .map(|(relay, number): (_, usize)| {
            format!(
                "a=candidate:{number} 1 UDP {} {} {} typ host",
                relay.priority,
                relay.address.ip(),
                relay.address.port()
            )
        })
        .collect();
    assert_eq!(named, ours);

    let again = Answer::read(text.as_bytes(), limits)
        .map(|again| (again.candidates().len(), again.written(relays)));
    assert_eq!(again, Ok((relays.len(), text)));
}

/// `gate_offer`: whatever the translator sends, no address of its own goes to
/// a server, and the login's lines go as they came.
pub(crate) fn gate_offer(data: &[u8]) {
    let limits = Limits::default();
    let offer = match Offer::read(data, &limits) {
        Ok(offer) => offer,
        Err(refusal) => {
            let _ = format!("{refusal} {refusal:?}");
            return;
        }
    };
    assert!((1..=limits.named_addresses).contains(&offer.ports().len()));
    assert!(!offer.ports().contains(&0));

    let sent = offer.text().expose_secret();
    assert!(sent.ends_with("\r\n"));
    let lines: Vec<&str> = sent.split_terminator("\r\n").collect();
    // Each line's end may have become one byte longer.
    assert!(sent.len() <= data.len() + lines.len() + OFFERS_OWN_WORDS);
    let mut written_anew = BTreeSet::new();
    for line in &lines {
        assert!(!line.contains(char::is_control));
        let names_no_address = match line.split_once('=') {
            Some(("v", value)) => value == "0",
            Some(("o", value)) => value == "- 1 1 IN IP4 0.0.0.0",
            Some(("c", value)) => value == "IN IP4 0.0.0.0",
            Some(("s", value)) => value == "-",
            Some(("t", value)) => value == "0 0",
            Some(("m", value)) => value == "application 9 UDP/DTLS/SCTP webrtc-datachannel",
            Some(("a", value)) => {
                let name = value.split_once(':').map_or(value, |(name, _)| name);
                OFFERS_ATTRIBUTES.contains(&name)
            }
            _ => false,
        };
        assert!(names_no_address, "a line that isn't the gate's");
        assert!(line.starts_with("a=") || written_anew.insert(*line));
    }
    let came = String::from_utf8_lossy(data);
    let came = came
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line));
    let the_logins = |line: &&str| THE_LOGINS.iter().any(|name| line.starts_with(name));
    assert_eq!(
        came.filter(the_logins).collect::<Vec<_>>(),
        lines.iter().copied().filter(the_logins).collect::<Vec<_>>()
    );
}
