//! One line of the translator's output, read. It's a list of what's known, never of what's hidden: a
//! line becomes one of the few things below, and nothing of its own words is kept. They can hold an
//! account's name, a server's address, chat, or a service's whole answer with a token in it.
//!
//! Java's log comes in the form `log4j2.xml` gives it, `LEVEL|Logger|fault|words`. Whatever else
//! arrives is the Java runtime's own, or a native library's, which no logger sees.

use crate::kinds;

/// How loud a line was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Level {
    /// Something failed.
    Error,
    /// Something isn't as it should be.
    Warn,
    /// Everything else.
    Info,
}

impl Level {
    /// Its word in our own lines.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Error => "ERROR",
            Self::Warn => "WARN",
            Self::Info => "INFO",
        }
    }
}

/// What a held-back line was: texts of our own alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Held {
    /// How loud it was.
    pub(crate) level: Level,
    /// Our name for its kind.
    pub(crate) kind: &'static str,
    /// The fault in it, if it's one of [`FAULTS`].
    pub(crate) fault: Option<&'static str>,
}

/// What a line said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Line {
    /// `ViaProxy` has our plugin and switched it on.
    PluginOn,
    /// `ViaProxy` is about to listen.
    Listens,
    /// `ViaProxy`'s start ended with a fault: it won't listen.
    StartFailed,
    /// Anything else, counted and never shown.
    Held(Held),
    /// Nothing at all, or one more line of a fault that's counted already.
    Nothing,
}

/// What `ViaProxy` says once it has switched our plugin on, by its name in `plugin/viaproxy.yml`.
const PLUGIN_ON: &str = "Enabled plugin 'afkfleet'";

/// The faults that are named. A name is a class of Java's or of the libraries', never a message.
const FAULTS: &[&str] = &[
    "UnknownHostException",
    "UnresolvedAddressException",
    "NoRouteToHostException",
    "PortUnreachableException",
    "BindException",
    "ConnectException",
    "AnnotatedConnectException",
    "HttpConnectTimeoutException",
    "HttpTimeoutException",
    "SocketTimeoutException",
    "SocketException",
    "ConnectTimeoutException",
    "ReadTimeoutException",
    "TimeoutException",
    "ClosedChannelException",
    "NativeIoException",
    "SSLHandshakeException",
    "SSLException",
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
    "DecoderException",
    "EncoderException",
    "InformativeException",
    "UnsatisfiedLinkError",
    "NoSuchMethodError",
    "NoClassDefFoundError",
    "ClassNotFoundException",
    "ExceptionInInitializerError",
    "OutOfMemoryError",
    "StackOverflowError",
    "FileNotFoundException",
    "AccessDeniedException",
    "FileSystemException",
    "IOException",
    "IndexOutOfBoundsException",
    "NullPointerException",
    "ClassCastException",
    "IllegalArgumentException",
    "IllegalStateException",
    "UnsupportedOperationException",
    "RuntimeException",
];

/// All that the plugin says, word for word (`Say.java`), which is then the kind's name too.
/// `just scripts-test` compares the two lists.
const PLUGIN: &[(Level, &str)] = &[
    (Level::Info, "the plugin is ready"),
    (
        Level::Error,
        "the plugin can't get ready: nobody is let through",
    ),
    (Level::Warn, "a login was refused"),
    (Level::Warn, "nobody came for a login"),
    (Level::Warn, "a connection without a login was refused"),
    (
        Level::Warn,
        "a server sent a batch that is too large or cut short",
    ),
    (Level::Info, "packets that a bot has no use for are dropped"),
    (Level::Warn, "a packet that couldn't be read was dropped"),
    (Level::Warn, "a server put a bot off"),
    (Level::Warn, "a server sent a bot to another address"),
];

/// Whose line it was, where its kind has no name of its own.
const LOGGERS: &[(&str, &str)] = &[
    ("ViaBedrock", "ViaBedrock's, of an unknown kind"),
    ("ViaVersion", "ViaVersion's, of an unknown kind"),
    ("ViaBackwards", "ViaBackwards', of an unknown kind"),
    ("ViaRewind", "ViaRewind's, of an unknown kind"),
    ("ViaLegacy", "ViaLegacy's, of an unknown kind"),
    ("ViaAprilFools", "ViaAprilFools', of an unknown kind"),
    ("ViaProxy", "ViaProxy's, of an unknown kind"),
];

/// Reads one line, without its end.
pub(crate) fn read(line: &str) -> Line {
    if line.trim().is_empty() {
        return Line::Nothing;
    }
    let Some((level, logger, fault, words)) = head(line) else {
        return raw(line);
    };
    let fault = known_fault(fault);
    match (level, logger) {
        (Level::Info, "ViaProxy") if words == PLUGIN_ON => Line::PluginOn,
        (Level::Info, "ViaProxy") if words.starts_with("Binding proxy server to ") => Line::Listens,
        (Level::Info, "LoggerPrintStream") => printed(words),
        (Level::Info, _) => held(level, "note", None),
        _ => held(level, name(logger, words), fault),
    }
}

/// `LEVEL|Logger|fault|words`: the parts. Only the words can hold a `|` of their own.
fn head(line: &str) -> Option<(Level, &str, &str, &str)> {
    let mut parts = line.splitn(4, '|');
    let level = match parts.next()? {
        "FATAL" | "ERROR" => Level::Error,
        "WARN" => Level::Warn,
        "INFO" | "DEBUG" | "TRACE" => Level::Info,
        _ => return None,
    };
    Some((level, parts.next()?, parts.next()?, parts.next()?))
}

const fn held(level: Level, kind: &'static str, fault: Option<&'static str>) -> Line {
    Line::Held(Held { level, kind, fault })
}

/// The name for a loud line: its kind's, or at least whose it was.
fn name(logger: &str, words: &str) -> &'static str {
    kinds::kind(logger, words)
        .or_else(|| {
            LOGGERS
                .iter()
                .find(|(known, _)| *known == logger)
                .map(|(_, name)| *name)
        })
        .unwrap_or("another library's")
}

/// What was printed instead of logged: `ViaProxy` puts it into its log with a mark.
fn printed(words: &str) -> Line {
    if let Some(words) = words.strip_prefix("[STDERR]: ") {
        return error_output(words);
    }
    words
        .strip_prefix("[STDOUT]: afkfleet: ")
        .map_or(held(Level::Info, "note", None), |said| {
            PLUGIN.iter().find(|(_, known)| *known == said).map_or(
                held(Level::Warn, "words the plugin doesn't have", None),
                |(level, known)| held(*level, known, None),
            )
        })
}

/// A line on Java's error output. A fault comes as many: its name, then a line for each place it went
/// through, which says nothing new.
fn error_output(words: &str) -> Line {
    let place = words.trim_start();
    if place.starts_with("at ") || place.starts_with("... ") {
        return Line::Nothing;
    }
    let (kind, class) = words
        .strip_prefix("Caused by: ")
        .map_or(("fault that nobody handled", words), |cause| {
            ("cause of a fault that nobody handled", cause)
        });
    held(
        Level::Error,
        kind,
        class.split(':').next().and_then(known_fault),
    )
}

/// A line that no logger wrote.
fn raw(line: &str) -> Line {
    if line.starts_with("Exception in thread \"main\"") {
        return Line::StartFailed;
    }
    let fault = line
        .split([' ', ':'])
        .find_map(|word| word.contains('.').then(|| known_fault(word)).flatten());
    held(Level::Warn, "line of the Java runtime's own", fault)
}

/// The fault of this class, `java.net.ConnectException` or `ConnectException`, if it's on the list.
fn known_fault(class: &str) -> Option<&'static str> {
    let name = class.trim().rsplit(['.', '$']).next()?;
    FAULTS.iter().find(|known| **known == name).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::tests as kinds;

    #[test]
    fn the_plugins_name_is_the_one_its_file_gives() {
        let file = include_str!("../../plugin/viaproxy.yml");

        let name = file.lines().find_map(|line| line.strip_prefix("name: "));

        assert_eq!(PLUGIN_ON, format!("Enabled plugin '{}'", name.unwrap()));
    }

    #[test]
    fn the_steps_of_the_start_are_told_by_viaproxys_own_lines() {
        for (line, read_as) in [
            ("INFO|ViaProxy||Enabled plugin 'afkfleet'", Line::PluginOn),
            (
                "INFO|ViaProxy||Binding proxy server to 0.0.0.0:25568",
                Line::Listens,
            ),
            ("Exception in thread \"main\" ", Line::StartFailed),
        ] {
            assert_eq!(read(line), read_as, "{line}");
        }
    }

    #[test]
    fn another_loggers_line_or_another_plugin_is_no_step_of_the_start() {
        for line in [
            "INFO|ViaBedrock||Enabled plugin 'afkfleet'",
            "INFO|ViaProxy||Enabled plugin 'Marked'",
            "INFO|ViaProxy||Enabled plugin 'afkfleet' ",
            "INFO|LoggerPrintStream||[STDOUT]: Binding proxy server to 0.0.0.0:25568",
            "INFO|ViaProxy||[CONNECT] (/192.0.2.77 | Marked) Binding proxy server to it",
        ] {
            assert_eq!(read(line), held(Level::Info, "note", None), "{line}");
        }
        assert_eq!(
            read("WARN|ViaProxy||Binding proxy server to 0.0.0.0:25568"),
            held(Level::Warn, "ViaProxy's, of an unknown kind", None)
        );
    }

    #[test]
    fn a_loud_line_becomes_its_kinds_name_whatever_stands_in_it() {
        for part in kinds::CHANGING {
            for (logger, name, words) in kinds::lines(part) {
                assert_eq!(
                    read(&format!("WARN|{logger}||{words}")),
                    held(Level::Warn, name, None),
                    "{logger}: {words}"
                );
            }
        }
    }

    #[test]
    fn a_server_that_cant_be_reached_and_a_plugin_that_didnt_load_have_names() {
        for (line, kind, fault) in [
            (
                "ERROR|ViaProxy|java.net.ConnectException|Error while connecting to the backend server",
                "server that couldn't be reached",
                Some("ConnectException"),
            ),
            (
                "ERROR|ViaProxy|java.lang.ClassNotFoundException|Unable to load plugin 'Marked.jar'",
                "plugin that ViaProxy couldn't use",
                Some("ClassNotFoundException"),
            ),
        ] {
            assert_eq!(read(line), held(Level::Error, kind, fault), "{line}");
        }
    }

    #[test]
    fn a_loud_line_of_no_known_kind_says_whose_it_was_and_its_fault() {
        for (line, kind, fault) in [
            (
                "ERROR|ViaProxy|java.net.ConnectException|Error while connecting to 192.0.2.77",
                "ViaProxy's, of an unknown kind",
                Some("ConnectException"),
            ),
            (
                "ERROR|Marked_Player7|io.example.Marked$Player7|Marked|with|bars",
                "another library's",
                None,
            ),
            (
                "FATAL|ViaVersion|io.netty.channel.AbstractChannel$AnnotatedConnectException|x",
                "ViaVersion's, of an unknown kind",
                Some("AnnotatedConnectException"),
            ),
        ] {
            assert_eq!(read(line), held(Level::Error, kind, fault), "{line}");
        }
    }

    #[test]
    fn a_fault_that_nobody_handled_counts_once_and_not_for_each_place() {
        assert_eq!(
            read("INFO|LoggerPrintStream||[STDERR]: java.net.BindException: Address in use"),
            held(
                Level::Error,
                "fault that nobody handled",
                Some("BindException")
            )
        );
        assert_eq!(
            read("INFO|LoggerPrintStream||[STDERR]: Caused by: java.io.IOException: 192.0.2.77"),
            held(
                Level::Error,
                "cause of a fault that nobody handled",
                Some("IOException")
            )
        );
        for line in [
            "INFO|LoggerPrintStream||[STDERR]: \tat Marked.Player7(Marked.java:7)",
            "INFO|LoggerPrintStream||[STDERR]: \t... 7 more",
            "",
            "   ",
        ] {
            assert_eq!(read(line), Line::Nothing, "{line}");
        }
    }

    #[test]
    fn the_plugins_lines_are_told_apart_word_for_word() {
        for (level, said) in PLUGIN {
            assert_eq!(
                read(&format!(
                    "INFO|LoggerPrintStream||[STDOUT]: afkfleet: {said}"
                )),
                held(*level, said, None)
            );
        }
        for said in [
            "a server put a bot off: Marked_Player7, bye",
            "Marked_Player7",
            "",
        ] {
            assert_eq!(
                read(&format!(
                    "INFO|LoggerPrintStream||[STDOUT]: afkfleet: {said}"
                )),
                held(Level::Warn, "words the plugin doesn't have", None),
                "{said}"
            );
        }
    }

    #[test]
    fn a_line_no_logger_wrote_is_the_java_runtimes() {
        for (line, fault) in [
            (
                "java.lang.OutOfMemoryError: Java heap space",
                Some("OutOfMemoryError"),
            ),
            (
                "Terminating due to java.lang.OutOfMemoryError: Java heap space",
                Some("OutOfMemoryError"),
            ),
            ("OpenJDK 64-Bit Server VM warning: Marked_Player7", None),
            ("LOUD|ViaBedrock||Unknown ActorEvent: 5", None),
            ("WARN|ViaBedrock|a part is missing", None),
            // A word of a sentence is no class.
            ("<Marked_Player7> OutOfMemoryError", None),
        ] {
            assert_eq!(
                read(line),
                held(Level::Warn, "line of the Java runtime's own", fault),
                "{line}"
            );
        }
    }
}
