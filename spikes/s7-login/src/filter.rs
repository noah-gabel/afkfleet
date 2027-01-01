//! What of the translator's output may be seen. It's a list of what passes, never of what is hidden:
//! a line is read into one of the few things below, or it's held back and only counted. ViaProxy
//! writes the text of a failed request into its output, and that text can be an answer of
//! Microsoft's with a token in it; so no line's own words ever go on, but for a kick's, which the
//! server wrote and [`crate::words`] cleans.

use std::fmt;

use crate::kinds;

/// The account's name. It's kept to take it out of a kick's words, and never shown.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountName(pub String);

impl fmt::Debug for AccountName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountName(…)")
    }
}

/// What the plugin or the translator said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// ViaProxy listens.
    Ready,
    /// Microsoft's page, with the code in it.
    Page { address: String, code: String },
    /// The same code once more, by itself.
    Code(String),
    /// Nobody entered the code in time.
    LoginTimedOut,
    /// The login failed, and the reason if it's on the list of known ones.
    LoginFailed(Option<&'static str>),
    /// ViaProxy has the account and uses it.
    Selected(AccountName),
    /// There is no saved account.
    NoAccount,
    /// One of the plugin's lines, by its place in [`PLUGIN`], with its numbers and its clock.
    Plugin {
        said: Said,
        numbers: Vec<u64>,
        nanos: Option<u64>,
    },
    /// The server's words for a kick, as they came: to be cleaned before anyone sees them.
    Kick(String),
    /// The server's answer to the first look at it.
    Status {
        protocol: u32,
        version: String,
        https: bool,
    },
    /// The server answers the first look and says nothing of itself.
    Unnamed { https: bool },
    /// Why the first look got no answer.
    NoStatus(&'static str),
    /// Which of the known proxies' own commands the server offers, and how many commands in all.
    Commands {
        count: u64,
        proxies: Vec<&'static str>,
    },
    /// A line of the plugin's form without this run's word.
    Unmarked,
    /// A warning or an error of a known kind: how loud it was, and our own name for the kind.
    Warning {
        level: &'static str,
        kind: &'static str,
    },
    /// Anything else: how loud it was, and the kind of fault if it's on the list.
    Held {
        level: &'static str,
        fault: Option<&'static str>,
    },
    /// Nothing at all.
    Empty,
}

/// What the plugin may say (spikes/s7-bedrock/translator/plugin, and Entry.java here).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Said {
    On,
    Distance,
    DistanceAgain,
    Asks,
    Answered,
    NoAnswerYet,
    NoAnswer,
    AsksStatistics,
    Statistics,
    Click,
    Request,
    Refused,
    PutBack,
    LetGo,
    Group,
    StackBack,
    Cursor,
    Slot,
    OwnSlot,
    Menu,
    Whole,
    BotAnswered,
    Sounds,
    Drops,
    Elsewhere,
    World,
}

/// The plugin's lines: `N` stands for a number of at most ten digits. Nothing else may differ.
const PLUGIN: &[(&str, Said)] = &[
    ("the plugin is on", Said::On),
    ("the distance is N", Said::Distance),
    (
        "the distance is N, as it was asked for before",
        Said::DistanceAgain,
    ),
    ("asks for distance N", Said::Asks),
    ("the server answers for N of N, distance N", Said::Answered),
    ("no answer to distance N: distance N", Said::NoAnswerYet),
    (
        "the distance doesn't answer: the statistics from now on",
        Said::NoAnswer,
    ),
    ("asks for the statistics", Said::AsksStatistics),
    ("the statistics came", Said::Statistics),
    ("click slot=N mode=N button=N", Said::Click),
    ("request N of N", Said::Request),
    ("Geyser refused a request, result N", Said::Refused),
    ("the menu put the stack back", Said::PutBack),
    ("the menu lets the stack go", Said::LetGo),
    ("a group of N", Said::Group),
    (
        "the menu cancels no more: the stack goes back",
        Said::StackBack,
    ),
    ("the cursor is N", Said::Cursor),
    ("slot N is N", Said::Slot),
    ("slot N of the bot's own is N", Said::OwnSlot),
    ("a menu of N rows (N slots came)", Said::Menu),
    (
        "not as the bot expects: the whole content goes out",
        Said::Whole,
    ),
    ("the bot has its answer", Said::BotAnswered),
    ("sounds left out: N", Said::Sounds),
    ("drops N of N from slot N", Said::Drops),
    ("the server sends the bot elsewhere", Said::Elsewhere),
    ("the bot is put into another world", Said::World),
];

/// Where Microsoft has people enter a code.
const PAGES: &[&str] = &[
    "www.microsoft.com",
    "microsoft.com",
    "login.live.com",
    "login.microsoftonline.com",
];

/// Why a login can fail, in the words of Microsoft's own closed lists, and nothing else of an answer.
pub const REASONS: &[&str] = &[
    "XO_E_ACCOUNT_CREATION_REQUIRED",
    "XO_E_ACCOUNT_CHILD_NOT_IN_FAMILY",
    "XO_E_ACCOUNT_PARENTALLY_RESTRICTED",
    "XO_E_ACCOUNT_COUNTRY_NOT_AUTHORIZED",
    "XO_E_ACCOUNT_AGE_VERIFICATION_REQUIRED",
    "XO_E_ACCOUNT_TERMS_OF_USE_NOT_ACCEPTED",
    "XO_E_ACCOUNT_NAME_CHANGE_REQUIRED",
    "XO_E_ACCOUNT_MAINTENANCE_REQUIRED",
    "XO_E_ACCOUNT_CURFEW",
    "XO_E_ACCOUNT_TYPE_NOT_ALLOWED",
    "XO_E_ENFORCEMENT_BAN",
    "XO_E_THIRD_PARTY_BAN",
    "XO_E_CONTENT_NOT_AUTHORIZED",
    "XO_E_DEVICE_CHALLENGE_REQUIRED",
    "XO_E_INVALID_DEVICE_TOKEN",
    "XO_E_INVALID_TITLE_TOKEN",
    "XO_E_INVALID_USER_TOKEN",
    "XO_E_EXPIRED_DEVICE_TOKEN",
    "XO_E_EXPIRED_USER_TOKEN",
    "authorization_declined",
    "access_denied",
    "expired_token",
    "bad_verification_code",
    "invalid_grant",
    "invalid_client",
    "unauthorized_client",
];

/// The kinds of fault that are named when a line is held back. A kind is a class of the libraries'.
pub const FAULTS: &[&str] = &[
    "UnknownHostException",
    "UnresolvedAddressException",
    "NoRouteToHostException",
    "ConnectException",
    "HttpConnectTimeoutException",
    "HttpTimeoutException",
    "SocketTimeoutException",
    "ConnectTimeoutException",
    "ReadTimeoutException",
    "SSLHandshakeException",
    "CertificateException",
    "SunCertPathBuilderException",
    "OfferRejected",
    "MsaRequestException",
    "XblRequestException",
    "PlayFabRequestException",
    "MinecraftRequestException",
    "MinecraftServicesRequestException",
    "InformativeHttpRequestException",
    "JsonParseException",
    "UnsatisfiedLinkError",
    "NoSuchMethodError",
    "NoClassDefFoundError",
    "OutOfMemoryError",
    "NullPointerException",
    "IllegalStateException",
];

/// Why the first look at the server got no answer (Entry.java).
const NO_STATUS: &[&str] = &[
    "listed",
    "name",
    "refused",
    "silent",
    "certificate",
    "tls",
    "notfound",
    "other",
];

/// Commands of Velocity, BungeeCord and Waterdog that few other plugins have.
const PROXIES: &[&str] = &["server", "velocity", "glist", "greload", "bungee", "wdlist"];

const LEVELS: &[&str] = &["FATAL", "ERROR", "WARN", "INFO", "DEBUG", "TRACE"];

/// Reads one line of the translator's output. `word` is this run's own, which the plugin puts into each
/// line it writes (Entry.java).
pub fn read(line: &str, word: &str) -> Line {
    let line = plain(line);
    if line.trim().is_empty() {
        return Line::Empty;
    }
    let Some((level, logger, words)) = head(&line) else {
        return Line::Held {
            level: "?",
            fault: fault(&line),
        };
    };
    console(words)
        .or_else(|| marked(words, word))
        .or_else(|| warning(level, logger, words))
        .unwrap_or_else(|| Line::Held {
            level,
            fault: fault(words),
        })
}

/// Without the colours' escape sequences.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.trim_end_matches(['\r', '\n']).chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            chars.by_ref().find(char::is_ascii_alphabetic);
        } else {
            out.push(c);
        }
    }
    out
}

/// `[12:00:01] [thread/LEVEL] (Logger) words`: the level, the logger and the words.
fn head(line: &str) -> Option<(&'static str, &str, &str)> {
    let (time, rest) = line.strip_prefix('[')?.split_once("] [")?;
    if time.len() != 8 || !time.chars().all(|c| c.is_ascii_digit() || c == ':') {
        return None;
    }
    let (thread, rest) = rest.split_once("] (")?;
    let level = thread.rsplit_once('/')?.1;
    let (logger, words) = rest.split_once(") ")?;
    let level = LEVELS.iter().find(|known| **known == level)?;
    Some((level, logger, words))
}

/// A warning or an error whose template is known ([`crate::kinds`]): nothing of it but the kind's name.
fn warning(level: &'static str, logger: &str, words: &str) -> Option<Line> {
    if !matches!(level, "FATAL" | "ERROR" | "WARN") {
        return None;
    }
    kinds::kind(logger, words).map(|kind| Line::Warning { level, kind })
}

/// What ViaProxy says itself.
fn console(words: &str) -> Option<Line> {
    if words.starts_with("Binding proxy server to ") {
        return Some(Line::Ready);
    }
    if words == "The authentication process timed out." {
        return Some(Line::LoginTimedOut);
    }
    if let Some(why) = words.strip_prefix("An error occurred while trying to authenticate: ") {
        return Some(Line::LoginFailed(whole_word(why, REASONS)));
    }
    if words == "No accounts to select from." || words.starts_with("Invalid account index ") {
        return Some(Line::NoAccount);
    }
    if let Some(name) = words
        .strip_prefix("Selected account 0: ")
        .and_then(|rest| rest.strip_suffix(" (Bedrock)."))
    {
        return Some(Line::Selected(AccountName(name.to_owned())));
    }
    if let Some(code) = words
        .strip_prefix("If the code is not inserted automatically, please enter the code: ")
        .and_then(|rest| rest.strip_suffix('.'))
    {
        return is_code(code).then(|| Line::Code(code.to_owned()));
    }
    let page = words
        .strip_prefix("Please open your browser and visit ")?
        .strip_suffix(" and login with your Microsoft account.")?;
    let (address, code) = page.split_once("?otc=")?;
    let (host, path) = address.strip_prefix("https://")?.split_once('/')?;
    let plain_path = path.len() <= 40
        && path
            .chars()
            .all(|c| c.is_ascii_lowercase() || matches!(c, '/' | '.' | '_') || c.is_ascii_digit());
    (PAGES.contains(&host) && plain_path && is_code(code)).then(|| Line::Page {
        address: address.to_owned(),
        code: code.to_owned(),
    })
}

fn is_code(code: &str) -> bool {
    (6..=12).contains(&code.len())
        && code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// A line of the plugin's: `S7`, this run's word, and what it says. In that form without the word it
/// isn't taken for the plugin's.
fn marked(words: &str, word: &str) -> Option<Line> {
    let rest = words.strip_prefix("[STDOUT]: S7")?;
    match rest
        .strip_prefix(' ')
        .and_then(|rest| rest.strip_prefix(word))
        .and_then(|rest| rest.strip_prefix(": "))
    {
        Some(said) if !word.is_empty() => plugin(said),
        _ => Some(Line::Unmarked),
    }
}

/// What our plugin says, behind its mark.
fn plugin(words: &str) -> Option<Line> {
    if let Some(kick) = words
        .strip_prefix("put off with \"")
        .and_then(|rest| rest.strip_suffix('"'))
    {
        return Some(Line::Kick(kick.to_owned()));
    }
    if let Some(why) = words.strip_prefix("no status: ") {
        return NO_STATUS
            .iter()
            .find(|known| **known == why)
            .map(|known| Line::NoStatus(known));
    }
    if let Some(signaling) = words.strip_prefix("status unnamed signaling=") {
        return way(signaling).map(|https| Line::Unnamed { https });
    }
    if let Some(status) = words.strip_prefix("status protocol=") {
        let (protocol, rest) = status.split_once(" version=")?;
        let (version, signaling) = rest.split_once(" signaling=")?;
        let numbers = version.len() <= 16
            && version.starts_with(|c: char| c.is_ascii_digit())
            && version.chars().all(|c| c.is_ascii_digit() || c == '.');
        return numbers.then_some(Line::Status {
            protocol: number(protocol)?.try_into().ok()?,
            version: version.to_owned(),
            https: way(signaling)?,
        });
    }
    if let Some(commands) = words.strip_prefix("commands count=") {
        let (count, named) = commands.split_once(" proxy=")?;
        let known = |name: &str| PROXIES.iter().find(|proxy| **proxy == name).copied();
        let proxies = named
            .split(',')
            .filter(|name| !name.is_empty())
            .map(known)
            .collect::<Option<Vec<_>>>()?;
        return Some(Line::Commands {
            count: number(count)?,
            proxies,
        });
    }
    let (said, nanos) = match words.rsplit_once(" nanos=") {
        Some((said, nanos)) => (said, Some(clock(nanos)?)),
        None => (words, None),
    };
    let (shape, numbers) = shape(said)?;
    let (_, said) = PLUGIN.iter().find(|(known, _)| *known == shape)?;
    Some(Line::Plugin {
        said: *said,
        numbers,
        nanos,
    })
}

fn way(signaling: &str) -> Option<bool> {
    match signaling {
        "https" => Some(true),
        "http" => Some(false),
        _ => None,
    }
}

/// `said` with `N` for each number, and the numbers. A minus sign belongs to its number.
fn shape(said: &str) -> Option<(String, Vec<u64>)> {
    let (mut shape, mut numbers, mut rest) = (String::new(), Vec::new(), said);
    while let Some(at) = rest.find(|c: char| c.is_ascii_digit()) {
        let (before, from) = rest.split_at(at);
        let end = from
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(from.len());
        let (digits, behind) = from.split_at(end);
        shape.push_str(before.strip_suffix('-').unwrap_or(before));
        shape.push('N');
        numbers.push(number(digits)?);
        rest = behind;
    }
    shape.push_str(rest);
    Some((shape, numbers))
}

/// Of at most ten digits: an account's number on Xbox has sixteen.
fn number(digits: &str) -> Option<u64> {
    (digits.len() <= 10 && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())?
}

/// The translator's own clock, counted from its machine's start.
fn clock(digits: &str) -> Option<u64> {
    (digits.len() <= 18 && digits.chars().all(|c| c.is_ascii_digit()))
        .then(|| digits.parse().ok())?
}

fn whole_word(words: &str, known: &'static [&'static str]) -> Option<&'static str> {
    words
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .find_map(|word| known.iter().find(|known| **known == word).copied())
}

pub fn fault(words: &str) -> Option<&'static str> {
    whole_word(words, FAULTS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::tests as tests_of_kinds;

    /// A line as ViaProxy writes it, colours and all.
    fn via(thread: &str, level: &str, logger: &str, words: &str) -> String {
        format!(
            "\x1b[34m[12:00:01]\x1b[m \x1b[32m[{thread}/{level}]\x1b[m \x1b[36m({logger})\x1b[m \x1b[m{words}\x1b[m"
        )
    }

    const WORD: &str = "0123456789abcdef";

    fn plugin(words: &str) -> Line {
        read(
            &via(
                "NetherNet/3",
                "INFO",
                "LoggerPrintStream",
                &format!("[STDOUT]: S7 {WORD}: {words}"),
            ),
            WORD,
        )
    }

    fn console(words: &str) -> Line {
        read(&via("Console-Handler", "INFO", "ViaProxy", words), WORD)
    }

    #[test]
    fn a_line_of_the_plugins_counts_only_with_this_runs_word() {
        let said = |mark: &str, words: &str, word: &str| {
            read(
                &via(
                    "NetherNet/3",
                    "INFO",
                    "LoggerPrintStream",
                    &format!("[STDOUT]: S7{mark}: {words}"),
                ),
                word,
            )
        };
        for words in [
            "the server answers for 1 of 1, distance 9 nanos=5",
            "the statistics came nanos=5",
            "put off with \"Bye\"",
            "status protocol=2259 version=26.70 signaling=https",
            "no status: refused",
            "status unnamed signaling=http",
            "commands count=3 proxy=server",
        ] {
            assert!(
                !matches!(
                    said(&format!(" {WORD}"), words, WORD),
                    Line::Held { .. } | Line::Unmarked
                ),
                "{words}"
            );
            for mark in [
                "",
                " ",
                " 0123456789abcdee",
                " 0123456789ABCDEF",
                &format!(" {WORD} {WORD}"),
                WORD,
            ] {
                assert_eq!(said(mark, words, WORD), Line::Unmarked, "{mark:?} {words}");
            }
            assert_eq!(
                said(" ", words, ""),
                Line::Unmarked,
                "without a word nothing passes"
            );
            assert_eq!(
                said("", words, ""),
                Line::Unmarked,
                "without a word nothing passes"
            );
        }
    }

    #[test]
    fn microsofts_page_and_the_code_pass() {
        assert_eq!(
            console(
                "Please open your browser and visit https://www.microsoft.com/link?otc=ABCD2345 and login with your Microsoft account."
            ),
            Line::Page {
                address: "https://www.microsoft.com/link".into(),
                code: "ABCD2345".into()
            }
        );
        assert_eq!(
            console("If the code is not inserted automatically, please enter the code: ABCD2345."),
            Line::Code("ABCD2345".into())
        );
    }

    #[test]
    fn a_page_that_isnt_microsofts_or_holds_more_than_a_code_is_held_back() {
        for page in [
            "https://www.microsoft.com.example.com/link?otc=ABCD2345",
            "http://www.microsoft.com/link?otc=ABCD2345",
            "https://example.com/link?otc=ABCD2345",
            "https://www.microsoft.com/link?otc=ABCD2345&token=S7MARK",
            "https://www.microsoft.com/link?otc=eyJhbGciOiJFUzM4NCJ9.S7MARK",
            "https://user:S7MARK@www.microsoft.com/link?otc=ABCD2345",
        ] {
            let line = console(&format!(
                "Please open your browser and visit {page} and login with your Microsoft account."
            ));
            assert_eq!(
                line,
                Line::Held {
                    level: "INFO",
                    fault: None
                },
                "{page}"
            );
        }
        assert_eq!(
            console(
                "If the code is not inserted automatically, please enter the code: S7MARK-a-long-secret."
            ),
            Line::Held {
                level: "INFO",
                fault: None
            }
        );
    }

    #[test]
    fn a_failed_login_gives_a_known_reason_and_none_of_its_words() {
        for (words, reason) in [
            (
                "An error occurred while trying to authenticate: {\"status\":500,\"Token\":\"S7MARK\"}",
                None,
            ),
            (
                "An error occurred while trying to authenticate: XO_E_ACCOUNT_CREATION_REQUIRED S7MARK",
                Some("XO_E_ACCOUNT_CREATION_REQUIRED"),
            ),
            (
                "An error occurred while trying to authenticate: S7MARK invalid_grant",
                Some("invalid_grant"),
            ),
            ("An error occurred while trying to authenticate: null", None),
        ] {
            let line = console(words);
            assert_eq!(line, Line::LoginFailed(reason), "{words}");
            assert!(!format!("{line:?}").contains("S7MARK"));
        }
        assert_eq!(
            console("The authentication process timed out."),
            Line::LoginTimedOut
        );
    }

    #[test]
    fn the_accounts_name_is_read_and_never_shown() {
        let line = console("Selected account 0: Some Player#1234 (Bedrock).");
        assert_eq!(line, Line::Selected(AccountName("Some Player#1234".into())));
        assert!(!format!("{line:?}").contains("Player"));
        assert_eq!(console("No accounts to select from."), Line::NoAccount);
        assert_eq!(
            console("Invalid account index (run 'account list' to see a list of all accounts)."),
            Line::NoAccount
        );
    }

    #[test]
    fn the_translators_start_passes() {
        assert_eq!(
            read(
                &via(
                    "main",
                    "INFO",
                    "ViaProxy",
                    "Binding proxy server to 0.0.0.0:25568"
                ),
                WORD
            ),
            Line::Ready
        );
    }

    #[test]
    fn the_plugins_lines_pass_with_their_numbers() {
        let said = |said, numbers: &[u64], nanos| Line::Plugin {
            said,
            numbers: numbers.to_vec(),
            nanos,
        };
        assert_eq!(plugin("the plugin is on"), said(Said::On, &[], None));
        assert_eq!(
            plugin("the distance is 10 nanos=123"),
            said(Said::Distance, &[10], Some(123))
        );
        assert_eq!(
            plugin("asks for distance 9 nanos=124"),
            said(Said::Asks, &[9], Some(124))
        );
        assert_eq!(
            plugin("the server answers for 0 of 0, distance 9 nanos=125"),
            said(Said::Answered, &[0, 0, 9], Some(125))
        );
        assert_eq!(
            plugin("no answer to distance 9: distance 8 nanos=126"),
            said(Said::NoAnswerYet, &[9, 8], Some(126))
        );
        assert_eq!(
            plugin("the distance doesn't answer: the statistics from now on nanos=1"),
            said(Said::NoAnswer, &[], Some(1))
        );
        assert_eq!(
            plugin("click slot=-999 mode=0 button=1 nanos=5"),
            said(Said::Click, &[999, 0, 1], Some(5))
        );
        assert_eq!(
            plugin("slot 3 of the bot's own is 64 nanos=5"),
            said(Said::OwnSlot, &[3, 64], Some(5))
        );
        assert_eq!(
            plugin("sounds left out: 101 nanos=5"),
            said(Said::Sounds, &[101], Some(5))
        );
        assert_eq!(
            plugin("drops 1 of 64 from slot 8 nanos=5"),
            said(Said::Drops, &[1, 64, 8], Some(5))
        );
    }

    #[test]
    fn a_line_that_only_begins_like_the_plugins_is_held_back() {
        for words in [
            "the distance is 10 S7MARK nanos=1",
            "the distance is S7MARK nanos=1",
            "S7MARK",
            "the distance is 10 nanos=S7MARK",
            "the plugin is on S7MARK",
            "the distance is 123456789012345678901234567890 nanos=1",
        ] {
            assert_eq!(
                plugin(words),
                Line::Held {
                    level: "INFO",
                    fault: None
                },
                "{words}"
            );
        }
        // The plugin's words outside its own way of writing them.
        assert_eq!(
            console("S7: the plugin is on"),
            Line::Held {
                level: "INFO",
                fault: None
            }
        );
    }

    #[test]
    fn a_kicks_words_are_handed_on_as_they_came() {
        assert_eq!(
            plugin("put off with \"You were kicked from lobby: \"slow\"\\nBye\""),
            Line::Kick("You were kicked from lobby: \"slow\"\\nBye".into())
        );
        assert_eq!(plugin("put off with \"\""), Line::Kick(String::new()));
    }

    #[test]
    fn the_first_look_at_the_server_passes_as_numbers_and_a_version() {
        assert_eq!(
            plugin("status protocol=2193 version=1.26.70 signaling=https"),
            Line::Status {
                protocol: 2193,
                version: "1.26.70".into(),
                https: true
            }
        );
        assert_eq!(
            plugin("status protocol=2193 version=1.26.70 signaling=http"),
            Line::Status {
                protocol: 2193,
                version: "1.26.70".into(),
                https: false
            }
        );
        assert_eq!(
            plugin("no status: certificate"),
            Line::NoStatus("certificate")
        );
        assert_eq!(
            plugin("status unnamed signaling=https"),
            Line::Unnamed { https: true }
        );
        assert_eq!(
            plugin("status unnamed signaling=http"),
            Line::Unnamed { https: false }
        );
        for words in [
            "status unnamed signaling=S7MARK",
            "status protocol=2193 version=S7MARK signaling=https",
            "status protocol=x version=1 signaling=https",
            "no status: S7MARK",
        ] {
            assert_eq!(
                plugin(words),
                Line::Held {
                    level: "INFO",
                    fault: None
                },
                "{words}"
            );
        }
    }

    #[test]
    fn only_a_proxys_own_commands_are_named() {
        assert_eq!(
            plugin("commands count=120 proxy=server,velocity"),
            Line::Commands {
                count: 120,
                proxies: vec!["server", "velocity"]
            }
        );
        assert_eq!(
            plugin("commands count=120 proxy="),
            Line::Commands {
                count: 120,
                proxies: vec![]
            }
        );
        assert_eq!(
            plugin("commands count=120 proxy=server,secretname"),
            Line::Held {
                level: "INFO",
                fault: None
            }
        );
    }

    #[test]
    fn everything_else_is_held_back_but_for_a_known_faults_name() {
        let held = |level, fault| Line::Held { level, fault };
        assert_eq!(
            read(&via("main", "WARN", "Whatever", "token=S7MARK"), WORD),
            held("WARN", None)
        );
        assert_eq!(
            read(
                &via(
                    "x",
                    "INFO",
                    "LoggerPrintStream",
                    "[STDERR]: java.net.UnknownHostException: S7MARK"
                ),
                WORD
            ),
            held("INFO", Some("UnknownHostException"))
        );
        assert_eq!(
            read(
                &via(
                    "x",
                    "INFO",
                    "LoggerPrintStream",
                    "[STDERR]: net.raphimc.minecraftauth.S7MARK: x"
                ),
                WORD
            ),
            held("INFO", None)
        );
        // A second line of a message has no head.
        assert_eq!(read("\"Token\":\"S7MARK\"", WORD), held("?", None));
        assert_eq!(
            read("[12:00:01] [main/S7MARK] (x) y", WORD),
            held("?", None)
        );
        assert_eq!(read("   ", WORD), Line::Empty);
    }

    #[test]
    fn a_warning_of_a_known_kind_goes_on_as_our_name_for_it() {
        let words = "Unknown ActorEvent: Marked_Player7";
        for (level, kind) in [
            ("WARN", Some("unknown event of an entity")),
            ("ERROR", Some("unknown event of an entity")),
            // What isn't a warning isn't counted as one.
            ("INFO", None),
            ("DEBUG", None),
        ] {
            assert_eq!(
                read(&via("NetherNet/3", level, "ViaBedrock", words), WORD),
                kind.map_or(Line::Held { level, fault: None }, |kind| Line::Warning {
                    level,
                    kind
                }),
                "{level}"
            );
        }
    }

    /// Of every template, with each of the made-up values wherever it changes.
    #[test]
    fn nothing_that_stands_in_a_warning_ever_passes() {
        let mut known = 0;
        for part in tests_of_kinds::CHANGING {
            for (logger, name, words) in tests_of_kinds::lines(part) {
                for words in [
                    words.clone(),
                    format!("{words}{part}"),
                    format!("{part}{words}"),
                ] {
                    let line = read(&via("NetherNet/3", "WARN", logger, &words), WORD);
                    match line {
                        Line::Warning { level, kind } => {
                            known += 1;
                            assert_eq!(level, "WARN");
                            assert!(!part.is_empty() || kind == name, "{words}: {kind}");
                        }
                        Line::Held { level, fault } => {
                            assert_eq!((level, fault), ("WARN", None), "{words}");
                        }
                        other => panic!("{words}: {other:?}"),
                    }
                    let shown = format!("{line:?}");
                    assert!(part.is_empty() || !shown.contains(part), "{words}: {shown}");
                    assert!(!shown.contains("Marked"), "{words}: {shown}");
                }
            }
        }
        assert!(known > 1000, "{known}");
    }

    /// Whatever a secret looks like and wherever it stands, only a kick's words and the account's
    /// name may hold it, and both are cleaned or kept behind this.
    #[test]
    fn a_secret_in_any_place_of_any_line_never_passes() {
        let good = [console(
            "Please open your browser and visit https://www.microsoft.com/link?otc=ABCD2345 and login with your Microsoft account.",
        )];
        assert!(matches!(good[0], Line::Page { .. }));
        let heads = [
            "Please open your browser and visit https://www.microsoft.com/link?otc=ABCD2345 and login with your Microsoft account.",
            "If the code is not inserted automatically, please enter the code: ABCD2345.",
            "The authentication process timed out.",
            "An error occurred while trying to authenticate: null",
            "No accounts to select from.",
            "Binding proxy server to 0.0.0.0:25568",
            "[STDOUT]: S7 0123456789abcdef: the distance is 10 nanos=123",
            "[STDOUT]: S7 0123456789abcdef: commands count=120 proxy=server",
            "[STDOUT]: S7 0123456789abcdef: status protocol=2193 version=1.26.70 signaling=https",
            "[STDOUT]: S7 0123456789abcdef: status unnamed signaling=https",
            "[STDERR]: java.net.UnknownHostException: x",
            "Unknown ActorEvent: x",
            "Unknown wolf variant x, defaulting to PALE.",
            "Received unknown packet x in state PLAY with content: x",
        ];
        for secret in [
            "S7MARKabcdefgh",
            "eyJhbGciOiJFUzM4NCJ9.eyJTN01BUksiOjF9.c2ln",
            "M.C5_S7MARK!abc*def$$",
        ] {
            for words in heads {
                for at in (0..=words.len()).filter(|at| words.is_char_boundary(*at)) {
                    let line = format!("{}{secret}{}", &words[..at], &words[at..]);
                    for (level, logger) in [("INFO", "X"), ("WARN", "ViaBedrock")] {
                        let shown = format!("{:?}", read(&via("main", level, logger, &line), WORD));
                        assert!(
                            !shown.contains(&secret[..6]) && !shown.contains("S7MARK"),
                            "{line}\n{shown}"
                        );
                    }
                }
            }
        }
    }
}
