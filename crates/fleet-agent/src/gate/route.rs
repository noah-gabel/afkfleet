//! The agent's own address on the way to another one (ADR-0073).
//!
//! The system knows it: a UDP socket that's connected gets it, and connecting
//! one sends nothing. A gate needs it three times: to listen where the
//! translator finds it, to see that an address is one of its own machine's,
//! and to send the game's datagrams from there and from nowhere else.

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use super::address::AddressRules;

/// Any port will do, since nothing is sent: this is the discard protocol's.
const ANY_PORT: u16 = 9;

/// Why there is no way from here to an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NoWay {
    /// It's an address of the machine the agent runs on.
    Home,
    /// The system knows no way there, as to IPv6 on a host that has none.
    Unreachable,
}

/// The address the agent would send to `peer` from.
///
/// # Errors
/// The system's own, when it knows no way there.
pub(super) fn own_address_towards(peer: IpAddr) -> io::Result<IpAddr> {
    let any = match peer {
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    };
    // Neither call waits for anything: both only ask the system's tables.
    let socket = UdpSocket::bind(SocketAddr::new(any, 0))?;
    socket.connect(SocketAddr::new(peer, ANY_PORT))?;
    Ok(socket.local_addr()?.ip())
}

/// The address to dial `peer` from.
///
/// # Errors
/// [`NoWay`] for an address of the agent's own machine, and for one the
/// system can't reach.
pub(super) fn from_here(peer: IpAddr) -> Result<IpAddr, NoWay> {
    judged(own_address_towards(peer).ok(), peer)
}

/// Whether `peer` is an address of the machine the agent runs on.
pub(super) fn is_home(peer: IpAddr) -> bool {
    from_here(peer) == Err(NoWay::Home)
}

/// What `own`, the agent's address on the way to `peer`, means. The system
/// has none where it knows no way.
fn judged(own: Option<IpAddr>, peer: IpAddr) -> Result<IpAddr, NoWay> {
    match own {
        Some(own) if AddressRules::leads_home(own, peer) => Err(NoWay::Home),
        Some(own) => Ok(own),
        None => Err(NoWay::Unreachable),
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[rstest]
    #[case::another_machine(Some("172.30.9.2"), "8.8.8.8", Ok("172.30.9.2"))]
    #[case::itself(Some("172.30.9.2"), "172.30.9.2", Err(NoWay::Home))]
    #[case::itself_in_ipv6s_form(Some("172.30.9.2"), "::ffff:172.30.9.2", Err(NoWay::Home))]
    #[case::a_second_address_of_its_own(Some("fd00::2"), "fd00::2", Err(NoWay::Home))]
    #[case::loopback_is_the_policys(Some("127.0.0.1"), "127.0.0.1", Ok("127.0.0.1"))]
    #[case::no_way_there(None, "2001:db8::1", Err(NoWay::Unreachable))]
    fn an_address_is_dialled_only_if_it_leads_away(
        #[case] own: Option<&str>,
        #[case] peer: &str,
        #[case] expected: Result<&str, NoWay>,
    ) {
        assert_eq!(judged(own.map(ip), ip(peer)), expected.map(ip));
    }

    #[test]
    fn on_loopback_the_agents_address_is_loopback() {
        assert_eq!(from_here(ip("127.0.0.1")), Ok(ip("127.0.0.1")));
    }
}
