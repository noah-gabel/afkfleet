//! One gate's run (ADR-0073): the translator's question and its offer, the
//! server's answer, and then the relays until the game is over.
//!
//! - **The first thing that goes wrong ends the gate.** It's good for one
//!   attempt, so a translator that was told no doesn't come back to it, and a
//!   gate at which two ask serves neither.
//! - **Why it ends is stored before the translator is sent a status**
//!   ([`Serving::refuse`]), so it's there as soon as the bot's connection
//!   fails. The status itself may be lost: a connection that's closed with
//!   bytes unread is reset. An end without a status (the translator is too
//!   slow, connects too often or is gone, or the agent stops) closes the
//!   connection first and is stored right after, with no wait in between.
//! - **Every wait has a bound:** [`Limits::wait`] for the translator's first
//!   connection, [`Limits::exchange`] from there to the answer,
//!   [`Limits::reply`] for writing a reply.
//! - Connections are served one after the other, and only the translator's:
//!   any other is closed unread and counts for nothing.

use core::future::Future;
use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::Arc;

use fleet_core::value::ServerAddress;
use tokio::io::{AsyncWrite, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_util::sync::CancellationToken;
use tracing::{Instrument as _, info, warn};

use super::address::{AddressRules, Lookup, Target};
use super::client::{Client, Way};
use super::error::{GateEnd, OpenError, Refusal, Tally, TranslatorFault};
use super::limits::Limits;
use super::metrics::{Counted, refused};
use super::offer::Offer;
use super::relay::{NotOpened, Relaying, Sender, Unanswered};
use super::request::{self, Asked, Exchange, Posted, Question, RequestError, Scheme};
use super::route;
use crate::metrics_endpoint::is_one_connections;

/// Everything one gate's run needs.
pub(super) struct Serving<L> {
    pub(super) client: Arc<Client<L>>,
    pub(super) rules: AddressRules,
    pub(super) server: ServerAddress,
    /// Who may connect and send: nobody else.
    pub(super) translator: IpAddr,
    /// Where the gate listens.
    pub(super) agent: IpAddr,
    pub(super) limits: Limits,
    /// Where the end is stored, once.
    pub(super) end: watch::Sender<Option<GateEnd>>,
    /// Counts the gate until this is dropped.
    pub(super) _counted: Counted,
}

/// What was served so far.
#[derive(Default)]
struct Served {
    exchange: Exchange,
    /// Set by the server's yes, and used up by the offer.
    way: Option<Way>,
}

/// The relays of an answer, and who may send into them.
struct Open {
    relays: Vec<Relaying>,
    translator: Sender,
}

impl<L: Lookup + 'static> Serving<L> {
    /// Serves the gate until it's over or `stop` is cancelled.
    pub(super) async fn run(self, listener: TcpListener, stop: CancellationToken) {
        let end = tokio::select! {
            biased;
            // Cancel-safe: waiting for the token loses nothing.
            () = stop.cancelled() => GateEnd::Stopped,
            // Dropped by the stop, with its sockets and its relays, as meant.
            end = self.serve(listener) => end,
        };
        self.store(end);
    }

    /// Stores why the gate ends, unless that's known already.
    fn store(&self, end: GateEnd) {
        let is_first = self.end.send_if_modified(|stored| {
            let is_first = stored.is_none();
            stored.get_or_insert(end);
            is_first
        });
        if is_first {
            info!(reason = end.as_str(), detail = %end, "a gate to a Bedrock server ended");
        }
    }

    async fn serve(&self, listener: TcpListener) -> GateEnd {
        let open = match self.exchange(&listener).await {
            Ok(open) => open,
            Err(end) => return end,
        };
        // Its port is closed from here on: a gate serves one offer.
        drop(listener);
        let mut relays = JoinSet::new();
        for relay in open.relays {
            relays.spawn(
                relay
                    .run(open.translator.clone(), self.limits)
                    .in_current_span(),
            );
        }
        // Each ends by itself when it falls silent, so this needs no timeout.
        while relays.join_next().await.is_some() {}
        GateEnd::Silent
    }

    /// The question and the offer, up to the answer.
    async fn exchange(&self, listener: &TcpListener) -> Result<Open, GateEnd> {
        let first = timeout(self.limits.wait, self.translators_next(listener))
            .await
            .map_err(|_elapsed| GateEnd::NeverUsed)??;
        let deadline = Instant::now() + self.limits.exchange;
        let mut first = Some(first);
        let mut served = Served::default();
        for _ in 0..self.limits.connections {
            let stream = match first.take() {
                Some(first) => first,
                None => timeout_at(deadline, self.translators_next(listener))
                    .await
                    .map_err(|_elapsed| GateEnd::Translator(TranslatorFault::TooSlow))??,
            };
            if let Some(open) = self.turn(stream, &mut served, deadline).await? {
                return Ok(open);
            }
        }
        Err(GateEnd::Translator(TranslatorFault::TooManyConnections))
    }

    /// The translator's next connection. The caller bounds the time.
    async fn translators_next(&self, listener: &TcpListener) -> Result<TcpStream, GateEnd> {
        loop {
            match listener.accept().await {
                Ok((stream, from)) if from.ip().to_canonical() == self.translator => {
                    return Ok(stream);
                }
                // A stranger's: closed unread.
                Ok(_) => {}
                Err(error) if is_one_connections(&error) => {}
                Err(error) => return Err(GateEnd::Broken(error.kind())),
            }
        }
    }

    /// Serves one connection and closes it: the relays once the offer was
    /// answered, nothing while there's more to come. It takes the connection,
    /// since a translator that got no reply waits for the close before it
    /// connects again.
    async fn turn(
        &self,
        mut stream: TcpStream,
        served: &mut Served,
        deadline: Instant,
    ) -> Result<Option<Open>, GateEnd> {
        let asked = timeout_at(deadline, request::read(&mut stream, &self.limits))
            .await
            .map_err(|_elapsed| GateEnd::Translator(TranslatorFault::TooSlow))?;
        let result = match asked {
            Ok(Asked::TlsGreeting | Asked::Nothing) | Err(RequestError::Connection(_)) => {
                return Ok(None);
            }
            Ok(Asked::Question(question)) => self
                .question(served, &question, deadline)
                .await
                .map(|scheme| (request::yes(scheme), None)),
            Ok(Asked::Offer(posted)) => self
                .offer(served, &posted, deadline)
                .await
                .map(|(answer, open)| (request::answer(&answer), Some(open))),
            Err(error) => Err(error.into()),
        };
        match result {
            Ok((reply, open)) => {
                self.reply(&mut stream, &reply)
                    .await
                    .map_err(|kind| GateEnd::from(RequestError::Connection(kind)))?;
                Ok(open)
            }
            Err(end) => {
                self.refuse(&mut stream, end).await;
                Err(end)
            }
        }
    }

    /// Asks the server the translator's question.
    async fn question(
        &self,
        served: &mut Served,
        question: &Question,
        deadline: Instant,
    ) -> Result<Scheme, GateEnd> {
        served.exchange.question(question)?;
        let asking = self.client.ask(&self.rules, &self.server, question);
        let way = self.asked(asking, deadline).await?;
        let scheme = way.scheme();
        if scheme == Scheme::Http {
            warn!(
                "the Bedrock server speaks no TLS: the bot's login goes to it over plain HTTP, which [translator] require_https refuses"
            );
        }
        served.way = Some(way);
        Ok(scheme)
    }

    /// Takes the offer to the server, and opens a relay to each address of its
    /// answer that may be dialled.
    async fn offer(
        &self,
        served: &mut Served,
        posted: &Posted,
        deadline: Instant,
    ) -> Result<(String, Open), GateEnd> {
        served.exchange.offer(posted)?;
        let offer = Offer::read(posted.body(), &self.limits)
            .map_err(|error| GateEnd::Translator(TranslatorFault::Offer(error)))?;
        // The exchange lets no offer through before the server's yes, which
        // set it.
        let way = served
            .way
            .take()
            .ok_or(GateEnd::from(RequestError::OutOfTurn))?;
        let scheme = way.scheme();
        let offering = self
            .client
            .offer(&self.rules, &self.server, way, posted, &offer);
        let replied = self.asked(offering, deadline).await?;
        let (answer, judged) = replied
            .judged(&self.rules, &self.limits)
            .and_then(|(answer, judged)| {
                let judged = judged
                    .away_from_home(route::is_home)
                    .map_err(Refusal::NoAddressLeft)?;
                Ok((answer, judged))
            })
            .map_err(|refusal| {
                if let Refusal::NoAddressLeft(left) = refusal {
                    tell_refused(&left.tally);
                }
                GateEnd::Refused(refusal)
            })?;
        tell_refused(&judged.tally);
        let relays = self.open(&judged.targets).await?;
        info!(
            scheme = scheme.as_str(),
            addresses = relays.len(),
            refused = judged.tally.refused(),
            "the way to a bot's Bedrock server is open"
        );
        let written: Vec<_> = relays.iter().map(Relaying::written).collect();
        let translator = Sender {
            address: self.translator,
            ports: offer.ports().into(),
        };
        Ok((answer.written(&written), Open { relays, translator }))
    }

    /// Opens a relay to each of the `targets` there is a way to.
    async fn open(&self, targets: &[Target]) -> Result<Vec<Relaying>, GateEnd> {
        let mut relays = Vec::with_capacity(targets.len());
        let mut addresses: HashMap<IpAddr, Unanswered> = HashMap::new();
        for target in targets {
            let unanswered = addresses
                .entry(target.socket().ip())
                .or_insert_with(|| Unanswered::new(&self.limits))
                .clone();
            match Relaying::open(self.agent, target, unanswered).await {
                Ok(relay) => relays.push(relay),
                Err(NotOpened::NoWay) => {}
                Err(NotOpened::NoSocket(kind)) => return Err(GateEnd::Broken(kind)),
            }
        }
        if relays.is_empty() {
            return Err(GateEnd::Refused(Refusal::NoRoute));
        }
        Ok(relays)
    }

    /// What the server said to `asking`, by the `deadline`.
    async fn asked<T>(
        &self,
        asking: impl Future<Output = Result<T, Refusal>>,
        deadline: Instant,
    ) -> Result<T, GateEnd> {
        let said = timeout_at(deadline, asking)
            .await
            .unwrap_or(Err(Refusal::TimedOut));
        said.map_err(|refusal| {
            if let Refusal::NotDialled(error) = refusal {
                tell_blocked(&self.server, &error);
            }
            GateEnd::Refused(refusal)
        })
    }

    /// Stores why the gate ends, and only then tells the translator that it
    /// does: the one place that refuses it anything.
    async fn refuse<S: AsyncWrite + Unpin>(&self, stream: &mut S, end: GateEnd) {
        self.store(end);
        if let Some(status) = end.status() {
            // A translator that's gone needs no status.
            let _gone = self.reply(stream, &request::no(status)).await;
        }
    }

    /// Writes a reply and ends the connection's own direction.
    async fn reply<S: AsyncWrite + Unpin>(
        &self,
        stream: &mut S,
        reply: &[u8],
    ) -> Result<(), io::ErrorKind> {
        timeout(self.limits.reply, async {
            stream.write_all(reply).await?;
            stream.shutdown().await
        })
        .await
        .map_err(|_elapsed| io::ErrorKind::TimedOut)?
        .map_err(|error| error.kind())
    }
}

/// One line for a server whose address may not be dialled, as for a Java bot.
pub(super) fn tell_blocked(server: &ServerAddress, error: &OpenError) {
    if let OpenError::Blocked { address, refusal } = error {
        warn!(
            %server,
            %address,
            %refusal,
            "a Bedrock server's address is refused: it's never dialled"
        );
    }
}

/// One line for an answer that names addresses no bot may dial, without any of
/// them. Those the game can't use anyway are no fault.
fn tell_refused(tally: &Tally) {
    let count = tally.refused() - tally.unusable;
    if count == 0 {
        return;
    }
    refused(count);
    let first = tally
        .first_refused
        .map_or_else(|| "it's a name".to_owned(), |refusal| refusal.to_string());
    warn!(
        count,
        first, "a Bedrock server's answer names addresses that no bot may dial: they're left out"
    );
}

#[cfg(test)]
mod tests {
    use core::pin::Pin;
    use core::task::{Context, Poll};

    use fleet_core::net::{PrivateTargets, TargetPolicy};

    use super::super::servers::{Authority, Names, loopback, patient};
    use super::super::{GateSettings, Gates, Roots};
    use super::*;

    /// The translator's end of a connection, which notes at every byte whether
    /// the reason was known by then.
    struct Hears {
        end: watch::Receiver<Option<GateEnd>>,
        knew: Vec<bool>,
    }

    impl AsyncWrite for Hears {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            let known = self.end.borrow().is_some();
            self.knew.push(known);
            Poll::Ready(Ok(bytes.len()))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    /// A bot whose connection fails asks at once why.
    #[tokio::test]
    async fn the_reason_is_stored_before_the_status_is_sent() {
        let targets = TargetPolicy::Checked {
            private: PrivateTargets::default(),
            public: true,
        };
        let names = Arc::new(Names::new(&[]));
        let settings = GateSettings {
            require_https: false,
            roots: Roots::Only(vec![Authority::new().root]),
            limits: patient(),
        };
        let gates = Gates::try_new(&settings, targets, names).unwrap();
        let (end, ended) = watch::channel(None);
        let serving = Serving {
            client: Arc::clone(&gates.client),
            rules: gates.rules.clone(),
            server: "mc.example.com".parse().unwrap(),
            translator: loopback(1),
            agent: loopback(1),
            limits: gates.limits,
            end,
            _counted: Counted::new(ended.clone()),
        };
        let mut stream = Hears {
            end: ended,
            knew: Vec::new(),
        };

        serving
            .refuse(&mut stream, GateEnd::Refused(Refusal::NotBedrock))
            .await;

        assert_eq!(stream.knew, [true]);
    }
}
