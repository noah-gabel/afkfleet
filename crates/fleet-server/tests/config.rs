//! `fleet_server::config::load` against real files and environment
//! variables. Every test runs inside `figment::Jail`: its own directory, and
//! an environment that's restored afterwards.
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::num::NonZeroU32;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use chrono::TimeDelta;
use figment::Jail;
use fleet_core::auth::{InviteTtl, LockoutPolicy, SessionPolicy};
use fleet_core::authz::{CommandAllowlist, CommandAllowlistError};
use fleet_core::backup::BackupPolicy;
use fleet_core::chat::ChatRate;
use fleet_core::placement::{BedrockServers, BedrockServersError, PlacePolicy};
use fleet_core::retention::{AuditRetention, ChatBound, ChatRetention};
use fleet_server::config::{
    AccountsConfig, Argon2Params, AuditConfig, AuthConfig, BackupConfig, BedrockConfig, ChatConfig,
    ConfigError, DatabaseConfig, GrpcConfig, Heartbeats, HttpConfig, LinkFlowLimits,
    LiveViewConfig, LogConfig, LogFilterError, LogFormat, ParseError, ParseProblem, ParseSource,
    PkiPaths, ProblemKind, Problems, Rate, RateLimitConfig, ServerConfig, UnknownLogFormatError,
    VaultConfig, load,
};
use fleet_server::http::rate_limit::{IpNet, IpNetError, TrustedProxies};
use fleet_startup::telemetry::{NoRules, layer_with};
use fleet_testkit::jail::in_jail;
use fleet_testkit::log_buffer::LogBuffer;
use rstest::rstest;
use tracing_subscriber::layer::SubscriberExt as _;

/// A day in seconds.
const DAY: u64 = 24 * 60 * 60;

/// The dev-mode warning, word for word.
const DEV_MODE_WARNING: &str = "dev mode is on: development-only features are enabled; never run a production server in dev mode";

/// An absolute path for the database, inside the jail.
fn db_path(jail: &Jail) -> PathBuf {
    jail.directory().join("afkfleet.db")
}

/// A TOML string for `path`; a literal string, so Windows backslashes stay.
fn toml_path(path: &Path) -> String {
    format!("'{}'", path.display())
}

/// The smallest valid config: only the database path.
fn minimal(jail: &Jail) -> String {
    format!(
        "[database]\npath = {}\n{}",
        toml_path(&db_path(jail)),
        vault(jail)
    )
}

/// An absolute path for vault key `id`, inside the jail. Loading the config
/// never reads it, so the file doesn't exist.
fn key_path(jail: &Jail, id: u32) -> PathBuf {
    jail.directory().join(format!("vault-key-{id}"))
}

/// The smallest valid `[vault]`: key 1, active.
fn vault(jail: &Jail) -> String {
    format!(
        "[vault]\nmaster_key_files = {{ 1 = {} }}\nactive_key_id = 1\n",
        toml_path(&key_path(jail, 1))
    )
}

/// The config of [`vault`].
fn vault_config(jail: &Jail) -> VaultConfig {
    VaultConfig {
        key_files: BTreeMap::from([(1, key_path(jail, 1))]),
        active_key_id: 1,
    }
}

/// An absolute path for one of the PKI's files, inside the jail. Loading the
/// config never reads it.
fn pki_path(jail: &Jail, name: &str) -> PathBuf {
    jail.directory().join("pki").join(name)
}

/// The paths of [`grpc`].
fn pki_paths(jail: &Jail) -> PkiPaths {
    PkiPaths {
        ca_cert_file: pki_path(jail, "ca.crt"),
        ca_key_file: pki_path(jail, "ca.key"),
        server_cert_file: pki_path(jail, "server.crt"),
        server_key_file: pki_path(jail, "server.key"),
    }
}

/// The smallest valid `[grpc]`: its four files.
fn grpc(jail: &Jail) -> String {
    format!(
        "[grpc]\nca_cert_file = {}\nca_key_file = {}\nserver_cert_file = {}\nserver_key_file = {}\n",
        toml_path(&pki_path(jail, "ca.crt")),
        toml_path(&pki_path(jail, "ca.key")),
        toml_path(&pki_path(jail, "server.crt")),
        toml_path(&pki_path(jail, "server.key")),
    )
}

fn load_toml(jail: &mut Jail, toml: &str) -> Result<ServerConfig, ConfigError> {
    jail.create_file("server.toml", toml).unwrap();
    load(&jail.directory().join("server.toml"))
}

fn invalid(result: Result<ServerConfig, ConfigError>) -> Problems {
    match result {
        Err(ConfigError::Invalid(problems)) => problems,
        other => panic!("expected validation problems, got {other:?}"),
    }
}

fn parse_error(result: Result<ServerConfig, ConfigError>) -> ParseError {
    match result {
        Err(ConfigError::Parse(error)) => *error,
        other => panic!("expected a parse error, got {other:?}"),
    }
}

fn keys(problems: &Problems) -> Vec<String> {
    problems
        .iter()
        .map(|problem| problem.key().to_string())
        .collect()
}

fn kinds(problems: &Problems) -> Vec<ProblemKind> {
    problems
        .iter()
        .map(|problem| problem.kind().clone())
        .collect()
}

fn addr(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

fn net(text: &str) -> IpNet {
    text.parse().unwrap()
}

fn nonzero(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).unwrap()
}

fn is_the_file(source: &ParseSource) -> bool {
    matches!(source, ParseSource::File { path } if path.ends_with("server.toml"))
}

/// Runs `warn_if_dev_mode` under fleet-startup's layer, as the server logs.
fn dev_mode_lines(config: &ServerConfig) -> LogBuffer {
    let buffer = LogBuffer::default();
    let subscriber = tracing_subscriber::registry().with(layer_with(
        &LogConfig::default(),
        &NoRules,
        false,
        buffer.clone(),
    ));
    tracing::subscriber::with_default(subscriber, || config.warn_if_dev_mode());
    buffer
}

// --- Valid configs ---------------------------------------------------------

#[test]
fn only_the_database_path_and_the_vault_are_required() {
    in_jail(|jail| {
        let toml = minimal(jail);

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config,
            ServerConfig {
                dev_mode: false,
                http: HttpConfig {
                    bind: addr("127.0.0.1:8080"),
                    request_timeout: Duration::from_secs(15),
                    max_body_bytes: 65_536,
                    trusted_proxies: TrustedProxies::default(),
                },
                database: DatabaseConfig {
                    path: db_path(jail),
                    backups: None
                },
                log: LogConfig::default(),
                auth: AuthConfig {
                    argon2: Argon2Params::default(),
                    sessions: SessionPolicy::default(),
                    lockout: LockoutPolicy::default(),
                    invites: InviteTtl::default(),
                },
                vault: vault_config(jail),
                rate_limits: RateLimitConfig::default(),
                accounts: AccountsConfig::default(),
                chat: ChatConfig::default(),
                bedrock: BedrockConfig::default(),
                audit: AuditConfig::default(),
                live_view: LiveViewConfig::default(),
                grpc: None,
                metrics: None,
            }
        );
    });
}

/// `every_key_maps_to_its_setting`'s `[audit]` and `[live_view]`.
const AUDIT_AND_LIVE_VIEW: &str = "[audit]
retention_days = 120

[live_view]
max_bots = 5
max_viewers = 9
";

/// `every_key_maps_to_its_setting`'s `[rate_limits]` section, which
/// [`every_rate_limit`] reads back.
const EVERY_RATE_LIMIT: &str = "[rate_limits]
per_ip_per_sec = 50
per_ip_burst = 100
login_per_ip_per_min = 10
refresh_per_ip_per_min = 60
register_per_ip_per_hour = 2
per_user_per_sec = 20
per_user_burst = 60
link_flows_total = 5
link_flows_per_user_per_day = 20
grants_by_name_per_user_per_hour = 4
grant_candidates_per_user_per_hour = 90
screen_reads_per_user_per_min = 9
facts_watches_per_user_per_min = 90
live_views_per_user_per_min = 45
enroll_per_ip_per_min = 4
connect_per_cert_per_min = 7
bot_actions_per_bot_per_min = 3
fresh_sessions_per_bot_per_hour = 2
chat_per_bot_interval_secs = 5
chat_per_bot_burst = 2
chat_per_user_per_min = 7
ws_connections_per_user = 6
";

/// The `[rate_limits]` that `every_key_maps_to_its_setting`'s file sets.
fn every_rate_limit() -> RateLimitConfig {
    RateLimitConfig {
        per_ip: Rate::per_second(nonzero(50), nonzero(100)),
        login: Rate::per_minute(nonzero(10)),
        refresh: Rate::per_minute(nonzero(60)),
        register: Rate::per_hour(nonzero(2)),
        per_user: Rate::per_second(nonzero(20), nonzero(60)),
        link_flows: LinkFlowLimits {
            total: nonzero(5),
            per_user_per_day: nonzero(20),
        },
        grants_by_name: Rate::per_hour(nonzero(4)),
        grant_candidates: Rate::per_hour(nonzero(90)),
        screen_reads: Rate::per_minute(nonzero(9)),
        facts_watches: Rate::per_minute(nonzero(90)),
        live_views: Rate::per_minute(nonzero(45)),
        enroll: Rate::per_minute(nonzero(4)),
        connect: Rate::per_minute(nonzero(7)),
        bot_actions: Rate::per_minute(nonzero(3)),
        fresh_sessions: Rate::per_hour(nonzero(2)),
        chat_per_bot: ChatRate::try_new(5, 2).unwrap(),
        chat_per_user: Rate::per_minute(nonzero(7)),
        ws_connections_per_user: nonzero(6),
    }
}

#[test]
fn every_key_maps_to_its_setting() {
    in_jail(|jail| {
        let toml = format!(
            r#"
dev_mode = true

[http]
bind = "0.0.0.0:9090"
request_timeout_secs = 18
max_body_bytes = 131072
trusted_proxies = ["192.0.2.0/24", "2001:db8::/32"]

[database]
path = {}

[log]
format = "pretty"
filter = "debug,sqlx=warn"

[auth]
argon2_memory_kib = 65536
argon2_iterations = 3
argon2_parallelism = 4
argon2_max_concurrent = 8
access_token_ttl_secs = 600
refresh_token_idle_days = 14
refresh_token_absolute_days = 60
lockout_threshold = 7
invite_ttl_hours = 24

{}
[accounts]
max_per_member = 7
allow_offline = true

[chat]
command_allowlist = ["/spawn", "/home"]
retention_days = 21
max_lines_per_bot = 1000

{}
[vault]
master_key_files = {{ 3 = {} }}
active_key_id = 3
"#,
            toml_path(&db_path(jail)),
            EVERY_RATE_LIMIT,
            AUDIT_AND_LIVE_VIEW,
            toml_path(&key_path(jail, 3))
        );

        let config = load_toml(jail, &toml).unwrap();

        assert!(config.dev_mode);
        assert_eq!(config.http.bind, addr("0.0.0.0:9090"));
        assert_eq!(config.http.request_timeout, Duration::from_secs(18));
        assert_eq!(config.http.max_body_bytes, 131_072);
        assert_eq!(
            config.http.trusted_proxies,
            TrustedProxies::new(vec![net("192.0.2.0/24"), net("2001:db8::/32")])
        );
        assert_eq!(config.database.path, db_path(jail));
        assert_eq!(config.log.format, LogFormat::Pretty);
        assert_eq!(config.log.filter.as_str(), "debug,sqlx=warn");
        assert_eq!(
            config.auth.argon2,
            Argon2Params::try_new(65_536, 3, 4, 8).unwrap()
        );
        assert_eq!(
            config.auth.sessions,
            SessionPolicy::try_new(
                Duration::from_secs(600),
                Duration::from_secs(14 * DAY),
                Duration::from_secs(60 * DAY)
            )
            .unwrap()
        );
        assert_eq!(
            config.vault,
            VaultConfig {
                key_files: BTreeMap::from([(3, key_path(jail, 3))]),
                active_key_id: 3,
            }
        );
        assert_eq!(config.auth.lockout, LockoutPolicy::try_new(7).unwrap());
        assert_eq!(config.auth.invites, InviteTtl::try_new(24).unwrap());
        assert_eq!(config.rate_limits, every_rate_limit());
        assert_eq!(
            config.accounts,
            AccountsConfig {
                max_per_member: nonzero(7),
                allow_offline: true,
            }
        );
        assert_eq!(
            config.chat,
            ChatConfig {
                command_allowlist: CommandAllowlist::try_new(&["/spawn", "/home"]).unwrap(),
                retention: ChatRetention::try_new(21).unwrap(),
                bound: ChatBound::try_new(1000).unwrap(),
            }
        );
        assert_eq!(
            config.audit,
            AuditConfig {
                retention: AuditRetention::try_new(120).unwrap(),
            }
        );
        assert_eq!(config.live_view, LiveViewConfig::try_new(5, 9).unwrap());
    });
}

#[test]
fn every_grpc_key_maps_to_its_setting() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n{}bind = \"0.0.0.0:7444\"\nagent_cert_lifetime_days = 30\nheartbeat_interval_secs = 5\nheartbeat_timeout_secs = 20\n",
            minimal(jail),
            grpc(jail)
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.grpc,
            Some(GrpcConfig {
                bind: addr("0.0.0.0:7444"),
                pki: pki_paths(jail),
                agent_cert_lifetime: TimeDelta::days(30),
                heartbeats: Heartbeats::try_from_secs(5, 20).unwrap(),
            })
        );
    });
}

#[test]
fn environment_variables_override_the_file() {
    in_jail(|jail| {
        let other = jail.directory().join("other.db");
        jail.set_env("AFKFLEET_SERVER__DEV_MODE", true);
        jail.set_env("AFKFLEET_SERVER__HTTP__BIND", "[::1]:8443");
        jail.set_env("AFKFLEET_SERVER__HTTP__MAX_BODY_BYTES", 2048);
        jail.set_env("AFKFLEET_SERVER__DATABASE__PATH", other.display());
        jail.set_env("AFKFLEET_SERVER__LOG__FORMAT", "pretty");
        jail.set_env("AFKFLEET_SERVER__AUTH__ARGON2_ITERATIONS", 5);
        jail.set_env("AFKFLEET_SERVER__AUTH__ACCESS_TOKEN_TTL_SECS", 600);
        jail.set_env(
            "AFKFLEET_SERVER__HTTP__TRUSTED_PROXIES",
            r#"["192.0.2.0/24", "2001:db8::/32"]"#,
        );
        jail.set_env("AFKFLEET_SERVER__AUTH__LOCKOUT_THRESHOLD", 9);
        jail.set_env("AFKFLEET_SERVER__AUTH__INVITE_TTL_HOURS", 48);
        jail.set_env("AFKFLEET_SERVER__RATE_LIMITS__PER_IP_BURST", 80);
        jail.set_env("AFKFLEET_SERVER__RATE_LIMITS__LINK_FLOWS_TOTAL", 2);
        jail.set_env(
            "AFKFLEET_SERVER__RATE_LIMITS__GRANTS_BY_NAME_PER_USER_PER_HOUR",
            3,
        );
        jail.set_env("AFKFLEET_SERVER__ACCOUNTS__MAX_PER_MEMBER", 1);
        jail.set_env("AFKFLEET_SERVER__ACCOUNTS__ALLOW_OFFLINE", true);
        let toml = minimal(jail);

        let config = load_toml(jail, &toml).unwrap();

        assert!(config.dev_mode);
        assert_eq!(config.http.bind, addr("[::1]:8443"));
        assert_eq!(config.http.max_body_bytes, 2048);
        assert_eq!(config.database.path, other);
        assert_eq!(config.log.format, LogFormat::Pretty);
        assert_eq!(config.auth.argon2.iterations(), 5);
        assert_eq!(config.auth.sessions.access_ttl(), Duration::from_secs(600));
        assert_eq!(
            config.http.trusted_proxies,
            TrustedProxies::new(vec![net("192.0.2.0/24"), net("2001:db8::/32")])
        );
        assert_eq!(config.auth.lockout.threshold(), 9);
        assert_eq!(config.auth.invites.hours(), 48);
        assert_eq!(config.rate_limits.per_ip.burst().get(), 80);
        assert_eq!(config.rate_limits.link_flows.total.get(), 2);
        assert_eq!(config.rate_limits.grants_by_name.burst().get(), 3);
        assert_eq!(config.accounts.max_per_member.get(), 1);
        assert!(config.accounts.allow_offline);
    });
}

#[rstest]
#[case::any_ipv4("0.0.0.0:8080")]
#[case::any_ipv6("[::]:8080")]
#[case::loopback_ipv6("[::1]:8443")]
#[case::highest_port("127.0.0.1:65535")]
fn bind_takes_any_ip_address_with_a_fixed_port(#[case] bind: &str) {
    in_jail(|jail| {
        let toml = format!("{}\n[http]\nbind = \"{bind}\"\n", minimal(jail));

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.http.bind, addr(bind));
    });
}

// --- The dev-mode warning ----------------------------------------------------

#[test]
fn dev_mode_logs_one_warning_when_it_is_on() {
    in_jail(|jail| {
        let toml = format!("dev_mode = true\n{}", minimal(jail));
        let config = load_toml(jail, &toml).unwrap();

        let buffer = dev_mode_lines(&config);

        let lines = buffer.json_lines().unwrap();
        assert_eq!(lines.len(), 1, "{}", buffer.text());
        assert_eq!(lines[0]["level"], "WARN");
        assert_eq!(lines[0]["message"], DEV_MODE_WARNING);
    });
}

#[test]
fn dev_mode_is_off_by_default_and_logs_nothing() {
    in_jail(|jail| {
        let toml = minimal(jail);
        let config = load_toml(jail, &toml).unwrap();

        let buffer = dev_mode_lines(&config);

        assert!(!config.dev_mode);
        assert_eq!(buffer.text(), "");
    });
}

// --- Errors that stop loading -----------------------------------------------

#[test]
fn a_missing_file_is_an_error_naming_its_path() {
    in_jail(|jail| {
        let path = jail.directory().join("missing.toml");
        assert_eq!(load(&path), Err(ConfigError::NotFound { path }));
    });
}

#[test]
fn a_misspelled_key_in_the_file_names_the_key_and_the_file() {
    in_jail(|jail| {
        let toml = format!("{}\n[http]\nbnd = \"127.0.0.1:8080\"\n", minimal(jail));
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "http.bnd");
        assert!(matches!(error.problem(), ParseProblem::UnknownKey { .. }));
        assert!(is_the_file(error.source()), "{:?}", error.source());
    });
}

#[test]
fn a_misspelled_environment_variable_names_the_variable() {
    in_jail(|jail| {
        jail.set_env("AFKFLEET_SERVER__HTTP__BINDD", "\"127.0.0.1:8080\"");
        let toml = minimal(jail);
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "http.bindd");
        assert!(matches!(error.problem(), ParseProblem::UnknownKey { .. }));
        assert_eq!(
            error.source(),
            &ParseSource::Env {
                variable: "AFKFLEET_SERVER__HTTP__BINDD".to_owned()
            }
        );
    });
}

/// `[database]` holds its path and, since P12.3, the `backup_*` keys
/// (ADR-0022): a typo of one is an unknown key that names them all.
#[test]
fn an_unknown_database_key_names_every_known_one() {
    in_jail(|jail| {
        let toml = format!(
            "[database]\npath = {}\nbackup_count = 14\n{}",
            toml_path(&db_path(jail)),
            vault(jail)
        );
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "database.backup_count");
        assert_eq!(
            error.problem(),
            &ParseProblem::UnknownKey {
                expected: &["path", "backup_dir", "backup_interval_hours", "backup_keep"]
            }
        );
    });
}

#[test]
fn an_unknown_section_names_every_known_one() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[monitoring]\nbind = \"127.0.0.1:9100\"\n",
            minimal(jail)
        );
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "monitoring");
        assert_eq!(
            error.problem(),
            &ParseProblem::UnknownKey {
                expected: &[
                    "dev_mode",
                    "http",
                    "database",
                    "log",
                    "auth",
                    "vault",
                    "rate_limits",
                    "accounts",
                    "bedrock",
                    "chat",
                    "audit",
                    "live_view",
                    "grpc",
                    "metrics"
                ]
            }
        );
    });
}

#[test]
fn a_value_of_the_wrong_type_names_the_key_and_the_file() {
    in_jail(|jail| {
        let toml = format!("{}\n[http]\nrequest_timeout_secs = \"15\"\n", minimal(jail));
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "http.request_timeout_secs");
        assert!(matches!(error.problem(), ParseProblem::WrongType { .. }));
        assert!(is_the_file(error.source()), "{:?}", error.source());
    });
}

// --- Validation ---------------------------------------------------------------

#[rstest]
#[case::no_section("")]
#[case::no_key("[database]\n")]
fn the_database_path_is_required(#[case] toml: &str) {
    in_jail(|jail| {
        let toml = format!("{toml}{}", vault(jail));
        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["database.path"]);
        assert_eq!(kinds(&problems), [ProblemKind::Missing]);
    });
}

#[rstest]
#[case::empty("", ProblemKind::Empty)]
#[case::file_name("afkfleet.db", ProblemKind::NotAbsolute)]
#[case::dot_relative("./data/afkfleet.db", ProblemKind::NotAbsolute)]
#[case::parent_relative("../afkfleet.db", ProblemKind::NotAbsolute)]
fn the_database_path_must_be_absolute(#[case] path: &str, #[case] kind: ProblemKind) {
    in_jail(|jail| {
        let toml = format!("[database]\npath = '{path}'\n{}", vault(jail));
        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["database.path"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

#[rstest]
#[case::host_name("localhost:8080", ProblemKind::SocketAddress)]
#[case::no_port("127.0.0.1", ProblemKind::SocketAddress)]
#[case::port_too_large("127.0.0.1:65536", ProblemKind::SocketAddress)]
#[case::ipv6_without_brackets("::1:8080", ProblemKind::SocketAddress)]
#[case::empty("", ProblemKind::SocketAddress)]
#[case::port_zero("127.0.0.1:0", ProblemKind::PortZero)]
#[case::port_zero_ipv6("[::]:0", ProblemKind::PortZero)]
fn bind_must_be_an_ip_address_with_a_fixed_port(#[case] bind: &str, #[case] kind: ProblemKind) {
    in_jail(|jail| {
        let toml = format!("{}\n[http]\nbind = \"{bind}\"\n", minimal(jail));
        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["http.bind"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

/// A key, and its lowest and highest valid values.
#[rstest]
#[case::request_timeout("request_timeout_secs", 1, 19)]
#[case::max_body("max_body_bytes", 1024, 1_048_576)]
fn numbers_are_checked_against_their_range(#[case] key: &str, #[case] min: u64, #[case] max: u64) {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u64| format!("{base}\n[http]\n{key} = {value}\n");

        for value in [min, max] {
            assert!(load_toml(jail, &with(value)).is_ok(), "{key} = {value}");
        }
        for value in [min - 1, max + 1] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), [format!("http.{key}")], "{key} = {value}");
            assert!(
                matches!(
                    problems.iter().next().unwrap().kind(),
                    ProblemKind::OutOfRange { .. }
                ),
                "{key} = {value}"
            );
        }
    });
}

/// An `[auth]` key, and its lowest and highest valid values: nothing below
/// §7.2's baseline (ADR-0016).
#[rstest]
#[case::memory("argon2_memory_kib", 19_456, 1_048_576)]
#[case::iterations("argon2_iterations", 2, 10)]
#[case::parallelism("argon2_parallelism", 1, 16)]
#[case::max_concurrent("argon2_max_concurrent", 1, 64)]
fn argon2_keys_are_checked_against_their_range(
    #[case] key: &str,
    #[case] min: u64,
    #[case] max: u64,
) {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u64| format!("{base}\n[auth]\n{key} = {value}\n");

        for value in [min, max] {
            assert!(load_toml(jail, &with(value)).is_ok(), "{key} = {value}");
        }
        for value in [min - 1, max + 1] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), [format!("auth.{key}")], "{key} = {value}");
            assert!(
                matches!(
                    problems.iter().next().unwrap().kind(),
                    ProblemKind::OutOfRange { .. }
                ),
                "{key} = {value}"
            );
        }
    });
}

/// A token lifetime key, its lowest and highest valid values, and a setting
/// that keeps the idle lifetime within the absolute one at both ends
/// (ADR-0016).
#[rstest]
#[case::access("access_token_ttl_secs", 60, 3600, "")]
#[case::idle("refresh_token_idle_days", 1, 90, "refresh_token_absolute_days = 365")]
#[case::absolute("refresh_token_absolute_days", 1, 365, "refresh_token_idle_days = 1")]
fn token_lifetimes_are_checked_against_their_range(
    #[case] key: &str,
    #[case] min: u64,
    #[case] max: u64,
    #[case] other: &str,
) {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u64| format!("{base}\n[auth]\n{other}\n{key} = {value}\n");

        for value in [min, max] {
            assert!(load_toml(jail, &with(value)).is_ok(), "{key} = {value}");
        }
        for value in [min - 1, max + 1] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), [format!("auth.{key}")], "{key} = {value}");
            assert!(
                matches!(
                    problems.iter().next().unwrap().kind(),
                    ProblemKind::OutOfRange { .. }
                ),
                "{key} = {value}"
            );
        }
    });
}

#[test]
fn an_idle_lifetime_longer_than_the_absolute_one_is_refused() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[auth]\nrefresh_token_idle_days = 31\nrefresh_token_absolute_days = 30\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["auth.refresh_token_idle_days"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::GreaterThanKey {
                key: "refresh_token_absolute_days"
            }]
        );
        assert_eq!(
            problems.iter().next().unwrap().kind().to_string(),
            "greater than `refresh_token_absolute_days`"
        );
    });
}

#[test]
fn an_idle_lifetime_equal_to_the_absolute_one_is_accepted() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[auth]\nrefresh_token_idle_days = 30\nrefresh_token_absolute_days = 30\n",
            minimal(jail)
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.auth.sessions.idle(), config.auth.sessions.absolute());
    });
}

#[test]
fn a_lifetime_out_of_range_isnt_also_compared_with_the_other() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[auth]\nrefresh_token_idle_days = 91\nrefresh_token_absolute_days = 30\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["auth.refresh_token_idle_days"]);
        assert!(matches!(
            problems.iter().next().unwrap().kind(),
            ProblemKind::OutOfRange { .. }
        ));
    });
}

#[test]
fn every_argon2_key_out_of_range_is_reported_at_once() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[auth]\nargon2_memory_kib = 1024\nargon2_iterations = 1\nargon2_parallelism = 0\nargon2_max_concurrent = 0\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            [
                "auth.argon2_iterations",
                "auth.argon2_max_concurrent",
                "auth.argon2_memory_kib",
                "auth.argon2_parallelism",
            ]
        );
    });
}

#[test]
fn bad_log_settings_are_refused() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[log]\nformat = \"compact\"\nfilter = \"info,sqlx=loud\"\n",
            minimal(jail)
        );
        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["log.filter", "log.format"]);
        assert_eq!(
            kinds(&problems),
            [
                ProblemKind::LogFilter(LogFilterError::InvalidDirective { index: 1 }),
                ProblemKind::LogFormat(UnknownLogFormatError),
            ]
        );
        assert!(!problems.to_string().contains("loud"));
    });
}

#[test]
fn every_problem_is_reported_at_once_without_values() {
    in_jail(|jail| {
        let problems = invalid(load_toml(
            jail,
            r#"
[http]
bind = "marker1"
request_timeout_secs = 0
max_body_bytes = 5

[database]
path = "marker2.db"

[log]
format = "marker3"
filter = "marker4=loud"

[vault]
master_key_files = { 1 = "marker5" }
active_key_id = 7
"#,
        ));

        assert_eq!(
            keys(&problems),
            [
                "database.path",
                "http.bind",
                "http.max_body_bytes",
                "http.request_timeout_secs",
                "log.filter",
                "log.format",
                "vault.master_key_files.1",
            ]
        );
        let shown = ConfigError::Invalid(problems).to_string();
        assert!(!shown.contains("marker"), "{shown}");
    });
}

// --- [vault] -------------------------------------------------------------------------

#[test]
fn the_vault_s_key_files_map_their_ids_to_absolute_paths() {
    in_jail(|jail| {
        let toml = format!(
            "[database]\npath = {}\n[vault]\nmaster_key_files = {{ 1 = {}, 4294967295 = {} }}\nactive_key_id = 4294967295\n",
            toml_path(&db_path(jail)),
            toml_path(&key_path(jail, 1)),
            toml_path(&key_path(jail, 2)),
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.vault,
            VaultConfig {
                key_files: BTreeMap::from([
                    (1, key_path(jail, 1)),
                    (4_294_967_295, key_path(jail, 2)),
                ]),
                active_key_id: 4_294_967_295,
            }
        );
    });
}

#[test]
fn a_key_file_can_come_from_the_environment() {
    in_jail(|jail| {
        jail.set_env(
            "AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__2",
            key_path(jail, 2).display(),
        );
        let toml = format!(
            "[database]\npath = {}\n[vault]\nactive_key_id = 2\n",
            toml_path(&db_path(jail))
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.vault.key_files,
            BTreeMap::from([(2, key_path(jail, 2))])
        );
        assert_eq!(config.vault.active_key_id, 2);
    });
}

#[test]
fn the_vault_section_is_required() {
    in_jail(|jail| {
        let toml = format!("[database]\npath = {}\n", toml_path(&db_path(jail)));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            ["vault.active_key_id", "vault.master_key_files"]
        );
        assert_eq!(
            kinds(&problems),
            [ProblemKind::Missing, ProblemKind::Missing]
        );
    });
}

#[rstest]
#[case::zero("0")]
#[case::too_large("4294967296")]
#[case::leading_zero("01")]
#[case::plus_sign("+1")]
#[case::negative("-1")]
#[case::not_a_number("one")]
fn a_key_file_s_id_must_be_a_canonical_u32_from_1(#[case] id: &str) {
    in_jail(|jail| {
        let toml = format!(
            "[database]\npath = {}\n[vault]\nmaster_key_files = {{ \"{id}\" = {} }}\nactive_key_id = 1\n",
            toml_path(&db_path(jail)),
            toml_path(&key_path(jail, 1)),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), [format!("vault.master_key_files.{id}")]);
        assert_eq!(kinds(&problems), [ProblemKind::KeyId]);
    });
}

#[rstest]
#[case::none(0)]
#[case::seventeen(17)]
fn the_vault_lists_1_to_16_key_files(#[case] count: u32) {
    in_jail(|jail| {
        let entries: Vec<String> = (1..=count)
            .map(|id| format!("{id} = {}", toml_path(&key_path(jail, id))))
            .collect();
        let toml = format!(
            "[database]\npath = {}\n[vault]\nmaster_key_files = {{ {} }}\nactive_key_id = 1\n",
            toml_path(&db_path(jail)),
            entries.join(", ")
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["vault.master_key_files"]);
        assert_eq!(kinds(&problems), [ProblemKind::KeyCount { max: 16 }]);
    });
}

#[test]
fn sixteen_key_files_are_allowed() {
    in_jail(|jail| {
        let entries: Vec<String> = (1..=16)
            .map(|id| format!("{id} = {}", toml_path(&key_path(jail, id))))
            .collect();
        let toml = format!(
            "[database]\npath = {}\n[vault]\nmaster_key_files = {{ {} }}\nactive_key_id = 16\n",
            toml_path(&db_path(jail)),
            entries.join(", ")
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.vault.key_files.len(), 16);
    });
}

#[rstest]
#[case::empty("", ProblemKind::Empty)]
#[case::file_name("vault-key-1", ProblemKind::NotAbsolute)]
#[case::relative("./secrets/vault-key-1", ProblemKind::NotAbsolute)]
fn a_key_file_s_path_must_be_absolute(#[case] path: &str, #[case] kind: ProblemKind) {
    in_jail(|jail| {
        let toml = format!(
            "[database]\npath = {}\n[vault]\nmaster_key_files = {{ 1 = '{path}' }}\nactive_key_id = 1\n",
            toml_path(&db_path(jail)),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["vault.master_key_files.1"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

#[rstest]
#[case::zero(0, ProblemKind::KeyId)]
#[case::too_large(4_294_967_296, ProblemKind::KeyId)]
#[case::not_listed(2, ProblemKind::UnknownKeyId)]
fn the_active_key_must_be_one_of_the_key_files(#[case] active: u64, #[case] kind: ProblemKind) {
    in_jail(|jail| {
        let toml = format!(
            "[database]\npath = {}\n[vault]\nmaster_key_files = {{ 1 = {} }}\nactive_key_id = {active}\n",
            toml_path(&db_path(jail)),
            toml_path(&key_path(jail, 1)),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["vault.active_key_id"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

/// `deploy/dev/server.toml`, the config `just dev-server` runs.
fn dev_config() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/dev/server.toml")
}

#[test]
fn the_dev_config_runs_in_dev_mode_with_the_database_and_vault_key_from_the_environment() {
    in_jail(|jail| {
        let path = db_path(jail);
        jail.set_env("AFKFLEET_SERVER__DATABASE__PATH", path.display());
        jail.set_env(
            "AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1",
            key_path(jail, 1).display(),
        );

        let config = load(&dev_config()).unwrap();

        assert!(config.dev_mode);
        assert_eq!(config.http.bind, HttpConfig::DEFAULT_BIND);
        assert_eq!(config.database.path, path);
        assert_eq!(config.log.format, LogFormat::Pretty);
        assert_eq!(config.vault, vault_config(jail));
        assert!(config.accounts.allow_offline);
        assert_eq!(config.grpc, None);
    });
}

/// `just dev-server` and `just dev-enrollment-token` turn the control plane
/// on with the PKI's four paths (ADR-0019); the bind stays the default,
/// which `just dev-enroll`'s config dials.
#[test]
fn the_dev_config_turns_the_control_plane_on_with_the_pki_from_the_environment() {
    in_jail(|jail| {
        jail.set_env("AFKFLEET_SERVER__DATABASE__PATH", db_path(jail).display());
        jail.set_env(
            "AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1",
            key_path(jail, 1).display(),
        );
        let pki = jail.directory().join("pki");
        for (key, file) in [
            ("CA_CERT_FILE", "ca.crt"),
            ("CA_KEY_FILE", "ca.key"),
            ("SERVER_CERT_FILE", "server.crt"),
            ("SERVER_KEY_FILE", "server.key"),
        ] {
            jail.set_env(
                format!("AFKFLEET_SERVER__GRPC__{key}"),
                pki.join(file).display(),
            );
        }

        let config = load(&dev_config()).unwrap();

        let grpc = config.grpc.unwrap();
        assert_eq!(grpc.bind, GrpcConfig::DEFAULT_BIND);
        assert_eq!(grpc.bind.to_string(), "127.0.0.1:7443");
        assert_eq!(grpc.pki.ca_cert_file, pki.join("ca.crt"));
        assert_eq!(grpc.pki.server_key_file, pki.join("server.key"));
    });
}

/// `just dev-rotate-key` (keys 1 and 2, active 2) and `just dev-server-rotated`
/// (key 2 only) set the active key through the environment over the dev
/// config's `active_key_id = 1` (ADR-0018).
#[rstest]
#[case::rotation(&[1, 2])]
#[case::rotated_server(&[2])]
fn the_active_key_can_come_from_the_environment(#[case] ids: &[u32]) {
    in_jail(|jail| {
        jail.set_env("AFKFLEET_SERVER__DATABASE__PATH", db_path(jail).display());
        for &id in ids {
            jail.set_env(
                format!("AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__{id}"),
                key_path(jail, id).display(),
            );
        }
        jail.set_env("AFKFLEET_SERVER__VAULT__ACTIVE_KEY_ID", 2);

        let config = load(&dev_config()).unwrap();

        assert_eq!(config.vault.active_key_id, 2);
        assert_eq!(
            config.vault.key_files,
            ids.iter()
                .map(|&id| (id, key_path(jail, id)))
                .collect::<BTreeMap<_, _>>()
        );
    });
}

#[test]
fn the_dev_config_holds_neither_the_database_path_nor_the_vault_key_file() {
    in_jail(|_jail| {
        let problems = invalid(load(&dev_config()));

        assert_eq!(keys(&problems), ["database.path", "vault.master_key_files"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::Missing, ProblemKind::Missing]
        );
    });
}

// --- Rate limits, the lockout threshold and trusted proxies (P7.10) --------------------

/// A `[rate_limits]` key, and its lowest and highest valid values (ADR-0016).
#[rstest]
#[case::per_ip("per_ip_per_sec", 1, 1000)]
#[case::per_ip_burst("per_ip_burst", 1, 10_000)]
#[case::login("login_per_ip_per_min", 1, 60)]
#[case::refresh("refresh_per_ip_per_min", 1, 600)]
#[case::register("register_per_ip_per_hour", 1, 100)]
#[case::per_user("per_user_per_sec", 1, 1000)]
#[case::per_user_burst("per_user_burst", 1, 10_000)]
#[case::link_flows_total("link_flows_total", 1, 16)]
#[case::link_flows_per_user_per_day("link_flows_per_user_per_day", 1, 100)]
#[case::grants_by_name("grants_by_name_per_user_per_hour", 1, 100)]
#[case::grant_candidates("grant_candidates_per_user_per_hour", 1, 600)]
#[case::screen_reads("screen_reads_per_user_per_min", 1, 60)]
#[case::facts_watches("facts_watches_per_user_per_min", 6, 600)]
#[case::live_views("live_views_per_user_per_min", 1, 120)]
#[case::enroll("enroll_per_ip_per_min", 1, 60)]
#[case::connect("connect_per_cert_per_min", 1, 60)]
#[case::bot_actions("bot_actions_per_bot_per_min", 1, 60)]
#[case::fresh_sessions("fresh_sessions_per_bot_per_hour", 1, 60)]
#[case::chat_per_bot_interval("chat_per_bot_interval_secs", 1, 60)]
#[case::chat_per_bot_burst("chat_per_bot_burst", 1, 8)]
#[case::chat_per_user("chat_per_user_per_min", 1, 60)]
#[case::ws_connections("ws_connections_per_user", 1, 10)]
fn rate_limit_keys_are_checked_against_their_range(
    #[case] key: &str,
    #[case] min: u64,
    #[case] max: u64,
) {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u64| format!("{base}\n[rate_limits]\n{key} = {value}\n");

        for value in [min, max] {
            assert!(load_toml(jail, &with(value)).is_ok(), "{key} = {value}");
        }
        for value in [min - 1, max + 1] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(
                keys(&problems),
                [format!("rate_limits.{key}")],
                "{key} = {value}"
            );
            assert!(
                matches!(
                    problems.iter().next().unwrap().kind(),
                    ProblemKind::OutOfRange { .. }
                ),
                "{key} = {value}"
            );
        }
    });
}

/// `[chat] command_allowlist` (Appendix A, P2.9): `/` and a command name
/// each, at most 64, missing means empty; the first bad entry is reported
/// under its index, never with its text.
#[test]
fn the_command_allowlist_holds_command_names() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |list: &str| format!("{base}\n[chat]\ncommand_allowlist = {list}\n");

        let empty = load_toml(jail, &with("[]")).unwrap();
        let listed = load_toml(jail, &with(r#"["/spawn", " /afk "]"#)).unwrap();
        let missing = load_toml(jail, &base).unwrap();

        assert_eq!(empty.chat.command_allowlist, CommandAllowlist::default());
        assert_eq!(missing.chat.command_allowlist, CommandAllowlist::default());
        assert_eq!(
            listed.chat.command_allowlist,
            CommandAllowlist::try_new(&["/spawn", "/afk"]).unwrap()
        );
    });
}

#[rstest]
#[case::no_slash(r#"["/spawn", "secret_home"]"#, 1, CommandAllowlistError::MissingSlash { index: 1 })]
#[case::arguments(r#"["/tp secret_name"]"#, 0, CommandAllowlistError::HasArguments { index: 0 })]
#[case::no_name(r#"["/spawn", "/home", "/"]"#, 2, CommandAllowlistError::EmptyName { index: 2 })]
fn a_bad_allowlist_entry_is_reported_under_its_index_without_its_text(
    #[case] list: &str,
    #[case] index: usize,
    #[case] error: CommandAllowlistError,
) {
    in_jail(|jail| {
        let toml = format!("{}\n[chat]\ncommand_allowlist = {list}\n", minimal(jail));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            [format!("chat.command_allowlist[{index}]")]
        );
        assert_eq!(kinds(&problems), [ProblemKind::CommandAllowlist(error)]);
        assert!(!problems.to_string().contains("secret"), "{problems}");
    });
}

#[test]
fn an_allowlist_of_more_than_64_entries_is_refused() {
    in_jail(|jail| {
        let entries: Vec<String> = (0..65).map(|n| format!("\"/c{n}\"")).collect();
        let toml = format!(
            "{}\n[chat]\ncommand_allowlist = [{}]\n",
            minimal(jail),
            entries.join(", ")
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["chat.command_allowlist"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::CommandAllowlist(
                CommandAllowlistError::TooMany { count: 65 }
            )]
        );
    });
}

#[test]
fn every_bedrock_key_maps_to_its_setting() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[bedrock]\nenabled = true\nservers = [\"play.example.com\", \"mc.example.com:19133\"]\n",
            minimal(jail)
        );

        let config = load_toml(jail, &toml).unwrap();

        let servers =
            BedrockServers::try_new(&["play.example.com", "mc.example.com:19133"]).unwrap();
        assert_eq!(
            config.bedrock,
            BedrockConfig {
                enabled: true,
                servers: servers.clone(),
            }
        );
        assert_eq!(
            config.place_policy(),
            PlacePolicy {
                allow_offline: config.accounts.allow_offline,
                bedrock: Some(servers),
            }
        );
    });
}

/// `[bedrock]` (P18.56, ADR-0074): off and empty by default, and a server
/// list alone turns nothing on.
#[test]
fn bedrock_is_off_until_the_host_turns_it_on() {
    in_jail(|jail| {
        let base = minimal(jail);

        let missing = load_toml(jail, &base).unwrap();
        let listed = load_toml(
            jail,
            &format!("{base}\n[bedrock]\nservers = [\"play.example.com\"]\n"),
        )
        .unwrap();

        assert_eq!(missing.bedrock, BedrockConfig::default());
        assert_eq!(missing.place_policy(), PlacePolicy::default());
        assert!(!listed.bedrock.enabled);
        assert_eq!(listed.place_policy().bedrock, None);
    });
}

/// The same as a container sets it, list and all.
#[test]
fn the_environment_turns_bedrock_on() {
    in_jail(|jail| {
        let base = minimal(jail);
        jail.set_env("AFKFLEET_SERVER__BEDROCK__ENABLED", "true");
        jail.set_env(
            "AFKFLEET_SERVER__BEDROCK__SERVERS",
            r#"["play.example.com"]"#,
        );

        let config = load_toml(jail, &base).unwrap();

        assert_eq!(
            config.place_policy().bedrock,
            Some(BedrockServers::try_new(&["play.example.com"]).unwrap())
        );
    });
}

/// A wrong entry stops the start, whether it's on or off, and is named by
/// its place: the log never shows what was written there.
#[rstest]
#[case::off(false)]
#[case::on(true)]
fn a_bad_bedrock_server_is_reported_under_its_index_without_its_text(#[case] enabled: bool) {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[bedrock]\nenabled = {enabled}\nservers = [\"play.example.com\", \"secret host\"]\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["bedrock.servers[1]"]);
        assert!(
            matches!(
                kinds(&problems).as_slice(),
                [ProblemKind::BedrockServers(BedrockServersError::Invalid {
                    index: 1,
                    ..
                })]
            ),
            "{problems}"
        );
        assert!(!problems.to_string().contains("secret"), "{problems}");
    });
}

#[test]
fn more_than_64_bedrock_servers_are_refused() {
    in_jail(|jail| {
        let entries: Vec<String> = (0..65).map(|n| format!("\"s{n}.example.com\"")).collect();
        let toml = format!(
            "{}\n[bedrock]\nservers = [{}]\n",
            minimal(jail),
            entries.join(", ")
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["bedrock.servers"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::BedrockServers(BedrockServersError::TooMany {
                len: 65
            })]
        );
    });
}

#[test]
fn a_members_quota_is_1_to_100_accounts() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[accounts]\nmax_per_member = {value}\n");

        for value in [1, 100] {
            let config = load_toml(jail, &with(value)).unwrap();
            assert_eq!(config.accounts.max_per_member.get(), value);
        }
        for (value, message) in [(0, "lower than 1"), (101, "greater than 100")] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), ["accounts.max_per_member"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

#[test]
fn the_lockout_threshold_is_3_to_20() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[auth]\nlockout_threshold = {value}\n");

        for value in [3, 20] {
            let config = load_toml(jail, &with(value)).unwrap();
            assert_eq!(config.auth.lockout.threshold(), value);
        }
        for (value, message) in [(2, "lower than 3"), (21, "greater than 20")] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), ["auth.lockout_threshold"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

#[test]
fn the_invite_lifetime_is_1_to_720_hours() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[auth]\ninvite_ttl_hours = {value}\n");

        for value in [1, 720] {
            let config = load_toml(jail, &with(value)).unwrap();
            assert_eq!(config.auth.invites.hours(), value);
        }
        for (value, message) in [(0, "lower than 1"), (721, "greater than 720")] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), ["auth.invite_ttl_hours"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

/// `[chat] retention_days` (U21): chat is kept 1 to 30 days.
#[test]
fn chat_is_kept_1_to_30_days() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[chat]\nretention_days = {value}\n");

        for value in [1, 30] {
            let config = load_toml(jail, &with(value)).unwrap();
            assert_eq!(config.chat.retention.days(), value);
        }
        for (value, message) in [(0, "lower than 1"), (31, "greater than 30")] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), ["chat.retention_days"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

/// `[chat] max_lines_per_bot` (U19): each bot keeps 100 to 200,000 lines.
#[test]
fn each_bot_keeps_100_to_200_000_lines() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[chat]\nmax_lines_per_bot = {value}\n");

        for value in [100, 200_000] {
            let config = load_toml(jail, &with(value)).unwrap();
            assert_eq!(config.chat.bound.lines(), value);
        }
        for (value, message) in [(99, "lower than 100"), (200_001, "greater than 200000")] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), ["chat.max_lines_per_bot"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

/// The backups' folder, inside the jail. Loading the config never reads it.
fn backups_path(jail: &Jail) -> PathBuf {
    jail.directory().join("backups")
}

/// The database's path, then `extra` lines of `[database]`, then the vault.
fn with_database(jail: &Jail, extra: &str) -> String {
    format!(
        "[database]\npath = {}\n{extra}\n{}",
        toml_path(&db_path(jail)),
        vault(jail)
    )
}

/// `[database] backup_dir` with `extra` lines after it.
fn with_backups(jail: &Jail, extra: &str) -> String {
    with_database(
        jail,
        &format!("backup_dir = {}\n{extra}", toml_path(&backups_path(jail))),
    )
}

/// ADR-0022, S4: without `backup_dir` the server takes no backups.
#[test]
fn backups_are_off_without_backup_dir() {
    in_jail(|jail| {
        let toml = minimal(jail);

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.database.backups, None);
    });
}

#[test]
fn backup_dir_alone_takes_a_backup_a_day_and_keeps_two_weeks() {
    in_jail(|jail| {
        let toml = with_backups(jail, "");

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.database.backups,
            Some(BackupConfig {
                dir: backups_path(jail),
                policy: BackupPolicy::default(),
            })
        );
        assert_eq!(config.database.path, db_path(jail));
    });
}

#[test]
fn every_backup_key_maps_to_its_setting() {
    in_jail(|jail| {
        let toml = with_backups(jail, "backup_interval_hours = 12\nbackup_keep = 30\n");

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.database.backups,
            Some(BackupConfig {
                dir: backups_path(jail),
                policy: BackupPolicy::try_new(12, 30).unwrap(),
            })
        );
    });
}

#[test]
fn a_backup_comes_every_1_to_168_hours() {
    in_jail(|jail| {
        let template = with_backups(jail, "EXTRA");
        let with = |hours: u32| {
            template.replace(
                "EXTRA",
                &format!("backup_interval_hours = {hours}\nbackup_keep = 1"),
            )
        };

        for hours in [1, 168] {
            let config = load_toml(jail, &with(hours)).unwrap();
            assert_eq!(
                config.database.backups.unwrap().policy.interval_hours(),
                hours
            );
        }
        for (hours, message) in [(0, "lower than 1"), (169, "greater than 168")] {
            let problems = invalid(load_toml(jail, &with(hours)));
            assert_eq!(keys(&problems), ["database.backup_interval_hours"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

#[test]
fn one_to_60_backups_are_kept() {
    in_jail(|jail| {
        let template = with_backups(jail, "EXTRA");
        let with = |keep: u32| {
            template.replace(
                "EXTRA",
                &format!("backup_interval_hours = 1\nbackup_keep = {keep}"),
            )
        };

        for keep in [1, 60] {
            let config = load_toml(jail, &with(keep)).unwrap();
            assert_eq!(config.database.backups.unwrap().policy.keep(), keep);
        }
        for (keep, message) in [(0, "lower than 1"), (61, "greater than 60")] {
            let problems = invalid(load_toml(jail, &with(keep)));
            assert_eq!(keys(&problems), ["database.backup_keep"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

/// The kept backups cover at most 720 hours, chat's 30-day ceiling, which
/// bounds how long deleted chat lives on in them.
#[test]
fn the_kept_backups_cover_at_most_720_hours() {
    in_jail(|jail| {
        let fits = load_toml(jail, &with_backups(jail, "backup_keep = 30\n")).unwrap();
        let over = invalid(load_toml(jail, &with_backups(jail, "backup_keep = 31\n")));

        assert_eq!(fits.database.backups.unwrap().policy.keep(), 30);
        assert_eq!(keys(&over), ["database.backup_keep"]);
        assert_eq!(
            kinds(&over),
            [ProblemKind::ProductOver {
                key: "backup_interval_hours",
                max: 720
            }]
        );
        assert_eq!(
            kinds(&over).first().unwrap().to_string(),
            "times `backup_interval_hours` must be at most 720"
        );
    });
}

#[test]
fn the_backup_numbers_need_backup_dir() {
    in_jail(|jail| {
        let toml = with_database(jail, "backup_interval_hours = 12\nbackup_keep = 7\n");

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            ["database.backup_interval_hours", "database.backup_keep"]
        );
        assert_eq!(
            kinds(&problems),
            [
                ProblemKind::Needs { key: "backup_dir" },
                ProblemKind::Needs { key: "backup_dir" }
            ]
        );
    });
}

#[rstest]
#[case::empty("''", ProblemKind::Empty)]
#[case::relative("'backups'", ProblemKind::NotAbsolute)]
fn backup_dir_is_an_absolute_path(#[case] value: &str, #[case] kind: ProblemKind) {
    in_jail(|jail| {
        let toml = with_database(jail, &format!("backup_dir = {value}\n"));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["database.backup_dir"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

#[test]
fn backup_dir_never_climbs() {
    in_jail(|jail| {
        // Written out: `join` resolves a `..` on a Windows verbatim path.
        let sep = std::path::MAIN_SEPARATOR;
        let climbing = format!("{}{sep}..{sep}elsewhere", backups_path(jail).display());
        let toml = with_database(jail, &format!("backup_dir = '{climbing}'\n"));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["database.backup_dir"]);
        assert_eq!(kinds(&problems), [ProblemKind::ParentDir]);
    });
}

#[test]
fn backup_dir_is_neither_the_databases_folder_nor_above_it() {
    in_jail(|jail| {
        let folder = jail.directory().to_owned();
        let above = folder.parent().unwrap().to_owned();

        for dir in [folder, above] {
            let toml = with_database(jail, &format!("backup_dir = {}\n", toml_path(&dir)));
            let problems = invalid(load_toml(jail, &toml));
            // The jail's folder holds the vault's key file too.
            assert_eq!(
                keys(&problems),
                ["database.backup_dir", "database.backup_dir"]
            );
            assert_eq!(
                kinds(&problems),
                [
                    ProblemKind::HoldsDatabase,
                    ProblemKind::HoldsKey {
                        key: "vault.master_key_files"
                    }
                ]
            );
        }
    });
}

#[test]
fn backup_dir_holds_no_vault_key() {
    in_jail(|jail| {
        let toml = format!(
            "[database]\npath = {}\nbackup_dir = {}\n[vault]\nmaster_key_files = {{ 1 = {}, 2 = {} }}\nactive_key_id = 1\n",
            toml_path(&db_path(jail)),
            toml_path(&backups_path(jail)),
            toml_path(&key_path(jail, 1)),
            toml_path(&backups_path(jail).join("vault-key-2")),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["database.backup_dir"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::HoldsKey {
                key: "vault.master_key_files"
            }]
        );
    });
}

#[test]
fn backup_dir_holds_neither_pki_key() {
    in_jail(|jail| {
        let backups = backups_path(jail);
        let inside = |name: &str| toml_path(&backups.join(name));
        let toml = format!(
            "{}[grpc]\nca_cert_file = {}\nca_key_file = {}\nserver_cert_file = {}\nserver_key_file = {}\n",
            with_backups(jail, ""),
            toml_path(&pki_path(jail, "ca.crt")),
            inside("ca.key"),
            toml_path(&pki_path(jail, "server.crt")),
            inside("server.key"),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            ["database.backup_dir", "database.backup_dir"]
        );
        assert_eq!(
            kinds(&problems),
            [
                ProblemKind::HoldsKey {
                    key: "grpc.ca_key_file"
                },
                ProblemKind::HoldsKey {
                    key: "grpc.server_key_file"
                }
            ]
        );
    });
}

/// `[audit] retention_days` (U22): the audit log is kept 90 to 730 days.
#[test]
fn the_audit_log_is_kept_90_to_730_days() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[audit]\nretention_days = {value}\n");

        for value in [90, 730] {
            let config = load_toml(jail, &with(value)).unwrap();
            assert_eq!(config.audit.retention.days(), value);
        }
        for (value, message) in [(89, "lower than 90"), (731, "greater than 730")] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), ["audit.retention_days"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

/// `[live_view]` (ADR-0081, W4): what the views hold in memory grows with
/// both.
#[rstest]
#[case::bots("max_bots", 1, 64)]
#[case::viewers("max_viewers", 1, 128)]
fn the_live_views_bounds_are_checked_against_their_range(
    #[case] key: &str,
    #[case] min: u32,
    #[case] max: u32,
) {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |value: u32| format!("{base}\n[live_view]\n{key} = {value}\n");

        for value in [min, max] {
            assert!(load_toml(jail, &with(value)).is_ok(), "{key} = {value}");
        }
        for (value, message) in [
            (min - 1, format!("lower than {min}")),
            (max + 1, format!("greater than {max}")),
        ] {
            let problems = invalid(load_toml(jail, &with(value)));
            assert_eq!(keys(&problems), [format!("live_view.{key}")]);
            assert_eq!(kinds(&problems), [ProblemKind::OutOfRange { message }]);
        }
    });
}

#[test]
fn an_unknown_live_view_key_names_the_known_ones() {
    in_jail(|jail| {
        let toml = format!("{}\n[live_view]\nviewers = 8\n", minimal(jail));
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "live_view.viewers");
        assert_eq!(
            error.problem(),
            &ParseProblem::UnknownKey {
                expected: &["max_bots", "max_viewers"]
            }
        );
    });
}

#[test]
fn an_unknown_audit_key_names_the_known_one() {
    in_jail(|jail| {
        let toml = format!("{}\n[audit]\nkeep_days = 365\n", minimal(jail));
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "audit.keep_days");
        assert_eq!(
            error.problem(),
            &ParseProblem::UnknownKey {
                expected: &["retention_days"]
            }
        );
    });
}

#[test]
fn the_retention_takes_its_three_keys() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[chat]\nretention_days = 7\nmax_lines_per_bot = 500\n[audit]\nretention_days = 100\n",
            minimal(jail)
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.retention(),
            fleet_core::retention::RetentionPolicy {
                chat: ChatRetention::try_new(7).unwrap(),
                bound: ChatBound::try_new(500).unwrap(),
                audit: AuditRetention::try_new(100).unwrap(),
            }
        );
    });
}

/// The retention's three keys, set in the file, are overridden by the
/// environment, as every other key is.
#[test]
fn environment_variables_override_the_retentions_keys() {
    in_jail(|jail| {
        jail.set_env("AFKFLEET_SERVER__CHAT__RETENTION_DAYS", 3);
        jail.set_env("AFKFLEET_SERVER__CHAT__MAX_LINES_PER_BOT", 100);
        jail.set_env("AFKFLEET_SERVER__AUDIT__RETENTION_DAYS", 730);
        let toml = format!(
            "{}\n[chat]\nretention_days = 7\nmax_lines_per_bot = 500\n[audit]\nretention_days = 100\n",
            minimal(jail)
        );

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.retention(),
            fleet_core::retention::RetentionPolicy {
                chat: ChatRetention::try_new(3).unwrap(),
                bound: ChatBound::try_new(100).unwrap(),
                audit: AuditRetention::try_new(730).unwrap(),
            }
        );
    });
}

#[test]
fn an_empty_list_of_trusted_proxies_trusts_nobody() {
    in_jail(|jail| {
        let toml = format!("{}\n[http]\ntrusted_proxies = []\n", minimal(jail));

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.http.trusted_proxies, TrustedProxies::default());
    });
}

#[rstest]
#[case::bare_address("192.0.2.10", IpNetError::Shape)]
#[case::host_name("proxy.example.com/24", IpNetError::Shape)]
#[case::too_long("192.0.2.0/33", IpNetError::PrefixLength { max: 32 })]
#[case::host_bits("192.0.2.5/24", IpNetError::HostBits)]
#[case::ipv6_host_bits("2001:db8::1/32", IpNetError::HostBits)]
#[case::mapped("::ffff:192.0.2.0/120", IpNetError::MappedIpv4)]
#[case::ipv4_everything("0.0.0.0/0", IpNetError::Everything)]
#[case::ipv6_everything("::/0", IpNetError::Everything)]
fn a_trusted_proxy_that_isnt_strict_cidr_is_refused_at_its_index(
    #[case] entry: &str,
    #[case] error: IpNetError,
) {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[http]\ntrusted_proxies = [\"198.51.100.0/24\", \"{entry}\"]\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["http.trusted_proxies[1]"]);
        assert_eq!(kinds(&problems), [ProblemKind::IpNet(error)]);
        let shown = problems.iter().next().unwrap().kind().to_string();
        assert!(!shown.contains(entry), "{shown}");
    });
}

#[test]
fn a_trusted_proxy_listed_twice_is_refused_at_its_second_index() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[http]\ntrusted_proxies = [\"192.0.2.0/24\", \"198.51.100.0/24\", \"192.0.2.0/24\"]\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["http.trusted_proxies[2]"]);
        assert_eq!(kinds(&problems), [ProblemKind::Duplicate]);
    });
}

/// `n` different /32 networks in 198.51.100.0/24, as a TOML list.
fn proxies(n: u8) -> String {
    let entries: Vec<String> = (0..n).map(|i| format!("\"198.51.100.{i}/32\"")).collect();
    format!("[{}]", entries.join(", "))
}

#[test]
fn at_most_32_trusted_proxies_are_allowed() {
    in_jail(|jail| {
        let base = minimal(jail);
        let with = |n: u8| format!("{base}\n[http]\ntrusted_proxies = {}\n", proxies(n));

        let most = load_toml(jail, &with(32)).unwrap();
        let problems = invalid(load_toml(jail, &with(33)));

        assert_eq!(most.http.trusted_proxies.networks().len(), 32);
        assert_eq!(keys(&problems), ["http.trusted_proxies"]);
        assert_eq!(kinds(&problems), [ProblemKind::TooManyEntries { max: 32 }]);
    });
}

#[test]
fn every_bad_trusted_proxy_is_reported_at_once() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[http]\ntrusted_proxies = [\"192.0.2.10\", \"192.0.2.0/24\", \"2001:db8::1/32\"]\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            ["http.trusted_proxies[0]", "http.trusted_proxies[2]"]
        );
    });
}

// --- [grpc] (P10.2) --------------------------------------------------------------------

#[test]
fn a_grpc_section_turns_the_control_plane_on_with_its_defaults() {
    in_jail(|jail| {
        let toml = format!("{}\n{}", minimal(jail), grpc(jail));

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(
            config.grpc,
            Some(GrpcConfig {
                bind: GrpcConfig::DEFAULT_BIND,
                pki: pki_paths(jail),
                agent_cert_lifetime: TimeDelta::days(60),
                heartbeats: Heartbeats::default(),
            })
        );
        assert_eq!(GrpcConfig::DEFAULT_BIND, addr("127.0.0.1:7443"));
        assert_eq!(
            (
                Heartbeats::default().interval(),
                Heartbeats::default().timeout()
            ),
            (Duration::from_secs(10), Duration::from_secs(30))
        );
    });
}

#[test]
fn a_grpc_section_needs_its_four_files() {
    in_jail(|jail| {
        let toml = format!("{}\n[grpc]\nbind = \"127.0.0.1:7443\"\n", minimal(jail));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            [
                "grpc.ca_cert_file",
                "grpc.ca_key_file",
                "grpc.server_cert_file",
                "grpc.server_key_file",
            ]
        );
        assert_eq!(kinds(&problems), vec![ProblemKind::Missing; 4]);
    });
}

#[rstest]
#[case::empty("", ProblemKind::Empty)]
#[case::file_name("ca.key", ProblemKind::NotAbsolute)]
#[case::relative("./pki/ca.key", ProblemKind::NotAbsolute)]
fn the_pki_files_must_be_absolute(#[case] path: &str, #[case] kind: ProblemKind) {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[grpc]\nca_cert_file = {}\nca_key_file = '{path}'\nserver_cert_file = {}\nserver_key_file = {}\n",
            minimal(jail),
            toml_path(&pki_path(jail, "ca.crt")),
            toml_path(&pki_path(jail, "server.crt")),
            toml_path(&pki_path(jail, "server.key")),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["grpc.ca_key_file"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

#[test]
fn the_pki_files_are_four_different_files() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[grpc]\nca_cert_file = {}\nca_key_file = {}\nserver_cert_file = {}\nserver_key_file = {}\n",
            minimal(jail),
            toml_path(&pki_path(jail, "ca.crt")),
            toml_path(&pki_path(jail, "ca.key")),
            toml_path(&pki_path(jail, "ca.crt")),
            toml_path(&pki_path(jail, "ca.key")),
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            ["grpc.server_cert_file", "grpc.server_key_file"]
        );
        assert_eq!(
            kinds(&problems),
            [
                ProblemKind::SameFileAs {
                    key: "ca_cert_file"
                },
                ProblemKind::SameFileAs { key: "ca_key_file" },
            ]
        );
    });
}

#[rstest]
#[case::host_name("localhost:7443", ProblemKind::SocketAddress)]
#[case::no_port("127.0.0.1", ProblemKind::SocketAddress)]
#[case::port_zero("127.0.0.1:0", ProblemKind::PortZero)]
#[case::http_s_port("0.0.0.0:8080", ProblemKind::SamePortAs { key: "http.bind" })]
fn grpc_bind_must_be_an_ip_address_with_its_own_fixed_port(
    #[case] bind: &str,
    #[case] kind: ProblemKind,
) {
    in_jail(|jail| {
        let toml = format!("{}\n{}bind = \"{bind}\"\n", minimal(jail), grpc(jail));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["grpc.bind"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

#[test]
fn an_agent_certificate_lives_1_to_365_days() {
    in_jail(|jail| {
        let base = format!("{}\n{}", minimal(jail), grpc(jail));
        let with = |days: u32| format!("{base}agent_cert_lifetime_days = {days}\n");

        for days in [1, 365] {
            let config = load_toml(jail, &with(days)).unwrap();
            assert_eq!(
                config.grpc.unwrap().agent_cert_lifetime,
                TimeDelta::days(i64::from(days))
            );
        }
        for (days, message) in [(0, "lower than 1"), (366, "greater than 365")] {
            let problems = invalid(load_toml(jail, &with(days)));
            assert_eq!(keys(&problems), ["grpc.agent_cert_lifetime_days"]);
            assert_eq!(
                kinds(&problems),
                [ProblemKind::OutOfRange {
                    message: message.to_owned()
                }]
            );
        }
    });
}

/// A heartbeat key, its value, and what's refused about it (ADR-0019, S23).
#[rstest]
#[case::interval_too_low("heartbeat_interval_secs", 0, "lower than 1")]
#[case::interval_too_high("heartbeat_interval_secs", 61, "greater than 60")]
#[case::timeout_too_low("heartbeat_timeout_secs", 1, "lower than 2")]
#[case::timeout_too_high("heartbeat_timeout_secs", 301, "greater than 300")]
fn grpc_heartbeats_out_of_range_are_refused(
    #[case] key: &str,
    #[case] value: u32,
    #[case] message: &str,
) {
    in_jail(|jail| {
        let toml = format!("{}\n{}{key} = {value}\n", minimal(jail), grpc(jail));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), [format!("grpc.{key}")]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::OutOfRange {
                message: message.to_owned()
            }]
        );
    });
}

#[test]
fn grpc_heartbeats_take_the_ends_of_their_ranges() {
    in_jail(|jail| {
        let base = format!("{}\n{}", minimal(jail), grpc(jail));
        let with = |interval: u32, timeout: u32| {
            format!(
                "{base}heartbeat_interval_secs = {interval}\nheartbeat_timeout_secs = {timeout}\n"
            )
        };

        for (interval, timeout) in [(1, 2), (60, 300), (1, 300)] {
            let heartbeats = load_toml(jail, &with(interval, timeout))
                .unwrap()
                .grpc
                .unwrap()
                .heartbeats;
            assert_eq!(
                (heartbeats.interval(), heartbeats.timeout()),
                (
                    Duration::from_secs(u64::from(interval)),
                    Duration::from_secs(u64::from(timeout))
                )
            );
        }
    });
}

#[test]
fn a_heartbeat_interval_over_half_the_timeout_is_refused_and_half_is_accepted() {
    in_jail(|jail| {
        let base = format!("{}\n{}", minimal(jail), grpc(jail));
        let with = |interval: u32| {
            format!("{base}heartbeat_interval_secs = {interval}\nheartbeat_timeout_secs = 30\n")
        };

        assert!(load_toml(jail, &with(15)).is_ok());
        let problems = invalid(load_toml(jail, &with(16)));
        assert_eq!(keys(&problems), ["grpc.heartbeat_interval_secs"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::MoreThanHalfOfKey {
                key: "heartbeat_timeout_secs"
            }]
        );
    });
}

#[test]
fn an_out_of_range_heartbeat_isnt_also_reported_as_over_half() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n{}heartbeat_interval_secs = 61\nheartbeat_timeout_secs = 30\n",
            minimal(jail),
            grpc(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["grpc.heartbeat_interval_secs"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::OutOfRange {
                message: "greater than 60".to_owned()
            }]
        );
    });
}

#[test]
fn the_grpc_section_can_come_from_the_environment() {
    in_jail(|jail| {
        for (key, name) in [
            ("CA_CERT_FILE", "ca.crt"),
            ("CA_KEY_FILE", "ca.key"),
            ("SERVER_CERT_FILE", "server.crt"),
            ("SERVER_KEY_FILE", "server.key"),
        ] {
            jail.set_env(
                format!("AFKFLEET_SERVER__GRPC__{key}"),
                pki_path(jail, name).display(),
            );
        }
        let toml = minimal(jail);

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.grpc.unwrap().pki, pki_paths(jail));
    });
}

// --- [metrics] (P12.4; ADR-0022, S10) ---------------------------------------------------

#[test]
fn metrics_are_off_without_a_metrics_section() {
    in_jail(|jail| {
        let toml = minimal(jail);

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.metrics, None);
    });
}

#[rstest]
#[case::loopback("127.0.0.1:9480")]
#[case::any_ipv4("0.0.0.0:9480")]
#[case::any_ipv6("[::]:9480")]
#[case::grpc_s_default_port_without_grpc("127.0.0.1:7443")]
fn metrics_bind_takes_any_ip_address_with_its_own_fixed_port(#[case] bind: &str) {
    in_jail(|jail| {
        let toml = format!("{}\n[metrics]\nbind = \"{bind}\"\n", minimal(jail));

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.metrics, Some(addr(bind)));
    });
}

#[test]
fn a_metrics_section_needs_its_bind() {
    in_jail(|jail| {
        let toml = format!("{}\n[metrics]\n", minimal(jail));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["metrics.bind"]);
        assert_eq!(kinds(&problems), [ProblemKind::Missing]);
    });
}

/// Ports are compared whatever the hosts: `0.0.0.0` and `127.0.0.1` on one
/// port clash on Linux and split the traffic on Windows.
#[rstest]
#[case::host_name("localhost:9480", ProblemKind::SocketAddress)]
#[case::no_port("127.0.0.1", ProblemKind::SocketAddress)]
#[case::port_zero("127.0.0.1:0", ProblemKind::PortZero)]
#[case::http_s_port("0.0.0.0:8080", ProblemKind::SamePortAs { key: "http.bind" })]
#[case::http_s_port_on_ipv6("[::]:8080", ProblemKind::SamePortAs { key: "http.bind" })]
fn metrics_bind_must_be_an_ip_address_with_its_own_fixed_port(
    #[case] bind: &str,
    #[case] kind: ProblemKind,
) {
    in_jail(|jail| {
        let toml = format!("{}\n[metrics]\nbind = \"{bind}\"\n", minimal(jail));

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["metrics.bind"]);
        assert_eq!(kinds(&problems), [kind]);
    });
}

#[rstest]
#[case::grpc_s_default_port("", "0.0.0.0:7443")]
#[case::grpc_s_own_port("bind = \"127.0.0.1:7500\"\n", "0.0.0.0:7500")]
fn metrics_bind_never_takes_the_grpc_port(#[case] grpc_bind: &str, #[case] metrics_bind: &str) {
    in_jail(|jail| {
        let toml = format!(
            "{}\n{}{grpc_bind}[metrics]\nbind = \"{metrics_bind}\"\n",
            minimal(jail),
            grpc(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(keys(&problems), ["metrics.bind"]);
        assert_eq!(
            kinds(&problems),
            [ProblemKind::SamePortAs { key: "grpc.bind" }]
        );
    });
}

/// The clash is found while `[grpc]` has problems of its own, and reported
/// together with them, so one run names every mistake (PR #96's review).
#[test]
fn a_metrics_port_clash_is_reported_with_the_grpc_sections_other_problems() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[grpc]\nbind = \"127.0.0.1:7500\"\n[metrics]\nbind = \"0.0.0.0:7500\"\n",
            minimal(jail)
        );

        let problems = invalid(load_toml(jail, &toml));

        assert_eq!(
            keys(&problems),
            [
                "grpc.ca_cert_file",
                "grpc.ca_key_file",
                "grpc.server_cert_file",
                "grpc.server_key_file",
                "metrics.bind"
            ]
        );
        assert_eq!(
            kinds(&problems).last(),
            Some(&ProblemKind::SamePortAs { key: "grpc.bind" })
        );
    });
}

#[test]
fn metrics_bind_can_come_from_the_environment() {
    in_jail(|jail| {
        jail.set_env("AFKFLEET_SERVER__METRICS__BIND", "0.0.0.0:9480");
        let toml = minimal(jail);

        let config = load_toml(jail, &toml).unwrap();

        assert_eq!(config.metrics, Some(addr("0.0.0.0:9480")));
    });
}

#[test]
fn an_unknown_metrics_key_names_the_known_one() {
    in_jail(|jail| {
        let toml = format!(
            "{}\n[metrics]\nbind = \"127.0.0.1:9480\"\ntoken = \"x\"\n",
            minimal(jail)
        );
        let error = parse_error(load_toml(jail, &toml));

        assert_eq!(error.key().to_string(), "metrics.token");
        assert_eq!(
            error.problem(),
            &ParseProblem::UnknownKey {
                expected: &["bind"]
            }
        );
    });
}

#[test]
fn the_dev_config_leaves_metrics_off() {
    in_jail(|jail| {
        jail.set_env("AFKFLEET_SERVER__DATABASE__PATH", db_path(jail).display());
        jail.set_env(
            "AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__1",
            key_path(jail, 1).display(),
        );

        let config = load(&dev_config()).unwrap();

        assert_eq!(config.metrics, None);
    });
}

// --- deploy/dod/server.toml (ADR-0020, U1, S72, R124, R126) ---

/// `deploy/dod/server.toml`, the config of the definition-of-done checks' recipes.
fn dod_config() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../deploy/dod/server.toml")
}

/// The repository's justfile.
fn justfile() -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../justfile")).unwrap()
}

/// `recipe`'s exports, its paths under target/dod-run moved into `root`.
fn dod_exports(recipe: &str, root: &Path) -> Vec<(String, String)> {
    fleet_testkit::justfile::recipe(&justfile(), recipe)
        .unwrap()
        .exports_under(&["target", "dod-run"], root)
        .unwrap()
}

/// `just dod-server`, `just dod-owner` and `just dod-enrollment-token` each
/// load `deploy/dod/server.toml` with exactly their exports and nothing else from the
/// environment; their paths go to the jail, never target/dod-run (U33). Only
/// `dod-server` exports the JSON format, and every command its recipe runs
/// takes it: `serve`, whose lines `scripts/dod-log.mjs` keeps in
/// target/dod-run/logs, and `pki init` when the PKI is missing, whose lines
/// reach the terminal alone (S134). The other two print Pretty lines to the
/// terminal.
#[rstest]
#[case::serve("dod-server", LogFormat::Json)]
#[case::create_owner("dod-owner", LogFormat::Pretty)]
#[case::enrollment_token("dod-enrollment-token", LogFormat::Pretty)]
fn the_dod_config_loads_with_exactly_each_dod_recipes_exports(
    #[case] recipe: &str,
    #[case] format: LogFormat,
) {
    in_jail(|jail| {
        let exports = dod_exports(recipe, jail.directory());
        jail.clear_env();
        for (name, value) in &exports {
            jail.set_env(name, value);
        }

        let config = load(&dod_config()).unwrap();

        assert!(!config.dev_mode);
        assert!(!config.accounts.allow_offline);
        assert_eq!(config.bedrock, BedrockConfig::default());
        assert_eq!(config.http.bind.to_string(), "127.0.0.1:8090");
        assert_eq!(config.log.format, format);
        assert_eq!(config.log.filter.as_str(), "info");
        assert_eq!(config.database.path, db_path(jail));
        assert_eq!(config.vault, vault_config(jail));
        let grpc = config.grpc.unwrap();
        assert_eq!(grpc.bind.to_string(), "127.0.0.1:7453");
        assert_eq!(grpc.pki, pki_paths(jail));
    });
}

/// R126: `deploy/dod/server.toml` sets `[grpc] bind`, so every command's
/// validation needs the PKI's four paths and the vault key; each recipe that
/// loads it passes what `dod-server` does, but the JSON format, which only
/// `dod-server` exports, for every command it runs (S134).
#[test]
fn every_dod_recipe_that_loads_the_server_config_exports_what_dod_server_does() {
    let root = Path::new("/dod-run");
    let mut served = dod_exports("dod-server", root);
    let json = ("AFKFLEET_SERVER__LOG__FORMAT".to_owned(), "json".to_owned());

    assert_eq!(served.len(), 8);
    assert!(served.contains(&json), "{served:?}");
    served.retain(|export| *export != json);
    assert_eq!(dod_exports("dod-owner", root), served);
    assert_eq!(dod_exports("dod-enrollment-token", root), served);
}
