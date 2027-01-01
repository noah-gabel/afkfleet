//! The two targets over the gate to a Bedrock server (P18.55; ADR-0073): the
//! server's answer, which a stranger writes, and the translator's offer,
//! which carries the bot's login. Both over the gate's public API alone.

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
///
/// # Panics
/// When a property breaks.
pub fn gate_answer(data: &[u8]) {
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
        names_ours_alone(&answer.written(&relays), &relays, &limits);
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

/// Holds `text`, the answer as the translator gets it: lines the gate knows,
/// `relays` as its only addresses, and the same text when it's read again.
fn names_ours_alone(text: &str, relays: &[Relay], limits: &Limits) {
    assert!(text.starts_with("v=0\r\n") && text.ends_with("\r\n"));
    let lines: Vec<&str> = text.split_terminator("\r\n").collect();
    for line in &lines {
        assert!(!line.contains(char::is_control));
        assert!(
            ANSWERS_LINES.iter().any(|known| line.starts_with(known)),
            "a line that isn't the gate's"
        );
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
    assert_eq!(named, ours, "an address that isn't the gate's");

    let again = Answer::read(text.as_bytes(), limits)
        .map(|again| (again.candidates().len(), again.written(relays)));
    assert_eq!(again, Ok((relays.len(), text.to_owned())));
}

/// `gate_offer`: whatever the translator sends, no address of its own goes to
/// a server, and the login's lines go as they came.
///
/// # Panics
/// When a property breaks.
pub fn gate_offer(data: &[u8]) {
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

    goes_on(data, offer.text().expose_secret());
}

/// Holds `sent`, what goes to the server of the offer `data`: no line that
/// could name an address, and the login's lines as they came.
fn goes_on(data: &[u8], sent: &str) {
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
        assert!(names_no_address, "a line that could name an address");
        assert!(line.starts_with("a=") || written_anew.insert(*line));
    }
    let came = String::from_utf8_lossy(data);
    let came = came
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line));
    let the_logins = |line: &&str| THE_LOGINS.iter().any(|name| line.starts_with(name));
    assert_eq!(
        came.filter(the_logins).collect::<Vec<_>>(),
        lines.iter().copied().filter(the_logins).collect::<Vec<_>>(),
        "a line of the login's that changed"
    );
}

/// An answer as a server writes it, with `candidates`.
fn an_answer(candidates: &[&str]) -> String {
    a_description("passive", "a=identity:SERVERIDENTITY", candidates)
}

/// An offer as the translator writes it, with its own address in it.
fn an_offer() -> String {
    a_description(
        "actpass",
        "a=identity:172.30.9.3/LOGINTOKEN+==",
        &["a=candidate:1 1 UDP 7 172.30.9.3 40000 typ host"],
    )
}

fn a_description(setup: &str, identity: &str, candidates: &[&str]) -> String {
    let fingerprint = ["0A"; 32].join(":");
    let mut text = format!(
        "v=0\r\no=rtc 1 0 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\na=group:BUNDLE 0\r\n\
         a=ice-options:ice2,trickle\r\n{identity}\r\n\
         m=application 19133 UDP/DTLS/SCTP webrtc-datachannel\r\nc=IN IP4 10.0.0.9\r\n\
         a=mid:0\r\na=sendrecv\r\na=sctp-port:5000\r\na=max-message-size:262144\r\n\
         a=ice-ufrag:WxYz\r\na=ice-pwd:zyxwvutsrqponmlkjihgfe\r\na=setup:{setup}\r\n\
         a=fingerprint:sha-256 {fingerprint}\r\n"
    );
    for candidate in candidates {
        text.push_str(candidate);
        text.push_str("\r\n");
    }
    text
}

/// The seeds of the target `name`; `None` for a name that isn't one of these
/// two.
#[must_use]
pub fn seeds(name: &str) -> Option<Vec<Vec<u8>>> {
    let texts = match name {
        // One address each server may name; every class of address, more than
        // once; and none at all.
        "gate_answer" => vec![
            an_answer(&["a=candidate:1 1 UDP 7 8.8.8.8 19132 typ host"]),
            an_answer(&[
                "a=candidate:1 1 UDP 9 10.0.0.7 19132 typ host",
                "a=candidate:2 1 UDP 8 8.8.4.4 19132 typ srflx raddr 10.0.0.9 rport 9",
                "a=candidate:3 1 UDP 7 172.30.9.2 19132 typ host",
                "a=candidate:4 1 UDP 6 ::ffff:172.30.9.3 19132 typ host",
                "a=candidate:5 1 UDP 5 169.254.169.254 80 typ host",
                "a=candidate:6 1 UDP 4 2606:4700::1111 65535 typ relay",
                "a=candidate:7 1 TCP 3 8.8.8.8 19132 typ host",
                "a=candidate:8 1 UDP 2 paper 19132 typ host",
                "a=candidate:9 1 UDP 1 8.8.4.4 19132 typ host",
            ]),
            an_answer(&[]),
        ],
        "gate_offer" => vec![an_offer(), an_offer().replace("\r\n", "\n")],
        _ => return None,
    };
    Some(texts.into_iter().map(String::into_bytes).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without this a target could check nothing: every text refused.
    #[test]
    fn the_seeds_are_read() {
        let limits = Limits::default();

        for seed in seeds("gate_answer").unwrap() {
            assert!(Answer::read(&seed, &limits).is_ok());
        }
        for seed in seeds("gate_offer").unwrap() {
            assert!(Offer::read(&seed, &limits).is_ok());
        }
    }

    /// The addresses of the second seed, as judged for a server at `reached`.
    fn judged(reached: IpAddr) -> Judged {
        let limits = Limits::default();
        let answer = Answer::read(&seeds("gate_answer").unwrap()[1], &limits).unwrap();
        rules(&policy().unwrap())
            .unwrap()
            .judge(answer.candidates(), reached, &limits)
            .unwrap()
    }

    #[test]
    fn a_server_on_a_private_address_may_name_a_private_one() {
        let judged = judged(SERVERS[1]);

        let relays = dialled(&judged, &policy().unwrap(), SERVERS[1], &Limits::default());

        assert_eq!(relays.len(), judged.targets.len());
    }

    #[test]
    #[should_panic(expected = "an address the server may not name")]
    fn a_private_address_from_a_public_server_fails() {
        let judged = judged(SERVERS[1]);

        dialled(&judged, &policy().unwrap(), SERVERS[0], &Limits::default());
    }

    /// What the translator gets for the first seed, with one relay.
    fn written() -> (String, Vec<Relay>) {
        let answer = Answer::read(&seeds("gate_answer").unwrap()[0], &Limits::default()).unwrap();
        let relays = vec![Relay {
            priority: 7,
            address: SocketAddr::new(AGENT, 51_000),
        }];
        (answer.written(&relays), relays)
    }

    #[test]
    fn a_written_answer_passes() {
        let (text, relays) = written();

        names_ours_alone(&text, &relays, &Limits::default());
    }

    #[test]
    #[should_panic(expected = "an address that isn't the gate's")]
    fn an_answer_with_a_servers_own_address_fails() {
        let (text, relays) = written();

        names_ours_alone(
            &format!("{text}a=candidate:2 1 UDP 7 8.8.8.8 19132 typ host\r\n"),
            &relays,
            &Limits::default(),
        );
    }

    #[test]
    #[should_panic(expected = "a line that isn't the gate's")]
    fn an_answer_with_an_unknown_line_fails() {
        let (text, relays) = written();

        names_ours_alone(
            &format!("{text}a=rtcp:9 IN IP4 10.0.0.9\r\n"),
            &relays,
            &Limits::default(),
        );
    }

    /// What goes to the server of the first offer.
    fn sent() -> (String, String) {
        let came = an_offer();
        let offer = Offer::read(came.as_bytes(), &Limits::default()).unwrap();
        let sent = offer.text().expose_secret().to_owned();
        (came, sent)
    }

    #[test]
    fn an_offer_as_the_gate_sends_it_passes() {
        let (came, sent) = sent();

        goes_on(came.as_bytes(), &sent);
    }

    #[test]
    #[should_panic(expected = "a line that could name an address")]
    fn an_offer_that_names_the_translator_fails() {
        let (came, sent) = sent();

        goes_on(
            came.as_bytes(),
            &format!("{sent}a=candidate:1 1 UDP 7 172.30.9.3 40000 typ host\r\n"),
        );
    }

    #[test]
    #[should_panic(expected = "a line of the login's that changed")]
    fn an_offer_whose_login_changed_fails() {
        let (came, sent) = sent();

        goes_on(came.as_bytes(), &sent.replace("LOGINTOKEN", "LOGINTOKEM"));
    }
}
