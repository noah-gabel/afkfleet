//! Which of the server's packets are about the bot's screens, for one that
//! azalea couldn't read (ADR-0062).
//!
//! The user's decision of 2026-12-23: only a packet that changes the open
//! screen, the cursor or the inventory makes the screen unsure, or one whose
//! name isn't known. **Never a team, a score, an objective, chat, the tab
//! list, a title or a boss bar:** a server's sidebar can send several a
//! second that azalea can't read, and no bot could click there at all.

use fleet_core::script::menu::Lost;

/// The packets that change the open screen, the cursor or the inventory, by
/// azalea's names, with what's lost when one can't be read. A new packet
/// that [`read_packets`](super::read_packets) reads joins them, or the
/// tests' list of those left out with its reason.
const CHANGES: [(&str, Lost); 12] = [
    // Which screen is open. A sign editor takes the place of the client's
    // screen, and a login or a world change ends it.
    ("open_screen", Lost::Opening),
    ("mount_screen_open", Lost::Opening),
    ("open_sign_editor", Lost::Opening),
    ("container_close", Lost::Opening),
    ("login", Lost::Opening),
    ("respawn", Lost::Opening),
    // What the open one, the cursor or the inventory holds.
    ("container_set_content", Lost::Content),
    ("container_set_slot", Lost::Content),
    ("container_set_data", Lost::Content),
    ("set_cursor_item", Lost::Content),
    ("set_player_inventory", Lost::Content),
    (TRADES, Lost::Content),
];

/// A merchant's trades, which no content brings again.
pub(super) const TRADES: &str = "merchant_offers";

/// What a packet with this name takes with it when it can't be read, or
/// `None` for one that isn't about the bot's screens.
pub(super) fn lost(name: Option<&str>) -> Option<Lost> {
    let Some(name) = name else {
        // It may have been any packet, so an opening too.
        return Some(Lost::Opening);
    };
    CHANGES
        .iter()
        .find_map(|(changes, lost)| (*changes == name).then_some(*lost))
}

/// The packets that say something of the bot's own slots, for its live facts,
/// or of the slot in its hand, for a chat line ([`line`](super::line)), and
/// nothing of a screen, which stays sure without one.
const OF_THE_SLOTS: [&str; 3] = ["set_held_slot", "start_configuration", "award_stats"];

/// Whether a packet with this name is about the bot's own slots alone, or the
/// one in its hand.
pub(super) fn of_the_slots(name: Option<&str>) -> bool {
    name.is_some_and(|name| OF_THE_SLOTS.contains(&name))
}

/// Whether the place of an unread packet with this name matters among the
/// packets that were read.
pub(crate) fn placed(name: Option<&str>) -> bool {
    lost(name).is_some() || of_the_slots(name)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use azalea::protocol::packets::game::ClientboundGamePacket;
    use rstest::rstest;

    use super::*;
    use crate::testing::read_as_azalea;

    /// The user's list, name by name.
    #[rstest]
    #[case::an_opening("open_screen", Lost::Opening)]
    #[case::a_mounts_opening("mount_screen_open", Lost::Opening)]
    #[case::a_sign_editor("open_sign_editor", Lost::Opening)]
    #[case::a_close("container_close", Lost::Opening)]
    #[case::a_login("login", Lost::Opening)]
    #[case::a_respawn("respawn", Lost::Opening)]
    #[case::a_content("container_set_content", Lost::Content)]
    #[case::a_slot("container_set_slot", Lost::Content)]
    #[case::a_containers_data("container_set_data", Lost::Content)]
    #[case::the_cursor("set_cursor_item", Lost::Content)]
    #[case::the_inventorys_slot("set_player_inventory", Lost::Content)]
    #[case::the_trades("merchant_offers", Lost::Content)]
    fn a_packet_of_the_bots_screens_makes_them_unsure(#[case] name: &str, #[case] what: Lost) {
        assert_eq!(lost(Some(name)), Some(what));
        assert!(placed(Some(name)));
        assert_eq!(CHANGES.len(), 12, "each has its case here");
    }

    /// Nobody has to close a screen because of one: the live facts and the
    /// chat lines alone hear of it.
    #[rstest]
    fn a_packet_of_the_slots_alone_leaves_the_screen_sure(
        #[values("set_held_slot", "start_configuration", "award_stats")] name: &str,
    ) {
        assert_eq!(lost(Some(name)), None);
        assert!(placed(Some(name)));
        assert_eq!(OF_THE_SLOTS.len(), 3, "each has its case here");
    }

    /// It could have been any packet, an opening too.
    #[test]
    fn a_packet_without_a_name_may_have_been_an_opening() {
        assert_eq!(lost(None), Some(Lost::Opening));
        assert!(placed(None));
    }

    #[rstest]
    fn no_other_packet_does(
        #[values(
            "set_player_team",
            "set_score",
            "reset_score",
            "set_objective",
            "set_display_objective",
            "system_chat",
            "player_chat",
            "disguised_chat",
            "tab_list",
            "player_info_update",
            "set_title_text",
            "set_subtitle_text",
            "set_action_bar_text",
            "boss_event",
            "player_combat_kill",
            "resource_pack_push",
            "server_data",
            "block_entity_data",
            "disconnect",
            "login_disconnect"
        )]
        name: &str,
    ) {
        assert_eq!(lost(Some(name)), None);
        assert!(!placed(Some(name)));
    }

    /// The names azalea has for the game's packets, as its reader says them
    /// of a packet that ends after its ID.
    fn azaleas_names() -> BTreeSet<String> {
        let ids = (0..0x80).map(|id| vec![id]);
        let more = (0x80..0x100_u16).map(|id| {
            let [low, _] = id.to_le_bytes();
            vec![low | 0x80, 1]
        });
        ids.chain(more)
            .filter_map(|id| read_as_azalea::<ClientboundGamePacket>(&id).err())
            .filter_map(|error| {
                let named = error.strip_prefix("Error reading packet ")?;
                named.split(' ').next().map(str::to_owned)
            })
            .collect()
    }

    /// A renamed packet would never be heard as one of the screen's.
    #[test]
    fn each_name_is_one_azalea_has() {
        let names = azaleas_names();

        assert!(names.contains("set_player_team"), "{names:?}");
        for (name, _) in CHANGES {
            assert!(names.contains(name), "azalea has no {name}");
        }
    }

    /// The packets `read_packets` reads that make no screen unsure, and why.
    const LEFT_OUT: [(&str, &str); 4] = [
        (
            "award_stats",
            "the barrier's reply: without it the action's fate is unanswered, and \
             the gate counts every later reply of the game one behind, so later \
             actions end unanswered too: more careful, never less",
        ),
        (
            "start_configuration",
            "it changes no screen the bot could click: the next server's login ends \
             the one that's open",
        ),
        (
            "set_held_slot",
            "it changes no screen: a screen shows the hotbar, not which slot is held",
        ),
        (
            "custom_payload",
            "the translator's own word, which is always the same few bytes, and no \
             server's",
        ),
    ];

    /// `OpenScreen` as azalea's reader names it, `open_screen`.
    fn snake(variant: &str) -> String {
        let mut name = String::new();
        for c in variant.chars() {
            if c.is_ascii_uppercase() && !name.is_empty() {
                name.push('_');
            }
            name.push(c.to_ascii_lowercase());
        }
        name
    }

    /// Read from its source, so that a packet added there can't be
    /// forgotten here.
    #[test]
    fn every_packet_read_packets_reads_is_on_the_list_or_left_out_with_a_reason() {
        let source = include_str!("mod.rs");
        let (_, body) = source.split_once("\nfn read_packets(").unwrap();
        let (body, _) = body.split_once("\n}\n").unwrap();

        let read: BTreeSet<String> = body
            .split("ClientboundGamePacket::")
            .skip(1)
            .map(|rest| {
                let end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap();
                snake(&rest[..end])
            })
            .collect();

        assert_eq!(read.len(), 15, "{read:?}");
        for name in read {
            assert!(
                lost(Some(&name)).is_some() != LEFT_OUT.iter().any(|(left, _)| *left == name),
                "{name} is neither on the list nor left out with a reason, or both"
            );
        }
    }
}
