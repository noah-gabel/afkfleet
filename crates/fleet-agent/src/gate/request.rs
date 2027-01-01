//! What the translator may ask a gate, and what the gate replies (ADR-0067,
//! C1).
//!
//! Two requests exist, in version 1 of the protocol between agent, gate and
//! plugin: whether the server speaks this protocol at all, and the offer. The
//! gate takes the few parts it needs out of each, checked and bounded, and
//! writes its own request to the server with them, so nothing the translator
//! sends reaches a server as it came. A gate serves one of each
//! ([`Exchange`]). **The four texts are fixed with the plugin,** and the tests
//! hold them word for word.
//!
//! **A translator may try HTTPS first,** and a gate speaks none: the two share
//! a network of their own. [`read`] takes such a greeting to its end, so that
//! the close that follows is an ordinary one. Closed with bytes unread, the
//! system would reset the connection, which the translator may take for a
//! server that isn't there.

use core::fmt;
use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _};
use zeroize::Zeroizing;

use super::limits::Limits;
use super::sdp;
use crate::http_head::{Head, read_head_after};

/// The path of the question, and the start of an offer's.
pub const PATH: &str = "/v1/join";

/// The header of the first reply that says how the server was reached,
/// `https` or `http`. The translator itself speaks HTTP to the gate, and the
/// login names how the server was reached.
pub const SCHEME_HEADER: &str = "afkfleet-scheme";

/// The most digits and dots of a question's `version`.
const MAX_VERSION: usize = 16;

/// The most digits of a question's `protocol`.
const MAX_PROTOCOL: usize = 6;

/// The most digits of a connection's number.
const MAX_ID: usize = 20;

/// The longest `User-Agent` passed on.
const MAX_USER_AGENT: usize = 128;

/// The first byte of a TLS greeting. No HTTP request starts with it.
const TLS_HANDSHAKE: u8 = 0x16;

/// The most a greeting's TLS record holds (RFC 8446, 5.1).
const MAX_TLS_RECORD: u16 = 1 << 14;

/// What came over one connection.
#[derive(Debug)]
pub enum Asked {
    /// Whether the server speaks this protocol.
    Question(Question),
    /// The offer.
    Offer(Posted),
    /// A TLS greeting, read to its end. It gets no reply.
    TlsGreeting,
    /// The translator closed before it had asked anything.
    Nothing,
}

/// The question's parts that go to the server. The gate holds their form
/// only: the numbers change with each release of the translator's.
#[derive(Clone, PartialEq, Eq)]
pub struct Question {
    version: String,
    protocol: String,
    id: String,
    user_agent: Option<String>,
}

/// An offer as it was posted, not read yet.
pub struct Posted {
    id: String,
    user_agent: Option<String>,
    /// It carries the bot's login, so it's wiped.
    body: Zeroizing<Vec<u8>>,
}

/// Why a request isn't served.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RequestError {
    /// Not a request the gate can read.
    #[error("the translator's request can't be read")]
    BadRequest,
    /// Another path than [`PATH`]'s two.
    #[error("the translator asked for something a gate doesn't have")]
    NotFound,
    /// The wrong method for the path.
    #[error("the translator used another method than the path takes")]
    MethodNotAllowed,
    /// An offer that doesn't say how long it is.
    #[error("the translator's offer doesn't say how long it is")]
    LengthRequired,
    /// An offer over [`Limits::offer_bytes`].
    #[error("the translator's offer is too long")]
    TooLarge,
    /// A head over [`Limits::head_bytes`].
    #[error("the head of the translator's request is too long")]
    HeadTooLarge,
    /// A second question or offer, or an offer before the question.
    #[error("the gate has served that already, or it's too early for it")]
    OutOfTurn,
    /// An offer under another number than the question's.
    #[error("the translator's offer has another number than its question")]
    AnotherConnection,
    /// The connection failed.
    #[error("the translator's connection failed: {0}")]
    Connection(io::ErrorKind),
}

impl RequestError {
    /// The status that says so; none for a connection that's gone.
    #[must_use]
    pub const fn status(self) -> Option<u16> {
        Some(match self {
            Self::BadRequest => 400,
            Self::NotFound => 404,
            Self::MethodNotAllowed => 405,
            Self::OutOfTurn | Self::AnotherConnection => 409,
            Self::LengthRequired => 411,
            Self::TooLarge => 413,
            Self::HeadTooLarge => 431,
            Self::Connection(_) => return None,
        })
    }
}

/// How the server was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scheme {
    /// Over TLS, its certificate checked.
    Https,
    /// Without TLS.
    Http,
}

impl Scheme {
    /// Its name in an address and in [`SCHEME_HEADER`].
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Https => "https",
            Self::Http => "http",
        }
    }
}

/// Reads one request from `stream`, bounded by `limits` in its size. The
/// caller bounds its time.
///
/// # Errors
/// [`RequestError`] for anything but one of the two requests.
pub async fn read<S: AsyncRead + Unpin>(
    stream: &mut S,
    limits: &Limits,
) -> Result<Asked, RequestError> {
    let mut first = [0_u8; 1];
    if !fill(stream, &mut first).await? {
        return Ok(Asked::Nothing);
    }
    if first == [TLS_HANDSHAKE] {
        return tls_greeting(stream).await;
    }
    let (head, rest) = match read_head_after(&first, stream, limits.head_bytes)
        .await
        .map_err(|error| connection(&error))?
    {
        Head::Complete { head, rest } => (head, rest),
        Head::TooLarge => return Err(RequestError::HeadTooLarge),
        Head::Cut => return Ok(Asked::Nothing),
    };
    let head = core::str::from_utf8(&head).map_err(|_| RequestError::BadRequest)?;
    let (target, headers) = parse(head)?;
    match target {
        Target::Question(query) => {
            if headers.chunked || headers.length.unwrap_or(0) > 0 || !rest.is_empty() {
                return Err(RequestError::BadRequest);
            }
            let question = Question::parse(query.unwrap_or_default(), headers.user_agent);
            question
                .map(Asked::Question)
                .ok_or(RequestError::BadRequest)
        }
        Target::Offer(id) => {
            let length = match (headers.length, headers.chunked) {
                (Some(length), false) => length,
                (None, _) => return Err(RequestError::LengthRequired),
                (Some(_), true) => return Err(RequestError::BadRequest),
            };
            if length > limits.offer_bytes {
                return Err(RequestError::TooLarge);
            }
            let mut body = Zeroizing::new(vec![0_u8; length]);
            let (start, missing) = body
                .split_at_mut_checked(rest.len())
                .ok_or(RequestError::BadRequest)?;
            start.copy_from_slice(&rest);
            if !fill(stream, missing).await? {
                return Ok(Asked::Nothing);
            }
            Ok(Asked::Offer(Posted {
                id: id.to_owned(),
                user_agent: headers.user_agent,
                body,
            }))
        }
    }
}

/// Reads a TLS greeting to the end of its record: nothing of it may be left
/// when the connection is closed.
async fn tls_greeting<S: AsyncRead + Unpin>(stream: &mut S) -> Result<Asked, RequestError> {
    let mut header = [0_u8; 4];
    if !fill(stream, &mut header).await? {
        return Ok(Asked::TlsGreeting);
    }
    let [_, _, high, low] = header;
    let length = u16::from_be_bytes([high, low]);
    if length > MAX_TLS_RECORD {
        return Err(RequestError::BadRequest);
    }
    let mut record = vec![0_u8; usize::from(length)];
    fill(stream, &mut record).await?;
    Ok(Asked::TlsGreeting)
}

/// Fills `into` from `stream`: `false` if the client closed before that.
async fn fill<S: AsyncRead + Unpin>(stream: &mut S, into: &mut [u8]) -> Result<bool, RequestError> {
    match stream.read_exact(into).await {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => Ok(false),
        Err(error) => Err(connection(&error)),
    }
}

fn connection(error: &io::Error) -> RequestError {
    RequestError::Connection(error.kind())
}

/// What a request line asks for.
enum Target<'a> {
    /// The question, with its query.
    Question(Option<&'a str>),
    /// To take an offer, under this number.
    Offer(&'a str),
}

/// The headers a gate reads. Every other is ignored, an offer to speak HTTP/2
/// among them.
#[derive(Default)]
struct Headers {
    length: Option<usize>,
    /// `Transfer-Encoding`, which a gate doesn't take.
    chunked: bool,
    user_agent: Option<String>,
}

/// Reads a request's head, its ending blank line cut off.
fn parse(head: &str) -> Result<(Target<'_>, Headers), RequestError> {
    let mut lines = head.split("\r\n");
    let target = request_line(lines.next().unwrap_or_default())?;
    let mut headers = Headers::default();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(RequestError::BadRequest)?;
        let is_name = !name.is_empty()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte));
        let value = value.trim_matches([' ', '\t']);
        if !is_name || value.contains(|letter: char| letter.is_control() && letter != '\t') {
            return Err(RequestError::BadRequest);
        }
        if name.eq_ignore_ascii_case("content-length") {
            let length = sdp::number(value).ok_or(RequestError::BadRequest)?;
            if headers.length.replace(length).is_some() {
                return Err(RequestError::BadRequest);
            }
        } else if name.eq_ignore_ascii_case("transfer-encoding") {
            headers.chunked = true;
        } else if name.eq_ignore_ascii_case("user-agent") {
            let plain = value.bytes().all(|byte| matches!(byte, b' '..=b'~'));
            headers.user_agent =
                ((1..=MAX_USER_AGENT).contains(&value.len()) && plain).then(|| value.to_owned());
        }
    }
    Ok((target, headers))
}

fn request_line(line: &str) -> Result<Target<'_>, RequestError> {
    let mut words = line.split(' ');
    let (Some(method), Some(target), Some("HTTP/1.1"), None) =
        (words.next(), words.next(), words.next(), words.next())
    else {
        return Err(RequestError::BadRequest);
    };
    if !target.starts_with('/') {
        return Err(RequestError::BadRequest);
    }
    let (path, query) = match target.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (target, None),
    };
    if path == PATH {
        return match method {
            "GET" => Ok(Target::Question(query)),
            _ => Err(RequestError::MethodNotAllowed),
        };
    }
    let id = path
        .strip_prefix(PATH)
        .and_then(|behind| behind.strip_prefix('/'))
        .filter(|id| is_digits(id, MAX_ID))
        .ok_or(RequestError::NotFound)?;
    match (method, query) {
        ("POST", None) => Ok(Target::Offer(id)),
        ("POST", Some(_)) => Err(RequestError::BadRequest),
        _ => Err(RequestError::MethodNotAllowed),
    }
}

/// 1 to `most` digits.
fn is_digits(text: &str, most: usize) -> bool {
    (1..=most).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}

impl Question {
    /// Reads the query: its three names in their order, and nothing else.
    fn parse(query: &str, user_agent: Option<String>) -> Option<Self> {
        let mut parts = query.split('&');
        let version = parts.next()?.strip_prefix("version=")?;
        let protocol = parts.next()?.strip_prefix("protocol=")?;
        let id = parts.next()?.strip_prefix("id=")?;
        let is_version = (1..=MAX_VERSION).contains(&version.len())
            && version
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.');
        (parts.next().is_none()
            && is_version
            && is_digits(protocol, MAX_PROTOCOL)
            && is_digits(id, MAX_ID))
        .then(|| Self {
            version: version.to_owned(),
            protocol: protocol.to_owned(),
            id: id.to_owned(),
            user_agent,
        })
    }

    /// The query for the server, without its `?`: the same three parts in the
    /// same order.
    #[must_use]
    pub fn query(&self) -> String {
        format!(
            "version={}&protocol={}&id={}",
            self.version, self.protocol, self.id
        )
    }

    /// The translator's `User-Agent`.
    #[must_use]
    pub fn user_agent(&self) -> Option<&str> {
        self.user_agent.as_deref()
    }
}

/// No part is shown: the texts are the translator's.
impl fmt::Debug for Question {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Question").finish_non_exhaustive()
    }
}

impl Posted {
    /// The connection's number, for the path at the server.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The translator's `User-Agent`.
    #[must_use]
    pub fn user_agent(&self) -> Option<&str> {
        self.user_agent.as_deref()
    }

    /// The offer, for [`Offer::read`](super::offer::Offer::read).
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.body
    }
}

/// How long it is, never what it says: it carries the bot's login.
impl fmt::Debug for Posted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Posted")
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// What a gate has served: one question, then one offer, and nothing after
/// it.
#[derive(Clone, Default, PartialEq, Eq)]
pub enum Exchange {
    /// Nothing yet.
    #[default]
    Fresh,
    /// The question, with the number it named.
    Questioned(String),
    /// The question and the offer.
    Offered,
}

/// How far it is, without the number.
impl fmt::Debug for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Fresh => "Fresh",
            Self::Questioned(_) => "Questioned",
            Self::Offered => "Offered",
        })
    }
}

impl Exchange {
    /// Takes the question.
    ///
    /// # Errors
    /// [`RequestError::OutOfTurn`] unless nothing was served yet.
    pub fn question(&mut self, question: &Question) -> Result<(), RequestError> {
        if *self != Self::Fresh {
            return Err(RequestError::OutOfTurn);
        }
        *self = Self::Questioned(question.id.clone());
        Ok(())
    }

    /// Takes the offer.
    ///
    /// # Errors
    /// [`RequestError::OutOfTurn`] unless the question alone was served, and
    /// [`RequestError::AnotherConnection`] for another number than its.
    pub fn offer(&mut self, posted: &Posted) -> Result<(), RequestError> {
        match self {
            Self::Questioned(id) if *id == posted.id => {
                *self = Self::Offered;
                Ok(())
            }
            Self::Questioned(_) => Err(RequestError::AnotherConnection),
            Self::Fresh | Self::Offered => Err(RequestError::OutOfTurn),
        }
    }
}

/// The reply to a question the server said yes to: an empty body, and how the
/// server was reached.
#[must_use]
pub fn yes(scheme: Scheme) -> Vec<u8> {
    reply(
        200,
        &format!("{SCHEME_HEADER}: {}\r\n", scheme.as_str()),
        "",
    )
}

/// The reply to the offer: `answer`, as the gate wrote it.
#[must_use]
pub fn answer(answer: &str) -> Vec<u8> {
    reply(200, "", answer)
}

/// The reply that refuses, with a server's `status` or the gate's own. A
/// number that says no error becomes 502.
#[must_use]
pub fn no(status: u16) -> Vec<u8> {
    let status = if (400..=599).contains(&status) {
        status
    } else {
        502
    };
    reply(status, "", "")
}

/// A reply, in the one form all have. Its connection serves nothing after it:
/// the translator's client would otherwise keep it for its next request.
fn reply(status: u16, header: &str, body: &str) -> Vec<u8> {
    let phrase = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        502 => "Bad Gateway",
        _ => "Refused",
    };
    format!(
        "HTTP/1.1 {status} {phrase}\r\n{header}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tokio::io::{AsyncWriteExt as _, duplex};

    use super::*;

    // The four texts of the protocol between the gate and the translator
    // (`translator/protocol/`, B). The plugin's tests read the same files.

    /// The question.
    const QUESTION: &str = include_str!("../../../../translator/protocol/question.http");

    /// The gate's yes to it.
    const YES: &str = include_str!("../../../../translator/protocol/question-answered.http");

    /// The offer's head. Its body has 2,214 bytes.
    const OFFER_HEAD: &str = include_str!("../../../../translator/protocol/offer.http");

    /// The gate's reply to the offer.
    const ANSWERED: &str = include_str!("../../../../translator/protocol/offer-answered.http");

    /// One of the four as it is on the wire: a line ends with a line feed in
    /// the file and with CR LF there.
    fn wire(text: &str) -> String {
        text.replace('\n', "\r\n")
    }

    /// A question's target in the right form.
    const TARGET: &str = "/v1/join?version=1.26.70&protocol=2259&id=77";

    /// What [`read`] makes of `sent` from a client that then closes.
    async fn asked(sent: &[u8]) -> Result<Asked, RequestError> {
        asked_in(&[sent], &Limits::default()).await
    }

    /// [`asked`] with each part written on its own.
    async fn asked_in(parts: &[&[u8]], limits: &Limits) -> Result<Asked, RequestError> {
        let (mut client, mut server) = duplex(256 * 1024);
        let reading = read(&mut server, limits);
        let writing = async {
            for part in parts {
                client.write_all(part).await.unwrap();
                tokio::task::yield_now().await;
            }
            client.shutdown().await.unwrap();
        };
        tokio::join!(reading, writing).0
    }

    fn post(id: &str, headers: &str, body: &str) -> String {
        format!("POST /v1/join/{id} HTTP/1.1\r\n{headers}\r\n{body}")
    }

    fn posted(result: Result<Asked, RequestError>) -> Posted {
        match result {
            Ok(Asked::Offer(posted)) => posted,
            other => panic!("expected an offer, got {other:?}"),
        }
    }

    fn question(result: Result<Asked, RequestError>) -> Question {
        match result {
            Ok(Asked::Question(question)) => question,
            other => panic!("expected a question, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn the_question_is_read_and_asked_on_with_the_same_three_parts() {
        let question = question(asked(wire(QUESTION).as_bytes()).await);

        assert_eq!(
            question.query(),
            "version=1.26.70&protocol=2259&id=1234567890123456789"
        );
        assert_eq!(question.user_agent(), None);
    }

    /// The numbers are a release's. The gate knows their form only.
    #[tokio::test]
    async fn the_longest_parts_are_asked_on() {
        let query = format!(
            "version={}&protocol=999999&id={}",
            "1.26.70.12345678",
            "9".repeat(20)
        );
        let sent = format!("GET /v1/join?{query} HTTP/1.1\r\n\r\n");

        assert_eq!(question(asked(sent.as_bytes()).await).query(), query);
    }

    /// What Java's HTTP client adds by itself when nobody turns it off.
    #[tokio::test]
    async fn an_offer_to_speak_http_2_is_ignored() {
        let sent = format!(
            "GET {TARGET} HTTP/1.1\r\nConnection: Upgrade, HTTP2-Settings\r\n\
             Host: 192.0.2.2:40001\r\nHTTP2-Settings: AAEAAEAAAAIAAAAB\r\nUpgrade: h2c\r\n\
             User-Agent: Java-http-client/21.0.5\r\nAccept: application/json\r\n\r\n"
        );

        let question = question(asked(sent.as_bytes()).await);

        assert_eq!(question.query(), "version=1.26.70&protocol=2259&id=77");
        assert_eq!(question.user_agent(), Some("Java-http-client/21.0.5"));
    }

    #[rstest]
    #[case::no_query("/v1/join")]
    #[case::an_empty_query("/v1/join?")]
    #[case::one_missing("/v1/join?version=1.26.70&id=77")]
    #[case::another_order("/v1/join?protocol=2259&version=1.26.70&id=77")]
    #[case::one_more("/v1/join?version=1.26.70&protocol=2259&id=77&x=1")]
    #[case::one_twice("/v1/join?version=1.26.70&protocol=2259&id=77&id=78")]
    #[case::an_empty_version("/v1/join?version=&protocol=2259&id=77")]
    #[case::a_long_version("/v1/join?version=1.26.70.123456789&protocol=2259&id=77")]
    #[case::a_version_with_a_letter("/v1/join?version=1.26.70b&protocol=2259&id=77")]
    #[case::an_escaped_version("/v1/join?version=1%2E26&protocol=2259&id=77")]
    #[case::a_long_protocol("/v1/join?version=1.26.70&protocol=1234567&id=77")]
    #[case::a_protocol_with_a_dot("/v1/join?version=1.26.70&protocol=22.59&id=77")]
    #[case::a_long_id("/v1/join?version=1.26.70&protocol=2259&id=123456789012345678901")]
    #[case::a_signed_id("/v1/join?version=1.26.70&protocol=2259&id=-77")]
    #[case::an_id_in_other_digits("/v1/join?version=1.26.70&protocol=2259&id=\u{0661}")]
    #[tokio::test]
    async fn a_question_in_another_form_is_refused(#[case] target: &str) {
        let sent = format!("GET {target} HTTP/1.1\r\nHost: a\r\n\r\n");

        assert_eq!(
            asked(sent.as_bytes()).await.unwrap_err(),
            RequestError::BadRequest
        );
    }

    #[tokio::test]
    async fn the_offer_is_read_with_its_number() {
        let body = format!("v=0\r\n{}", "a".repeat(2209));

        let posted = posted(asked(format!("{}{body}", wire(OFFER_HEAD)).as_bytes()).await);

        assert_eq!(posted.id(), "1234567890123456789");
        assert_eq!(posted.body(), body.as_bytes());
        assert_eq!(posted.user_agent(), None);
    }

    /// However the network cuts it: byte for byte, or in the middle of the
    /// blank line or the body.
    #[rstest]
    #[case::in_the_first_word(3)]
    #[case::behind_the_first_byte(1)]
    #[case::in_the_blank_line(63)]
    #[case::in_the_body(70)]
    #[tokio::test]
    async fn an_offer_that_comes_in_parts_is_read_whole(#[case] at: usize) {
        let text = post(
            "77",
            "Content-Length: 12\r\nUser-Agent: a\r\n",
            "v=0\r\nm=app\r\n",
        );
        let (first, rest) = text.as_bytes().split_at(at);

        let posted = posted(asked_in(&[first, rest], &Limits::default()).await);

        assert_eq!(posted.body(), b"v=0\r\nm=app\r\n");
    }

    #[rstest]
    #[case::the_root("GET / HTTP/1.1\r\n\r\n", RequestError::NotFound)]
    #[case::the_metrics("GET /metrics HTTP/1.1\r\n\r\n", RequestError::NotFound)]
    #[case::a_path_below("GET /v1/join/ HTTP/1.1\r\n\r\n", RequestError::NotFound)]
    #[case::a_path_that_climbs("GET /v1/join/../../x HTTP/1.1\r\n\r\n", RequestError::NotFound)]
    #[case::an_escaped_path("GET /v1%2Fjoin HTTP/1.1\r\n\r\n", RequestError::NotFound)]
    #[case::another_address(
        "GET http://10.0.0.1/v1/join HTTP/1.1\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::a_tunnel("CONNECT 10.0.0.1:22 HTTP/1.1\r\n\r\n", RequestError::BadRequest)]
    #[case::a_post_without_a_number(
        "POST /v1/join HTTP/1.1\r\n\r\n",
        RequestError::MethodNotAllowed
    )]
    #[case::a_get_with_a_number("GET /v1/join/7 HTTP/1.1\r\n\r\n", RequestError::MethodNotAllowed)]
    #[case::delete("DELETE /v1/join HTTP/1.1\r\n\r\n", RequestError::MethodNotAllowed)]
    #[case::a_word_as_number(
        "POST /v1/join/abc HTTP/1.1\r\nContent-Length: 1\r\n\r\nv",
        RequestError::NotFound
    )]
    #[case::a_number_too_long(
        "POST /v1/join/184467440737095516150 HTTP/1.1\r\nContent-Length: 1\r\n\r\nv",
        RequestError::NotFound
    )]
    #[case::a_signed_number(
        "POST /v1/join/+7 HTTP/1.1\r\nContent-Length: 1\r\n\r\nv",
        RequestError::NotFound
    )]
    #[case::an_offer_with_a_query(
        "POST /v1/join/7?x=1 HTTP/1.1\r\nContent-Length: 1\r\n\r\nv",
        RequestError::BadRequest
    )]
    #[case::a_fragment(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77#c HTTP/1.1\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::a_space_in_the_query(
        "GET /v1/join?version=1.26.70&protocol=2259&id=7 7 HTTP/1.1\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::http_2(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77 HTTP/2\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::garbage("\u{1}\u{2}\u{3}\r\n\r\n", RequestError::BadRequest)]
    #[case::a_header_without_a_colon(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77 HTTP/1.1\r\nHost\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::a_folded_header(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77 HTTP/1.1\r\nA: b\r\n c\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::a_space_before_the_colon(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77 HTTP/1.1\r\nHost : a\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::a_line_break_of_its_own(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77 HTTP/1.1\r\nUser-Agent: a\nX: b\r\n\r\n",
        RequestError::BadRequest
    )]
    #[case::a_question_with_a_body(
        "GET /v1/join?version=1.26.70&protocol=2259&id=77 HTTP/1.1\r\nContent-Length: 1\r\n\r\nv",
        RequestError::BadRequest
    )]
    #[case::an_offer_without_a_length(
        "POST /v1/join/7 HTTP/1.1\r\n\r\nv",
        RequestError::LengthRequired
    )]
    #[case::an_offer_in_chunks(
        "POST /v1/join/7 HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n1\r\nv\r\n0\r\n\r\n",
        RequestError::LengthRequired
    )]
    #[case::two_lengths(
        "POST /v1/join/7 HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\nvv",
        RequestError::BadRequest
    )]
    #[case::a_length_and_chunks(
        "POST /v1/join/7 HTTP/1.1\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\nv",
        RequestError::BadRequest
    )]
    #[case::a_signed_length(
        "POST /v1/join/7 HTTP/1.1\r\nContent-Length: +1\r\n\r\nv",
        RequestError::BadRequest
    )]
    #[case::no_number_as_length(
        "POST /v1/join/7 HTTP/1.1\r\nContent-Length: x\r\n\r\nv",
        RequestError::BadRequest
    )]
    #[case::more_than_it_said(
        "POST /v1/join/7 HTTP/1.1\r\nContent-Length: 1\r\n\r\nvv",
        RequestError::BadRequest
    )]
    #[tokio::test]
    async fn only_the_two_requests_are_taken(#[case] sent: &str, #[case] expected: RequestError) {
        assert_eq!(asked(sent.as_bytes()).await.unwrap_err(), expected);
    }

    /// Its name isn't needed, so a strange one only isn't passed on.
    #[rstest]
    #[case::too_long(&"a".repeat(129))]
    #[case::another_script("Jävä")]
    #[case::empty("")]
    #[tokio::test]
    async fn a_strange_user_agent_isnt_passed_on(#[case] name: &str) {
        let sent = format!("GET {TARGET} HTTP/1.1\r\nUser-Agent: {name}\r\n\r\n");

        assert_eq!(question(asked(sent.as_bytes()).await).user_agent(), None);
    }

    /// Refused by what it says of itself, before a byte of it is waited for.
    #[tokio::test]
    async fn an_offer_above_the_limit_gets_413() {
        let (mut client, mut server) = duplex(1024);
        let text = post("7", "Content-Length: 32769\r\n", "");
        client.write_all(text.as_bytes()).await.unwrap();

        let error = read(&mut server, &Limits::default()).await.unwrap_err();

        assert_eq!(error, RequestError::TooLarge);
        assert_eq!(error.status(), Some(413));
    }

    #[tokio::test]
    async fn an_offer_of_exactly_the_limit_is_read() {
        let body = "v".repeat(32 * 1024);

        let read = asked(post("7", "Content-Length: 32768\r\n", &body).as_bytes()).await;

        assert_eq!(posted(read).body().len(), 32 * 1024);
    }

    #[tokio::test]
    async fn a_head_over_the_limit_is_refused() {
        let sent = format!("GET {TARGET} HTTP/1.1\r\nX: {}\r\n\r\n", "a".repeat(9000));

        assert_eq!(
            asked(sent.as_bytes()).await.unwrap_err(),
            RequestError::HeadTooLarge
        );
    }

    #[rstest]
    #[case::nothing("")]
    #[case::a_part_of_the_head("GET /v1/jo")]
    #[case::a_part_of_the_body("POST /v1/join/7 HTTP/1.1\r\nContent-Length: 9\r\n\r\nv=0")]
    #[tokio::test]
    async fn a_translator_that_closes_early_asked_nothing(#[case] sent: &str) {
        assert!(matches!(asked(sent.as_bytes()).await, Ok(Asked::Nothing)));
    }

    /// One TLS record of `length` bytes behind its header.
    fn greeting(length: u16) -> Vec<u8> {
        let mut record = vec![0x16, 3, 1];
        record.extend(length.to_be_bytes());
        record.resize(5 + usize::from(length), 0x5a);
        record
    }

    /// Whatever stood unread would turn the close into a reset.
    #[rstest]
    #[case::at_once(&[1800])]
    #[case::behind_its_first_byte(&[1])]
    #[case::in_its_header(&[3, 900])]
    #[tokio::test]
    async fn a_tls_greeting_is_read_to_its_end(#[case] cuts: &[usize]) {
        let (mut client, mut server) = duplex(64 * 1024);
        let record = greeting(1700);
        let reading = async {
            let asked = read(&mut server, &Limits::default()).await;
            // Nothing of it is left: the next byte is the one behind it.
            (asked, server.read_u8().await.unwrap())
        };
        let writing = async {
            let mut rest: &[u8] = &record;
            for cut in cuts {
                let (part, behind) = rest.split_at((*cut).min(rest.len()));
                client.write_all(part).await.unwrap();
                tokio::task::yield_now().await;
                rest = behind;
            }
            client.write_all(rest).await.unwrap();
            tokio::task::yield_now().await;
            client.write_all(b"!").await.unwrap();
        };

        let ((asked, next), ()) = tokio::join!(reading, writing);

        assert!(matches!(asked, Ok(Asked::TlsGreeting)), "{asked:?}");
        assert_eq!(next, b'!');
    }

    /// Its length is the translator's word, so it's bounded too.
    #[rstest]
    #[case::cut_in_its_header(&[0x16, 3][..], Ok(()))]
    #[case::cut_behind_it(&[0x16, 3, 1, 0, 200, 1, 2][..], Ok(()))]
    #[case::longer_than_a_record(&[0x16, 3, 1, 0xff, 0xff, 1][..], Err(RequestError::BadRequest))]
    #[tokio::test]
    async fn a_greeting_that_isnt_whole_ends_too(
        #[case] sent: &[u8],
        #[case] expected: Result<(), RequestError>,
    ) {
        let asked = asked(sent).await;

        match expected {
            Ok(()) => assert!(matches!(asked, Ok(Asked::TlsGreeting)), "{asked:?}"),
            Err(error) => assert_eq!(asked.unwrap_err(), error),
        }
    }

    /// The question and the offer under `id`.
    async fn both(id: &str) -> (Question, Posted) {
        let get = format!("GET /v1/join?version=1.26.70&protocol=2259&id={id} HTTP/1.1\r\n\r\n");
        let post = post(id, "Content-Length: 3\r\n", "v=0");
        (
            question(asked(get.as_bytes()).await),
            posted(asked(post.as_bytes()).await),
        )
    }

    #[tokio::test]
    async fn a_gate_serves_one_question_and_then_one_offer() {
        let (question, offer) = both("77").await;
        let mut exchange = Exchange::default();

        assert_eq!(
            exchange.offer(&offer),
            Err(RequestError::OutOfTurn),
            "too early"
        );
        assert_eq!(exchange.question(&question), Ok(()));
        assert_eq!(exchange.question(&question), Err(RequestError::OutOfTurn));
        assert_eq!(exchange.offer(&offer), Ok(()));
        assert_eq!(exchange.offer(&offer), Err(RequestError::OutOfTurn));
        assert_eq!(exchange.question(&question), Err(RequestError::OutOfTurn));
    }

    #[tokio::test]
    async fn an_offer_under_another_number_is_refused_and_takes_no_turn() {
        let (question, offer) = both("77").await;
        let (_, another) = both("78").await;
        let mut exchange = Exchange::default();
        exchange.question(&question).unwrap();

        assert_eq!(
            exchange.offer(&another),
            Err(RequestError::AnotherConnection)
        );
        assert_eq!(exchange.offer(&offer), Ok(()));
    }

    #[rstest]
    #[case::bad_request(RequestError::BadRequest, Some(400))]
    #[case::not_found(RequestError::NotFound, Some(404))]
    #[case::method(RequestError::MethodNotAllowed, Some(405))]
    #[case::out_of_turn(RequestError::OutOfTurn, Some(409))]
    #[case::another_connection(RequestError::AnotherConnection, Some(409))]
    #[case::length(RequestError::LengthRequired, Some(411))]
    #[case::too_large(RequestError::TooLarge, Some(413))]
    #[case::head(RequestError::HeadTooLarge, Some(431))]
    #[case::connection(RequestError::Connection(io::ErrorKind::ConnectionReset), None)]
    fn each_error_has_its_status(#[case] error: RequestError, #[case] status: Option<u16>) {
        assert_eq!(error.status(), status);
    }

    #[test]
    fn a_yes_names_how_the_server_was_reached() {
        let yes_over_https = wire(YES);

        assert_eq!(
            String::from_utf8(yes(Scheme::Https)).unwrap(),
            yes_over_https
        );
        assert_eq!(
            String::from_utf8(yes(Scheme::Http)).unwrap(),
            yes_over_https.replace("https", "http")
        );
    }

    #[test]
    fn the_answer_goes_out_in_the_protocols_form() {
        assert_eq!(
            String::from_utf8(answer("v=0\r\n")).unwrap(),
            wire(ANSWERED)
        );
    }

    #[rstest]
    #[case::not_found(404, "HTTP/1.1 404 Not Found\r\n")]
    #[case::a_second_offer(409, "HTTP/1.1 409 Conflict\r\n")]
    #[case::one_without_a_phrase_here(499, "HTTP/1.1 499 Refused\r\n")]
    #[case::the_last(599, "HTTP/1.1 599 Refused\r\n")]
    #[case::a_yes_is_none(200, "HTTP/1.1 502 Bad Gateway\r\n")]
    #[case::a_redirect_is_none(302, "HTTP/1.1 502 Bad Gateway\r\n")]
    #[case::no_status_at_all(600, "HTTP/1.1 502 Bad Gateway\r\n")]
    fn a_no_has_a_status_that_says_so_and_no_body(#[case] status: u16, #[case] line: &str) {
        assert_eq!(
            String::from_utf8(no(status)).unwrap(),
            format!("{line}Content-Length: 0\r\nConnection: close\r\n\r\n")
        );
    }

    #[tokio::test]
    async fn no_debug_and_no_error_repeats_a_part_of_a_request() {
        let text = post(
            "987654",
            "Content-Length: 10\r\nUser-Agent: SECRET\r\n",
            "LOGINTOKEN",
        );
        let offer = asked(text.as_bytes()).await;
        let question =
            asked(b"GET /v1/join?version=1.26.70&protocol=2259&id=987654 HTTP/1.1\r\n\r\n").await;
        let refused = asked(b"GET /SECRET HTTP/1.1\r\n\r\n").await;

        let said = format!(
            "{offer:?} {question:?} {refused:?} {}",
            refused.as_ref().unwrap_err()
        );

        assert!(said.contains("Posted"), "{said}");
        assert!(said.contains("Question"), "{said}");
        for hidden in ["LOGINTOKEN", "SECRET", "987654"] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
    }
}
