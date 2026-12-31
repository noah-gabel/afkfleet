//! The game's own way through a gate (ADR-0073, K2): one pair of UDP sockets
//! for each address that was judged. The translator sends to the inner one,
//! and what it sends goes out of the outer one to that address, and back.
//!
//! - **From the translator** only datagrams from its own address and from a
//!   port its offer named count.
//! - **To the server** they go to the one judged address, from the agent's own
//!   address on the way there. Only what comes from that address counts.
//! - **A peer gets STUN alone until it has sent some itself,** the
//!   connectivity checks, and a bounded number of them for each address,
//!   whatever its ports ([`Unanswered`]). A server's answer may name a
//!   stranger's public address, which can't be told from an honest one. One
//!   that doesn't speak STUN gets those few small packets and nothing after
//!   them. One that does opens its relay with its reply: any STUN message
//!   counts, since a server may be one that only replies to checks. How much
//!   goes there from then on is the translator's ICE to bound.
//! - **It ends** when either side was silent for [`Limits::silence`], and when
//!   its sockets do nothing but fail. A datagram that can't be sent is lost,
//!   as on any network.
//!
//! Nothing of a datagram is kept, logged or changed.

use core::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::net::UdpSocket;
use tokio::time::{Instant, sleep_until};

use super::address::Target;
use super::answer::Relay;
use super::limits::Limits;
use super::metrics::{Side, dropped};
use super::route;

/// Who may send into a relay: the translator, from the ports its offer named.
#[derive(Clone)]
pub(super) struct Sender {
    /// The translator's address.
    pub(super) address: IpAddr,
    /// Its ports.
    pub(super) ports: Arc<[u16]>,
}

impl Sender {
    fn is(&self, from: SocketAddr) -> bool {
        from.ip().to_canonical() == self.address && self.ports.contains(&from.port())
    }
}

/// How many more datagrams an address may get that hasn't answered. All relays
/// of a gate to that address share it: several ports are still one stranger.
#[derive(Clone)]
pub(super) struct Unanswered(Arc<AtomicUsize>);

impl Unanswered {
    /// As many as [`Limits::unanswered`] says.
    pub(super) fn new(limits: &Limits) -> Self {
        Self(Arc::new(AtomicUsize::new(limits.unanswered)))
    }

    /// Whether one more may go out, which counts it.
    fn one_more(&self) -> bool {
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(1)
            })
            .is_ok()
    }
}

/// Whether `from` is the `peer`: its address and its port, without what else a
/// system may write beside an IPv6 address.
fn is_at(peer: SocketAddr, from: SocketAddr) -> bool {
    (peer.ip(), peer.port()) == (from.ip(), from.port())
}

/// Why no relay was opened to an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotOpened {
    /// There is no way there from the agent.
    NoWay,
    /// The agent got no socket.
    NoSocket(io::ErrorKind),
}

/// One relay's sockets.
pub(super) struct Relaying {
    /// Where the translator sends to.
    inside: UdpSocket,
    /// Connected to `peer`.
    outside: UdpSocket,
    peer: SocketAddr,
    /// What the translator's answer says of it.
    written: Relay,
    /// What `peer` may get before it has answered.
    unanswered: Unanswered,
}

impl Relaying {
    /// Opens a relay to `target`, for the translator to find at `agent`. It
    /// shares `unanswered` with the others to the same address.
    ///
    /// # Errors
    /// [`NotOpened`].
    pub(super) async fn open(
        agent: IpAddr,
        target: &Target,
        unanswered: Unanswered,
    ) -> Result<Self, NotOpened> {
        let no_socket = |error: io::Error| NotOpened::NoSocket(error.kind());
        let peer = target.socket();
        let own = route::from_here(peer.ip()).map_err(|_no_way| NotOpened::NoWay)?;
        // Neither a bind nor a UDP connect waits for anything.
        let outside = UdpSocket::bind((own, 0)).await.map_err(no_socket)?;
        outside
            .connect(peer)
            .await
            .map_err(|_error| NotOpened::NoWay)?;
        let inside = UdpSocket::bind((agent, 0)).await.map_err(no_socket)?;
        let written = Relay {
            priority: target.priority(),
            address: inside.local_addr().map_err(no_socket)?,
        };
        Ok(Self {
            inside,
            outside,
            peer,
            written,
            unanswered,
        })
    }

    /// What the answer for the translator says in the place of the server's
    /// address: this relay's own port, and nothing else.
    pub(super) const fn written(&self) -> Relay {
        self.written
    }

    /// Passes datagrams on, both ways, until it ends.
    pub(super) async fn run(self, translator: Sender, limits: Limits) {
        // One byte more than a datagram may have, so that a longer one shows.
        let room = limits.datagram_bytes.saturating_add(1);
        let (mut out, mut back) = (vec![0_u8; room], vec![0_u8; room]);
        let mut flow = Flow::new(Instant::now(), limits, self.unanswered.clone());
        let silence = sleep_until(flow.ends());
        tokio::pin!(silence);
        while !flow.is_broken() {
            // Every branch is cancel-safe: tokio's `recv_from` loses no
            // datagram, and the timer is kept.
            tokio::select! {
                came = self.inside.recv_from(&mut out) => {
                    let sent = came.map(|(length, from)| {
                        out.get(..length).filter(|_| translator.is(from)).map(|it| (it, from))
                    });
                    match flow.outwards(sent, Instant::now()) {
                        // UDP waits for room in the system's buffer alone, and
                        // the gate's end drops this task. A datagram that can't
                        // be sent is lost.
                        Some(datagram) => if pass_on(|| self.outside.send(datagram)).await.is_err() {
                            dropped(Side::Translator);
                        },
                        None => dropped(Side::Translator),
                    }
                }
                came = self.outside.recv_from(&mut back) => {
                    // What came before the socket was connected may be anyone's.
                    let sent = came.map(|(length, from)| {
                        back.get(..length).filter(|_| is_at(self.peer, from))
                    });
                    match flow.back(sent, Instant::now()) {
                        // As above.
                        Some((datagram, to)) => if self.inside.send_to(datagram, to).await.is_err() {
                            dropped(Side::Server);
                        },
                        None => dropped(Side::Server),
                    }
                }
                () = &mut silence => {
                    if flow.ends() <= Instant::now() {
                        return;
                    }
                    silence.as_mut().reset(flow.ends());
                }
            }
        }
    }
}

/// Sends a datagram by `send`, and once more when that failed with what became
/// of the datagram before. Linux says at the next send that the peer's port was
/// closed for the last one, and then sends nothing, so every second check to a
/// server that isn't up yet would be lost.
async fn pass_on<F>(send: impl Fn() -> F) -> io::Result<usize>
where
    F: Future<Output = io::Result<usize>>,
{
    match send().await {
        Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => send().await,
        said => said,
    }
}

/// What a relay decides about each datagram, apart from its sockets.
struct Flow {
    limits: Limits,
    /// When each side last sent something that was passed on.
    translator_heard: Instant,
    server_heard: Instant,
    /// Where the translator sent from last, and so where the answers go.
    translator: Option<SocketAddr>,
    /// Whether the peer has sent a STUN message.
    answered: bool,
    /// What may still go out before it does.
    unanswered: Unanswered,
    /// Failed reads since the last datagram.
    faults: usize,
}

impl Flow {
    const fn new(now: Instant, limits: Limits, unanswered: Unanswered) -> Self {
        Self {
            limits,
            translator_heard: now,
            server_heard: now,
            translator: None,
            answered: false,
            unanswered,
            faults: 0,
        }
    }

    /// When it ends if nothing more comes. A game needs both sides, and the
    /// library's own checks go both ways all the time.
    fn ends(&self) -> Instant {
        self.translator_heard.min(self.server_heard) + self.limits.silence
    }

    /// Whether its sockets do nothing but fail. A closed port says so once for
    /// each datagram sent there, so an open relay to one ends here.
    const fn is_broken(&self) -> bool {
        self.faults > self.limits.faults
    }

    /// The datagram the translator sent, if it goes out: `None` for a failed
    /// read, a stranger's (`Ok(None)`), one that's too long, and one that a
    /// peer which hasn't answered may not get.
    fn outwards<'a>(
        &mut self,
        came: io::Result<Option<(&'a [u8], SocketAddr)>>,
        now: Instant,
    ) -> Option<&'a [u8]> {
        let (datagram, from) = self.read(came)??;
        if datagram.len() > self.limits.datagram_bytes {
            return None;
        }
        // What isn't STUN uses none of the few up.
        let may_go = self.answered || (is_stun(datagram) && self.unanswered.one_more());
        if !may_go {
            return None;
        }
        self.translator = Some(from);
        self.translator_heard = now;
        Some(datagram)
    }

    /// The datagram the server sent and where it goes, if it's passed on:
    /// `None` for the same as in [`Self::outwards`], and while the translator
    /// hasn't sent anything.
    fn back<'a>(
        &mut self,
        came: io::Result<Option<&'a [u8]>>,
        now: Instant,
    ) -> Option<(&'a [u8], SocketAddr)> {
        let datagram = self.read(came)??;
        if datagram.len() > self.limits.datagram_bytes {
            return None;
        }
        let to = self.translator?;
        self.answered |= is_stun(datagram);
        self.server_heard = now;
        Some((datagram, to))
    }

    /// Counts the faults in a row.
    fn read<T>(&mut self, came: io::Result<T>) -> Option<T> {
        if came.is_ok() {
            self.faults = 0;
        } else {
            self.faults += 1;
        }
        came.ok()
    }
}

/// Whether `datagram` is a STUN message (RFC 8489, 5): two zero bits, the
/// length of what follows its header, and the magic cookie.
fn is_stun(datagram: &[u8]) -> bool {
    match datagram {
        [first, _, high, low, 0x21, 0x12, 0xA4, 0x42, rest @ ..] => {
            let length = usize::from(u16::from_be_bytes([*high, *low]));
            // The transaction's 12 bytes end the header.
            first & 0xC0 == 0 && length % 4 == 0 && rest.len() == length + 12
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;
    use std::net::Ipv4Addr;

    use rstest::rstest;

    use super::*;

    const BOT: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(172, 30, 9, 3)), 47_000);

    fn flow() -> Flow {
        let limits = Limits {
            unanswered: 3,
            faults: 2,
            silence: Duration::from_secs(60),
            ..Limits::default()
        };
        Flow::new(Instant::now(), limits, Unanswered::new(&limits))
    }

    /// A STUN message with `attributes` behind its header.
    fn stun(attributes: &[u8]) -> Vec<u8> {
        let length = u16::try_from(attributes.len()).unwrap().to_be_bytes();
        [
            &[0, 1][..],
            &length,
            &[0x21, 0x12, 0xA4, 0x42],
            &[7; 12],
            attributes,
        ]
        .concat()
    }

    fn goes_out(flow: &mut Flow, datagram: &[u8]) -> bool {
        flow.outwards(Ok(Some((datagram, BOT))), Instant::now())
            .is_some()
    }

    fn comes_back(flow: &mut Flow, datagram: &[u8]) -> Option<SocketAddr> {
        flow.back(Ok(Some(datagram)), Instant::now())
            .map(|(_, to)| to)
    }

    fn fault() -> io::Error {
        io::Error::from(io::ErrorKind::ConnectionReset)
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_peer_gets_a_bounded_number_of_checks() {
        let mut flow = flow();

        let out: Vec<_> = (0..5).map(|_| goes_out(&mut flow, &stun(&[]))).collect();

        assert_eq!(out, [true, true, true, false, false]);
    }

    /// Any STUN message does, a reply too: a server may be one that sends no
    /// check of its own. What isn't STUN doesn't use the few up either.
    #[rstest]
    #[case::a_check(0x0001)]
    #[case::a_reply(0x0101)]
    #[tokio::test(start_paused = true)]
    async fn only_stun_from_the_peer_opens_the_way_for_the_game(#[case] kind: u16) {
        let mut from_the_peer = stun(&[]);
        from_the_peer[..2].copy_from_slice(&kind.to_be_bytes());
        let mut flow = flow();
        assert!(!goes_out(&mut flow, b"game"));
        assert!(goes_out(&mut flow, &stun(&[])));
        assert_eq!(comes_back(&mut flow, b"no STUN"), Some(BOT));
        assert!(!goes_out(&mut flow, b"game"), "the peer sent no STUN yet");

        assert_eq!(comes_back(&mut flow, &from_the_peer), Some(BOT));

        assert!((0..9).all(|_| goes_out(&mut flow, b"game")));
    }

    /// The answers go where the translator sent from last.
    #[tokio::test(start_paused = true)]
    async fn nothing_goes_back_before_the_translator_sent_something() {
        let mut flow = flow();

        assert_eq!(comes_back(&mut flow, &stun(&[])), None);
        assert!(!goes_out(&mut flow, b"game"), "and it opens nothing");
        assert!(goes_out(&mut flow, &stun(&[])));
        assert_eq!(comes_back(&mut flow, &stun(&[])), Some(BOT));
    }

    #[tokio::test(start_paused = true)]
    async fn a_stranger_a_fault_and_a_long_datagram_go_nowhere() {
        let mut flow = flow();
        let long = vec![0; Limits::default().datagram_bytes + 1];
        assert!(goes_out(&mut flow, &stun(&[])));
        assert!(comes_back(&mut flow, &stun(&[])).is_some());

        assert_eq!(flow.outwards(Ok(None), Instant::now()), None);
        assert_eq!(flow.outwards(Err(fault()), Instant::now()), None);
        assert!(!goes_out(&mut flow, &long));
        assert_eq!(flow.back(Ok(None), Instant::now()), None);
        assert_eq!(flow.back(Err(fault()), Instant::now()), None);
        assert_eq!(comes_back(&mut flow, &long), None);
    }

    /// Both sides send all the time in a game, so one that fell silent is
    /// gone, however much the other still sends.
    #[rstest]
    #[case::the_server_is_silent(true)]
    #[case::the_translator_is_silent(false)]
    #[tokio::test(start_paused = true)]
    async fn it_ends_when_either_side_is_silent(#[case] translator_sends: bool) {
        let mut flow = flow();
        assert!(goes_out(&mut flow, &stun(&[])));
        assert!(comes_back(&mut flow, &stun(&[])).is_some());
        let since = Instant::now();

        tokio::time::advance(Duration::from_secs(40)).await;
        if translator_sends {
            assert!(goes_out(&mut flow, b"game"));
        } else {
            assert!(comes_back(&mut flow, b"game").is_some());
        }

        assert_eq!(flow.ends(), since + Duration::from_secs(60));
    }

    /// What isn't passed on keeps nothing open.
    #[tokio::test(start_paused = true)]
    async fn a_strangers_datagrams_keep_no_relay_open() {
        let mut flow = flow();
        let ends = flow.ends();

        tokio::time::advance(Duration::from_secs(40)).await;
        assert_eq!(flow.outwards(Ok(None), Instant::now()), None);
        assert_eq!(flow.back(Ok(None), Instant::now()), None);

        assert_eq!(flow.ends(), ends);
    }

    /// What a send says of the datagram before costs the next one nothing, and
    /// what it says of its own is an end of it.
    #[rstest]
    #[case::the_ones_before(&[Err(io::ErrorKind::ConnectionRefused), Ok(20)], true, 2)]
    #[case::twice(&[Err(io::ErrorKind::ConnectionRefused); 2], false, 2)]
    #[case::its_own(&[Err(io::ErrorKind::NetworkUnreachable)], false, 1)]
    #[case::none(&[Ok(20)], true, 1)]
    #[tokio::test]
    async fn a_send_is_tried_again_only_for_the_datagram_befores_fault(
        #[case] said: &[Result<usize, io::ErrorKind>],
        #[case] goes_out: bool,
        #[case] sends: usize,
    ) {
        let count = core::cell::Cell::new(0);

        let sent = pass_on(|| {
            let said = said[count.get()];
            count.set(count.get() + 1);
            core::future::ready(said.map_err(io::Error::from))
        })
        .await;

        assert_eq!((sent.is_ok(), count.get()), (goes_out, sends));
    }

    #[tokio::test(start_paused = true)]
    async fn sockets_that_only_fail_end_it() {
        let mut flow = flow();
        for _ in 0..2 {
            assert_eq!(flow.back(Err(fault()), Instant::now()), None);
        }
        assert!(!flow.is_broken());
        // One datagram, a stranger's even, shows that they work.
        assert_eq!(flow.outwards(Ok(None), Instant::now()), None);
        for _ in 0..2 {
            assert_eq!(flow.outwards(Err(fault()), Instant::now()), None);
        }
        assert!(!flow.is_broken());

        assert_eq!(flow.back(Err(fault()), Instant::now()), None);

        assert!(flow.is_broken());
    }

    #[rstest]
    #[case::a_check(stun(&[]), true)]
    #[case::with_attributes(stun(&[0, 6, 0, 0]), true)]
    #[case::cut(stun(&[0, 6, 0, 0])[..22].to_vec(), false)]
    #[case::longer_than_it_says([stun(&[]), vec![0; 4]].concat(), false)]
    #[case::not_padded(stun(&[1, 2, 3]), false)]
    #[case::another_cookie([&[0, 1, 0, 0, 1, 2, 3, 4][..], &[7; 12]].concat(), false)]
    #[case::dtls([&[22, 254, 253, 0, 0x21, 0x12, 0xA4, 0x42][..], &[0; 12]].concat(), false)]
    #[case::the_two_first_bits([&[0x40, 1, 0, 0, 0x21, 0x12, 0xA4, 0x42][..], &[7; 12]].concat(), false)]
    #[case::empty(Vec::new(), false)]
    fn a_stun_message_is_known_by_its_header(#[case] datagram: Vec<u8>, #[case] expected: bool) {
        assert_eq!(is_stun(&datagram), expected);
    }

    #[rstest]
    #[case::itself("[2001:db8::1]:19133", true)]
    #[case::with_a_scope("[2001:db8::1%4]:19133", true)]
    #[case::another_port("[2001:db8::1]:19134", false)]
    #[case::another_address("[2001:db8::2]:19133", false)]
    fn a_peer_is_its_address_and_its_port(#[case] from: &str, #[case] expected: bool) {
        let peer = "[2001:db8::1]:19133".parse().unwrap();

        assert_eq!(is_at(peer, from.parse().unwrap()), expected);
    }

    #[rstest]
    #[case::its_port("172.30.9.3:47000", true)]
    #[case::its_other_port("172.30.9.3:47001", true)]
    #[case::in_ipv6s_form("[::ffff:172.30.9.3]:47000", true)]
    #[case::a_port_it_didnt_name("172.30.9.3:47002", false)]
    #[case::another_address("172.30.9.4:47000", false)]
    fn the_translator_is_its_address_and_a_port_it_named(
        #[case] from: &str,
        #[case] expected: bool,
    ) {
        let translator = Sender {
            address: BOT.ip(),
            ports: vec![47_000, 47_001].into(),
        };

        assert_eq!(translator.is(from.parse().unwrap()), expected);
    }
}
