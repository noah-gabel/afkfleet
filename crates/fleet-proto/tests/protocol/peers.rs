//! A server and an agent of different releases (ADR-0067). The server is
//! updated first and the agents after it, so for a while each kind of peer
//! meets the other. What must hold whoever is older: a Bedrock bot is never
//! read as a Java one, and a Bedrock login never as a Java session.
//!
//! What these tests read of the other releases' messages is written out here,
//! since the generated code knows only today's.

use fleet_core::bot::{BotAccount, BotSpec, DesiredRunState};
use fleet_core::mc::GrantedSession;
use fleet_core::mode::ModeDefinition;
use fleet_proto::control::{
    AgentMessage, Hello, ServerMessage, SessionGrant, SessionRequestId, VIEWS_LEVEL, ViewSupport,
    read_hello,
};
use fleet_proto::generated as wire;
use fleet_proto::{ConvertError, PROTOCOL_VERSION, Problem};
use prost::Message;

/// Of the messages a Bedrock account changed, the fields these tests read,
/// under the numbers they had before it. They aren't any release's whole
/// messages: a hello's bots and most of an online session are left out, and
/// the first releases' hello had no `script_api` and no `facts`.
mod before {
    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct Hello {
        #[prost(string, tag = "1")]
        pub(super) name: String,
        #[prost(string, tag = "2")]
        pub(super) agent_version: String,
        #[prost(uint32, tag = "3")]
        pub(super) protocol_version: u32,
        #[prost(uint32, tag = "4")]
        pub(super) capacity: u32,
        #[prost(uint32, tag = "6")]
        pub(super) script_api: u32,
        #[prost(uint32, tag = "7")]
        pub(super) facts: u32,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct BotAccount {
        #[prost(oneof = "Account", tags = "1, 2")]
        pub(super) account: Option<Account>,
    }

    #[derive(Clone, PartialEq, Eq, prost::Oneof)]
    pub(super) enum Account {
        #[prost(string, tag = "1")]
        OfflineUsername(String),
        #[prost(bytes = "vec", tag = "2")]
        OnlineAccountId(Vec<u8>),
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct SessionGrant {
        #[prost(uint64, tag = "1")]
        pub(super) id: u64,
        #[prost(bytes = "vec", tag = "2")]
        pub(super) bot_id: Vec<u8>,
        #[prost(oneof = "Session", tags = "3, 4")]
        pub(super) session: Option<Session>,
    }

    #[derive(Clone, PartialEq, prost::Oneof)]
    pub(super) enum Session {
        #[prost(message, tag = "3")]
        Online(OnlineSession),
        #[prost(message, tag = "4")]
        Offline(OfflineSession),
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct OnlineSession {
        #[prost(string, tag = "1")]
        pub(super) username: String,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct OfflineSession {
        #[prost(string, tag = "1")]
        pub(super) username: String,
    }
}

/// The two messages as a later release might have them, with a kind of account
/// and of session this one doesn't know.
mod later {
    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct BotAccount {
        #[prost(bytes = "vec", tag = "4")]
        pub(super) another_edition_account_id: Vec<u8>,
    }

    #[derive(Clone, PartialEq, prost::Message)]
    pub(super) struct SessionGrant {
        #[prost(uint64, tag = "1")]
        pub(super) id: u64,
        #[prost(bytes = "vec", tag = "2")]
        pub(super) bot_id: Vec<u8>,
        #[prost(message, optional, tag = "6")]
        pub(super) another_edition: Option<super::before::OfflineSession>,
    }
}

const BOT: &str = "018bcfe5-6800-7bab-abab-abababababab";
const ACCOUNT: &str = "018bcfe5-6800-7ddd-8ddd-dddddddddddd";

fn bytes(text: &str) -> Vec<u8> {
    text.parse::<uuid::Uuid>().unwrap().as_bytes().to_vec()
}

fn spec(account: BotAccount) -> BotSpec {
    BotSpec {
        id: BOT.parse().unwrap(),
        account,
        server: "mc.example.com".parse().unwrap(),
        mode: ModeDefinition::afk(),
        desired: DesiredRunState::Running,
        conflict_texts: fleet_core::disconnect::ConflictTexts::default(),
        chat_rate: fleet_core::chat::ChatRate::default(),
        chat_formats: fleet_core::chat::ChatFormats::default(),
    }
}

/// What an agent from before finds of the account in a spec of today's.
fn account_before(account: BotAccount) -> Option<before::Account> {
    let written = wire::BotSpec::from(spec(account)).account.unwrap();
    before::BotAccount::decode(written.encode_to_vec().as_slice())
        .unwrap()
        .account
}

/// Today's grant of a Bedrock login, on the wire.
fn bedrock_grant() -> Vec<u8> {
    let login = fleet_core::mc::BedrockLogin {
        token: "not-a-real.multiplayer.token".parse().unwrap(),
        key: fleet_core::mc::LoginKey::try_from([0x5A; 48].as_slice()).unwrap(),
        device_id: uuid::Uuid::max().try_into().unwrap(),
        gamertag: Some("AfkBot1".parse().unwrap()),
        expires_at: chrono::DateTime::from_timestamp(1_790_000_000, 0).unwrap(),
    };
    let message = wire::ServerMessage::try_from(ServerMessage::SessionGrant(SessionGrant {
        id: SessionRequestId::new(core::num::NonZeroU64::MIN),
        bot_id: BOT.parse().unwrap(),
        credentials: GrantedSession::Bedrock(login),
    }))
    .unwrap();
    let Some(wire::server_message::Msg::SessionGrant(grant)) = message.msg else {
        panic!("a grant");
    };
    grant.encode_to_vec()
}

fn hello(translator: bool) -> Hello {
    Hello {
        name: "agent-1".parse().unwrap(),
        agent_version: "0.6.0".parse().unwrap(),
        protocol_version: PROTOCOL_VERSION,
        capacity: 20_u32.try_into().unwrap(),
        running: Vec::new(),
        script_api: 3,
        facts: 1,
        translator,
        views: ViewSupport {
            level: VIEWS_LEVEL,
            at_once: 4,
        },
    }
}

// --- A newer server, an older agent ----------------------------------------------

#[test]
fn an_older_agent_finds_no_account_in_a_bedrock_bot() {
    assert_eq!(
        account_before(BotAccount::Bedrock(ACCOUNT.parse().unwrap())),
        None
    );
}

#[test]
fn an_older_agent_reads_a_java_bots_account_as_before() {
    assert_eq!(
        account_before(BotAccount::Online(ACCOUNT.parse().unwrap())),
        Some(before::Account::OnlineAccountId(bytes(ACCOUNT)))
    );
    assert_eq!(
        account_before(BotAccount::Offline("AfkBot1".parse().unwrap())),
        Some(before::Account::OfflineUsername("AfkBot1".to_owned()))
    );
}

#[test]
fn an_older_agent_finds_no_session_in_a_bedrock_grant() {
    let read = before::SessionGrant::decode(bedrock_grant().as_slice()).unwrap();

    assert_eq!(read.id, 1);
    assert_eq!(read.bot_id, bytes(BOT));
    assert_eq!(read.session, None);
}

/// The rule the server must keep, since an older agent ends its whole stream
/// at such a bot: a hello that doesn't say it has a translator has none.
#[test]
fn an_older_agents_hello_has_no_translator() {
    let older = before::Hello {
        name: "agent-1".to_owned(),
        agent_version: "0.5.1".to_owned(),
        protocol_version: PROTOCOL_VERSION,
        capacity: 20,
        script_api: 3,
        facts: 1,
    };
    let hello = wire::Hello::decode(older.encode_to_vec().as_slice()).unwrap();

    let read = read_hello(wire::AgentMessage {
        msg: Some(wire::agent_message::Msg::Hello(hello)),
    })
    .unwrap();

    assert!(!read.translator);
    assert_eq!(read.views, ViewSupport::NONE, "nor does it send a view");
    assert_eq!(read.agent_version.as_str(), "0.5.1");
}

// --- An older server, a newer agent ----------------------------------------------

#[test]
fn an_older_server_reads_a_newer_agents_hello_as_before() {
    let message = wire::AgentMessage::try_from(AgentMessage::Hello(hello(true))).unwrap();
    let Some(wire::agent_message::Msg::Hello(written)) = message.msg else {
        panic!("a hello");
    };

    let read = before::Hello::decode(written.encode_to_vec().as_slice()).unwrap();

    assert!(written.translator, "what the older server skips");
    assert_eq!((written.views, written.views_at_once), (1, 4), "and this");
    assert_eq!(
        read,
        before::Hello {
            name: "agent-1".to_owned(),
            agent_version: "0.6.0".to_owned(),
            protocol_version: PROTOCOL_VERSION,
            capacity: 20,
            script_api: 3,
            facts: 1,
        }
    );
}

#[test]
fn an_older_servers_accounts_are_java_accounts() {
    for (written, expected) in [
        (
            before::Account::OnlineAccountId(bytes(ACCOUNT)),
            BotAccount::Online(ACCOUNT.parse().unwrap()),
        ),
        (
            before::Account::OfflineUsername("AfkBot1".to_owned()),
            BotAccount::Offline("AfkBot1".parse().unwrap()),
        ),
    ] {
        let account = before::BotAccount {
            account: Some(written),
        };
        let mut spec = wire::BotSpec::from(spec(BotAccount::Bedrock(ACCOUNT.parse().unwrap())));
        spec.account = Some(wire::BotAccount::decode(account.encode_to_vec().as_slice()).unwrap());

        assert_eq!(
            BotSpec::try_from(spec).map(|spec| spec.account),
            Ok(expected)
        );
    }
}

// --- A later release, with a third edition ---------------------------------------

#[test]
fn an_edition_this_version_doesnt_know_is_no_account() {
    let later = later::BotAccount {
        another_edition_account_id: bytes(ACCOUNT),
    };
    let mut spec = wire::BotSpec::from(spec(BotAccount::Offline("AfkBot1".parse().unwrap())));
    spec.account = Some(wire::BotAccount::decode(later.encode_to_vec().as_slice()).unwrap());

    assert_eq!(
        BotSpec::try_from(spec),
        Err(ConvertError::new("BotAccount.account", Problem::Missing))
    );
}

/// Today's grant of a Bedrock login, but for `name` in the gamertag's place,
/// as this version reads it.
fn login_named(name: &str) -> Result<SessionGrant, ConvertError> {
    let mut grant = wire::SessionGrant::decode(bedrock_grant().as_slice()).unwrap();
    let Some(wire::session_grant::Session::Bedrock(session)) = &mut grant.session else {
        panic!("a Bedrock login");
    };
    name.clone_into(&mut session.gamertag);
    let message = wire::ServerMessage {
        msg: Some(wire::server_message::Msg::SessionGrant(grant)),
    };
    let ServerMessage::SessionGrant(read) = ServerMessage::try_from(message)? else {
        panic!("a grant");
    };
    Ok(read)
}

/// A later server may take a name this version doesn't. A grant it can't read
/// would end the stream for every bot of the agent, so such a name costs the
/// login its name and nothing else.
#[rstest::rstest]
#[case::that_fits("Afk Bot#1234", Some("Afk Bot#1234"))]
#[case::of_the_longest_length(
    "A2345678901234567890123456789012",
    Some("A2345678901234567890123456789012")
)]
#[case::that_is_missing("", None)]
#[case::one_character_too_long("A23456789012345678901234567890123", None)]
#[case::far_too_long(&"A".repeat(100_000), None)]
#[case::with_a_formatting_code("§cAfkBot1", None)]
#[case::with_an_invisible_character("Afk\u{200D}Bot", None)]
#[case::with_a_line_break("Afk\nBot", None)]
#[case::with_a_space_behind("AfkBot1 ", None)]
fn a_name_this_version_doesnt_take_costs_a_login_only_its_name(
    #[case] name: &str,
    #[case] read_as: Option<&str>,
) {
    let read = login_named(name).unwrap();

    let GrantedSession::Bedrock(login) = &read.credentials else {
        panic!("a Bedrock login");
    };
    assert_eq!(
        login
            .gamertag
            .as_ref()
            .map(fleet_core::value::Gamertag::as_str),
        read_as
    );
    // The rest is what was sent.
    let named = login_named("AfkBot1").unwrap();
    let GrantedSession::Bedrock(sent) = named.credentials else {
        panic!("a Bedrock login");
    };
    let sent = SessionGrant {
        credentials: GrantedSession::Bedrock(fleet_core::mc::BedrockLogin {
            gamertag: login.gamertag.clone(),
            ..sent
        }),
        ..named
    };
    assert!(crate::same_grant(&read, &sent), "{read:?}");
}

#[test]
fn a_kind_of_session_this_version_doesnt_know_is_no_session() {
    let later = later::SessionGrant {
        id: 1,
        bot_id: bytes(BOT),
        another_edition: Some(before::OfflineSession {
            username: "AfkBot1".to_owned(),
        }),
    };
    let grant = wire::SessionGrant::decode(later.encode_to_vec().as_slice()).unwrap();
    let message = wire::ServerMessage {
        msg: Some(wire::server_message::Msg::SessionGrant(grant)),
    };

    assert_eq!(
        ServerMessage::try_from(message).err(),
        Some(ConvertError::new("SessionGrant.session", Problem::Missing))
    );
}
