//! Descriptions put together from seeded randomness: mostly right, with
//! addresses of every kind and lines nobody knows.

use fleet_core::system::SecureRandom as _;
use fleet_testkit::system::SeededRandom;

/// Addresses of every class and form, names, and what is neither.
const ADDRESSES: [&str; 24] = [
    "8.8.8.8",
    "8.8.4.4",
    "1.1.1.1",
    "2606:4700::1111",
    "::ffff:8.8.8.8",
    "10.0.0.7",
    "10.9.9.9",
    "::ffff:10.0.0.7",
    "64:ff9b::a00:7",
    "2002:a00:7::1",
    "192.168.1.7",
    "172.30.9.2",
    "172.30.9.3",
    "::ffff:172.30.9.3",
    "127.0.0.1",
    "::1",
    "169.254.169.254",
    "0.0.0.0",
    "255.255.255.255",
    "fd00::1",
    "fe80::1",
    "paper",
    "0f1e.local",
    "2130706433",
];

/// Lines with no part in a data channel, or with one in another place.
const STRANGE: [&str; 10] = [
    "a=rtcp:9 IN IP4 10.0.0.9",
    "a=remote-candidates:1 10.0.0.9 22",
    "a=candidate-pair:1",
    "a=ice-lite",
    "a=x-unknown",
    "b=AS:30",
    "i=8.8.8.8",
    "k=clear:nothing",
    "a=fingerprint:sha-1 00:11",
    "nonsense",
];

const PORTS: [&str; 6] = ["19132", "1", "65535", "0", "65536", "http"];

/// A source of made-up descriptions. The same seed makes the same ones.
pub(crate) struct MadeUp(SeededRandom);

impl MadeUp {
    pub(crate) fn new(seed: u64) -> Self {
        Self(SeededRandom::new(seed))
    }

    /// A number below `end`.
    fn below(&self, end: usize) -> usize {
        let mut bytes = [0; 4];
        self.0.fill(&mut bytes).unwrap();
        usize::try_from(u32::from_le_bytes(bytes)).unwrap() % end
    }

    fn one_in(&self, chances: usize) -> bool {
        self.below(chances) == 0
    }

    fn pick<'a>(&self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }

    fn candidate(&self) -> String {
        let transport = if self.one_in(8) { "TCP" } else { "UDP" };
        let port = if self.one_in(6) {
            self.pick(&PORTS)
        } else {
            "19132"
        };
        let kind = self.pick(&["host", "host", "srflx raddr 10.0.0.9 rport 9", "relay"]);
        format!(
            "a=candidate:{} 1 {transport} {} {} {port} typ {kind}",
            self.below(9),
            self.below(1_000),
            self.pick(&ADDRESSES),
        )
    }

    /// The lines both kinds have, with `setup` and up to 40 addresses.
    fn lines(&self, setup: &str, identity: &str) -> Vec<String> {
        let mut lines: Vec<String> = [
            "o=rtc 1 0 IN IP4 127.0.0.1",
            "s=-",
            "t=0 0",
            "a=group:BUNDLE 0",
            "a=ice-options:ice2,trickle",
            identity,
            "m=application 19133 UDP/DTLS/SCTP webrtc-datachannel",
            "c=IN IP4 10.0.0.9",
            "a=mid:0",
            "a=sendrecv",
            "a=sctp-port:5000",
            "a=max-message-size:262144",
            "a=ice-ufrag:WxYz",
            "a=ice-pwd:zyxwvutsrqponmlkjihgfe",
        ]
        .map(str::to_owned)
        .to_vec();
        lines.push(format!("a=setup:{setup}"));
        lines.push(format!("a=fingerprint:sha-256 {}", ["0A"; 32].join(":")));
        let most = if self.one_in(10) { 41 } else { 12 };
        for _ in 0..self.below(most) {
            lines.push(self.candidate());
        }
        for _ in 0..self.below(4) {
            let place = self.below(lines.len());
            lines.insert(place, self.pick(&STRANGE).to_owned());
        }
        if self.one_in(8) {
            lines.remove(self.below(lines.len()));
        }
        lines
    }

    fn text(&self, lines: &[String]) -> Vec<u8> {
        let end = if self.one_in(4) { "\n" } else { "\r\n" };
        let mut text = format!("v=0{end}");
        for line in lines {
            text.push_str(line);
            text.push_str(end);
        }
        text.into_bytes()
    }

    pub(crate) fn answer(&mut self) -> Vec<u8> {
        let setup = self.pick(&["active", "passive"]);
        self.text(&self.lines(setup, "a=identity:SERVERIDENTITY"))
    }

    pub(crate) fn offer(&mut self) -> Vec<u8> {
        self.text(&self.lines("actpass", "a=identity:172.30.9.3/LOGINTOKEN+=="))
    }

    pub(crate) fn damaged_answer(&mut self) -> Vec<u8> {
        let text = self.answer();
        self.damaged(text)
    }

    pub(crate) fn damaged_offer(&mut self) -> Vec<u8> {
        let text = self.offer();
        self.damaged(text)
    }

    fn damaged(&self, mut text: Vec<u8>) -> Vec<u8> {
        for _ in 0..=self.below(3) {
            let at = self.below(text.len());
            match self.below(4) {
                0 => text[at] = u8::try_from(self.below(256)).unwrap(),
                1 => text.truncate(at.max(1)),
                2 => text.insert(at, b"\r\n:= \0"[self.below(6)]),
                _ => {
                    let behind = text.split_off(at);
                    let again = behind.len().min(40);
                    text.extend_from_slice(&behind[..again]);
                    text.extend(behind);
                }
            }
        }
        text
    }
}
