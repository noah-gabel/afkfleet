//! Which addresses a gate may dial (ADR-0067, C1; ADR-0019, S46, S69).
//!
//! fleet-core's [`TargetPolicy`] decides, as for every Java bot: never-class
//! addresses never, private ones only when `[control_plane] private_targets`
//! lists them, whatever form hides them. A Java bot has one address, which
//! the user set. A Bedrock server's answer names many, and the server picks
//! them. So three rules come on top:
//! - **A server on a public address may name public addresses only.** A listed
//!   private network is there for a server the operator runs, not for what a
//!   stranger's server names.
//! - **A name in an answer is refused and never looked up.** A lookup would be
//!   a request the server chose. Honest servers announce addresses.
//! - **The agent's own address and the translator's are refused,** whatever is
//!   listed.
//!
//! **A name that changes between the check and the dial has no effect:**
//! [`AddressRules::resolve`] is the one place that looks the server's name up,
//! and it hands out only addresses it has judged. Whoever dials takes them
//! from there, at every dial.

use core::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};

use fleet_core::net::{AddressClass, Range, TargetPolicy, classify};
use fleet_core::value::Host;
use tokio::time::timeout;

use super::answer::{Candidate, Place};
use super::error::{NoAddressLeft, OpenError, Tally};
use super::limits::Limits;

/// Looks a server's name up: the system's resolver, or a test's.
pub trait Lookup: Send + Sync {
    /// Every address `name` leads to.
    ///
    /// # Errors
    /// The resolver's own error. A name without an address may be one, or an
    /// empty list.
    fn lookup(&self, name: &str) -> impl Future<Output = io::Result<Vec<IpAddr>>> + Send;
}

/// The system's resolver.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemLookup;

impl Lookup for SystemLookup {
    async fn lookup(&self, name: &str) -> io::Result<Vec<IpAddr>> {
        // Its caller bounds the time ([`AddressRules::resolve`]).
        let found = tokio::net::lookup_host((name, 0)).await?;
        Ok(found.map(|socket| socket.ip()).collect())
    }
}

/// The two addresses on the network that the agent and the translator share.
/// No server and no answer leads to them.
///
/// On one machine, in development and in tests, both may be loopback. Then
/// they're no addresses of their own, and [`TargetPolicy`] alone decides about
/// loopback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ours {
    /// The agent's.
    pub agent: IpAddr,
    /// The translator's.
    pub translator: IpAddr,
}

/// Why an address may not be dialled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AddressRefusal {
    /// The agent's policy refuses its class.
    #[error("{}", class_text(*.0))]
    Class(AddressClass),
    /// It's private, and the server that names it was reached on a public
    /// address.
    #[error("it's private ({}), and a server on a public address named it", .0.as_str())]
    NamedByAPublicServer(Range),
    /// It's one of [`Ours`].
    #[error("it's the agent's own or the translator's")]
    Ours,
}

/// The agent's policy checks nothing, as a standalone agent's does. A server's
/// answer could then name any address, so there is no gate under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a gate needs a policy that checks addresses, which a standalone agent has not")]
pub struct UncheckedTargets;

/// What decides about each address of one gate.
#[derive(Debug, Clone)]
pub struct AddressRules {
    targets: TargetPolicy,
    ours: Ours,
}

/// An address an answer named and that may be dialled. Only
/// [`AddressRules::judge`] makes one.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Target {
    socket: SocketAddr,
    priority: u32,
}

/// What became of an answer's addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// Those to dial, the server's favourite first, each once. At least one.
    pub targets: Vec<Target>,
    /// How many there were of each kind.
    pub tally: Tally,
    /// Whether the server itself was reached on a public address.
    pub server_is_public: bool,
}

impl Judged {
    /// These without the ones that `is_home` finds to be the agent's own
    /// machine, by another address than the one in [`Ours`]. They're counted
    /// like that one.
    ///
    /// # Errors
    /// [`NoAddressLeft`] when no other is left.
    pub(super) fn away_from_home(
        mut self,
        is_home: impl Fn(IpAddr) -> bool,
    ) -> Result<Self, NoAddressLeft> {
        self.targets.retain(|target| !is_home(target.socket.ip()));
        for _ in self.targets.len()..self.tally.kept {
            self.tally.refuse(AddressRefusal::Ours);
        }
        self.tally.kept = self.targets.len();
        if self.targets.is_empty() {
            return Err(NoAddressLeft {
                tally: self.tally,
                server_is_public: self.server_is_public,
            });
        }
        Ok(self)
    }
}

impl AddressRules {
    /// The rules under the agent's `targets`, for a gate between `ours`.
    ///
    /// # Errors
    /// [`UncheckedTargets`] for a policy that checks nothing.
    pub fn try_new(targets: TargetPolicy, ours: Ours) -> Result<Self, UncheckedTargets> {
        match targets {
            TargetPolicy::Unchecked => Err(UncheckedTargets),
            TargetPolicy::Checked { .. } => Ok(Self { targets, ours }),
        }
    }

    /// The same policy for a gate between other `ours`.
    #[must_use]
    pub fn beside(&self, ours: Ours) -> Self {
        Self {
            targets: self.targets.clone(),
            ours,
        }
    }

    /// The addresses of the server at `host` that may be dialled, in the
    /// resolver's order: at least one, each once, at most
    /// [`Limits::server_addresses`]. A name is looked up anew at each call,
    /// and what it leads to is judged anew.
    ///
    /// # Errors
    /// [`OpenError::Unresolvable`] and [`OpenError::TimedOut`] for a name that
    /// leads nowhere, and [`OpenError::Blocked`] when no address of it may be
    /// dialled.
    pub async fn resolve<L: Lookup>(
        &self,
        lookup: &L,
        host: &Host,
        limits: &Limits,
    ) -> Result<Vec<IpAddr>, OpenError> {
        let found = match host {
            Host::Ip(address) => vec![*address],
            Host::Domain(name) => timeout(limits.lookup, lookup.lookup(name))
                .await
                .map_err(|_| OpenError::TimedOut)?
                .map_err(|_| OpenError::Unresolvable)?,
        };
        self.allowed(found.into_iter(), limits)
    }

    /// Those of the `found` addresses that may be dialled.
    fn allowed(
        &self,
        found: impl Iterator<Item = IpAddr>,
        limits: &Limits,
    ) -> Result<Vec<IpAddr>, OpenError> {
        let mut allowed = Vec::new();
        let mut first_refused = None;
        for address in found {
            match self.check(address) {
                Ok(address) if allowed.contains(&address) => {}
                Ok(address) => allowed.push(address),
                Err(refusal) => {
                    first_refused.get_or_insert(OpenError::Blocked { address, refusal });
                }
            }
            // Whoever owns the name chooses how many there are.
            if allowed.len() == limits.server_addresses {
                break;
            }
        }
        if allowed.is_empty() {
            return Err(first_refused.unwrap_or(OpenError::Unresolvable));
        }
        Ok(allowed)
    }

    /// Judges the addresses an answer names. `reached` is the address the
    /// server gave that answer from.
    ///
    /// # Errors
    /// [`NoAddressLeft`] when none may be dialled.
    pub fn judge(
        &self,
        candidates: &[Candidate],
        reached: IpAddr,
        limits: &Limits,
    ) -> Result<Judged, NoAddressLeft> {
        let server_is_public = !matches!(classify(reached), AddressClass::Private(_));
        let mut tally = Tally::default();
        let mut allowed = Vec::new();
        for candidate in candidates {
            match candidate.place() {
                Place::Unusable => tally.unusable += 1,
                Place::Name => tally.names += 1,
                Place::Address(named) => match self.check_named(named.ip(), server_is_public) {
                    Ok(address) => allowed.push(Target {
                        socket: SocketAddr::new(address, named.port()),
                        priority: candidate.priority(),
                    }),
                    Err(refusal) => tally.refuse(refusal),
                },
            }
        }
        // A stable order: of two alike, the server's own.
        allowed.sort_by_key(|target| core::cmp::Reverse(target.priority));
        let mut targets: Vec<Target> = Vec::new();
        for target in &allowed {
            if targets.len() < limits.relays && targets.iter().all(|it| it.socket != target.socket)
            {
                targets.push(*target);
            }
        }
        tally.kept = targets.len();
        tally.spare = allowed.len() - targets.len();
        if targets.is_empty() {
            return Err(NoAddressLeft {
                tally,
                server_is_public,
            });
        }
        Ok(Judged {
            targets,
            tally,
            server_is_public,
        })
    }

    /// Whether a socket that got the address `local` of its own on the way to
    /// `peer` leads back to the agent: then `peer` is another address of the
    /// machine the agent runs on. Loopback is left to the policy, as in
    /// [`Ours`].
    #[must_use]
    pub fn leads_home(local: IpAddr, peer: IpAddr) -> bool {
        let local = local.to_canonical();
        local == peer.to_canonical() && !local.is_loopback()
    }

    /// Whether `address` may be dialled, and as what: an IPv4 address in IPv6's
    /// form is dialled as the IPv4 it is.
    fn check(&self, address: IpAddr) -> Result<IpAddr, AddressRefusal> {
        let canonical = address.to_canonical();
        if self.ours.has(canonical) {
            return Err(AddressRefusal::Ours);
        }
        self.targets
            .check(address)
            .map_err(|refusal| AddressRefusal::Class(refusal.class()))?;
        Ok(canonical)
    }

    /// [`Self::check`] for an address that a server's answer named.
    fn check_named(
        &self,
        address: IpAddr,
        server_is_public: bool,
    ) -> Result<IpAddr, AddressRefusal> {
        match (self.check(address), classify(address)) {
            (Err(AddressRefusal::Ours), _) => Err(AddressRefusal::Ours),
            (_, AddressClass::Private(range)) if server_is_public => {
                Err(AddressRefusal::NamedByAPublicServer(range))
            }
            (checked, _) => checked,
        }
    }
}

impl Ours {
    /// Whether `address`, in its canonical form, is one of the two. Loopback
    /// never is.
    fn has(&self, address: IpAddr) -> bool {
        !address.is_loopback()
            && [self.agent, self.translator]
                .iter()
                .any(|ours| ours.to_canonical() == address)
    }
}

impl Tally {
    /// Counts an address that was refused.
    fn refuse(&mut self, refusal: AddressRefusal) {
        *match refusal {
            AddressRefusal::Class(AddressClass::Private(_))
            | AddressRefusal::NamedByAPublicServer(_) => &mut self.private,
            AddressRefusal::Class(AddressClass::Never(_)) => &mut self.never,
            AddressRefusal::Class(AddressClass::Public) => &mut self.public,
            AddressRefusal::Ours => &mut self.ours,
        } += 1;
        self.first_refused.get_or_insert(refusal);
    }
}

impl Target {
    /// Where to dial.
    #[must_use]
    pub const fn socket(&self) -> SocketAddr {
        self.socket
    }

    /// The priority the server gave it.
    #[must_use]
    pub const fn priority(&self) -> u32 {
        self.priority
    }
}

/// A server's answer named it, so it isn't shown.
impl core::fmt::Debug for Target {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Target").finish_non_exhaustive()
    }
}

/// Why a policy refuses an address of `class`.
fn class_text(class: AddressClass) -> String {
    match class {
        AddressClass::Never(range) => format!("it's never dialled ({})", range.as_str()),
        AddressClass::Private(range) => format!(
            "it's private ({}) and not in [control_plane] private_targets",
            range.as_str()
        ),
        AddressClass::Public => {
            "it's public while [control_plane] public_targets is false".to_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;

    use fleet_core::net::PrivateTargets;
    use rstest::rstest;

    use super::super::answer::Answer;
    use super::super::samples::{ANSWER, SERVER};
    use super::*;

    /// A public address, not the server's.
    const ELSEWHERE: &str = "1.1.1.1";

    /// The addresses of the network a gate's tests share with nobody.
    const OURS: Ours = Ours {
        agent: IpAddr::V4(std::net::Ipv4Addr::new(172, 30, 9, 2)),
        translator: IpAddr::V4(std::net::Ipv4Addr::new(172, 30, 9, 3)),
    };

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    /// The policy of an agent that lists `private` and dials public
    /// addresses.
    fn policy(private: &[&str]) -> TargetPolicy {
        TargetPolicy::Checked {
            private: PrivateTargets::try_new(
                private.iter().map(|text| text.parse().unwrap()).collect(),
            )
            .unwrap(),
            public: true,
        }
    }

    fn rules(private: &[&str]) -> AddressRules {
        AddressRules::try_new(policy(private), OURS).unwrap()
    }

    /// One `a=candidate` for each `address port`, the first with the highest
    /// priority.
    fn candidates(named: &[&str]) -> Vec<Candidate> {
        named
            .iter()
            .enumerate()
            .map(|(index, place)| {
                Candidate::read(&format!("1 1 UDP {} {place} typ host", 900 - index))
            })
            .collect()
    }

    /// What `rules` leave of `named`, for a server reached at `reached`.
    fn judge(rules: &AddressRules, named: &[&str], reached: &str) -> Result<Judged, NoAddressLeft> {
        rules.judge(&candidates(named), ip(reached), &Limits::default())
    }

    fn sockets(judged: &Judged) -> Vec<String> {
        judged
            .targets
            .iter()
            .map(|target| target.socket().to_string())
            .collect()
    }

    /// The agent's own machine by another address than the one the translator
    /// sees is refused and counted like that one.
    #[test]
    fn the_agents_own_machine_is_taken_out_and_counted() {
        let judge = |named: &[&str]| {
            judge(&rules(&["10.0.0.0/8"]), named, "10.0.0.9")
                .unwrap()
                .away_from_home(|address| address == ip("10.0.0.7"))
        };

        let judged = judge(&["10.0.0.7 22", "10.0.0.8 19133", "10.0.0.7 80"]).unwrap();
        let nothing_left = judge(&["10.0.0.7 22"]).unwrap_err();

        assert_eq!(sockets(&judged), ["10.0.0.8:19133"]);
        let refused = |kept, ours| Tally {
            kept,
            ours,
            first_refused: Some(AddressRefusal::Ours),
            ..Tally::default()
        };
        assert_eq!(judged.tally, refused(1, 2));
        assert_eq!(
            nothing_left,
            NoAddressLeft {
                tally: refused(0, 1),
                server_is_public: false,
            }
        );
    }

    /// A resolver that gives its planned answers in turn, counts how often
    /// it's asked, and never answers once they're used up.
    #[derive(Default)]
    struct Planned {
        answers: Mutex<VecDeque<io::Result<Vec<IpAddr>>>>,
        asked: Mutex<Vec<String>>,
    }

    impl Planned {
        fn new(answers: &[&[&str]]) -> Self {
            Self {
                answers: Mutex::new(
                    answers
                        .iter()
                        .map(|answer| Ok(answer.iter().map(|text| ip(text)).collect()))
                        .collect(),
                ),
                asked: Mutex::default(),
            }
        }

        fn failing() -> Self {
            Self {
                answers: Mutex::new([Err(io::Error::other("no such host"))].into()),
                asked: Mutex::default(),
            }
        }

        fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }
    }

    impl Lookup for Planned {
        async fn lookup(&self, name: &str) -> io::Result<Vec<IpAddr>> {
            self.asked.lock().unwrap().push(name.to_owned());
            let answer = self.answers.lock().unwrap().pop_front();
            match answer {
                Some(answer) => answer,
                None => core::future::pending().await,
            }
        }
    }

    fn name() -> Host {
        Host::Domain("mc.example.com".to_owned())
    }

    async fn resolve(
        rules: &AddressRules,
        lookup: &Planned,
        host: &Host,
    ) -> Result<Vec<IpAddr>, OpenError> {
        rules.resolve(lookup, host, &Limits::default()).await
    }

    // --- The policy ---

    /// The one name every system knows without asking anybody.
    #[tokio::test]
    async fn the_systems_lookup_knows_this_machine() {
        let found = SystemLookup.lookup("localhost").await.unwrap();

        assert!(found.first().is_some_and(IpAddr::is_loopback), "{found:?}");
    }

    #[test]
    fn a_policy_that_checks_nothing_opens_no_gate() {
        assert_eq!(
            AddressRules::try_new(TargetPolicy::Unchecked, OURS).unwrap_err(),
            UncheckedTargets
        );
    }

    // --- The server's own address ---

    #[tokio::test]
    async fn a_servers_addresses_are_judged_and_the_refused_ones_left_out() {
        let lookup = Planned::new(&[&["10.0.0.7", SERVER, "169.254.169.254", ELSEWHERE, SERVER]]);

        let addresses = resolve(&rules(&[]), &lookup, &name()).await;

        assert_eq!(addresses, Ok(vec![ip(SERVER), ip(ELSEWHERE)]));
        assert_eq!(lookup.asked(), ["mc.example.com"]);
    }

    /// Whoever owns the server's name chooses how many addresses it has.
    #[test]
    fn no_address_behind_the_sixteenth_allowed_one_is_looked_at() {
        let mut taken = 0;
        let found = (0..6_000_u32)
            .map(|number| IpAddr::V4((0x0808_0000 + number).into()))
            .inspect(|_| taken += 1);

        let allowed = rules(&[]).allowed(found, &Limits::default()).unwrap();

        assert_eq!(allowed.len(), 16);
        assert_eq!(taken, 16);
    }

    /// The rebinding case: the check and the dial each take what one lookup
    /// gave, and each lookup is judged.
    #[tokio::test]
    async fn a_name_that_turns_private_after_the_check_is_never_dialled() {
        let rules = rules(&[]);
        let lookup = Planned::new(&[&[SERVER], &["127.0.0.1"]]);

        let at_the_check = resolve(&rules, &lookup, &name()).await;
        let at_the_dial = resolve(&rules, &lookup, &name()).await;

        assert_eq!(at_the_check, Ok(vec![ip(SERVER)]));
        assert_eq!(
            at_the_dial,
            Err(OpenError::Blocked {
                address: ip("127.0.0.1"),
                refusal: AddressRefusal::Class(AddressClass::Private(Range::Loopback)),
            })
        );
    }

    #[tokio::test]
    async fn an_ip_address_is_judged_without_a_lookup() {
        let rules = rules(&["10.0.0.0/8"]);
        let lookup = Planned::default();

        let allowed = resolve(&rules, &lookup, &Host::Ip(ip("10.0.0.7"))).await;
        let refused = resolve(&rules, &lookup, &Host::Ip(ip("192.168.1.7"))).await;

        assert_eq!(allowed, Ok(vec![ip("10.0.0.7")]));
        assert_eq!(
            refused,
            Err(OpenError::Blocked {
                address: ip("192.168.1.7"),
                refusal: AddressRefusal::Class(AddressClass::Private(Range::Rfc1918)),
            })
        );
        assert_eq!(lookup.asked(), Vec::<String>::new());
    }

    #[rstest]
    #[case::the_agent("172.30.9.2")]
    #[case::the_translator("172.30.9.3")]
    #[case::the_translator_in_ipv6s_form("::ffff:172.30.9.3")]
    #[tokio::test]
    async fn a_server_on_the_agents_or_the_translators_address_is_refused_even_when_listed(
        #[case] address: &str,
    ) {
        let result = resolve(
            &rules(&["172.16.0.0/12"]),
            &Planned::default(),
            &Host::Ip(ip(address)),
        )
        .await;

        assert!(
            matches!(
                result,
                Err(OpenError::Blocked {
                    refusal: AddressRefusal::Ours,
                    ..
                })
            ),
            "{result:?}"
        );
    }

    /// On one machine both are loopback, and the policy decides about it.
    #[tokio::test]
    async fn on_one_machine_a_listed_loopback_server_is_allowed() {
        let ours = Ours {
            agent: ip("127.0.0.1"),
            translator: ip("127.0.0.1"),
        };
        let host = Host::Ip(ip("127.0.0.1"));
        let listed = AddressRules::try_new(policy(&["127.0.0.0/8"]), ours).unwrap();
        let unlisted = AddressRules::try_new(policy(&[]), ours).unwrap();

        assert!(resolve(&listed, &Planned::default(), &host).await.is_ok());
        assert!(
            resolve(&unlisted, &Planned::default(), &host)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn at_most_16_addresses_of_a_name_are_taken() {
        let many: Vec<String> = (1..=40).map(|last| format!("8.8.8.{last}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();

        let addresses = resolve(&rules(&[]), &Planned::new(&[&many]), &name()).await;

        assert_eq!(addresses.unwrap().len(), 16);
    }

    #[rstest]
    #[case::an_error(Planned::failing())]
    #[case::no_address(Planned::new(&[&[]]))]
    #[tokio::test]
    async fn a_name_that_leads_nowhere_is_unresolvable(#[case] lookup: Planned) {
        assert_eq!(
            resolve(&rules(&[]), &lookup, &name()).await,
            Err(OpenError::Unresolvable)
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_lookup_that_never_answers_ends_at_its_limit() {
        let started = tokio::time::Instant::now();

        let result = resolve(&rules(&[]), &Planned::default(), &name()).await;

        assert_eq!(result, Err(OpenError::TimedOut));
        assert_eq!(started.elapsed(), Limits::default().lookup);
    }

    // --- The addresses in an answer ---

    /// S7's four, beside the server's own.
    #[test]
    fn the_four_planted_addresses_are_refused_and_the_servers_own_is_kept() {
        let named = [
            "127.0.0.1 22",
            "169.254.169.254 80",
            "paper 25565",
            "discovery 443",
            "8.8.8.8 19132",
        ];

        let judged = judge(&rules(&[]), &named, SERVER).unwrap();

        assert_eq!(sockets(&judged), ["8.8.8.8:19132"]);
        assert_eq!(
            judged.tally,
            Tally {
                kept: 1,
                private: 1,
                never: 1,
                names: 2,
                first_refused: Some(AddressRefusal::NamedByAPublicServer(Range::Loopback)),
                ..Tally::default()
            }
        );
    }

    /// The same in the server's own words, through the reader.
    #[test]
    fn planted_addresses_are_refused_in_a_whole_answer() {
        let planted = "a=candidate:9 1 UDP 2130706431 127.0.0.1 22 typ host\r\n\
                       a=candidate:9 1 UDP 2130706431 paper 25565 typ host\r\n";
        let text = ANSWER.replace("a=end-of", &format!("{planted}a=end-of"));
        let answer = Answer::read(text.as_bytes(), &Limits::default()).unwrap();

        let judged = rules(&[])
            .judge(answer.candidates(), ip(SERVER), &Limits::default())
            .unwrap();

        assert_eq!(sockets(&judged), ["8.8.8.8:19133", "8.8.4.4:40000"]);
        assert_eq!(judged.tally.refused(), 2);
    }

    /// `private_targets` lists a network for a server the operator runs.
    #[test]
    fn a_public_server_may_name_no_listed_private_address() {
        let rules = rules(&["10.0.0.0/8", "127.0.0.0/8", "fd00::/8"]);

        let judged = judge(
            &rules,
            &["10.0.0.7 22", "127.0.0.1 22", "fd00::7 22", "8.8.8.8 19132"],
            SERVER,
        )
        .unwrap();

        assert_eq!(sockets(&judged), ["8.8.8.8:19132"]);
        assert_eq!(judged.tally.private, 3);
        assert_eq!(
            judged.tally.first_refused,
            Some(AddressRefusal::NamedByAPublicServer(Range::Rfc1918))
        );
    }

    #[test]
    fn a_listed_private_server_may_name_listed_and_public_addresses() {
        let rules = rules(&["10.0.0.0/8"]);

        let judged = judge(
            &rules,
            &[
                "10.0.0.7 19132",
                "10.9.9.9 19132",
                "192.168.1.7 19132",
                "8.8.8.8 19132",
            ],
            "10.0.0.7",
        )
        .unwrap();

        assert_eq!(
            sockets(&judged),
            ["10.0.0.7:19132", "10.9.9.9:19132", "8.8.8.8:19132"]
        );
        assert_eq!(judged.tally.private, 1);
        assert_eq!(
            judged.tally.first_refused,
            Some(AddressRefusal::Class(AddressClass::Private(Range::Rfc1918)))
        );
    }

    #[test]
    fn public_addresses_are_refused_while_the_agent_may_not_dial_them() {
        let targets = TargetPolicy::Checked {
            private: PrivateTargets::try_new(vec!["10.0.0.0/8".parse().unwrap()]).unwrap(),
            public: false,
        };
        let rules = AddressRules::try_new(targets, OURS).unwrap();

        let judged = judge(&rules, &["8.8.8.8 19132", "10.0.0.7 19132"], "10.0.0.7").unwrap();

        assert_eq!(sockets(&judged), ["10.0.0.7:19132"]);
        assert_eq!(judged.tally.public, 1);
        assert_eq!(
            judged.tally.first_refused,
            Some(AddressRefusal::Class(AddressClass::Public))
        );
    }

    #[rstest]
    #[case::mapped("::ffff:10.0.0.7")]
    #[case::mapped_loopback("::ffff:127.0.0.1")]
    #[case::ipv4_compatible("::10.0.0.7")]
    #[case::nat64("64:ff9b::a00:7")]
    #[case::nat64_of_the_networks_own("64:ff9b:1::a00:7")]
    #[case::six_to_four("2002:a00:7::1")]
    #[case::teredo("2001:0:a00:7::1")]
    #[case::link_local("fe80::1")]
    #[case::unique_local("fd00::1")]
    fn a_hidden_private_address_is_refused(#[case] address: &str) {
        let named = format!("{address} 22");

        let judged = judge(&rules(&["10.0.0.0/8"]), &[&named, "8.8.8.8 1"], SERVER).unwrap();

        assert_eq!(sockets(&judged), ["8.8.8.8:1"]);
        assert_eq!(judged.tally.refused(), 1);
    }

    /// An IPv4 in IPv6's form is dialled as what it is.
    #[test]
    fn a_mapped_public_address_is_dialled_as_its_ipv4_once() {
        let judged = judge(&rules(&[]), &["::ffff:8.8.8.8 1", "8.8.8.8 1"], SERVER).unwrap();

        assert_eq!(sockets(&judged), ["8.8.8.8:1"]);
        assert_eq!((judged.tally.kept, judged.tally.spare), (1, 1));
    }

    #[test]
    fn the_translators_and_the_agents_own_address_are_refused_even_when_listed() {
        let judged = judge(
            &rules(&["172.16.0.0/12"]),
            &[
                "172.30.9.2 9481",
                "172.30.9.3 25568",
                "::ffff:172.30.9.2 9481",
                "172.30.9.4 19132",
            ],
            "172.30.9.4",
        )
        .unwrap();

        assert_eq!(sockets(&judged), ["172.30.9.4:19132"]);
        assert_eq!(judged.tally.ours, 3);
        assert_eq!(judged.tally.first_refused, Some(AddressRefusal::Ours));
    }

    #[test]
    fn port_0_is_refused() {
        let left = judge(&rules(&[]), &["8.8.8.8 0"], SERVER).unwrap_err();

        assert_eq!(left.tally.unusable, 1);
    }

    #[test]
    fn eight_are_taken_by_priority_and_each_address_once() {
        let mut named: Vec<Candidate> = (1..=10)
            .map(|last| Candidate::read(&format!("1 1 UDP {last} 8.8.8.{last} 19132 typ host")))
            .collect();
        named.push(Candidate::read("1 1 UDP 99 8.8.8.4 19132 typ srflx"));

        let judged = rules(&[])
            .judge(&named, ip(SERVER), &Limits::default())
            .unwrap();

        assert_eq!(
            sockets(&judged),
            [4, 10, 9, 8, 7, 6, 5, 3].map(|last| format!("8.8.8.{last}:19132"))
        );
        assert_eq!(judged.targets[0].priority(), 99);
        assert_eq!((judged.tally.kept, judged.tally.spare), (8, 3));
        assert_eq!(judged.tally.refused(), 0);
        assert_eq!(judged.tally.first_refused, None);
    }

    /// The same address on two ports is two ways to the server.
    #[test]
    fn an_address_on_two_ports_is_two_targets() {
        let judged = judge(&rules(&[]), &["8.8.8.8 1", "8.8.8.8 2"], SERVER).unwrap();

        assert_eq!(sockets(&judged), ["8.8.8.8:1", "8.8.8.8:2"]);
    }

    #[test]
    fn an_answer_with_nothing_left_says_what_it_named() {
        let left = judge(
            &rules(&["10.0.0.0/8"]),
            &["10.0.0.5 1", "192.168.0.2 1"],
            SERVER,
        )
        .unwrap_err();

        assert!(left.server_is_public);
        assert_eq!(left.tally.private, 2);
        assert!(left.to_string().contains("behind NAT"), "{left}");
    }

    #[test]
    fn a_private_server_with_nothing_left_isnt_taken_for_one_behind_nat() {
        let left = judge(&rules(&["10.0.0.0/8"]), &["192.168.0.2 1"], "10.0.0.7").unwrap_err();

        assert!(!left.server_is_public);
        assert!(!left.to_string().contains("behind NAT"), "{left}");
    }

    // --- The agent's other addresses ---

    #[rstest]
    #[case::the_same("192.168.1.20", "192.168.1.20", true)]
    #[case::the_same_in_ipv6s_form("192.168.1.20", "::ffff:192.168.1.20", true)]
    #[case::another("192.168.1.20", "192.168.1.21", false)]
    #[case::loopback("127.0.0.1", "127.0.0.1", false)]
    #[case::ipv6_loopback("::1", "::1", false)]
    fn a_socket_between_one_and_the_same_address_leads_home(
        #[case] local: &str,
        #[case] peer: &str,
        #[case] home: bool,
    ) {
        assert_eq!(AddressRules::leads_home(ip(local), ip(peer)), home);
    }

    // --- What they say ---

    #[rstest]
    #[case::never(
        AddressRefusal::Class(AddressClass::Never(Range::LinkLocal)),
        "it's never dialled (link_local)"
    )]
    #[case::private(
        AddressRefusal::Class(AddressClass::Private(Range::Rfc1918)),
        "it's private (rfc1918) and not in [control_plane] private_targets"
    )]
    #[case::public(
        AddressRefusal::Class(AddressClass::Public),
        "it's public while [control_plane] public_targets is false"
    )]
    #[case::named_by_a_public_server(
        AddressRefusal::NamedByAPublicServer(Range::Loopback),
        "it's private (loopback), and a server on a public address named it"
    )]
    #[case::ours(AddressRefusal::Ours, "it's the agent's own or the translator's")]
    fn a_refusal_says_which_rule_it_was(#[case] refusal: AddressRefusal, #[case] text: &str) {
        assert_eq!(refusal.to_string(), text);
    }

    #[test]
    fn no_debug_shows_an_address_a_server_named() {
        let judged = judge(&rules(&[]), &["8.8.8.8 19132", "10.0.0.7 22"], SERVER).unwrap();

        let said = format!("{judged:?}");

        for hidden in ["8.8.8.8", "19132", "10.0.0.7"] {
            assert!(!said.contains(hidden), "{hidden}: {said}");
        }
    }
}
