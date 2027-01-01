//! [`VaultBedrockRecords`]: the [`BedrockRecords`] over the vault
//! (ADR-0072, L10).
//!
//! # The record
//! What the vault seals, for the purpose `ms_bedrock` and the account's ID:
//!
//! | bytes | what |
//! |---|---|
//! | 1 | the form, `FORM_2` |
//! | 32 | the device's private number, the highest byte first |
//! | 16 | the device's ID, as a UUID's bytes |
//! | 32 | the fingerprint of the player it was linked with |
//! | the rest, 1 to 16,384 | the refresh token, visible ASCII |
//!
//! The first byte is there so that a later form can be told from this one. A
//! stored account can't be signed in again without its record, so the form
//! never changes under the same byte: a test writes one out by hand. Form 1
//! had no player, and no release ever wrote it, so it isn't read.

use std::sync::Arc;

use fleet_core::id::AccountId;
use fleet_core::mc::DeviceId;
use secrecy::{ExposeSecret as _, SecretString};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::ports::bedrock_auth::{BedrockDevice, DeviceKey, PlayerFingerprint};
use crate::ports::bedrock_record::{BedrockRecordError, BedrockRecords, BedrockSignIn, RecordRule};
use crate::ports::msauth::{RefreshToken, TokenError};
use crate::ports::vault::{Vault, VaultError, VaultPurpose};

/// The first byte of the one form there is.
const FORM_2: u8 = 2;
/// The length of a device's ID.
const ID_LEN: usize = 16;
/// The length of what stands before the refresh token.
const HEAD_LEN: usize = 1 + DeviceKey::LEN + ID_LEN + PlayerFingerprint::LEN;

/// The Bedrock accounts' records, sealed by a [`Vault`].
#[derive(Debug, Clone)]
pub struct VaultBedrockRecords {
    vault: Arc<dyn Vault>,
}

impl VaultBedrockRecords {
    /// The records that `vault` seals.
    #[must_use]
    pub fn new(vault: Arc<dyn Vault>) -> Self {
        Self { vault }
    }
}

impl BedrockRecords for VaultBedrockRecords {
    fn seal(
        &self,
        account: AccountId,
        device: &BedrockDevice,
        player: &PlayerFingerprint,
        refresh: &RefreshToken,
    ) -> Result<Vec<u8>, VaultError> {
        let token = refresh.expose_secret().as_bytes();
        // Made in one piece, so no smaller copy of it is left behind, and
        // wiped when it's sealed.
        let mut record = Zeroizing::new(Vec::with_capacity(HEAD_LEN.saturating_add(token.len())));
        record.push(FORM_2);
        record.extend_from_slice(device.key.secret().expose_secret());
        record.extend_from_slice(device.id.get().as_bytes());
        record.extend_from_slice(player.as_bytes());
        record.extend_from_slice(token);
        self.vault
            .seal(VaultPurpose::MsBedrockSignIn, account.into(), &record)
    }

    fn open(
        &self,
        account: AccountId,
        envelope: &[u8],
    ) -> Result<BedrockSignIn, BedrockRecordError> {
        let record = self
            .vault
            .open(VaultPurpose::MsBedrockSignIn, account.into(), envelope)?;
        Ok(read(record.expose_secret())?)
    }
}

/// The sign-in that `record` holds.
fn read(record: &[u8]) -> Result<BedrockSignIn, RecordRule> {
    let (form, rest) = record.split_first().ok_or(RecordRule::Short)?;
    // First: what follows is read by the form, its length too.
    if *form != FORM_2 {
        return Err(RecordRule::Form);
    }
    let (number, rest) = rest
        .split_at_checked(DeviceKey::LEN)
        .ok_or(RecordRule::Short)?;
    let (id, rest) = rest
        .split_first_chunk::<ID_LEN>()
        .ok_or(RecordRule::Short)?;
    let (player, token) = rest
        .split_first_chunk::<{ PlayerFingerprint::LEN }>()
        .ok_or(RecordRule::Short)?;
    let key = DeviceKey::try_from(number).map_err(|_| RecordRule::DeviceKey)?;
    let id = DeviceId::try_from(Uuid::from_bytes(*id)).map_err(|_| RecordRule::DeviceId)?;
    // Not `String::from_utf8`: its error would carry the bytes.
    let token =
        core::str::from_utf8(token).map_err(|_| RecordRule::Token(TokenError::Character))?;
    let refresh = RefreshToken::try_from(SecretString::from(token)).map_err(RecordRule::Token)?;
    Ok(BedrockSignIn {
        device: BedrockDevice { key, id },
        player: PlayerFingerprint::from(*player),
        refresh,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use fleet_core::system::RandomError;
    use fleet_testkit::system::SeededRandom;
    use rstest::rstest;
    use secrecy::SecretBox;

    use super::*;
    use crate::infra::crypto::vault::{VaultKeys, XChaChaVault};
    use crate::ports::msauth::MAX_TOKEN_BYTES;

    /// A device's private number that no other test uses, so a text that has
    /// it can only have it from here.
    const NUMBER: [u8; DeviceKey::LEN] = [0x5a; DeviceKey::LEN];
    const ID: [u8; ID_LEN] = [0xc3; ID_LEN];
    const PLAYER: [u8; PlayerFingerprint::LEN] = [0xe7; PlayerFingerprint::LEN];
    const TOKEN: &str = "M.C5_afkfleet-record-marker";

    fn vault() -> Arc<dyn Vault> {
        let keys = BTreeMap::from([(7, SecretBox::new(Box::new([0x42; 32])))]);
        Arc::new(XChaChaVault::new(
            VaultKeys::from_keys(keys, 7).unwrap(),
            Arc::new(SeededRandom::new(5)),
        ))
    }

    fn account(n: u8) -> AccountId {
        AccountId::try_from(Uuid::from_bytes([
            0x01, 0x92, 0xa3, 0xb4, 0xc5, 0xd6, 0x7e, 0x8f, 0x9a, 0x0b, 0x1c, 0x2d, 0x3e, 0x4f,
            0x5a, n,
        ]))
        .unwrap()
    }

    fn device() -> BedrockDevice {
        BedrockDevice {
            key: DeviceKey::try_from(NUMBER.as_slice()).unwrap(),
            id: DeviceId::try_from(Uuid::from_bytes(ID)).unwrap(),
        }
    }

    fn player() -> PlayerFingerprint {
        PlayerFingerprint::from(PLAYER)
    }

    fn token(text: &str) -> RefreshToken {
        RefreshToken::try_from(SecretString::from(text)).unwrap()
    }

    /// A record written by hand, as the module's table has it.
    fn written(form: u8, number: &[u8], id: &[u8], player: &[u8], token: &[u8]) -> Vec<u8> {
        [&[form], number, id, player, token].concat()
    }

    /// What opening `plaintext`, sealed for the account as its sign-in, says.
    fn opened(plaintext: &[u8]) -> Result<BedrockSignIn, BedrockRecordError> {
        let vault = vault();
        let envelope = vault
            .seal(VaultPurpose::MsBedrockSignIn, account(1).into(), plaintext)
            .unwrap();
        VaultBedrockRecords::new(vault).open(account(1), &envelope)
    }

    // --- The form ------------------------------------------------------------

    /// The form is fixed once an account is stored in it: this is the one
    /// place that writes it without the code under test.
    #[test]
    fn a_sealed_record_is_the_form_the_number_the_id_the_player_and_the_token() {
        let vault = vault();
        let records = VaultBedrockRecords::new(Arc::clone(&vault));

        let envelope = records
            .seal(account(1), &device(), &player(), &token(TOKEN))
            .unwrap();

        let plaintext = vault
            .open(VaultPurpose::MsBedrockSignIn, account(1).into(), &envelope)
            .unwrap();
        assert_eq!(
            plaintext.expose_secret().as_slice(),
            written(2, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes())
        );
    }

    #[test]
    fn a_record_written_by_hand_opens() {
        let sign_in = opened(&written(2, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes())).unwrap();

        assert_eq!(sign_in.device.key.secret().expose_secret(), &NUMBER);
        assert_eq!(sign_in.device.id, device().id);
        assert_eq!(sign_in.player, player());
        assert_eq!(sign_in.refresh.expose_secret(), TOKEN);
    }

    #[rstest]
    #[case::the_shortest(1)]
    #[case::the_longest(MAX_TOKEN_BYTES)]
    fn a_token_of_any_length_comes_back(#[case] len: usize) {
        let records = VaultBedrockRecords::new(vault());
        let text = "t".repeat(len);

        let envelope = records
            .seal(account(1), &device(), &player(), &token(&text))
            .unwrap();
        let sign_in = records.open(account(1), &envelope).unwrap();

        assert_eq!(sign_in.refresh.expose_secret(), text);
    }

    // --- What isn't a record ---------------------------------------------------

    #[rstest]
    #[case::nothing(Vec::new(), RecordRule::Short)]
    #[case::the_form_alone(vec![2], RecordRule::Short)]
    #[case::one_byte_of_the_id_missing(written(2, &NUMBER, &ID[1..], b"", b""), RecordRule::Short)]
    #[case::one_byte_of_the_player_missing(
        written(2, &NUMBER, &ID, &PLAYER[1..], b""),
        RecordRule::Short
    )]
    #[case::no_token(written(2, &NUMBER, &ID, &PLAYER, b""), RecordRule::Token(TokenError::Length))]
    #[case::too_long_a_token(
        written(2, &NUMBER, &ID, &PLAYER, &vec![b't'; MAX_TOKEN_BYTES + 1]),
        RecordRule::Token(TokenError::Length)
    )]
    #[case::a_space_in_the_token(
        written(2, &NUMBER, &ID, &PLAYER, b"a token"),
        RecordRule::Token(TokenError::Character)
    )]
    #[case::a_line_after_the_token(
        written(2, &NUMBER, &ID, &PLAYER, b"token\n"),
        RecordRule::Token(TokenError::Character)
    )]
    #[case::bytes_that_are_no_text(
        written(2, &NUMBER, &ID, &PLAYER, &[0xff, 0xfe]),
        RecordRule::Token(TokenError::Character)
    )]
    #[case::form_0(written(0, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes()), RecordRule::Form)]
    #[case::form_1(written(1, &NUMBER, &ID, b"", TOKEN.as_bytes()), RecordRule::Form)]
    #[case::a_later_form(written(3, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes()), RecordRule::Form)]
    #[case::a_later_form_thats_short(vec![3], RecordRule::Form)]
    #[case::number_0(
        written(2, &[0; DeviceKey::LEN], &ID, &PLAYER, TOKEN.as_bytes()),
        RecordRule::DeviceKey
    )]
    #[case::a_number_past_the_order(
        written(2, &[0xff; DeviceKey::LEN], &ID, &PLAYER, TOKEN.as_bytes()),
        RecordRule::DeviceKey
    )]
    #[case::the_nil_id(
        written(2, &NUMBER, &[0; ID_LEN], &PLAYER, TOKEN.as_bytes()),
        RecordRule::DeviceId
    )]
    // What `vault` and the tests before this form sealed there: a token alone.
    #[case::a_token_alone(
        b"M.C5_a-refresh-token-that-is-longer-than-the-head-of-a-record".to_vec(),
        RecordRule::Form
    )]
    fn whatever_isnt_exactly_a_record_is_an_error(
        #[case] plaintext: Vec<u8>,
        #[case] expected: RecordRule,
    ) {
        match opened(&plaintext) {
            Err(BedrockRecordError::Malformed(rule)) => assert_eq!(rule, expected),
            other => panic!("{other:?}"),
        }
    }

    // --- Whose it is ---------------------------------------------------------

    #[test]
    fn a_record_opens_only_for_its_own_account() {
        let records = VaultBedrockRecords::new(vault());
        let envelope = records
            .seal(account(1), &device(), &player(), &token(TOKEN))
            .unwrap();

        let other = records.open(account(2), &envelope);

        assert!(
            matches!(
                other,
                Err(BedrockRecordError::Vault(VaultError::Rejected {
                    key_id: 7
                }))
            ),
            "{other:?}"
        );
    }

    /// A Java account's refresh token isn't a sign-in, whatever its bytes.
    #[test]
    fn no_other_secret_of_the_account_opens_as_its_record() {
        let vault = vault();
        let envelope = vault
            .seal(
                VaultPurpose::MsRefreshToken,
                account(1).into(),
                &written(2, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes()),
            )
            .unwrap();

        let other = VaultBedrockRecords::new(vault).open(account(1), &envelope);

        assert!(
            matches!(
                other,
                Err(BedrockRecordError::Vault(VaultError::Rejected { .. }))
            ),
            "{other:?}"
        );
    }

    #[test]
    fn a_vault_that_cant_seal_says_so() {
        let random = SeededRandom::new(5);
        random.fail_next(RandomError::Unavailable);
        let keys = BTreeMap::from([(7, SecretBox::new(Box::new([0x42; 32])))]);
        let vault = XChaChaVault::new(VaultKeys::from_keys(keys, 7).unwrap(), Arc::new(random));

        let sealed = VaultBedrockRecords::new(Arc::new(vault)).seal(
            account(1),
            &device(),
            &player(),
            &token(TOKEN),
        );

        assert!(matches!(sealed, Err(VaultError::Random(_))), "{sealed:?}");
    }

    // --- No secret in a text -----------------------------------------------------

    /// Neither what was opened nor why it couldn't be says a part of it.
    #[test]
    fn no_debug_and_no_error_has_a_part_of_the_record() {
        let sign_in = opened(&written(2, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes())).unwrap();
        let broken = [
            opened(&written(
                2,
                &NUMBER,
                &ID,
                &PLAYER,
                b"afkfleet-record-marker \n",
            ))
            .unwrap_err(),
            opened(&written(0x5a, &NUMBER, &ID, &PLAYER, TOKEN.as_bytes())).unwrap_err(),
            opened(&written(2, &[0xff; 32], &ID, &PLAYER, TOKEN.as_bytes())).unwrap_err(),
        ];

        let mut texts = vec![format!("{sign_in:?}")];
        for error in broken {
            texts.push(error.to_string());
            texts.push(format!("{error:?}"));
        }

        let id = device().id.get();
        for text in texts {
            for part in [
                "marker",
                "90",
                "5a5a",
                "5A5A",
                "195",
                "231",
                "e7e7",
                "E7E7",
                &id.hyphenated().to_string(),
                &id.simple().to_string(),
            ] {
                assert!(!text.contains(part), "{part} in {text}");
            }
        }
    }

    #[rstest]
    #[case::short(RecordRule::Short, "it's too short")]
    #[case::form(RecordRule::Form, "its form is unknown")]
    #[case::key(RecordRule::DeviceKey, "its device's number isn't a private key")]
    #[case::id(RecordRule::DeviceId, "its device's ID is the nil UUID")]
    #[case::token(
        RecordRule::Token(TokenError::Length),
        "its refresh token isn't a valid token"
    )]
    fn each_rule_has_its_text(#[case] rule: RecordRule, #[case] text: &str) {
        assert_eq!(rule.to_string(), text);
        assert_eq!(
            BedrockRecordError::from(rule).to_string(),
            format!("the record can't be read: {text}")
        );
    }
}
