//! What asks a Bedrock server for a bot (ADR-0073, K2, K4, K9, K12): the
//! agent's one HTTP client, and what its errors mean.
//!
//! **It dials only what was judged.** For a name the client asks its resolver
//! at every dial, and that is [`Dial`]: the one judged lookup. For an address
//! it asks no resolver, so such an address is judged before its URL is
//! written. It follows no redirect, takes no proxy and keeps no connection.
//!
//! **HTTPS comes first, always.** Plain HTTP follows only when the server took
//! the connection and then showed no TLS: it closed, or what it sent isn't
//! TLS. Never after a certificate that doesn't hold, a TLS alert or a timeout.
//! From here a server that breaks off within the greeting looks like one that
//! never spoke TLS. So the question goes first in plain HTTP too, which holds
//! no login, and only a server that says yes there gets the offer there.
//!
//! **The offer goes the way the question went.** [`Client::ask`] makes a
//! [`Way`], nothing else does, and [`Client::offer`] uses it up. What comes
//! back knows its peer from the connection ([`Replied`]), so the rules on the
//! addresses it names are the ones for the server that really answered.
//!
//! The reader is bounded: an announced length over the limit is refused before
//! a byte is read, and a body that grows past it drops the connection. An
//! offer's bytes in reqwest's and hyper's own buffers can't be wiped, a known
//! limit (as ADR-0018 has it for the server).
//!
//! This is the one module in fleet-agent that names reqwest's client types:
//! clippy.toml bans them everywhere else.
#![expect(
    clippy::disallowed_types,
    reason = "the one place fleet-agent builds and holds a reqwest client (ADR-0073, K12)"
)]

use core::error::Error;
use core::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use fleet_core::account::Edition;
use fleet_core::value::{Host, ServerAddress};
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::{ACCEPT, CONTENT_TYPE, USER_AGENT};
use reqwest::{RequestBuilder, Response, Url};
use rustls::pki_types::CertificateDer;
use secrecy::ExposeSecret as _;

use super::address::{AddressRules, Judged, Lookup};
use super::answer::Answer;
use super::error::{OpenError, Refusal};
use super::limits::Limits;
use super::offer::Offer;
use super::request::{PATH, Posted, Question, Scheme};
use super::route::{self, NoWay};

/// The form an offer and its answer have.
const DESCRIPTION: &str = "application/sdp";

/// Whose certificates a Bedrock server's is checked against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Roots {
    /// The system's, as every other program's. This is an agent's.
    System,
    /// These alone, for a test's own server.
    Only(Vec<CertificateDer<'static>>),
}

/// Why the HTTP client couldn't be built: no TLS setup to use, or no roots.
#[derive(Debug, thiserror::Error)]
#[error("the HTTP client for Bedrock servers can't be built")]
pub struct BuildError(#[source] Box<dyn Error + Send + Sync>);

/// The judged lookup, which the client dials by.
pub(super) struct Dial<L>(Arc<Judging<L>>);

struct Judging<L> {
    lookup: L,
    limits: Limits,
    /// The newest gate's. The client's resolver is told a name and nothing of
    /// the gate that asks. What differs from gate to gate is the translator's
    /// address, and the newest is the one that's true.
    rules: Mutex<AddressRules>,
}

/// The agent's one client for Bedrock servers.
pub(super) struct Client<L> {
    http: reqwest::Client,
    dial: Dial<L>,
    require_https: bool,
}

/// The way on which a server said yes to the question. Only [`Client::ask`]
/// makes one, and the offer uses it up.
pub(super) struct Way(Reached);

enum Reached {
    Https,
    /// At this address, which the offer goes to as well.
    Http(IpAddr),
}

/// What a server answered to the offer, and where it came from. Only
/// [`Client::offer`] makes one, from the connection itself.
pub(super) struct Replied {
    body: Vec<u8>,
    peer: IpAddr,
}

/// What went wrong with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// The server took the connection and showed no TLS.
    NoTls,
    /// Anything else, which plain HTTP never follows.
    Final(Refusal),
}

impl<L> Clone for Dial<L> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<L: Lookup> Dial<L> {
    /// Looks names up with `lookup`, within `limits`, and judges them by
    /// `rules` until a gate brings its own.
    pub(super) fn new(lookup: L, rules: AddressRules, limits: Limits) -> Self {
        Self(Arc::new(Judging {
            lookup,
            limits,
            rules: Mutex::new(rules),
        }))
    }

    /// Judges what the client dials by `rules` from now on.
    pub(super) fn judge_by(&self, rules: AddressRules) {
        *self.0.rules.lock().unwrap_or_else(PoisonError::into_inner) = rules;
    }

    fn rules(&self) -> AddressRules {
        self.0
            .rules
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The addresses of `host` to dial now, by `rules`: looked up anew, judged,
    /// and none that leads back to the agent's own machine.
    ///
    /// # Errors
    /// [`OpenError`], as [`AddressRules::resolve`] and [`left`] have it.
    pub(super) async fn addresses(
        &self,
        rules: &AddressRules,
        host: &Host,
    ) -> Result<Vec<IpAddr>, OpenError> {
        let allowed = rules
            .resolve(&self.0.lookup, host, &self.0.limits)
            .await?
            .into_iter()
            .map(|address| (address, route::from_here(address).map(|_own| ())));
        left(allowed)
    }
}

/// Those of the `allowed` addresses that there is a way to.
fn left(
    allowed: impl Iterator<Item = (IpAddr, Result<(), NoWay>)>,
) -> Result<Vec<IpAddr>, OpenError> {
    let mut left = Vec::new();
    let mut first_refused = None;
    for (address, way) in allowed {
        match way {
            Ok(()) => left.push(address),
            Err(NoWay::Home) => {
                first_refused.get_or_insert(OpenError::ours(address));
            }
            Err(NoWay::Unreachable) => {}
        }
    }
    if left.is_empty() {
        return Err(first_refused.unwrap_or(OpenError::NoRoute));
    }
    Ok(left)
}

impl<L: Lookup + 'static> Resolve for Dial<L> {
    fn resolve(&self, name: Name) -> Resolving {
        let dial = self.clone();
        Box::pin(async move {
            let host = Host::Domain(name.as_str().to_owned());
            let addresses = dial.addresses(&dial.rules(), &host).await?;
            // The URL has the port, which takes the place of this 0.
            let sockets = addresses
                .into_iter()
                .map(|address| SocketAddr::new(address, 0));
            Ok(Box::new(sockets) as Addrs)
        })
    }
}

impl<L: Lookup + 'static> Client<L> {
    /// The client, which dials by `dial`. It reads the system's roots, so it's
    /// built once, when the agent starts.
    ///
    /// # Errors
    /// [`BuildError`] when TLS can't be set up.
    pub(super) fn try_new(
        dial: Dial<L>,
        require_https: bool,
        roots: &Roots,
    ) -> Result<Self, BuildError> {
        let failed = |error: reqwest::Error| BuildError(Box::new(error));
        let builder = reqwest::Client::builder()
            .dns_resolver(dial.clone())
            .connect_timeout(dial.0.limits.connect)
            .https_only(require_https)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .retry(reqwest::retry::never())
            .referer(false)
            .pool_max_idle_per_host(0)
            // Named, though this crate enables none of them: another crate's
            // features would switch them on for the whole build.
            .http1_only()
            .no_gzip()
            .no_brotli()
            .no_zstd()
            .no_deflate();
        let builder = match roots {
            Roots::System => builder,
            Roots::Only(roots) => {
                let roots = roots
                    .iter()
                    .map(|root| reqwest::Certificate::from_der(root))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(failed)?;
                builder.tls_certs_only(roots)
            }
        };
        Ok(Self {
            http: builder.build().map_err(failed)?,
            dial,
            require_https,
        })
    }

    /// The judged lookup.
    pub(super) const fn dial(&self) -> &Dial<L> {
        &self.dial
    }

    /// Asks `server` whether it speaks the game's protocol, judging what is
    /// dialled by `rules`. The caller bounds the time.
    ///
    /// # Errors
    /// [`Refusal`] for a server that says no, or that can't be asked.
    pub(super) async fn ask(
        &self,
        rules: &AddressRules,
        server: &ServerAddress,
        question: &Question,
    ) -> Result<Way, Refusal> {
        let path = format!("{PATH}?{}", question.query());
        let url = self.https(rules, server, &path).await?;
        match self.question(url, question).await {
            Ok(response) => {
                said_yes(&response, Scheme::Https)?;
                return Ok(Way(Reached::Https));
            }
            Err(Failure::Final(refusal)) => return Err(refusal),
            Err(Failure::NoTls) if self.require_https => return Err(Refusal::HttpsRequired),
            Err(Failure::NoTls) => {}
        }
        let addresses = self
            .dial
            .addresses(rules, server.host())
            .await
            .map_err(Refusal::NotDialled)?;
        let mut last = Refusal::Unreachable;
        for address in addresses {
            // The address stands in the URL, and so in `Host`: a server that
            // doesn't know its own name learns there how it's reached.
            let url = url_of(Scheme::Http, &Host::Ip(address), server, &path)?;
            match self.question(url, question).await {
                Ok(response) => {
                    said_yes(&response, Scheme::Http)?;
                    return Ok(Way(Reached::Http(address)));
                }
                Err(failure) => last = failure.refusal(),
            }
        }
        Err(last)
    }

    /// Sends the offer the `way` the question went, and reads what the server
    /// answers. The caller bounds the time.
    ///
    /// # Errors
    /// [`Refusal`] for a server that says no, that can't be asked any more, or
    /// whose answer is too long.
    pub(super) async fn offer(
        &self,
        rules: &AddressRules,
        server: &ServerAddress,
        way: Way,
        posted: &Posted,
        offer: &Offer,
    ) -> Result<Replied, Refusal> {
        let path = format!("{PATH}/{}", posted.id());
        let (scheme, url) = match way.0 {
            Reached::Https => (Scheme::Https, self.https(rules, server, &path).await?),
            Reached::Http(address) => (
                Scheme::Http,
                url_of(Scheme::Http, &Host::Ip(address), server, &path)?,
            ),
        };
        let request = self
            .http
            .post(url)
            .header(CONTENT_TYPE, DESCRIPTION)
            .header(ACCEPT, DESCRIPTION)
            .body(offer.text().expose_secret().to_owned());
        let response = send(request, posted.user_agent())
            .await
            .map_err(Failure::refusal)?;
        said_yes_to_the_offer(&response, scheme)?;
        // Which server answered is the connection's word, never a lookup's: a
        // name may lead to a listed private address and to a public one.
        let peer = response.remote_addr().ok_or(Refusal::NoReply)?.ip();
        let body = read(response, self.dial.0.limits.answer_bytes).await?;
        Ok(Replied { body, peer })
    }

    async fn question(&self, url: Url, question: &Question) -> Result<Response, Failure> {
        let request = self.http.get(url).header(ACCEPT, "application/json");
        send(request, question.user_agent()).await
    }

    /// The HTTPS URL of `path` at `server`. The client asks its resolver about
    /// a name; about an address it asks nobody, so that is judged here.
    async fn https(
        &self,
        rules: &AddressRules,
        server: &ServerAddress,
        path: &str,
    ) -> Result<Url, Refusal> {
        if let Host::Ip(_) = server.host() {
            self.dial
                .addresses(rules, server.host())
                .await
                .map_err(Refusal::NotDialled)?;
        }
        url_of(Scheme::Https, server.host(), server, path)
    }
}

impl Way {
    /// How the server was reached.
    pub(super) const fn scheme(&self) -> Scheme {
        match self.0 {
            Reached::Https => Scheme::Https,
            Reached::Http(_) => Scheme::Http,
        }
    }
}

impl Replied {
    /// Reads the answer, and judges the addresses it names by the peer that
    /// sent it.
    ///
    /// # Errors
    /// [`Refusal`] for what isn't an answer, and for one that names no address
    /// the bot may use.
    pub(super) fn judged(
        &self,
        rules: &AddressRules,
        limits: &Limits,
    ) -> Result<(Answer, Judged), Refusal> {
        let answer = Answer::read(&self.body, limits)?;
        let judged = rules
            .judge(answer.candidates(), self.peer, limits)
            .map_err(Refusal::NoAddressLeft)?;
        Ok((answer, judged))
    }
}

/// How much came, never what it says: it's a stranger's text.
impl fmt::Debug for Replied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Replied")
            .field("bytes", &self.body.len())
            .finish_non_exhaustive()
    }
}

/// `path` at `host`, on the `server`'s port. A URL's reader takes some names
/// for addresses, and the client would dial such a one without asking its
/// resolver. A [`Host`] has no such name, and this holds it.
fn url_of(scheme: Scheme, host: &Host, server: &ServerAddress, path: &str) -> Result<Url, Refusal> {
    let port = server.port_on(Edition::Bedrock);
    let (authority, name) = match host {
        Host::Domain(name) => (format!("{name}:{port}"), Some(name.as_str())),
        Host::Ip(address) => (SocketAddr::new(*address, port).to_string(), None),
    };
    Url::parse(&format!("{}://{authority}{path}", scheme.as_str()))
        .ok()
        .filter(|url| url.domain() == name)
        .ok_or(Refusal::NotDialled(OpenError::Unresolvable))
}

async fn send(request: RequestBuilder, user_agent: Option<&str>) -> Result<Response, Failure> {
    let request = match user_agent {
        Some(user_agent) => request.header(USER_AGENT, user_agent),
        None => request,
    };
    request.send().await.map_err(|error| classify(&error))
}

/// Whether the status of the reply to the question is a yes.
fn said_yes(response: &Response, scheme: Scheme) -> Result<(), Refusal> {
    match response.status().as_u16() {
        404 => Err(Refusal::NotBedrock),
        _ => said_yes_to_the_offer(response, scheme),
    }
}

/// Whether the status of the reply to the offer is a yes.
fn said_yes_to_the_offer(response: &Response, scheme: Scheme) -> Result<(), Refusal> {
    match (response.status().as_u16(), scheme) {
        (200..=299, _) => Ok(()),
        (300..=399, _) => Err(Refusal::Redirected),
        (426, Scheme::Http) => Err(Refusal::TlsRequired),
        (status, _) => Err(Refusal::Status(status)),
    }
}

/// Reads a body of at most `max` bytes.
async fn read(mut response: Response, max: usize) -> Result<Vec<u8>, Refusal> {
    let too_large = Refusal::TooLarge { max };
    let announced = response.content_length().unwrap_or(0);
    if usize::try_from(announced).map_or(true, |announced| announced > max) {
        return Err(too_large);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| classify(&error).refusal())?
    {
        if body.len().saturating_add(chunk.len()) > max {
            // Dropping the response drops its connection: the rest is never
            // read.
            return Err(too_large);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

impl Failure {
    /// The refusal it is where plain HTTP was spoken anyway.
    const fn refusal(self) -> Refusal {
        match self {
            Self::NoTls => Refusal::NoReply,
            Self::Final(refusal) => refusal,
        }
    }
}

/// What a request's error means. The error itself, which may name a URL, isn't
/// kept.
fn classify(error: &reqwest::Error) -> Failure {
    failure_of(error, error.is_connect(), error.is_timeout())
}

/// [`classify`]'s rule, apart from reqwest's error so that tests can drive it.
/// `connecting` says that it happened before the request was sent.
fn failure_of(error: &(dyn Error + 'static), connecting: bool, timed_out: bool) -> Failure {
    let mut timed_out = timed_out;
    let mut broke_off = false;
    for cause in causes(error) {
        if let Some(refused) = cause.downcast_ref::<OpenError>() {
            return Failure::Final(Refusal::NotDialled(*refused));
        }
        if let Some(tls) = cause.downcast_ref::<rustls::Error>() {
            return match tls {
                rustls::Error::InvalidMessage(rustls::InvalidMessage::InvalidContentType)
                    if connecting =>
                {
                    Failure::NoTls
                }
                rustls::Error::InvalidCertificate(_) => Failure::Final(Refusal::Certificate),
                _ => Failure::Final(Refusal::Tls),
            };
        }
        match cause.downcast_ref::<io::Error>().map(io::Error::kind) {
            Some(io::ErrorKind::TimedOut) => timed_out = true,
            Some(
                io::ErrorKind::UnexpectedEof
                | io::ErrorKind::ConnectionReset
                | io::ErrorKind::ConnectionAborted
                | io::ErrorKind::BrokenPipe,
            ) => broke_off = true,
            _ => {}
        }
    }
    match (timed_out, connecting, broke_off) {
        (true, ..) => Failure::Final(Refusal::TimedOut),
        (false, true, true) => Failure::NoTls,
        (false, true, false) => Failure::Final(Refusal::Unreachable),
        (false, false, _) => Failure::Final(Refusal::NoReply),
    }
}

/// `error` and what caused it, one after the other.
fn causes<'a>(error: &'a (dyn Error + 'static)) -> impl Iterator<Item = &'a (dyn Error + 'static)> {
    core::iter::successors(Some(error), |error| cause_of(*error))
}

/// What caused `error`, also inside an `io::Error`: its own `source` skips
/// the error it wraps.
fn cause_of<'a>(error: &'a (dyn Error + 'static)) -> Option<&'a (dyn Error + 'static)> {
    match error
        .downcast_ref::<io::Error>()
        .and_then(io::Error::get_ref)
    {
        Some(inner) => Some(inner),
        None => error.source(),
    }
}

#[cfg(test)]
mod tests {
    use core::time::Duration;

    use fleet_core::net::{PrivateTargets, TargetPolicy};
    use rstest::rstest;

    use super::super::address::Ours;
    use super::super::request::{self, Asked};
    use super::super::samples::{ANSWER, OFFER};
    use super::super::servers::{Authority, Greeting, Names, Server, loopback, reply};
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    fn rules(private: &[&str]) -> AddressRules {
        AddressRules::try_new(
            TargetPolicy::Checked {
                private: PrivateTargets::try_new(
                    private.iter().map(|it| it.parse().unwrap()).collect(),
                )
                .unwrap(),
                public: true,
            },
            Ours {
                agent: ip("172.30.9.2"),
                translator: ip("172.30.9.3"),
            },
        )
        .unwrap()
    }

    // ---- What a failure means ----

    /// An error that wraps another, as reqwest and hyper do.
    #[derive(Debug, thiserror::Error)]
    #[error("wrapped")]
    struct Wrapped(#[source] Box<dyn Error + Send + Sync>);

    fn wrapped(error: impl Into<Box<dyn Error + Send + Sync>>) -> Wrapped {
        Wrapped(error.into())
    }

    fn tls(error: rustls::Error) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, error)
    }

    fn not_tls() -> io::Error {
        tls(rustls::InvalidMessage::InvalidContentType.into())
    }

    #[rstest]
    #[case::not_tls(not_tls(), Failure::NoTls)]
    #[case::closed(io::ErrorKind::UnexpectedEof.into(), Failure::NoTls)]
    #[case::reset(io::ErrorKind::ConnectionReset.into(), Failure::NoTls)]
    #[case::aborted(io::ErrorKind::ConnectionAborted.into(), Failure::NoTls)]
    #[case::broken_pipe(io::ErrorKind::BrokenPipe.into(), Failure::NoTls)]
    #[case::a_certificate(
        tls(rustls::CertificateError::Expired.into()),
        Failure::Final(Refusal::Certificate)
    )]
    #[case::an_alert(
        tls(rustls::Error::AlertReceived(rustls::AlertDescription::HandshakeFailure)),
        Failure::Final(Refusal::Tls)
    )]
    #[case::another_message(
        tls(rustls::InvalidMessage::MessageTooShort.into()),
        Failure::Final(Refusal::Tls)
    )]
    #[case::refused(
        io::ErrorKind::ConnectionRefused.into(),
        Failure::Final(Refusal::Unreachable)
    )]
    #[case::no_way_there(
        io::ErrorKind::NetworkUnreachable.into(),
        Failure::Final(Refusal::Unreachable)
    )]
    #[case::timed_out(io::ErrorKind::TimedOut.into(), Failure::Final(Refusal::TimedOut))]
    #[case::not_allowed(
        io::Error::other(OpenError::TimedOut),
        Failure::Final(Refusal::NotDialled(OpenError::TimedOut))
    )]
    fn a_failure_while_connecting_is_told_apart(
        #[case] error: io::Error,
        #[case] expected: Failure,
    ) {
        assert_eq!(failure_of(&wrapped(error), true, false), expected);
    }

    /// Once the request is out, nothing means "no TLS": it may hold a login.
    #[rstest]
    #[case::not_tls(not_tls(), Refusal::Tls)]
    #[case::closed(io::ErrorKind::UnexpectedEof.into(), Refusal::NoReply)]
    #[case::reset(io::ErrorKind::ConnectionReset.into(), Refusal::NoReply)]
    fn a_failure_after_connecting_never_means_no_tls(
        #[case] error: io::Error,
        #[case] expected: Refusal,
    ) {
        assert_eq!(
            failure_of(&wrapped(error), false, false),
            Failure::Final(expected)
        );
    }

    /// reqwest's own word for a timeout counts, whatever else is in the error:
    /// a broken connection behind it says nothing of TLS.
    #[test]
    fn a_timeout_never_means_no_tls() {
        let error = wrapped(io::Error::from(io::ErrorKind::ConnectionReset));

        assert_eq!(
            failure_of(&error, true, true),
            Failure::Final(Refusal::TimedOut)
        );
    }

    // ---- What is dialled ----

    #[rstest]
    #[case::a_name("mc.example.com", "https://mc.example.com:19132/v1/join")]
    #[case::an_ipv4("192.0.2.10", "https://192.0.2.10:19132/v1/join")]
    #[case::an_ipv6("2001:db8::1", "https://[2001:db8::1]:19132/v1/join")]
    fn a_url_names_the_server_as_it_is(#[case] host: &str, #[case] expected: &str) {
        let server: ServerAddress = host.parse().unwrap();

        let url = url_of(Scheme::Https, server.host(), &server, PATH).unwrap();

        assert_eq!(url.as_str(), expected);
    }

    /// The client would dial these without asking its resolver.
    #[rstest]
    #[case::one_number("2130706433")]
    #[case::hexadecimal("0x7f.0.0.1")]
    #[case::short("127.1")]
    fn a_name_that_a_url_takes_for_an_address_is_never_dialled(#[case] name: &str) {
        let server: ServerAddress = "mc.example.com".parse().unwrap();

        let url = url_of(Scheme::Https, &Host::Domain(name.to_owned()), &server, PATH);

        assert_eq!(
            url.unwrap_err(),
            Refusal::NotDialled(OpenError::Unresolvable)
        );
    }

    #[test]
    fn an_address_of_the_agents_own_machine_is_left_out() {
        let (own, far) = (ip("172.30.9.2"), ip("192.0.2.10"));

        assert_eq!(
            left([(own, Err(NoWay::Home)), (far, Ok(()))].into_iter()),
            Ok(vec![far])
        );
        assert_eq!(
            left([(own, Err(NoWay::Home)), (far, Err(NoWay::Unreachable))].into_iter()),
            Err(OpenError::ours(own))
        );
        assert_eq!(
            left([(far, Err(NoWay::Unreachable))].into_iter()),
            Err(OpenError::NoRoute)
        );
    }

    // ---- Whose answer it is ----

    /// A hostile name leads to a listed private address, where nobody answers,
    /// and to a public one, which answers and names an address of the listed
    /// network. The rules are the public one's.
    #[test]
    fn an_answer_is_judged_by_the_peer_that_sent_it() {
        let rules = rules(&["10.0.0.0/8"]);
        let limits = Limits::default();
        let judged_from = |peer: &str| {
            let body = ANSWER.replace("8.8.8.8 19133", "10.0.0.7 22");
            let replied = Replied {
                body: body.into_bytes(),
                peer: ip(peer),
            };
            replied.judged(&rules, &limits).map(|(_, judged)| {
                judged
                    .targets
                    .iter()
                    .map(|it| it.socket().ip())
                    .collect::<Vec<_>>()
            })
        };

        assert_eq!(judged_from("8.8.8.8"), Ok(vec![ip("8.8.4.4")]));
        assert_eq!(
            judged_from("10.0.0.7"),
            Ok(vec![ip("10.0.0.7"), ip("8.8.4.4")])
        );
    }

    #[test]
    fn no_debug_shows_a_part_of_an_answer() {
        let replied = Replied {
            body: ANSWER.as_bytes().to_vec(),
            peer: ip("8.8.8.8"),
        };

        assert_eq!(
            format!("{replied:?}"),
            format!("Replied {{ bytes: {}, .. }}", ANSWER.len())
        );
    }

    async fn read_question() -> Question {
        let request = b"GET /v1/join?version=1.26.50&protocol=1001&id=42 HTTP/1.1\r\n\r\n";
        match request::read(&mut &request[..], &Limits::default()).await {
            Ok(Asked::Question(question)) => question,
            other => panic!("{other:?}"),
        }
    }

    async fn read_offer() -> Posted {
        let request = format!(
            "POST /v1/join/42 HTTP/1.1\r\nContent-Length: {}\r\n\r\n{OFFER}",
            OFFER.len()
        );
        match request::read(&mut request.as_bytes(), &Limits::default()).await {
            Ok(Asked::Offer(posted)) => posted,
            other => panic!("{other:?}"),
        }
    }

    /// The client asks its resolver about names alone. An address is judged
    /// before its URL is written, for the question and for the offer.
    #[tokio::test]
    async fn an_address_that_isnt_allowed_is_never_dialled() {
        let server = Server::start(SocketAddr::new(loopback(1), 0), Greeting::Says(b""), |_| {
            reply("200 OK", "")
        });
        let (allowed, limits) = (rules(&["127.0.0.0/8"]), Limits::default());
        let names = Arc::new(Names::new(&[]));
        let dial = Dial::new(names, allowed, limits);
        let roots = Roots::Only(vec![Authority::new().root]);
        let client = Client::try_new(dial, false, &roots).unwrap();
        let address: ServerAddress = server.address.to_string().parse().unwrap();
        let posted = read_offer().await;
        let offer = Offer::read(posted.body(), &limits).unwrap();
        // The gate's own rules count, not the ones the resolver has.
        let strict = rules(&[]);

        let asked = client
            .ask(&strict, &address, &read_question().await)
            .await
            .map(|_way| ());
        let offered = client
            .offer(&strict, &address, Way(Reached::Https), &posted, &offer)
            .await
            .map(|_replied| ());

        for refused in [asked, offered] {
            assert!(
                matches!(refused, Err(Refusal::NotDialled(OpenError::Blocked { .. }))),
                "{refused:?}"
            );
        }
        assert_eq!(server.connections(), 0);
    }

    /// The first address the name leads to doesn't answer, and the second
    /// does. The peer is the second, over TLS and without.
    #[rstest]
    #[case::over_tls(true)]
    #[case::over_plain_http(false)]
    #[tokio::test]
    async fn the_peer_is_the_address_that_answered(#[case] tls: bool) {
        let authority = Authority::new();
        let greeting = if tls {
            authority.tls(&["mc.example.com"], 4000)
        } else {
            Greeting::Says(b"")
        };
        let server = Server::start(SocketAddr::new(loopback(1), 0), greeting, |_| {
            reply("200 OK", ANSWER)
        });
        // An address no other test uses: nobody listens there.
        let names = Arc::new(Names::new(&[&[loopback(8), loopback(1)]]));
        let rules = rules(&["127.0.0.0/8"]);
        let limits = Limits {
            connect: Duration::from_secs(10),
            ..Limits::default()
        };
        let client = Client::try_new(
            Dial::new(names, rules.clone(), limits),
            false,
            &Roots::Only(vec![authority.root.clone()]),
        )
        .unwrap();
        let address: ServerAddress = format!("mc.example.com:{}", server.address.port())
            .parse()
            .unwrap();
        let posted = read_offer().await;
        let offer = Offer::read(posted.body(), &limits).unwrap();

        let way = client
            .ask(&rules, &address, &read_question().await)
            .await
            .unwrap();
        let replied = client
            .offer(&rules, &address, way, &posted, &offer)
            .await
            .unwrap();

        assert_eq!(replied.peer, loopback(1));
        assert_eq!(replied.body, ANSWER.as_bytes());
        assert!(server.heard().iter().all(|it| it.tls == tls));
        assert_eq!(server.heard().len(), 2);
    }
}
