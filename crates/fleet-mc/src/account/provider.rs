//! Which TLS library azalea's own two requests run on (ADR-0064): the join at
//! the session server and the chat certificate's, the ones a session makes
//! with its Minecraft token.
//!
//! Both rustls providers are compiled in wherever azalea is, aws-lc-rs and
//! `ring`, and azalea hands its requests none: reqwest takes the one the
//! process installed, which every binary of ours does first. These tests
//! install it as a binary does, make the real requests and read the greeting
//! (`ClientHello`) they send. **Nothing reaches Mojang or Microsoft:** the
//! requests go through a proxy on loopback, which says yes to whatever host
//! is asked for, reads the greeting and hangs up.
//!
//! The greeting tells the two apart by the key exchanges it offers:
//! X25519MLKEM768 is aws-lc-rs's, and `ring` has no such exchange.
//!
//! **What they can't see:** a session joins without a proxy, and azalea keeps
//! a client of its own for that, which only ever talks to Mojang.
//! [`a_client_built_as_the_joins_own_runs_on_aws_lc_rs`] builds one with the
//! same calls instead, as they are at the pinned commit
//! (`azalea-auth/src/sessionserver.rs`): an azalea bump reads them again.
//! Nor do they fail for a process that installed no provider: reqwest then
//! falls back to aws-lc-rs, whose feature the workspace turns on. That every
//! binary installs one is each binary's own test.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};

use azalea::auth::certs::fetch_certificates;
use rustls::NamedGroup;
use rustls::server::Acceptor;

use super::*;

/// How long a greeting may take to come: a bound, never a wait.
const PATIENCE: Duration = Duration::from_secs(60);

/// The variable that makes [`fetches_a_certificate_in_a_child`] a child: set,
/// it makes the request.
const CHILD: &str = "AFKFLEET_CERTIFICATE_CHILD";

/// A Minecraft token that is none.
const TOKEN: &str = "placeholder-minecraft-token";

/// What a request's TLS greeting said.
#[derive(Debug, PartialEq, Eq)]
struct Greeting {
    /// The host it wants to talk to.
    host: Option<String>,
    /// Whether it offers the key exchange only aws-lc-rs has.
    aws_lc_rs: bool,
}

impl Greeting {
    /// Reads the greeting a client sends on `stream`.
    fn read(stream: &mut TcpStream) -> Self {
        let mut acceptor = Acceptor::default();
        loop {
            assert!(acceptor.read_tls(stream).unwrap() > 0, "the client hung up");
            if let Some(accepted) = acceptor.accept().expect("a TLS greeting") {
                let hello = accepted.client_hello();
                return Self {
                    host: hello.server_name().map(str::to_owned),
                    aws_lc_rs: hello
                        .named_groups()
                        .expect("the key exchanges")
                        .contains(&NamedGroup::X25519MLKEM768),
                };
            }
        }
    }
}

/// Answers one client on loopback: with `proxy`, its `CONNECT` first, as a
/// proxy that reached the host. Returns where, and the greeting that comes.
fn listen(proxy: bool) -> (SocketAddr, Receiver<Greeting>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (heard, greeting) = sync_channel(1);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        if proxy {
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                let mut byte = [0];
                stream.read_exact(&mut byte).unwrap();
                request.extend(byte);
            }
            assert!(request.starts_with(b"CONNECT "));
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        }
        heard.send(Greeting::read(&mut stream)).unwrap();
    });
    (address, greeting)
}

/// As every binary does before it connects anywhere.
fn install_as_a_binary_does() {
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .expect("nothing was installed before");
}

#[tokio::test]
async fn the_join_at_the_session_server_runs_on_aws_lc_rs() {
    install_as_a_binary_does();
    let (address, greeting) = listen(true);
    let (account, _reports) = account(
        SessionCredentials::Online {
            username: "AfkBot1".parse().unwrap(),
            uuid: Uuid::from_u128(1),
            access_token: SecretString::from(TOKEN.to_owned()),
            expires_at: any(),
        },
        "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
        PATIENCE,
    );
    let proxy = reqwest::Proxy::all(format!("http://{address}")).unwrap();

    let joined = account.join("a-server-id", Some(proxy)).await;

    assert!(joined.is_err(), "the proxy hung up");
    assert_eq!(
        greeting.recv_timeout(PATIENCE).unwrap(),
        Greeting {
            host: Some("sessionserver.mojang.com".to_owned()),
            aws_lc_rs: true,
        }
    );
}

/// azalea asks for the certificate itself, with a client that takes its proxy
/// from the environment, so the request is made in a child process, which has
/// one of its own.
#[test]
fn the_chat_certificates_request_runs_on_aws_lc_rs() {
    let (address, greeting) = listen(true);
    let mut child = Command::new(std::env::current_exe().unwrap());
    child
        .args([
            "account::provider::fetches_a_certificate_in_a_child",
            "--exact",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("HTTPS_PROXY", format!("http://{address}"))
        .stdin(Stdio::null());
    for other in [
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "NO_PROXY",
        "no_proxy",
    ] {
        // Windows reads a variable's name in either case.
        if !(cfg!(windows) && other == "https_proxy") {
            child.env_remove(other);
        }
    }

    let ended = child.status().unwrap();

    assert!(ended.success(), "{ended}");
    assert_eq!(
        greeting.recv_timeout(PATIENCE).unwrap(),
        Greeting {
            host: Some("api.minecraftservices.com".to_owned()),
            aws_lc_rs: true,
        }
    );
}

/// The child's side of [`the_chat_certificates_request_runs_on_aws_lc_rs`]:
/// azalea's own function, as its chat signing calls it. Run as a test of its
/// own, it does nothing.
#[tokio::test]
async fn fetches_a_certificate_in_a_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    install_as_a_binary_does();

    let fetched = fetch_certificates(TOKEN).await;

    assert!(fetched.is_err(), "the proxy hung up");
}

#[tokio::test]
async fn a_client_built_as_the_joins_own_runs_on_aws_lc_rs() {
    install_as_a_binary_does();
    let (address, greeting) = listen(false);
    let client = reqwest::ClientBuilder::new().no_proxy().build().unwrap();

    let answer = client
        .post(format!("https://localhost:{}/", address.port()))
        .send()
        .await;

    assert!(answer.is_err(), "the listener hung up");
    assert_eq!(
        greeting.recv_timeout(PATIENCE).unwrap(),
        Greeting {
            host: Some("localhost".to_owned()),
            aws_lc_rs: true,
        }
    );
}

/// The adapter never reads an expiry, so any will do.
fn any<T: Default>() -> T {
    T::default()
}
