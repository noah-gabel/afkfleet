//! A whole gate over loopback, between a translator and a server of the test's
//! own: what goes through it, what doesn't, and how it ends.
//!
//! Nothing here can leave the PC: the policy lists loopback alone and allows
//! no public address. Every wait is bounded.

use core::time::Duration;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use fleet_core::net::{PrivateTargets, TargetPolicy};
use fleet_core::value::ServerAddress;
use rstest::rstest;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

use super::error::{GateEnd, OpenError, Refusal, TranslatorFault};
use super::limits::Limits;
use super::request::RequestError;
use super::samples::{ANSWER, OFFER};
use super::servers::{
    Authority, Greeting, Heard, Names, Said, Server, loopback, on_one_port, patient, reply,
    with_headers,
};
use super::{Gate, GateSettings, Gates, Roots};

/// The server's name in most tests. It leads where a test's [`Names`] say.
const NAME: &str = "mc.example.com";

/// The most anything here may take: far more than it does, and less than the
/// limits of a [`patient`] gate, so that a hang shows as one.
const BOUND: Duration = Duration::from_secs(60);

const QUESTION: &str = "GET /v1/join?version=1.26.50&protocol=1001&id=42 HTTP/1.1\r\nHost: gate\r\nUser-Agent: libhttpclient/1.0.0.0\r\n\r\n";

/// A test's own request to its server. That takes one connection after the
/// other, so once it has answered this one it's done with all the gate's.
const LAST: &str = "GET /last HTTP/1.1\r\n\r\n";

/// The year a certificate ends that holds.
const VALID: i32 = 4000;

/// And of one that doesn't.
const EXPIRED: i32 = 2021;

fn targets() -> TargetPolicy {
    TargetPolicy::Checked {
        private: PrivateTargets::try_new(vec!["127.0.0.0/8".parse().unwrap()]).unwrap(),
        public: false,
    }
}

/// A test's gates, and what its names lead to.
struct World {
    gates: Gates<Arc<Names>>,
    names: Arc<Names>,
    stop: CancellationToken,
}

impl World {
    /// Gates that trust `authority` alone, for names that lead to `answers`
    /// in turn.
    fn new(settings: &GateSettings, answers: &[&[IpAddr]]) -> Self {
        let names = Arc::new(Names::new(answers));
        Self {
            gates: Gates::try_new(settings, targets(), Arc::clone(&names)).unwrap(),
            names,
            stop: CancellationToken::new(),
        }
    }

    async fn open(&self, host: &str, port: u16) -> Gate {
        let server: ServerAddress = format!("{host}:{port}").parse().unwrap();
        self.gates
            .open(&server, loopback(1), &self.stop)
            .await
            .unwrap()
    }
}

fn settings(authority: &Authority) -> GateSettings {
    GateSettings {
        require_https: false,
        roots: Roots::Only(vec![authority.root.clone()]),
        limits: patient(),
    }
}

/// Sends `request` to the gate and reads until it closes. A connection that's
/// reset gives what came before.
async fn ask(gate: SocketAddr, request: &[u8]) -> String {
    say(TcpStream::connect(gate).await.unwrap(), request).await
}

/// [`ask`] over a connection that's there.
async fn say(mut stream: TcpStream, request: &[u8]) -> String {
    timeout(BOUND, async {
        let _refused = stream.write_all(request).await;
        let mut reply = Vec::new();
        let mut chunk = [0; 4096];
        while let Ok(read @ 1..) = stream.read(&mut chunk).await {
            reply.extend_from_slice(&chunk[..read]);
        }
        String::from_utf8(reply).unwrap()
    })
    .await
    .unwrap()
}

async fn ended(gate: &mut Gate) -> GateEnd {
    timeout(BOUND, gate.ended()).await.unwrap()
}

/// The translator's offer, which names `port` as its own.
fn offer(port: u16) -> Vec<u8> {
    let body = OFFER.replace("47000", &port.to_string());
    let length = body.len();
    format!(
        "POST /v1/join/42 HTTP/1.1\r\nHost: gate\r\nContent-Type: application/sdp\r\nContent-Length: {length}\r\n\r\n{body}"
    )
    .into_bytes()
}

/// The server's answer, which names `at` alone.
fn answer(at: SocketAddr) -> String {
    ANSWER
        .replace("8.8.8.8 19133", &format!("{} {}", at.ip(), at.port()))
        .replace("8.8.4.4 40000", "8.8.4.4 0")
}

/// A server that says yes to the question and `answer` to the offer.
fn joins(answer: String) -> impl Fn(&Heard) -> Said + Send + Sync + 'static {
    move |heard| {
        if heard.head.starts_with("GET ") {
            reply("200 OK", "")
        } else {
            reply("200 OK", &answer)
        }
    }
}

fn at(last: u8) -> SocketAddr {
    SocketAddr::new(loopback(last), 0)
}

/// The addresses in an answer the gate wrote.
fn relays_of(reply: &str) -> Vec<SocketAddr> {
    reply
        .lines()
        .filter_map(|line| line.strip_prefix("a=candidate:"))
        .map(|line| {
            let words: Vec<_> = line.split(' ').collect();
            SocketAddr::new(words[4].parse().unwrap(), words[5].parse().unwrap())
        })
        .collect()
}

/// The one address in an answer the gate wrote.
fn relay_of(reply: &str) -> SocketAddr {
    let relays = relays_of(reply);
    let [relay] = relays[..] else {
        panic!("not one address: {relays:?}");
    };
    relay
}

// ---- The exchange ----

#[tokio::test]
async fn a_question_and_an_offer_reach_an_https_server() {
    let authority = Authority::new();
    let peer = UdpSocket::bind(at(1)).await.unwrap();
    let server = Server::start(
        at(1),
        authority.tls(&[NAME], VALID),
        joins(answer(peer.local_addr().unwrap())),
    );
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, server.address.port()).await;

    let yes = ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(47_000)).await;

    assert_eq!(
        yes,
        "HTTP/1.1 200 OK\r\nafkfleet-scheme: https\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    );
    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    assert_eq!(relay_of(&answered).ip(), loopback(1));
    let heard = server.heard();
    assert!(heard.iter().all(|it| it.tls));
    let [question, offer] = &heard[..] else {
        panic!("{} requests", heard.len());
    };
    let port = server.address.port();
    assert_head(
        &question.head,
        &[
            "GET /v1/join?version=1.26.50&protocol=1001&id=42 HTTP/1.1",
            "accept: application/json",
            "user-agent: libhttpclient/1.0.0.0",
            &format!("host: {NAME}:{port}"),
        ],
    );
    assert_head(
        &offer.head,
        &[
            "POST /v1/join/42 HTTP/1.1",
            "content-type: application/sdp",
            "accept: application/sdp",
            &format!("host: {NAME}:{port}"),
            &format!("content-length: {}", offer.body.len()),
        ],
    );
    assert!(offer.body.contains("a=identity:LOGINTOKEN\r\n"));
    assert!(!offer.body.contains("172.30.9.3"));
}

/// `head` is these lines and no other, whatever their order behind the first.
#[track_caller]
fn assert_head(head: &str, lines: &[&str]) {
    let mut said: Vec<_> = head.trim_end().split("\r\n").collect();
    let mut expected = lines.to_vec();
    assert_eq!(said.first(), expected.first());
    said.sort_unstable();
    expected.sort_unstable();
    assert_eq!(said, expected);
}

/// The server learns its own address from `Host`, over plain HTTP. The last
/// two do speak some TLS, which rustls doesn't tell from none: a warning is
/// nothing to it, and a hello that breaks off is a closed connection.
#[rstest]
#[case::that_closes(Greeting::Says(b""))]
#[case::that_warns_in_tls_and_closes(Greeting::Says(&[0x15, 3, 3, 0, 2, 1, 0]))]
#[case::that_breaks_off_its_hello(Greeting::Says(&[0x16, 3, 3, 0, 4, 2, 0, 0, 50]))]
#[case::that_answers_in_http(Greeting::Says(b"HTTP/1.1 400 Bad Request\r\n\r\n"))]
#[case::that_resets(Greeting::Resets)]
#[tokio::test]
async fn a_server_without_tls_is_asked_over_plain_http(#[case] greeting: Greeting) {
    let authority = Authority::new();
    let peer = UdpSocket::bind(at(1)).await.unwrap();
    let server = Server::start(at(1), greeting, joins(answer(peer.local_addr().unwrap())));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, server.address.port()).await;

    let yes = ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(47_000)).await;

    assert!(yes.contains("\r\nafkfleet-scheme: http\r\n"), "{yes}");
    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    let heard = server.heard();
    assert_eq!(heard.len(), 2);
    let host = format!("host: {}\r\n", server.address);
    assert!(heard.iter().all(|it| !it.tls && it.head.contains(&host)));
}

/// Each address of a name is taken for itself: plain HTTP is for one that
/// showed no TLS, and never for another that speaks it. Here one closes on
/// everybody, and one speaks both on the same port.
#[rstest]
#[case::in_the_same_order(false, false)]
#[case::in_turned_order(true, false)]
#[case::with_https_required(false, true)]
#[tokio::test]
async fn an_address_that_speaks_tls_is_never_asked_in_plain_http(
    #[case] turned: bool,
    #[case] require_https: bool,
) {
    let authority = Authority::new();
    let peer = UdpSocket::bind(at(1)).await.unwrap();
    let [closes, speaks] = on_one_port([loopback(2), loopback(1)]);
    let closes = Server::listening(closes, Greeting::Says(b""), |_| Said::Whole(Vec::new()));
    let port = closes.address.port();
    let speaks = Server::listening(
        speaks,
        authority.tls(&[NAME], VALID),
        joins(answer(peer.local_addr().unwrap())),
    );
    let settings = GateSettings {
        require_https,
        ..settings(&authority)
    };
    let order: &[IpAddr] = &[loopback(2), loopback(1)];
    let third: &[IpAddr] = if turned {
        &[loopback(1), loopback(2)]
    } else {
        order
    };
    let world = World::new(&settings, &[order, order, third, order]);
    let gate = world.open(NAME, port).await;

    let yes = ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(47_000)).await;

    assert!(yes.contains("\r\nafkfleet-scheme: https\r\n"), "{yes}");
    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    let heard: Vec<_> = speaks.heard().iter().map(|it| it.tls).collect();
    assert_eq!(heard, [true, true]);
}

/// The same where the one that speaks TLS has a certificate that doesn't
/// hold: it's never asked in plain HTTP because another showed no TLS, and
/// it's the end, whatever another address behind it would say.
#[tokio::test]
async fn a_bad_certificate_beside_an_address_without_tls_ends_the_gate() {
    let authority = Authority::new();
    let [closes, anothers, willing] = on_one_port([loopback(2), loopback(1), loopback(3)]);
    let closes = Server::listening(closes, Greeting::Says(b""), |_| Said::Whole(Vec::new()));
    let port = closes.address.port();
    let anothers = Server::listening(anothers, Authority::new().tls(&[NAME], VALID), |_| {
        reply("200 OK", "")
    });
    let willing = Server::listening(willing, Greeting::Says(b""), |_| reply("200 OK", ""));
    let world = World::new(
        &settings(&authority),
        &[&[loopback(2), loopback(1), loopback(3)]],
    );
    let mut gate = world.open(NAME, port).await;

    ask(gate.address(), QUESTION.as_bytes()).await;

    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Refused(Refusal::Certificate)
    );
    assert_eq!(anothers.heard(), []);
    assert_eq!(willing.connections(), 0);
}

/// The offer carries the login. It follows an HTTPS question over HTTPS alone,
/// even when the server speaks no TLS any more.
#[tokio::test]
async fn an_offer_never_goes_plain_after_an_https_question() {
    let authority = Authority::new();
    let [tls, plain] = on_one_port([loopback(1), loopback(2)]);
    let tls = Server::listening(tls, authority.tls(&[NAME], VALID), |_| reply("200 OK", ""));
    let port = tls.address.port();
    let plain = Server::listening(plain, Greeting::Says(b""), |_| reply("200 OK", ""));
    // Open, question, offer: each looks the name up.
    let world = World::new(
        &settings(&authority),
        &[&[loopback(1)], &[loopback(1)], &[loopback(2)]],
    );
    let mut gate = world.open(NAME, port).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    ask(gate.address(), &offer(47_000)).await;

    assert_eq!(ended(&mut gate).await, GateEnd::Refused(Refusal::NoReply));
    assert_eq!(plain.connections(), 1, "it was dialled over HTTPS");
    assert_eq!(plain.heard(), [], "it heard no request");
}

/// A certificate that doesn't hold, a fatal TLS alert and silence are the end:
/// that server isn't asked in plain HTTP.
#[rstest]
#[case::anothers_ca(|_: &Authority| Authority::new().tls(&[NAME], VALID), Refusal::Certificate)]
#[case::another_name(|it: &Authority| it.tls(&["other.example.com"], VALID), Refusal::Certificate)]
#[case::expired(|it: &Authority| it.tls(&[NAME], EXPIRED), Refusal::Certificate)]
#[case::a_tls_alert(|_: &Authority| Greeting::Says(&[0x15, 3, 3, 0, 2, 2, 40]), Refusal::Tls)]
#[case::silence(|_: &Authority| Greeting::Stalls, Refusal::TimedOut)]
#[tokio::test]
async fn plain_http_follows_no_failure_of_tls(
    #[case] greeting: impl Fn(&Authority) -> Greeting,
    #[case] expected: Refusal,
) {
    let authority = Authority::new();
    let server = Server::start(at(1), greeting(&authority), |_| reply("200 OK", ""));
    let mut settings = settings(&authority);
    if expected == Refusal::TimedOut {
        settings.limits.connect = Duration::from_millis(500);
    }
    let world = World::new(&settings, &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;

    assert_eq!(ended(&mut gate).await, GateEnd::Refused(expected));
    ask(server.address, LAST.as_bytes()).await;
    let heard: Vec<_> = server.heard().into_iter().map(|it| it.head).collect();
    assert_eq!(heard, [LAST]);
    assert_eq!(server.connections(), 2, "the gate's one, and this one");
}

/// That the server speaks no TLS is the reason, also when another address of
/// its isn't there at all.
#[rstest]
#[case::at_its_one_address(&[loopback(1)])]
#[case::beside_a_dead_one(&[loopback(1), loopback(8)])]
#[tokio::test]
async fn plain_http_is_refused_when_https_is_required(#[case] addresses: &[IpAddr]) {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("200 OK", ""));
    let settings = GateSettings {
        require_https: true,
        ..settings(&authority)
    };
    let world = World::new(&settings, &[addresses]);
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;

    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Refused(Refusal::HttpsRequired)
    );
    assert_eq!(server.heard(), []);
}

/// The first reply that isn't a yes ends the gate: no login follows it.
#[rstest]
#[case::not_bedrock("404 Not Found", Refusal::NotBedrock)]
#[case::wants_tls("426 Upgrade Required", Refusal::TlsRequired)]
#[case::full("503 Service Unavailable", Refusal::Status(503))]
#[case::odd("199 What", Refusal::NoReply)]
#[tokio::test]
async fn a_question_the_server_refuses_ends_the_gate(
    #[case] status: &'static str,
    #[case] expected: Refusal,
) {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), move |_| reply(status, ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;

    assert_eq!(ended(&mut gate).await, GateEnd::Refused(expected));
    assert_eq!(server.heard().len(), 1);
}

/// The gate is over for whoever is connected already, too: an offer behind a
/// refused question gets no reply at all.
#[tokio::test]
async fn nobody_is_served_after_a_refused_question() {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("404 Not Found", ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, server.address.port()).await;
    let asks = TcpStream::connect(gate.address()).await.unwrap();
    let offers = TcpStream::connect(gate.address()).await.unwrap();

    let refused = say(asks, QUESTION.as_bytes()).await;
    let silence = say(offers, &offer(47_000)).await;

    assert!(refused.starts_with("HTTP/1.1 404 "), "{refused}");
    assert_eq!(silence, "");
    assert_eq!(server.heard().len(), 1);
}

/// A redirect may point anywhere, and it's never followed: neither the
/// question's nor the offer's.
#[rstest]
#[case::the_questions(false)]
#[case::the_offers(true)]
#[tokio::test]
async fn a_redirect_is_a_refusal_and_its_target_is_never_dialled(#[case] says_yes: bool) {
    let authority = Authority::new();
    let elsewhere = Server::start(at(2), Greeting::Says(b""), |_| reply("200 OK", ""));
    let location = format!("Location: http://{}/v1/join\r\n", elsewhere.address);
    let server = Server::start(at(1), Greeting::Says(b""), move |heard| {
        if says_yes && heard.head.starts_with("GET ") {
            reply("200 OK", "")
        } else {
            with_headers("307 Temporary Redirect", &location, "")
        }
    });
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    if says_yes {
        ask(gate.address(), &offer(47_000)).await;
    }

    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Refused(Refusal::Redirected)
    );
    assert_eq!(elsewhere.connections(), 0);
}

/// What a server may answer to the offer, and what the gate makes of it.
fn answers_with(said: impl Fn() -> Said + Send + Sync + 'static) -> Server {
    Server::start(at(1), Greeting::Says(b""), move |heard| {
        if heard.head.starts_with("GET ") {
            reply("200 OK", "")
        } else {
            said()
        }
    })
}

/// How a gate ends whose server answers the offer with `said`.
async fn end_after(settings: &GateSettings, server: &Server) -> GateEnd {
    let world = World::new(settings, &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;
    ask(gate.address(), QUESTION.as_bytes()).await;
    ask(gate.address(), &offer(47_000)).await;
    ended(&mut gate).await
}

#[tokio::test]
async fn an_announced_length_over_the_limit_is_refused_before_a_byte_is_read() {
    let authority = Authority::new();
    let settings = settings(&authority);
    let max = settings.limits.answer_bytes;
    // It announces too much and then sends nothing: a gate that read on would
    // time out.
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", max + 1);
    let server = answers_with(move || Said::Stalling(head.clone().into_bytes()));

    let end = end_after(&settings, &server).await;

    assert_eq!(end, GateEnd::Refused(Refusal::TooLarge { max }));
}

#[tokio::test]
async fn a_body_without_a_length_is_cut_at_the_limit() {
    let authority = Authority::new();
    let settings = settings(&authority);
    let max = settings.limits.answer_bytes;
    let server = answers_with(move || {
        let mut said = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
        for _ in 0..=max / 4096 {
            said.extend_from_slice(b"1000\r\n");
            said.extend_from_slice(&[b'a'; 4096]);
            said.extend_from_slice(b"\r\n");
        }
        // No end: a gate that waited for one would time out.
        Said::Stalling(said)
    });

    let end = end_after(&settings, &server).await;

    assert_eq!(end, GateEnd::Refused(Refusal::TooLarge { max }));
}

/// Whatever another crate's features switch on: the gate asked for nothing
/// compressed and unpacks nothing.
#[tokio::test]
async fn a_compressed_answer_isnt_unpacked() {
    let authority = Authority::new();
    let server = answers_with(|| with_headers("200 OK", "Content-Encoding: gzip\r\n", ANSWER));

    let end = end_after(&settings(&authority), &server).await;

    // It was read as it came. Unpacked, it would have been no reply at all.
    assert!(
        matches!(end, GateEnd::Refused(Refusal::NoAddressLeft(_))),
        "{end:?}"
    );
    assert!(
        server
            .heard()
            .iter()
            .all(|it| !it.head.contains("accept-encoding"))
    );
}

#[tokio::test]
async fn a_server_that_answers_too_slowly_ends_the_gate_in_time() {
    let authority = Authority::new();
    let mut settings = settings(&authority);
    settings.limits.exchange = Duration::from_millis(1_500);
    let server = answers_with(|| {
        Said::Stalling(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nv=0\r\n".to_vec())
    });
    let world = World::new(&settings, &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    // Both requests wait at the gate's port before it takes the first, so all
    // it can wait for is the server, however slow this machine is.
    let _translator = [QUESTION.as_bytes().to_vec(), offer(47_000)].map(|request| {
        let mut stream = std::net::TcpStream::connect(gate.address()).unwrap();
        std::io::Write::write_all(&mut stream, &request).unwrap();
        stream
    });

    assert_eq!(ended(&mut gate).await, GateEnd::Refused(Refusal::TimedOut));
}

/// The head of a reply is hyper's to bound. A server that never ends it is
/// refused all the same, and it's the gate that breaks off.
#[tokio::test]
async fn a_reply_whose_head_never_ends_is_refused() {
    let authority = Authority::new();
    let server = answers_with(|| {
        let mut head = b"HTTP/1.1 200 OK\r\nX-Long: ".to_vec();
        head.resize(1024 * 1024, b'a');
        Said::Stalling(head)
    });

    let end = end_after(&settings(&authority), &server).await;

    assert_eq!(end, GateEnd::Refused(Refusal::NoReply));
    ask(server.address, LAST.as_bytes()).await;
    assert!(!server.waited_in_vain());
}

/// The four addresses that a hostile answer once planted (spike S7), and the
/// one that the server really has.
#[tokio::test]
async fn of_a_planted_answer_only_the_servers_own_address_gets_a_relay() {
    let authority = Authority::new();
    let peer = UdpSocket::bind(at(1)).await.unwrap();
    let own = peer.local_addr().unwrap();
    let planted = "a=candidate:5 1 UDP 9999 169.254.169.254 80 typ host\r\n\
                   a=candidate:6 1 UDP 9998 10.0.0.7 22 typ host\r\n\
                   a=candidate:7 1 UDP 9997 paper 25565 typ host\r\n\
                   a=candidate:8 1 UDP 9996 8.8.8.8 443 typ host\r\n";
    let answer = answer(own).replace(
        "a=end-of-candidates\r\n",
        &format!("{planted}a=end-of-candidates\r\n"),
    );
    let server = Server::start(at(1), Greeting::Says(b""), joins(answer));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(47_000)).await;

    let relay = relay_of(&answered);
    assert_eq!(relay.ip(), loopback(1));
    assert_ne!(relay, own);
}

#[tokio::test]
async fn an_offer_the_server_refuses_ends_the_gate_with_its_status() {
    let authority = Authority::new();
    let server = answers_with(|| reply("503 Service Unavailable", "the server is full"));

    let end = end_after(&settings(&authority), &server).await;

    assert_eq!(end, GateEnd::Refused(Refusal::Status(503)));
}

/// A rejection may come as a yes with a text of its own.
#[tokio::test]
async fn a_yes_without_an_answer_is_refused() {
    let authority = Authority::new();
    let server = answers_with(|| reply("200 OK", "the server is full"));

    let end = end_after(&settings(&authority), &server).await;

    assert!(
        matches!(end, GateEnd::Refused(Refusal::NotAnAnswer(_))),
        "{end:?}"
    );
}

#[tokio::test]
async fn an_answer_with_nothing_left_says_what_it_named() {
    let authority = Authority::new();
    let server = answers_with(|| reply("200 OK", ANSWER));

    let end = end_after(&settings(&authority), &server).await;

    assert_eq!(
        end.to_string(),
        "the server's answer names no address the bot may use: 2 public"
    );
}

// ---- Names ----

/// The name leads to an allowed address when the gate opens, and to a
/// forbidden one when it dials.
#[tokio::test]
async fn a_name_that_turns_after_the_check_is_never_dialled() {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("200 OK", ""));
    let forbidden = "169.254.169.254".parse().unwrap();
    let world = World::new(&settings(&authority), &[&[loopback(1)], &[forbidden]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;

    let end = ended(&mut gate).await;
    assert!(
        matches!(
            end,
            GateEnd::Refused(Refusal::NotDialled(OpenError::Blocked { address, .. }))
                if address == forbidden
        ),
        "{end:?}"
    );
    assert_eq!(server.connections(), 0);
}

/// Between the question and the offer too: the login goes nowhere.
#[tokio::test]
async fn a_name_that_turns_before_the_offer_gets_no_login() {
    let authority = Authority::new();
    let server = Server::start(at(1), authority.tls(&[NAME], VALID), |_| {
        reply("200 OK", "")
    });
    let forbidden = "10.0.0.7".parse().unwrap();
    let world = World::new(
        &settings(&authority),
        &[&[loopback(1)], &[loopback(1)], &[forbidden]],
    );
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    ask(gate.address(), &offer(47_000)).await;

    let end = ended(&mut gate).await;
    assert!(
        matches!(end, GateEnd::Refused(Refusal::NotDialled(_))),
        "{end:?}"
    );
    assert_eq!(server.heard().len(), 1);
}

/// Over plain HTTP the offer goes to the address that said yes, wherever the
/// name leads by then.
#[tokio::test]
async fn a_plain_offer_goes_to_the_address_that_said_yes() {
    let authority = Authority::new();
    let peer = UdpSocket::bind(at(1)).await.unwrap();
    let answer = answer(peer.local_addr().unwrap());
    let [server, other] = on_one_port([loopback(1), loopback(2)]);
    let server = Server::listening(server, Greeting::Says(b""), joins(answer));
    let port = server.address.port();
    let other = Server::listening(other, Greeting::Says(b""), |_| reply("200 OK", ""));
    // Open, the question, and any lookup after that.
    let here: &[IpAddr] = &[loopback(1)];
    let world = World::new(&settings(&authority), &[here, here, &[loopback(2)]]);
    let gate = world.open(NAME, port).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(47_000)).await;

    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    assert_eq!(server.heard().len(), 2);
    assert_eq!(other.connections(), 0);
}

#[tokio::test]
async fn a_server_that_may_not_be_dialled_opens_no_gate() {
    let authority = Authority::new();
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    for host in ["8.8.8.8", "169.254.169.254", "192.168.1.7"] {
        let server: ServerAddress = format!("{host}:19132").parse().unwrap();

        let refused = world
            .gates
            .open(&server, loopback(1), &world.stop)
            .await
            .map(|_gate| ());

        assert!(
            matches!(refused, Err(OpenError::Blocked { .. })),
            "{host}: {refused:?}"
        );
    }
    assert_eq!(world.names.asked(), 0, "an address is never looked up");
}

/// An address is no name: nobody is asked about it, and it's judged all the
/// same. With TLS its certificate names it.
#[rstest]
#[case::with_tls(true)]
#[case::without(false)]
#[tokio::test]
async fn a_server_given_by_its_address_is_reached_without_a_lookup(#[case] tls: bool) {
    let authority = Authority::new();
    let greeting = if tls {
        authority.tls(&["127.0.0.1"], VALID)
    } else {
        Greeting::Says(b"")
    };
    let peer = UdpSocket::bind(at(1)).await.unwrap();
    let server = Server::start(at(1), greeting, joins(answer(peer.local_addr().unwrap())));
    let world = World::new(&settings(&authority), &[&[loopback(2)]]);
    let gate = world.open("127.0.0.1", server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(47_000)).await;

    assert!(answered.starts_with("HTTP/1.1 200 OK\r\n"), "{answered}");
    assert_eq!(world.names.asked(), 0);
    assert!(server.heard().iter().all(|it| it.tls == tls));
}

/// This machine's own address on the way to another network. Finding it sends
/// nothing.
fn own_address() -> IpAddr {
    super::route::own_address_towards("192.0.2.1".parse().unwrap()).unwrap()
}

/// Gates that may dial any private address, and public ones: only what leads
/// back to this machine is refused, which is all that's ever named here.
fn anywhere(authority: &Authority) -> Gates<Arc<Names>> {
    let private = [
        "10.0.0.0/8",
        "172.16.0.0/12",
        "192.168.0.0/16",
        "100.64.0.0/10",
        "127.0.0.0/8",
    ];
    let targets = TargetPolicy::Checked {
        private: PrivateTargets::try_new(private.map(|it| it.parse().unwrap()).to_vec()).unwrap(),
        public: true,
    };
    let names = Arc::new(Names::new(&[&[loopback(1)]]));
    Gates::try_new(&settings(authority), targets, names).unwrap()
}

/// Every address of the agent's machine is its own, also one that isn't on the
/// network it shares with the translator.
#[tokio::test]
async fn a_server_on_the_agents_own_machine_opens_no_gate() {
    let gates = anywhere(&Authority::new());
    let server: ServerAddress = format!("{}:19132", own_address()).parse().unwrap();

    let refused = gates
        .open(&server, loopback(1), &CancellationToken::new())
        .await
        .map(|_gate| ());

    assert_eq!(refused, Err(OpenError::ours(own_address())));
}

/// The same for an address that an answer names. It's counted and named like
/// the agent's address towards the translator.
#[tokio::test]
async fn an_answer_that_names_the_agents_own_machine_opens_no_relay() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let rendered = recorder.handle();
    let _recorder = metrics::set_default_local_recorder(&recorder);
    let authority = Authority::new();
    let named = answer(SocketAddr::new(own_address(), 19_133));
    let server = Server::start(at(1), Greeting::Says(b""), joins(named));
    let address: ServerAddress = format!("{NAME}:{}", server.address.port()).parse().unwrap();
    let mut gate = anywhere(&authority)
        .open(&address, loopback(1), &CancellationToken::new())
        .await
        .unwrap();

    ask(gate.address(), QUESTION.as_bytes()).await;
    ask(gate.address(), &offer(47_000)).await;

    assert_eq!(
        ended(&mut gate).await.to_string(),
        "the server's answer names no address the bot may use: 1 of the agent's or the translator's, \
         1 not usable for the game"
    );
    let rendered = rendered.render();
    assert!(
        rendered.contains("\nafkfleet_gate_refused_addresses_total 1\n"),
        "{rendered}"
    );
}

/// An address no socket gets a way to: Windows knows none to the unspecified
/// one, and Linux none to everyone at once unless it's asked for that.
#[tokio::test]
async fn a_translator_the_agent_cant_reach_opens_no_gate() {
    let authority = Authority::new();
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let server: ServerAddress = NAME.parse().unwrap();
    let nowhere = if cfg!(windows) {
        "0.0.0.0"
    } else {
        "255.255.255.255"
    };

    let refused = world
        .gates
        .open(&server, nowhere.parse().unwrap(), &world.stop)
        .await
        .map(|_gate| ());

    assert!(
        matches!(refused, Err(OpenError::NoTranslator(_))),
        "{refused:?}"
    );
    assert_eq!(world.names.asked(), 0);
}

#[test]
fn a_policy_that_checks_nothing_has_no_gates() {
    let made = Gates::try_new(
        &GateSettings::new(false),
        TargetPolicy::Unchecked,
        Arc::new(Names::new(&[])),
    );

    assert!(matches!(made, Err(super::GatesError::Unchecked(_))));
}

// ---- The translator ----

/// Its transport tries TLS first and gets no reply, and then asks in HTTP.
#[tokio::test]
async fn a_translators_tls_greeting_costs_nothing() {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("200 OK", ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, server.address.port()).await;

    let greeted = ask(gate.address(), &[0x16, 3, 1, 0, 3, 1, 2, 3]).await;
    let yes = ask(gate.address(), QUESTION.as_bytes()).await;

    assert_eq!(greeted, "");
    assert!(yes.starts_with("HTTP/1.1 200 OK\r\n"), "{yes}");
}

/// What the translator does wrong, and what the gate says of it.
#[rstest]
#[case::no_request(b"nonsense\r\n\r\n".to_vec(), "400", RequestError::BadRequest)]
#[case::another_path(b"GET / HTTP/1.1\r\n\r\n".to_vec(), "404", RequestError::NotFound)]
#[case::an_offer_first(offer(47_000), "409", RequestError::OutOfTurn)]
#[tokio::test]
async fn a_wrong_request_ends_the_gate_with_its_reason(
    #[case] request: Vec<u8>,
    #[case] status: &str,
    #[case] expected: RequestError,
) {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("200 OK", ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    let said = ask(gate.address(), &request).await;

    assert!(said.starts_with(&format!("HTTP/1.1 {status} ")), "{said}");
    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Translator(TranslatorFault::Request(expected))
    );
    assert_eq!(server.connections(), 0);
}

/// Two that ask at one gate: it serves neither any further.
#[tokio::test]
async fn a_second_question_ends_the_gate() {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("200 OK", ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    ask(gate.address(), QUESTION.as_bytes()).await;
    let said = ask(gate.address(), QUESTION.as_bytes()).await;

    assert!(said.starts_with("HTTP/1.1 409 "), "{said}");
    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Translator(TranslatorFault::Request(RequestError::OutOfTurn))
    );
    assert_eq!(server.heard().len(), 1);
}

/// The status of a refusal may be lost with the bytes nobody read. The reason
/// isn't.
#[tokio::test]
async fn a_refusal_with_bytes_unread_still_has_its_reason() {
    let authority = Authority::new();
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, 19_132).await;
    let length = 4 * Limits::default().offer_bytes;
    let mut request = format!("POST /v1/join/42 HTTP/1.1\r\nContent-Length: {length}\r\n\r\n");
    request.push_str(&"a".repeat(length));

    ask(gate.address(), request.as_bytes()).await;

    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Translator(TranslatorFault::Request(RequestError::TooLarge))
    );
}

/// Once the refusal is read, the reason is there: nobody has to wait for it.
#[tokio::test]
async fn the_reason_is_known_before_the_translator_hears_of_it() {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("404 Not Found", ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, server.address.port()).await;

    let said = ask(gate.address(), QUESTION.as_bytes()).await;

    assert!(said.starts_with("HTTP/1.1 404 "), "{said}");
    // Polled once, without a wait in between.
    let known = futures_now(gate.ended());
    assert_eq!(known, Some(GateEnd::Refused(Refusal::NotBedrock)));
}

/// What `future` has to say at once.
fn futures_now<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut future = core::pin::pin!(future);
    let mut context = core::task::Context::from_waker(core::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        core::task::Poll::Ready(value) => Some(value),
        core::task::Poll::Pending => None,
    }
}

/// Another program on the network gets nothing, and costs the translator
/// nothing.
#[tokio::test]
async fn a_stranger_gets_nothing_and_counts_for_nothing() {
    let authority = Authority::new();
    let server = Server::start(at(1), Greeting::Says(b""), |_| reply("200 OK", ""));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, server.address.port()).await;

    for _ in 0..2 * Limits::default().connections {
        let said = timeout(BOUND, async {
            let socket = tokio::net::TcpSocket::new_v4().unwrap();
            socket.bind(at(2)).unwrap();
            let mut stream = socket.connect(gate.address()).await.unwrap();
            let _refused = stream.write_all(QUESTION.as_bytes()).await;
            let mut said = Vec::new();
            let _reset = stream.read_to_end(&mut said).await;
            said
        });
        assert_eq!(said.await.unwrap(), b"");
    }
    let yes = ask(gate.address(), QUESTION.as_bytes()).await;

    assert!(yes.starts_with("HTTP/1.1 200 OK\r\n"), "{yes}");
    assert_eq!(server.heard().len(), 1);
}

#[tokio::test]
async fn a_translator_that_only_connects_is_cut_off() {
    let authority = Authority::new();
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut gate = world.open(NAME, 19_132).await;

    for _ in 0..Limits::default().connections {
        assert_eq!(ask(gate.address(), &[0x16, 3, 1, 0, 0]).await, "");
    }

    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Translator(TranslatorFault::TooManyConnections)
    );
}

// ---- The game ----

/// A STUN message of `kind` with nothing in it.
fn stun(kind: u16) -> Vec<u8> {
    let [high, low] = kind.to_be_bytes();
    [&[high, low, 0, 0, 0x21, 0x12, 0xA4, 0x42][..], &[7; 12][..]].concat()
}

const BINDING_REQUEST: u16 = 0x0001;
const BINDING_SUCCESS: u16 = 0x0101;

/// A bot that joined: its own socket, the server's, and the relay between.
struct Game {
    world: World,
    gate: Gate,
    _server: Server,
    server: UdpSocket,
    bot: UdpSocket,
    relay: SocketAddr,
}

impl Game {
    async fn new(limits: Limits) -> Self {
        let authority = Authority::new();
        let settings = GateSettings {
            limits,
            ..settings(&authority)
        };
        let server = UdpSocket::bind(at(1)).await.unwrap();
        let bot = UdpSocket::bind(at(1)).await.unwrap();
        let answer = answer(server.local_addr().unwrap());
        let http = Server::start(at(1), Greeting::Says(b""), joins(answer));
        let world = World::new(&settings, &[&[loopback(1)]]);
        let gate = world.open(NAME, http.address.port()).await;
        ask(gate.address(), QUESTION.as_bytes()).await;
        let port = bot.local_addr().unwrap().port();
        let answered = ask(gate.address(), &offer(port)).await;
        Self {
            world,
            gate,
            _server: http,
            server,
            bot,
            relay: relay_of(&answered),
        }
    }

    /// Opens the way as ICE does. Returns where the relay sends from.
    async fn check(&self) -> SocketAddr {
        self.bot
            .send_to(&stun(BINDING_REQUEST), self.relay)
            .await
            .unwrap();
        let (heard, from) = next(&self.server).await;
        assert_eq!(heard, stun(BINDING_REQUEST));
        self.server
            .send_to(&stun(BINDING_SUCCESS), from)
            .await
            .unwrap();
        let (heard, back) = next(&self.bot).await;
        assert_eq!((heard, back), (stun(BINDING_SUCCESS), self.relay));
        from
    }
}

/// The next datagram and who sent it.
async fn next(socket: &UdpSocket) -> (Vec<u8>, SocketAddr) {
    let mut datagram = vec![0; 4096];
    let (length, from) = timeout(BOUND, socket.recv_from(&mut datagram))
        .await
        .unwrap()
        .unwrap();
    datagram.truncate(length);
    (datagram, from)
}

#[tokio::test]
async fn the_game_runs_both_ways_through_its_relay() {
    let game = Game::new(patient()).await;
    let outside = game.check().await;

    game.bot.send_to(b"from the bot", game.relay).await.unwrap();
    let (heard, from) = next(&game.server).await;
    game.server.send_to(b"from the server", from).await.unwrap();
    let (back, _) = next(&game.bot).await;

    assert_eq!((heard, from), (b"from the bot".to_vec(), outside));
    assert_eq!(back, b"from the server");
    assert_ne!(outside, game.relay, "each side has a port of its own");
}

/// Neither another program's datagram to the relay's inner port nor one to its
/// outer port goes through. The next honest one is the first that arrives.
#[tokio::test]
async fn only_the_two_that_belong_to_a_relay_are_heard() {
    let game = Game::new(patient()).await;
    let outside = game.check().await;
    // On the translator's address with a port its offer doesn't name, and on
    // another address altogether.
    let another_port = UdpSocket::bind(at(1)).await.unwrap();
    let another_address = UdpSocket::bind(at(2)).await.unwrap();

    for stranger in [&another_port, &another_address] {
        stranger.send_to(b"stranger", game.relay).await.unwrap();
        stranger.send_to(b"stranger", outside).await.unwrap();
    }
    game.bot.send_to(b"honest", game.relay).await.unwrap();
    game.server.send_to(b"honest too", outside).await.unwrap();

    assert_eq!(next(&game.server).await.0, b"honest");
    assert_eq!(next(&game.bot).await.0, b"honest too");
}

/// A peer that hasn't answered may be anyone, and gets connectivity checks
/// alone. How many is [`super::relay`]'s own test.
#[tokio::test]
async fn a_peer_that_hasnt_answered_gets_no_part_of_the_game() {
    let game = Game::new(patient()).await;

    game.bot.send_to(b"too early", game.relay).await.unwrap();
    // The first thing the server hears is the check that follows.
    game.check().await;
    game.bot.send_to(b"in time", game.relay).await.unwrap();

    assert_eq!(next(&game.server).await.0, b"in time");
}

/// One stranger behind two ports is one stranger: what it may get before it
/// has answered is counted for its address.
#[tokio::test]
async fn a_stranger_behind_two_ports_gets_no_more_than_behind_one() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let rendered = recorder.handle();
    let _recorder = metrics::set_default_local_recorder(&recorder);
    let authority = Authority::new();
    let mut settings = settings(&authority);
    settings.limits.unanswered = 3;
    let first = UdpSocket::bind(at(1)).await.unwrap();
    let second = UdpSocket::bind(at(1)).await.unwrap();
    let another = second.local_addr().unwrap();
    let answer = answer(first.local_addr().unwrap()).replace(
        "a=end-of-candidates\r\n",
        &format!(
            "a=candidate:5 1 UDP 5 {} {} typ host\r\na=end-of-candidates\r\n",
            another.ip(),
            another.port()
        ),
    );
    let http = Server::start(at(1), Greeting::Says(b""), joins(answer));
    let world = World::new(&settings, &[&[loopback(1)]]);
    let gate = world.open(NAME, http.address.port()).await;
    let bot = UdpSocket::bind(at(1)).await.unwrap();
    ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(bot.local_addr().unwrap().port())).await;
    let [to_first, to_second] = relays_of(&answered)[..] else {
        panic!("{answered}");
    };

    for (relay, server, arrive) in [(to_first, &first, 2), (to_second, &second, 1)] {
        for _ in 0..2 {
            bot.send_to(&stun(BINDING_REQUEST), relay).await.unwrap();
        }
        for _ in 0..arrive {
            assert_eq!(next(server).await.0, stun(BINDING_REQUEST));
        }
    }

    // The fourth is dropped, which its number says.
    let dropped = timeout(BOUND, async {
        let series = "afkfleet_gate_dropped_datagrams_total{side=\"translator\"} 1";
        while !rendered.render().lines().any(|line| line == series) {
            tokio::task::yield_now().await;
        }
    });
    tokio::select! {
        dropped = dropped => dropped.unwrap(),
        _ = next(&second) => panic!("the stranger got a fourth"),
    }
}

#[tokio::test]
async fn a_datagram_that_is_too_long_is_dropped_whole() {
    let game = Game::new(patient()).await;
    let outside = game.check().await;
    let most = Limits::default().datagram_bytes;

    for length in [most + 1, most + 900, most] {
        game.bot
            .send_to(&vec![1; length], game.relay)
            .await
            .unwrap();
        game.server
            .send_to(&vec![2; length], outside)
            .await
            .unwrap();
    }

    assert_eq!(next(&game.server).await.0, vec![1; most]);
    assert_eq!(next(&game.bot).await.0, vec![2; most]);
}

/// A server that isn't up yet, or restarts its socket: the system reports a
/// closed port for each datagram, and none of that ends the relay or costs the
/// next one. Linux says it at the next send, which then sends nothing, so an
/// odd and an even number went there before.
#[rstest]
#[case::after_an_odd_number(9)]
#[case::after_an_even_number(10)]
#[tokio::test]
async fn a_closed_port_at_the_peer_doesnt_end_the_relay(#[case] before: usize) {
    let authority = Authority::new();
    // An address no other test uses, so nobody takes the port in between.
    let first = UdpSocket::bind(at(9)).await.unwrap();
    let place = first.local_addr().unwrap();
    drop(first);
    let http = Server::start(at(1), Greeting::Says(b""), joins(answer(place)));
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let gate = world.open(NAME, http.address.port()).await;
    let bot = UdpSocket::bind(at(1)).await.unwrap();
    ask(gate.address(), QUESTION.as_bytes()).await;
    let answered = ask(gate.address(), &offer(bot.local_addr().unwrap().port())).await;
    let relay = relay_of(&answered);

    for _ in 0..before {
        bot.send_to(&stun(BINDING_REQUEST), relay).await.unwrap();
        tokio::task::yield_now().await;
    }
    let server = UdpSocket::bind(place).await.unwrap();
    // Another kind, so that it can't be taken for one of those before.
    bot.send_to(&stun(BINDING_SUCCESS), relay).await.unwrap();

    while next(&server).await.0 != stun(BINDING_SUCCESS) {}
}

// ---- The end ----

#[tokio::test]
async fn a_silent_game_ends_its_gate() {
    let mut game = Game::new(Limits {
        silence: Duration::from_millis(200),
        ..patient()
    })
    .await;

    let end = ended(&mut game.gate).await;

    assert_eq!(end, GateEnd::Silent);
    assert_eq!(ended(&mut game.gate).await, end, "it may be asked again");
}

#[tokio::test]
async fn a_gate_nobody_uses_ends() {
    let authority = Authority::new();
    let mut settings = settings(&authority);
    settings.limits.wait = Duration::from_millis(100);
    let world = World::new(&settings, &[&[loopback(1)]]);
    let mut gate = world.open(NAME, 19_132).await;

    assert_eq!(ended(&mut gate).await, GateEnd::NeverUsed);
}

#[tokio::test]
async fn a_translator_that_stops_midway_ends_the_gate() {
    let authority = Authority::new();
    let mut settings = settings(&authority);
    settings.limits.exchange = Duration::from_millis(200);
    let world = World::new(&settings, &[&[loopback(1)]]);
    let mut gate = world.open(NAME, 19_132).await;
    let mut stream = TcpStream::connect(gate.address()).await.unwrap();
    stream.write_all(b"GET /v1/jo").await.unwrap();

    assert_eq!(
        ended(&mut gate).await,
        GateEnd::Translator(TranslatorFault::TooSlow)
    );
}

#[tokio::test]
async fn the_agents_stop_ends_every_gate() {
    let mut game = Game::new(patient()).await;
    let mut unused = game.world.open(NAME, 19_132).await;

    game.world.stop.cancel();

    assert_eq!(ended(&mut game.gate).await, GateEnd::Stopped);
    assert_eq!(ended(&mut unused).await, GateEnd::Stopped);
}

/// A bot's actor opens its gate in a task that may move between threads.
#[tokio::test]
async fn a_gate_is_opened_and_waited_for_in_a_task() {
    let authority = Authority::new();
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let mut tasks = tokio::task::JoinSet::new();

    tasks.spawn(async move {
        let mut gate = world.open(NAME, 19_132).await;
        world.stop.cancel();
        ended(&mut gate).await
    });

    assert_eq!(tasks.join_next().await.unwrap().unwrap(), GateEnd::Stopped);
}

/// Whether `bind` works once every task here had its turns. Another test may
/// take a port the moment it's free, so a port that stays taken says nothing
/// by itself: the caller tries several.
async fn is_free<S>(bind: impl AsyncFn() -> std::io::Result<S>) -> bool {
    for _ in 0..100 {
        tokio::task::yield_now().await;
        if bind().await.is_ok() {
            return true;
        }
    }
    false
}

#[tokio::test]
async fn dropping_a_gate_closes_its_relays() {
    for _ in 0..5 {
        let Game { gate, relay, .. } = Game::new(patient()).await;
        drop(gate);
        if is_free(async || UdpSocket::bind(relay).await).await {
            return;
        }
    }
    panic!("five relays outlived their gates");
}

/// A gate serves one offer: its port is closed while the game goes on.
#[tokio::test]
async fn the_gates_port_closes_with_the_answer() {
    for _ in 0..5 {
        let game = Game::new(patient()).await;
        let address = game.gate.address();
        if is_free(async || tokio::net::TcpListener::bind(address).await).await {
            game.check().await;
            return;
        }
    }
    panic!("five gates kept listening");
}

// ---- What is counted and what is said ----

#[tokio::test]
async fn a_gates_numbers_are_counted() {
    let recorder = metrics_exporter_prometheus::PrometheusBuilder::new().build_recorder();
    let rendered = recorder.handle();
    let _recorder = metrics::set_default_local_recorder(&recorder);
    let has = |series: &str| rendered.render().lines().any(|line| line == series);

    assert!(
        !rendered.render().contains("afkfleet_gate"),
        "an agent without gates has none of their numbers"
    );
    let game = Game::new(patient()).await;
    let outside = game.check().await;
    let stranger = UdpSocket::bind(at(2)).await.unwrap();
    stranger.send_to(b"stranger", game.relay).await.unwrap();
    game.bot.send_to(b"in time", game.relay).await.unwrap();
    next(&game.server).await;
    game.server.send_to(&[0; 3000], outside).await.unwrap();
    game.server.send_to(b"back", outside).await.unwrap();
    next(&game.bot).await;

    assert!(has("afkfleet_gates 1"), "{}", rendered.render());
    drop(game);
    tokio::task::yield_now().await;
    for series in [
        "afkfleet_gates 0",
        "afkfleet_gate_ends_total{reason=\"stopped\"} 1",
        "afkfleet_gate_ends_total{reason=\"refused\"} 0",
        "afkfleet_gate_refused_addresses_total 0",
        "afkfleet_gate_dropped_datagrams_total{side=\"translator\"} 1",
        "afkfleet_gate_dropped_datagrams_total{side=\"server\"} 1",
    ] {
        assert!(has(series), "{series}: {}", rendered.render());
    }
}

/// The log says what a gate did and how it ended, and holds neither the login
/// nor anything of what the server answered.
#[tokio::test]
async fn no_log_line_holds_a_login_or_an_answer() {
    fleet_testkit::log_capture::install().unwrap();
    let game = Game::new(patient()).await;
    game.check().await;
    drop(game);
    let authority = Authority::new();
    let server = answers_with(|| reply("200 OK", ANSWER));
    end_after(&settings(&authority), &server).await;

    for part in [
        "LOGINTOKEN",
        "SERVERIDENTITY",
        "abcdefghijklmnopqrstuv",
        "zyxwvutsrqponmlkjihgfe",
        "AA:BB:CC",
        "8.8.8.8",
    ] {
        fleet_testkit::log_capture::check_absent(part).unwrap();
    }
    let said = |needle| fleet_testkit::log_capture::count("fleet_agent::gate::serving", needle);
    assert!(said("the way to a bot's Bedrock server is open") >= 1);
    assert!(said("a gate to a Bedrock server ended") >= 1);
}

/// One line for a server that may not be dialled, with its address as for a
/// Java bot, and one for an answer's addresses, without any.
#[tokio::test]
async fn what_is_refused_is_logged_once() {
    const TARGET: &str = "fleet_agent::gate::serving";
    use fleet_testkit::log_capture::{check_absent, count_at, install};
    use tracing::Level;

    install().unwrap();
    let authority = Authority::new();
    let world = World::new(&settings(&authority), &[&[loopback(1)]]);
    let server: ServerAddress = "192.168.1.7:19132".parse().unwrap();
    let opened = world.gates.open(&server, loopback(1), &world.stop).await;
    assert!(opened.is_err());
    let answers = answers_with(|| reply("200 OK", ANSWER));
    end_after(&settings(&authority), &answers).await;

    let warned = |needle| count_at(TARGET, Level::WARN, needle);
    assert_eq!(warned("a Bedrock server's address is refused"), 1);
    assert_eq!(warned("names addresses that no bot may dial"), 1);
    check_absent("8.8.8.8").unwrap();
}
