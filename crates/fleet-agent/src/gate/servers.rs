//! Bedrock servers of a test's own, on loopback, for what the client does with
//! each kind: with TLS and without, honest and not. What one says is planned,
//! and what it heard is kept.
//!
//! Each runs on a thread of its own and serves one connection after the other.
//! Every wait of its is bounded, and dropping it ends it.

use core::future::{Future, ready};
use core::time::Duration;
use std::collections::VecDeque;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    PKCS_ED25519, SanType,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use secrecy::ExposeSecret as _;

use super::address::Lookup;
use super::limits::Limits;

/// How long a server waits for a client that says nothing.
const PATIENCE: Duration = Duration::from_secs(30);

/// An agent's limits, with waits that a machine which stands still for a while
/// doesn't overrun. A test of one of them sets that one.
pub(super) fn patient() -> Limits {
    let patience = Duration::from_secs(300);
    Limits {
        lookup: patience,
        connect: patience,
        wait: patience,
        exchange: patience,
        reply: patience,
        silence: patience,
        ..Limits::default()
    }
}

/// The loopback address that ends in `last`.
pub(super) const fn loopback(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(127, 0, 0, last))
}

/// A CA of this test's own. No other one has its key, whichever test made it:
/// a port may have been another test's server's before.
pub(super) struct Authority {
    issuer: Issuer<'static, KeyPair>,
    /// Its certificate.
    pub(super) root: CertificateDer<'static>,
}

/// How many keys this process has made.
static KEYS: AtomicU32 = AtomicU32::new(0);

fn key() -> KeyPair {
    let mut bytes = [7_u8; 32];
    bytes[..4].copy_from_slice(&std::process::id().to_be_bytes());
    bytes[4..8].copy_from_slice(&KEYS.fetch_add(1, Ordering::Relaxed).to_be_bytes());
    let der = fleet_core::pki::ed25519_pkcs8(&bytes);
    let der = PrivatePkcs8KeyDer::from(der.expose_secret().as_slice());
    KeyPair::from_pkcs8_der_and_sign_algo(&der, &PKCS_ED25519).unwrap()
}

impl Authority {
    pub(super) fn new() -> Self {
        let mut params = CertificateParams::default();
        params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
        params
            .distinguished_name
            .push(DnType::CommonName, "a gate's test CA");
        let key = key();
        let root = params.self_signed(&key).unwrap().der().clone();
        Self {
            issuer: Issuer::new(params, key),
            root,
        }
    }

    /// TLS with a certificate for `names`, valid until the first day of the
    /// year `until`.
    pub(super) fn tls(&self, names: &[&str], until: i32) -> Greeting {
        let mut params = CertificateParams::default();
        params.subject_alt_names = names
            .iter()
            .map(|name| match name.parse() {
                Ok(address) => SanType::IpAddress(address),
                Err(_) => SanType::DnsName((*name).try_into().unwrap()),
            })
            .collect();
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.not_before = rcgen::date_time_ymd(2020, 1, 1);
        params.not_after = rcgen::date_time_ymd(until, 1, 1);
        let key = key();
        let certificate = params.signed_by(&key, &self.issuer).unwrap();
        let provider = rustls::crypto::aws_lc_rs::default_provider();
        let config = ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![certificate.der().clone()],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())),
            )
            .unwrap();
        Greeting::Speaks(Arc::new(config))
    }
}

/// What a server does with a TLS greeting.
#[derive(Clone)]
pub(super) enum Greeting {
    /// It speaks TLS.
    Speaks(Arc<ServerConfig>),
    /// It reads it and sends these bytes, none for a mere close.
    Says(&'static [u8]),
    /// It closes with the greeting unread, which resets the connection.
    Resets,
    /// It keeps the connection and says nothing.
    Stalls,
}

/// A request as a server heard it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Heard {
    pub(super) tls: bool,
    pub(super) head: String,
    pub(super) body: String,
}

/// What a server says to a request.
pub(super) enum Said {
    /// All of it.
    Whole(Vec<u8>),
    /// This, and then nothing more, with the connection kept.
    Stalling(Vec<u8>),
}

/// A reply with `status` and `body`, its length named.
pub(super) fn reply(status: &str, body: &str) -> Said {
    with_headers(status, "", body)
}

/// [`reply`] with `headers`, each ended by a line break.
pub(super) fn with_headers(status: &str, headers: &str, body: &str) -> Said {
    let length = body.len();
    Said::Whole(
        format!("HTTP/1.1 {status}\r\n{headers}Content-Length: {length}\r\n\r\n{body}")
            .into_bytes(),
    )
}

type Plan = dyn Fn(&Heard) -> Said + Send + Sync;

/// How often [`on_one_port`] tries another port.
const PORTS_TRIED: usize = 64;

/// Listeners on one port, one at each of `hosts`: for a name that leads to
/// several addresses. The system picks the port for the first. Another test,
/// in a process of its own, may hold that port at a later address; then all
/// are let go and another port is tried, where binding the later ones to a
/// port chosen before could only fail.
pub(super) fn on_one_port<const N: usize>(hosts: [IpAddr; N]) -> [TcpListener; N] {
    on_one_port_by(hosts, |host, port| {
        TcpListener::bind(SocketAddr::new(host, port))
    })
}

/// [`on_one_port`], binding through `bind`.
fn on_one_port_by<const N: usize>(
    hosts: [IpAddr; N],
    mut bind: impl FnMut(IpAddr, u16) -> io::Result<TcpListener>,
) -> [TcpListener; N] {
    for _ in 0..PORTS_TRIED {
        let mut port = 0;
        let mut bound = Vec::with_capacity(N);
        for host in hosts {
            match bind(host, port) {
                Ok(listener) => {
                    // The first one's port is the one the others are asked for.
                    if bound.is_empty() {
                        port = listener.local_addr().unwrap().port();
                    }
                    bound.push(listener);
                }
                Err(fault) if fault.kind() == io::ErrorKind::AddrInUse => break,
                Err(fault) => panic!("{host}: {fault}"),
            }
        }
        if let Ok(all) = <[TcpListener; N]>::try_from(bound) {
            return all;
        }
    }
    panic!("no port was free at every one of {hosts:?} in {PORTS_TRIED} tries");
}

/// A running server.
pub(super) struct Server {
    pub(super) address: SocketAddr,
    heard: Arc<Mutex<Vec<Heard>>>,
    connections: Arc<AtomicUsize>,
    waited_in_vain: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// A server on `at` that meets TLS as `greeting` says and answers by
    /// `plan`.
    pub(super) fn start(
        at: SocketAddr,
        greeting: Greeting,
        plan: impl Fn(&Heard) -> Said + Send + Sync + 'static,
    ) -> Self {
        Self::listening(TcpListener::bind(at).unwrap(), greeting, plan)
    }

    /// A server on `listener`, which is bound already: see [`on_one_port`].
    pub(super) fn listening(
        listener: TcpListener,
        greeting: Greeting,
        plan: impl Fn(&Heard) -> Said + Send + Sync + 'static,
    ) -> Self {
        let address = listener.local_addr().unwrap();
        let heard = Arc::new(Mutex::default());
        let connections = Arc::new(AtomicUsize::new(0));
        let waited_in_vain = Arc::new(AtomicBool::new(false));
        let stopped = Arc::new(AtomicBool::new(false));
        let thread = std::thread::spawn({
            let (heard, connections, waited_in_vain, stopped) = (
                Arc::clone(&heard),
                Arc::clone(&connections),
                Arc::clone(&waited_in_vain),
                Arc::clone(&stopped),
            );
            move || {
                for stream in listener.incoming() {
                    if stopped.load(Ordering::SeqCst) {
                        break;
                    }
                    connections.fetch_add(1, Ordering::SeqCst);
                    // A client that breaks off is part of the tests.
                    let over = stream.and_then(|it| serve(it, &greeting, &plan, &heard));
                    // What a read says whose time is up, on Linux and Windows.
                    if over.is_err_and(|it| {
                        matches!(
                            it.kind(),
                            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                        )
                    }) {
                        waited_in_vain.store(true, Ordering::SeqCst);
                    }
                }
            }
        });
        Self {
            address,
            heard,
            connections,
            waited_in_vain,
            stopped,
            thread: Some(thread),
        }
    }

    /// Every request so far.
    pub(super) fn heard(&self) -> Vec<Heard> {
        self.heard.lock().unwrap().clone()
    }

    /// Whether the server closed a connection because its client neither went
    /// on nor broke off for [`PATIENCE`]. True of a connection only once a
    /// later one was served.
    pub(super) fn waited_in_vain(&self) -> bool {
        self.waited_in_vain.load(Ordering::SeqCst)
    }

    /// How many connections came.
    pub(super) fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        // Wakes it from its wait for a connection.
        let _woken = TcpStream::connect_timeout(&self.address, PATIENCE);
        if let Some(thread) = self.thread.take() {
            let _ended = thread.join();
        }
    }
}

fn serve(
    mut stream: TcpStream,
    greeting: &Greeting,
    plan: &Plan,
    heard: &Mutex<Vec<Heard>>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut first = [0; 1];
    if stream.peek(&mut first)? == 0 {
        return Ok(());
    }
    if first != [0x16] {
        return talk(&mut stream, false, plan, heard);
    }
    match greeting {
        Greeting::Speaks(config) => {
            let connection = ServerConnection::new(Arc::clone(config)).map_err(io::Error::other)?;
            let mut stream = StreamOwned::new(connection, stream);
            talk(&mut stream, true, plan, heard)?;
            stream.conn.send_close_notify();
            stream.flush()
        }
        Greeting::Says(bytes) => {
            // The greeting's record: its header names its length.
            let mut header = [0; 5];
            stream.read_exact(&mut header)?;
            let mut record = vec![0; usize::from(u16::from_be_bytes([header[3], header[4]]))];
            stream.read_exact(&mut record)?;
            stream.write_all(bytes)
        }
        Greeting::Resets => Ok(()),
        Greeting::Stalls => wait_for_the_end(&mut stream),
    }
}

/// Reads one request and answers it.
fn talk<S: Read + Write>(
    stream: &mut S,
    tls: bool,
    plan: &Plan,
    heard: &Mutex<Vec<Heard>>,
) -> io::Result<()> {
    let mut read = Vec::new();
    let mut byte = [0; 1];
    while !read.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte)?;
        read.push(byte[0]);
    }
    let text = String::from_utf8(read).unwrap();
    let length = text
        .lines()
        .find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("content-length: ")?
                .parse()
                .ok()
        })
        .unwrap_or(0);
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    let request = Heard {
        tls,
        head: text,
        body: String::from_utf8(body).unwrap(),
    };
    let said = plan(&request);
    heard.lock().unwrap().push(request);
    match said {
        Said::Whole(bytes) => {
            stream.write_all(&bytes)?;
            stream.flush()
        }
        Said::Stalling(bytes) => {
            stream.write_all(&bytes)?;
            stream.flush()?;
            wait_for_the_end(stream)
        }
    }
}

/// Reads until the client closes, or [`PATIENCE`] is over.
fn wait_for_the_end<S: Read>(stream: &mut S) -> io::Result<()> {
    let mut thrown_away = [0; 512];
    while stream.read(&mut thrown_away)? > 0 {}
    Ok(())
}

/// A resolver that gives planned answers in turn, the last one again and
/// again, and counts how often it's asked.
pub(super) struct Names {
    answers: Mutex<VecDeque<Vec<IpAddr>>>,
    asked: AtomicUsize,
}

impl Names {
    pub(super) fn new(answers: &[&[IpAddr]]) -> Self {
        Self {
            answers: Mutex::new(answers.iter().map(|it| it.to_vec()).collect()),
            asked: AtomicUsize::new(0),
        }
    }

    /// How often a name was looked up.
    pub(super) fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl Lookup for Arc<Names> {
    fn lookup(&self, _name: &str) -> impl Future<Output = io::Result<Vec<IpAddr>>> + Send {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let mut answers = self.answers.lock().unwrap();
        let answer = if answers.len() > 1 {
            answers.pop_front()
        } else {
            answers.front().cloned()
        };
        ready(answer.ok_or_else(|| io::Error::other("no such host")))
    }
}

/// A port that another test holds at the second address costs a try, not the
/// test: both listeners are let go, and the next try starts from a port of the
/// system's choice again.
#[test]
fn a_port_taken_at_a_later_address_is_let_go_and_another_is_tried() {
    let mut asked = Vec::new();
    let mut taken_once = false;

    let [first, _second] = on_one_port_by([loopback(1), loopback(2)], |host, port| {
        asked.push((host, port));
        if host == loopback(2) && !taken_once {
            taken_once = true;
            return Err(io::Error::from(io::ErrorKind::AddrInUse));
        }
        // The stand-in for the later address binds wherever it's free, so this
        // test can't meet a port that really is taken.
        let port = if host == loopback(1) { port } else { 0 };
        TcpListener::bind(SocketAddr::new(host, port))
    });

    let port = first.local_addr().unwrap().port();
    let hosts: Vec<IpAddr> = asked.iter().map(|(host, _)| *host).collect();
    assert_eq!(hosts, [loopback(1), loopback(2), loopback(1), loopback(2)]);
    let fresh: Vec<bool> = asked.iter().map(|(_, port)| *port == 0).collect();
    assert_eq!(fresh, [true, false, true, false]);
    assert_eq!(asked.last(), Some(&(loopback(2), port)));
}

/// A fault that isn't a taken port isn't tried away.
#[test]
#[should_panic(expected = "127.0.0.2")]
fn another_fault_than_a_taken_port_ends_the_test() {
    let _: [TcpListener; 2] = on_one_port_by([loopback(1), loopback(2)], |host, port| {
        if host == loopback(2) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        TcpListener::bind(SocketAddr::new(host, port))
    });
}
