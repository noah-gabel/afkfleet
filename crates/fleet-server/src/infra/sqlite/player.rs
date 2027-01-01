//! Who a stored account is on Minecraft's servers: the one place that reads
//! and writes the columns `kind`, `edition` and `mc_uuid`, which
//! `mc_accounts` and `releasing_bots` share (ADR-0074).
//!
//! **A Bedrock account's Xbox ID is in `mc_uuid`,** as the UUID
//! `00000000-0000-0000-xxxx-xxxxxxxxxxxx`: the high half is zero, the low
//! half is the number. The tables ask every Microsoft account for an
//! `mc_uuid`, and a table's rule changes only by building the table anew,
//! which would empty what points at it. So one unique index keeps both kinds
//! from being linked twice, and a person's two accounts never meet in it: a
//! UUID Mojang gives out has its version in the high half.
//!
//! A Java UUID of that form is neither written nor read, so a row can't be
//! one player to the index and another to the server.

use fleet_core::account::{AccountKind, Edition};
use fleet_core::value::{AccountName, McUuid, Xuid};
use uuid::Uuid;

use crate::ports::accounts::Player;

/// The text a Java player's UUID is stored as; `None` for one that has an
/// Xbox ID's form, which no Java player has.
pub(super) fn java_text(uuid: McUuid) -> Option<String> {
    let (high, _) = uuid.as_uuid().as_u64_pair();
    (high != 0).then(|| uuid.to_string())
}

/// Reads what [`java_text`] writes; `None` for anything else.
pub(super) fn parse_java(text: &str) -> Option<McUuid> {
    let uuid: McUuid = text.parse().ok()?;
    (java_text(uuid)? == text).then_some(uuid)
}

/// The text a Bedrock player's Xbox ID is stored as (module docs).
pub(super) fn bedrock_text(xuid: Xuid) -> String {
    Uuid::from_u64_pair(0, xuid.get()).hyphenated().to_string()
}

/// Reads what [`bedrock_text`] writes; `None` for anything else, the ID 0
/// among it.
pub(super) fn parse_bedrock(text: &str) -> Option<Xuid> {
    let (0, low) = Uuid::try_parse(text).ok()?.as_u64_pair() else {
        return None;
    };
    let xuid = Xuid::try_from(low).ok()?;
    (bedrock_text(xuid) == text).then_some(xuid)
}

/// The player a row's `kind`, `edition` and `mc_uuid` describe.
///
/// # Errors
/// The name of the column that doesn't read back, or that the others don't
/// allow.
pub(super) fn read_player(
    kind: &str,
    edition: &str,
    mc_uuid: Option<&str>,
) -> Result<Player, &'static str> {
    let kind: AccountKind = kind.parse().map_err(|_| "kind")?;
    let edition: Edition = edition.parse().map_err(|_| "edition")?;
    match (kind, edition) {
        (AccountKind::Microsoft, Edition::Java) => mc_uuid
            .and_then(parse_java)
            .map(Player::Java)
            .ok_or("mc_uuid"),
        (AccountKind::Microsoft, Edition::Bedrock) => mc_uuid
            .and_then(parse_bedrock)
            .map(Player::Bedrock)
            .ok_or("mc_uuid"),
        (AccountKind::Offline, Edition::Java) => match mc_uuid {
            None => Ok(Player::Offline),
            Some(_) => Err("mc_uuid"),
        },
        // Nobody plays Bedrock without signing in.
        (AccountKind::Offline, Edition::Bedrock) => Err("edition"),
    }
}

/// The name of an account that plays `edition`, as `mc_name` stores it.
///
/// # Errors
/// The column's name when the edition has no such name.
pub(super) fn read_name(edition: Edition, mc_name: &str) -> Result<AccountName, &'static str> {
    AccountName::try_new(edition, mc_name).map_err(|_| "mc_name")
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use rstest::rstest;

    use super::*;

    const JAVA: &str = "069a79f4-44e9-4726-a5be-fca90e38aaf5";
    const BEDROCK: &str = "00000000-0000-0000-0009-01f1a2b3c4d5";

    fn java() -> McUuid {
        JAVA.parse().unwrap()
    }

    fn bedrock() -> Xuid {
        Xuid::try_from(0x0009_01f1_a2b3_c4d5).unwrap()
    }

    #[test]
    fn an_xbox_id_is_the_low_half_of_the_column() {
        assert_eq!(bedrock_text(bedrock()), BEDROCK);
        assert_eq!(parse_bedrock(BEDROCK), Some(bedrock()));
    }

    #[rstest]
    #[case::java(JAVA)]
    #[case::zero("00000000-0000-0000-0000-000000000000")]
    #[case::one_bit_too_high("00000000-0000-0001-0009-01f1a2b3c4d5")]
    #[case::uppercase("00000000-0000-0000-0009-01F1A2B3C4D5")]
    #[case::simple("0000000000000000000901f1a2b3c4d5")]
    #[case::the_number("2535285000000000")]
    #[case::empty("")]
    fn other_text_is_no_xbox_id(#[case] text: &str) {
        assert_eq!(parse_bedrock(text), None);
    }

    #[rstest]
    #[case::bedrock(BEDROCK)]
    #[case::zero("00000000-0000-0000-0000-000000000000")]
    #[case::uppercase("069A79F4-44E9-4726-A5BE-FCA90E38AAF5")]
    #[case::simple("069a79f444e94726a5befca90e38aaf5")]
    #[case::empty("")]
    fn other_text_is_no_java_player(#[case] text: &str) {
        assert_eq!(parse_java(text), None);
    }

    #[rstest]
    #[case::java("microsoft", "java", Some(JAVA), Ok(Player::Java(java())))]
    #[case::bedrock("microsoft", "bedrock", Some(BEDROCK), Ok(Player::Bedrock(bedrock())))]
    #[case::offline("offline", "java", None, Ok(Player::Offline))]
    #[case::unknown_kind("mojang", "java", Some(JAVA), Err("kind"))]
    #[case::unknown_edition("microsoft", "legacy", Some(JAVA), Err("edition"))]
    #[case::offline_bedrock("offline", "bedrock", None, Err("edition"))]
    #[case::java_with_an_xbox_id("microsoft", "java", Some(BEDROCK), Err("mc_uuid"))]
    #[case::bedrock_with_a_java_uuid("microsoft", "bedrock", Some(JAVA), Err("mc_uuid"))]
    #[case::java_without("microsoft", "java", None, Err("mc_uuid"))]
    #[case::bedrock_without("microsoft", "bedrock", None, Err("mc_uuid"))]
    #[case::offline_with("offline", "java", Some(JAVA), Err("mc_uuid"))]
    fn a_player_is_read_only_from_columns_that_agree(
        #[case] kind: &str,
        #[case] edition: &str,
        #[case] mc_uuid: Option<&str>,
        #[case] expected: Result<Player, &'static str>,
    ) {
        assert_eq!(read_player(kind, edition, mc_uuid), expected);
    }

    #[test]
    fn a_name_is_read_as_its_edition_writes_it() {
        assert_eq!(
            read_name(Edition::Bedrock, "Afk Bot#1234")
                .unwrap()
                .as_str(),
            "Afk Bot#1234"
        );
        assert_eq!(read_name(Edition::Java, "Afk Bot#1234"), Err("mc_name"));
    }

    proptest! {
        #[test]
        fn every_xbox_id_comes_back_from_the_column(number in 1..=u64::MAX) {
            let xuid = Xuid::try_from(number).unwrap();

            let text = bedrock_text(xuid);

            prop_assert_eq!(parse_bedrock(&text), Some(xuid));
            prop_assert_eq!(parse_java(&text), None);
        }

        /// Mojang gives out random UUIDs (version 4), and an offline server
        /// makes a player's from the name's hash (version 3): both have the
        /// version in the half that's zero for an Xbox ID.
        #[test]
        fn no_uuid_a_java_player_can_have_reads_as_an_xbox_id(bytes in any::<[u8; 16]>()) {
            for uuid in [
                uuid::Builder::from_random_bytes(bytes).into_uuid(),
                uuid::Builder::from_md5_bytes(bytes).into_uuid(),
            ] {
                let uuid = McUuid::try_from(uuid).unwrap();

                let text = java_text(uuid).unwrap();

                prop_assert_eq!(parse_java(&text), Some(uuid));
                prop_assert_eq!(parse_bedrock(&text), None);
            }
        }
    }
}
