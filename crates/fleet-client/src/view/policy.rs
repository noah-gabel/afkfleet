//! Which ends of its socket a live view comes back from by itself, and which
//! are its own (ADR-0081).
//!
//! It comes back wherever only the connection or the server's moment was at
//! fault, with the live events' waiting times ([`crate::events::policy`]),
//! and never where a person has to decide, where it would be refused again,
//! or where it would cost everyone who watches the bot another picture.

use fleet_api_types::live_view::LiveViewClose;

use super::ViewEnd;
use crate::events::policy::{End, Refused};

/// The close codes an application gives a meaning of its own (RFC 6455,
/// 7.4.2).
const OWN_CODES: core::ops::RangeInclusive<u16> = 4000..=4999;

/// How a view is over whose socket ended in `end`, or `None` if it comes back.
#[must_use]
pub(crate) fn over(end: End) -> Option<ViewEnd> {
    match end {
        End::Closed(Some(code)) => closed(code),
        // The person may no longer watch the bot, or it's gone: the server
        // doesn't say which.
        End::Ticket(Refused::Status {
            status: 403 | 404, ..
        }) => Some(ViewEnd::NotAllowed),
        // The live events' socket, which the same certificate ends, says so
        // to the person (ADR-0020, R73).
        End::Ticket(Refused::Certificate)
        | End::Upgrade(Refused::Certificate)
        | End::TooLarge
        | End::EarlyEvent => Some(ViewEnd::Failed),
        End::Closed(None)
        | End::Lost
        | End::Silent
        | End::NoReady
        | End::Ticket(_)
        | End::Upgrade(_)
        | End::Handshake => None,
    }
}

/// How a view is over that the server closed with `code`, or `None` if it
/// comes back.
fn closed(code: u16) -> Option<ViewEnd> {
    let Some(close) = LiveViewClose::of_code(code) else {
        // One of its own is a newer server's reason: this version can't tell
        // whether coming back is allowed, so the person decides. Any other is
        // a proxy's, or a server's fault.
        return OWN_CODES.contains(&code).then_some(ViewEnd::Failed);
    };
    match close {
        LiveViewClose::ShuttingDown
        | LiveViewClose::Busy
        | LiveViewClose::Idle
        | LiveViewClose::Unauthenticated => None,
        LiveViewClose::RefusedFrame => Some(ViewEnd::Failed),
        LiveViewClose::TooSlow => Some(ViewEnd::TooSlow),
        LiveViewClose::TakenOver => Some(ViewEnd::TakenOver),
        LiveViewClose::NotAllowed => Some(ViewEnd::NotAllowed),
        LiveViewClose::MachineFull | LiveViewClose::AgentTooOld => Some(
            close
                .refusal()
                .map_or(ViewEnd::Failed, |why| ViewEnd::Refused(why.into())),
        ),
    }
}

#[cfg(test)]
mod tests {
    use fleet_api_types::live_view::LiveViewRefusal;
    use rstest::rstest;

    use super::*;

    /// Every code of the contract, so that a new one is decided here.
    #[test]
    fn each_close_of_the_contract_comes_back_or_ends_the_view() {
        let refused = |why: LiveViewRefusal| Some(ViewEnd::Refused(why.into()));
        let told: Vec<(LiveViewClose, Option<ViewEnd>)> = LiveViewClose::ALL
            .into_iter()
            .map(|close| (close, over(End::Closed(Some(close.code())))))
            .collect();

        assert_eq!(
            told,
            [
                (LiveViewClose::ShuttingDown, None),
                (LiveViewClose::RefusedFrame, Some(ViewEnd::Failed)),
                (LiveViewClose::Busy, None),
                (LiveViewClose::Idle, None),
                (LiveViewClose::Unauthenticated, None),
                (LiveViewClose::TooSlow, Some(ViewEnd::TooSlow)),
                (LiveViewClose::TakenOver, Some(ViewEnd::TakenOver)),
                (LiveViewClose::NotAllowed, Some(ViewEnd::NotAllowed)),
                (
                    LiveViewClose::MachineFull,
                    refused(LiveViewRefusal::MachineFull)
                ),
                (
                    LiveViewClose::AgentTooOld,
                    refused(LiveViewRefusal::AgentTooOld)
                ),
            ]
        );
    }

    #[rstest]
    #[case::no_code(None, None)]
    #[case::normal(Some(1000), None)]
    #[case::a_servers_fault(Some(1011), None)]
    #[case::a_proxys(Some(3999), None)]
    #[case::a_newer_servers(Some(4007), Some(ViewEnd::Failed))]
    #[case::the_last_of_its_own(Some(4999), Some(ViewEnd::Failed))]
    #[case::past_them(Some(5000), None)]
    fn another_code_ends_the_view_only_if_its_the_servers_own(
        #[case] code: Option<u16>,
        #[case] end: Option<ViewEnd>,
    ) {
        assert_eq!(over(End::Closed(code)), end);
    }

    const fn status(status: u16) -> Refused {
        Refused::Status {
            status,
            retry_after: None,
        }
    }

    #[rstest]
    #[case::forbidden(End::Ticket(status(403)), Some(ViewEnd::NotAllowed))]
    #[case::gone(End::Ticket(status(404)), Some(ViewEnd::NotAllowed))]
    #[case::too_many(End::Ticket(status(429)), None)]
    #[case::busy(End::Ticket(status(503)), None)]
    #[case::unreachable(End::Ticket(Refused::Unreachable), None)]
    #[case::timed_out(End::Ticket(Refused::TimedOut), None)]
    #[case::not_an_answer(End::Ticket(Refused::Malformed), None)]
    #[case::the_store(End::Ticket(Refused::Local), None)]
    #[case::a_certificate(End::Ticket(Refused::Certificate), Some(ViewEnd::Failed))]
    #[case::a_certificate_at_the_upgrade(End::Upgrade(Refused::Certificate), Some(ViewEnd::Failed))]
    #[case::a_ticket_too_late(End::Upgrade(status(404)), None)]
    #[case::an_upgrades_403(End::Upgrade(status(403)), None)]
    #[case::a_bad_101(End::Handshake, None)]
    #[case::lost(End::Lost, None)]
    #[case::silent(End::Silent, None)]
    #[case::no_first_frame(End::NoReady, None)]
    #[case::too_large(End::TooLarge, Some(ViewEnd::Failed))]
    fn what_only_the_moment_was_at_fault_for_comes_back(
        #[case] end: End,
        #[case] over_as: Option<ViewEnd>,
    ) {
        assert_eq!(over(end), over_as);
    }
}
