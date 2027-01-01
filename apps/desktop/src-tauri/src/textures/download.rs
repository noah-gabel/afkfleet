//! The client's jar from Mojang's own server, on the person's click and never
//! by itself (the user's decision of 2026-12-23).
//!
//! - **One address,** compiled in. Nothing the page, a server or a file says
//!   changes it, and an answer that sends the app elsewhere is a failure.
//! - **A client of its own,** which knows nothing of the session's: over
//!   https alone, with the certificates Windows trusts, without a proxy as
//!   every call to the fleet's server, without cookies, and without a word
//!   about who asks.
//! - **Bounded** in the connecting, the silence, the whole time and the
//!   bytes: nothing is read past the chunk that goes over the jar's size.
//! - **Into memory,** never to the disk: what's kept is what's unpacked of it
//!   ([`super::files`]). Whether it's the jar, its hash says, not this module.

use core::time::Duration;

use fleet_api_types::app::TexturesFailure;
use reqwest::StatusCode;
use reqwest::redirect::Policy;

/// Where Mojang offers the jar of `fleet_textures::MINECRAFT`: the address
/// its version metadata names, with the jar's SHA-1 in it. It moves with a
/// Minecraft bump.
pub const CLIENT_JAR: &str =
    "https://piston-data.mojang.com/v1/objects/c51ee711a01fe08367403248f57ab6be85b372ac/client.jar";

/// How long the download may take, and its steps.
#[derive(Debug, Clone, Copy)]
pub(super) struct Patience {
    /// Connecting, TLS included: as long as the app's other connections get.
    pub(super) connect: Duration,
    /// Without a byte, before the answer and in it.
    pub(super) silence: Duration,
    /// From the click to the last byte: enough for half a megabit a second.
    pub(super) whole: Duration,
}

impl Patience {
    /// The app's.
    pub(super) const REAL: Self = Self {
        connect: Duration::from_secs(5),
        silence: Duration::from_secs(20),
        whole: Duration::from_mins(15),
    };
}

/// Where the jar comes from.
pub(super) struct Source {
    pub(super) address: String,
    pub(super) patience: Patience,
    /// Only a test of this crate, against a server on loopback, says no.
    pub(super) https_only: bool,
}

impl Source {
    /// The bytes at the address, which are `size` bytes. `progress` is told
    /// how many there are after each piece.
    ///
    /// # Errors
    /// [`TexturesFailure::Unreachable`] when no answer comes, when it's no
    /// plain yes, or when it stops or lasts too long, and
    /// [`TexturesFailure::WrongDownload`] when it has another size.
    pub(super) async fn fetch(
        &self,
        size: usize,
        progress: impl Fn(usize),
    ) -> Result<Vec<u8>, TexturesFailure> {
        // Every wait below ends by one of the three: reqwest counts the
        // silence and the whole for the body's pieces too.
        let client = reqwest::Client::builder()
            .https_only(self.https_only)
            .redirect(Policy::none())
            .no_proxy()
            .referer(false)
            .connect_timeout(self.patience.connect)
            .read_timeout(self.patience.silence)
            .timeout(self.patience.whole)
            .build()
            .map_err(|_| TexturesFailure::Unreachable)?;
        let mut answer = client
            .get(&self.address)
            .send()
            .await
            .map_err(|_| TexturesFailure::Unreachable)?;
        if answer.status() != StatusCode::OK {
            return Err(TexturesFailure::Unreachable);
        }
        let said = answer.content_length();
        if said.is_some_and(|said| usize::try_from(said) != Ok(size)) {
            return Err(TexturesFailure::WrongDownload);
        }
        let mut bytes = Vec::new();
        while let Some(piece) = answer
            .chunk()
            .await
            .map_err(|_| TexturesFailure::Unreachable)?
        {
            if piece.len() > size.saturating_sub(bytes.len()) {
                return Err(TexturesFailure::WrongDownload);
            }
            bytes.extend_from_slice(&piece);
            progress(bytes.len());
        }
        if bytes.len() == size {
            Ok(bytes)
        } else {
            Err(TexturesFailure::WrongDownload)
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::io::Write as _;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread::JoinHandle;

    use rcgen::{CertifiedKey, generate_simple_self_signed};
    use rstest::rstest;
    use rustls::pki_types::PrivatePkcs8KeyDer;

    use super::*;

    /// Long enough for loopback on a busy machine, and no more.
    pub(crate) const PATIENT: Patience = Patience {
        connect: Duration::from_secs(5),
        silence: Duration::from_secs(5),
        whole: Duration::from_secs(20),
    };

    /// A server on loopback that answers one request and then ends.
    pub(crate) struct Mojang {
        pub(crate) address: String,
        /// The request's head, once it came.
        pub(crate) asked: mpsc::Receiver<String>,
        serving: JoinHandle<()>,
    }

    /// Reads a request's head off `socket`.
    fn head(socket: &mut impl std::io::Read) -> String {
        let mut head = Vec::new();
        let mut byte = [0; 1];
        while !head.ends_with(b"\r\n\r\n") && socket.read(&mut byte).unwrap_or(0) == 1 {
            head.push(byte[0]);
        }
        String::from_utf8(head).unwrap()
    }

    impl Mojang {
        /// A server whose answer `write` writes. It gives up when nobody
        /// takes it, so a test that stops reading doesn't keep it.
        pub(crate) fn new(write: impl FnOnce(&mut TcpStream) + Send + 'static) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = format!("http://{}/client.jar", listener.local_addr().unwrap());
            let (ask, asked) = mpsc::channel();
            let serving = std::thread::spawn(move || {
                let (mut socket, _) = listener.accept().unwrap();
                socket.set_read_timeout(Some(PATIENT.whole)).unwrap();
                socket.set_write_timeout(Some(PATIENT.whole)).unwrap();
                let _ = ask.send(head(&mut socket));
                write(&mut socket);
            });
            Self {
                address,
                asked,
                serving,
            }
        }

        /// A server that answers `status` with `body` and says its length.
        pub(crate) fn answering(status: &str, body: &[u8]) -> Self {
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            let answer = [head.as_bytes(), body].concat();
            Self::new(move |socket| {
                let _ = socket.write_all(&answer);
            })
        }

        /// The source that asks this server.
        pub(crate) fn source(&self, patience: Patience) -> Source {
            Source {
                address: self.address.clone(),
                patience,
                https_only: false,
            }
        }

        /// Waits until the connection was closed from the other side or the
        /// answer was written, and no longer than the client would wait.
        /// Off the test's one thread, which the client closes it on.
        pub(crate) async fn ends(self) {
            let joined = tokio::task::spawn_blocking(move || self.serving.join());
            let ended = tokio::time::timeout(PATIENT.silence, joined).await;
            ended.expect("the connection stays open").unwrap().unwrap();
        }
    }

    /// Installs the app's TLS provider; another test of the process may have.
    pub(crate) fn tls() {
        let _ = crate::startup::install_crypto_provider();
    }

    async fn fetch(server: &Mojang, size: usize) -> Result<Vec<u8>, TexturesFailure> {
        tls();
        server.source(PATIENT).fetch(size, |_| {}).await
    }

    #[test]
    fn the_jar_comes_from_mojangs_server_over_https() {
        let address = tauri::Url::parse(CLIENT_JAR).unwrap();

        assert_eq!(address.scheme(), "https");
        assert_eq!(address.host_str(), Some("piston-data.mojang.com"));
        assert_eq!(address.port(), None);
    }

    /// The bounds the app runs with, which the tests replace.
    #[test]
    fn the_shipped_patience_is_this() {
        let Patience {
            connect,
            silence,
            whole,
        } = Patience::REAL;

        assert_eq!(
            [connect, silence, whole].map(|time| time.as_secs()),
            [5, 20, 900]
        );
    }

    #[tokio::test]
    async fn the_bytes_come_with_their_progress_and_the_request_says_nothing_of_the_person() {
        tls();
        let server = Mojang::answering("200 OK", b"the jar");
        let told = Mutex::new(Vec::new());

        let bytes = server
            .source(PATIENT)
            .fetch(7, |done| told.lock().unwrap().push(done))
            .await
            .unwrap();

        assert_eq!(bytes, b"the jar");
        assert_eq!(told.lock().unwrap().last(), Some(&7));
        let asked = server.asked.recv().unwrap().to_ascii_lowercase();
        let mut lines: Vec<_> = asked
            .trim_end()
            .lines()
            .map(|line| line.split(':').next().unwrap())
            .collect();
        lines[1..].sort_unstable();
        assert_eq!(lines, ["get /client.jar http/1.1", "accept", "host"]);
    }

    #[rstest]
    #[case::not_there("404 Not Found")]
    #[case::refused("403 Forbidden")]
    #[case::a_part("206 Partial Content")]
    #[case::broken("500 Internal Server Error")]
    #[tokio::test]
    async fn any_answer_but_a_plain_yes_is_no_download(#[case] status: &str) {
        let server = Mojang::answering(status, b"the jar");

        assert_eq!(fetch(&server, 7).await, Err(TexturesFailure::Unreachable));
    }

    /// The second server would be asked if the client followed.
    #[tokio::test]
    async fn an_answer_that_sends_elsewhere_isnt_followed() {
        let other = Mojang::answering("200 OK", b"the jar");
        let to = format!(
            "HTTP/1.1 302 Found\r\nLocation: {}\r\nContent-Length: 0\r\n\r\n",
            other.address
        );
        let server = Mojang::new(move |socket| socket.write_all(to.as_bytes()).unwrap());

        assert_eq!(fetch(&server, 7).await, Err(TexturesFailure::Unreachable));
        assert!(other.asked.try_recv().is_err());
    }

    #[tokio::test]
    async fn plain_http_is_never_asked() {
        tls();
        let server = Mojang::answering("200 OK", b"the jar");
        let source = Source {
            https_only: true,
            ..server.source(PATIENT)
        };

        assert_eq!(
            source.fetch(7, |_| {}).await,
            Err(TexturesFailure::Unreachable)
        );
        assert!(server.asked.try_recv().is_err());
    }

    /// What the server wrote of an answer that's too large before its reader
    /// was gone.
    const PIECE: usize = 64 * 1024;

    /// A server that says no length and writes on until nobody reads.
    fn endless() -> (Mojang, Arc<Mutex<usize>>) {
        let written = Arc::new(Mutex::new(0));
        let count = Arc::clone(&written);
        let server = Mojang::new(move |socket| {
            let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n");
            let piece = vec![7; PIECE];
            while socket.write_all(&piece).is_ok() {
                *count.lock().unwrap() += PIECE;
            }
        });
        (server, written)
    }

    #[tokio::test]
    async fn an_answer_without_end_is_left_at_the_jars_size() {
        let (server, written) = endless();
        let size = 10 * PIECE;

        assert_eq!(
            fetch(&server, size).await,
            Err(TexturesFailure::WrongDownload)
        );

        // It ends because its reader is gone, with what the sockets held.
        server.ends().await;
        assert!(*written.lock().unwrap() >= size);
    }

    /// The body never comes, so only the length it says can end this early.
    #[rstest]
    #[case::more(8)]
    #[case::fewer(6)]
    #[tokio::test]
    async fn an_answer_that_says_another_length_is_refused_before_its_body(#[case] length: usize) {
        let (stay, gone) = mpsc::channel::<()>();
        let server = Mojang::new(move |socket| {
            let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n");
            socket.write_all(head.as_bytes()).unwrap();
            let _ = gone.recv_timeout(PATIENT.whole);
        });

        assert_eq!(fetch(&server, 7).await, Err(TexturesFailure::WrongDownload));
        drop(stay);
    }

    #[tokio::test]
    async fn an_answer_that_ends_early_is_no_download() {
        let cut = Mojang::new(|socket| {
            let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\nthe");
        });
        let short = Mojang::new(|socket| {
            let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nthe");
        });

        assert_eq!(fetch(&cut, 7).await, Err(TexturesFailure::Unreachable));
        assert_eq!(fetch(&short, 7).await, Err(TexturesFailure::WrongDownload));
    }

    /// What a server writes before it falls silent.
    #[rstest]
    #[case::before_the_answer(b"")]
    #[case::in_its_body(b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\nthe")]
    #[tokio::test]
    async fn a_server_that_falls_silent_is_left(#[case] first: &'static [u8]) {
        tls();
        let (stay, gone) = mpsc::channel::<()>();
        let server = Mojang::new(move |socket| {
            let _ = socket.write_all(first);
            let _ = gone.recv_timeout(PATIENT.whole);
        });
        let source = server.source(Patience {
            silence: Duration::from_millis(200),
            ..PATIENT
        });

        let fetched = tokio::time::timeout(PATIENT.silence, source.fetch(7, |_| {})).await;

        assert_eq!(fetched, Ok(Err(TexturesFailure::Unreachable)));
        drop(stay);
    }

    /// Never silent for long, and never done.
    #[tokio::test]
    async fn a_server_that_sends_too_slowly_is_left_at_the_whole_time() {
        tls();
        let (stay, gone) = mpsc::channel::<()>();
        let server = Mojang::new(move |socket| {
            let _ = socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000000\r\n\r\n");
            while gone.recv_timeout(Duration::from_millis(20))
                == Err(mpsc::RecvTimeoutError::Timeout)
                && socket.write_all(b"x").is_ok()
            {}
        });
        let source = server.source(Patience {
            whole: Duration::from_millis(500),
            ..PATIENT
        });

        let fetched = tokio::time::timeout(PATIENT.silence, source.fetch(1_000_000, |_| {})).await;

        assert_eq!(fetched, Ok(Err(TexturesFailure::Unreachable)));
        drop(stay);
    }

    /// A server with a certificate nobody vouches for, over the client the
    /// app uses.
    #[tokio::test]
    async fn a_certificate_windows_doesnt_trust_is_refused() {
        tls();
        let CertifiedKey { cert, signing_key } =
            generate_simple_self_signed(["127.0.0.1".to_owned()]).unwrap();
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![cert.der().clone()],
                PrivatePkcs8KeyDer::from(signing_key.serialize_der()).into(),
            )
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("https://{}/client.jar", listener.local_addr().unwrap());
        let serving = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(PATIENT.whole)).unwrap();
            let mut tls = rustls::ServerConnection::new(Arc::new(config)).unwrap();
            let mut stream = rustls::Stream::new(&mut tls, &mut socket);
            let asked = head(&mut stream);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\nthe jar");
            asked
        });
        let source = Source {
            address,
            patience: PATIENT,
            https_only: true,
        };

        let fetched = source.fetch(7, |_| {}).await;

        assert_eq!(fetched, Err(TexturesFailure::Unreachable));
        assert_eq!(serving.join().unwrap(), "", "the request was sent");
    }
}
