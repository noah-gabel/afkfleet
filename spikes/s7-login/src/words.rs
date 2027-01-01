//! A kick's words, cleaned: what the server wrote, without the account, the server, any address and
//! anything that looks like a token.

/// What must not be read in what the tool writes.
#[derive(Default)]
pub struct Private {
    /// The account's name, once it's known.
    pub account: Option<String>,
    /// The server's host name, as it was typed.
    pub host: String,
}

/// The most of a kick's words that is kept.
pub const LONGEST: usize = 400;

impl Private {
    /// `words` as a file and a screen may have them.
    pub fn clean(&self, words: &str) -> String {
        let mut text = without_controls(words);
        for name in self.names() {
            text = replaced(&text, &name, "<account>");
        }
        // The whole host first; then its own name, as a server signs its texts with.
        let label = self
            .host
            .trim_end_matches('.')
            .rsplit('.')
            .nth(1)
            .filter(|label| label.len() >= 4);
        for host in [Some(self.host.as_str()), label]
            .into_iter()
            .flatten()
            .filter(|host| host.len() >= 4)
        {
            text = replaced(&text, host, "<server>");
        }
        let mut words: Vec<&str> = Vec::new();
        for word in text.split(' ').filter(|word| !word.is_empty()) {
            words.push(judged(word));
        }
        let clean = words.join(" ");
        match clean.char_indices().nth(LONGEST) {
            Some((end, _)) => format!("{}…", clean[..end].trim_end()),
            None => clean,
        }
    }

    /// The account's name in every way a server may write it: Floodgate puts a sign in front and
    /// `_` for a space, and has 16 characters for both together. The longest first, so that nothing of
    /// it is left.
    fn names(&self) -> Vec<String> {
        let Some(name) = self
            .account
            .as_deref()
            .map(str::trim)
            .filter(|name| name.len() >= 3)
        else {
            return Vec::new();
        };
        let mut names = Vec::new();
        for way in [
            name.to_owned(),
            name.replace(' ', "_"),
            name.replace(' ', ""),
        ] {
            let cut: String = way.chars().take(15).collect();
            for way in [way, cut] {
                names.extend([format!(".{way}"), format!("*{way}"), way]);
            }
        }
        names.sort_by_key(|name| std::cmp::Reverse(name.len()));
        names
    }
}

/// Without colours, and with ` / ` for a line's end, which the plugin writes as `\n`.
fn without_controls(words: &str) -> String {
    let mut out = String::with_capacity(words.len());
    let words = words.replace("\\n", " / ");
    let mut chars = words.chars();
    while let Some(c) = chars.next() {
        match c {
            '§' => drop(chars.next()),
            '\n' => out.push_str(" / "),
            _ if c.is_control() => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// `text` with `with` for each `what`, however it's written.
fn replaced(text: &str, what: &str, with: &str) -> String {
    let (lower, what) = (text.to_ascii_lowercase(), what.to_ascii_lowercase());
    let (mut out, mut from) = (String::with_capacity(text.len()), 0);
    while let Some(at) = lower[from..].find(&what) {
        out.push_str(&text[from..from + at]);
        out.push_str(with);
        from += at + what.len();
    }
    out.push_str(&text[from..]);
    out
}

/// A word as it is, or what stands for it: an address, or a name of somebody or something.
fn judged(word: &str) -> &str {
    let bare = word.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | '(' | ')' | '[' | ']' | ',' | ';' | '!' | '?' | '.' | '#' | ':'
        )
    });
    if bare.starts_with('<') || bare.is_empty() {
        return word;
    }
    if is_address(bare) {
        return "<address>";
    }
    if is_id(bare) { "<id>" } else { word }
}

fn is_address(word: &str) -> bool {
    if word.contains("://") || word.contains('@') {
        return true;
    }
    // 2001:db8::1, but not 12:30 or "from:lobby".
    if word.matches(':').count() >= 2
        && word
            .chars()
            .all(|c| c.is_ascii_hexdigit() || matches!(c, ':' | '.' | '%'))
    {
        return true;
    }
    let host = word.split(['/', ':']).next().unwrap_or_default();
    let parts: Vec<&str> = host.split('.').collect();
    let numbers = parts
        .iter()
        .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()));
    if numbers {
        return parts.len() == 4; // 1.26.70 is a version
    }
    let named =
        |part: &&str| !part.is_empty() && part.chars().all(|c| c.is_alphanumeric() || c == '-');
    let last = parts.last().copied().unwrap_or_default();
    parts.len() >= 2
        && parts.iter().all(named)
        && last.chars().count() >= 2
        && last.chars().all(char::is_alphabetic)
}

/// A long run of what tokens, keys and accounts' numbers are written with. A word of a language has
/// no digits in it, and a number people read is short.
fn is_id(word: &str) -> bool {
    let run = |c: char| {
        c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '+' | '/' | '=' | '.' | '*' | '$' | '!')
    };
    let count = word.chars().count();
    let digits = word.chars().filter(char::is_ascii_digit).count();
    word.chars().all(run) && ((count >= 8 && digits >= 3) || count >= 32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn private() -> Private {
        Private {
            account: Some("Some Player".into()),
            host: "play.mc-example.com".into(),
        }
    }

    #[test]
    fn a_proxys_words_stay_as_they_are() {
        for words in [
            "You were kicked from lobby: You were too slow",
            "Unable to connect you to lobby. Please try again later.",
            "You are already connected to this proxy!",
            "You are logging in too fast, try again later.",
            "You must wait 30 seconds before joining again (1.26.70 is supported).",
            "Du wurdest gekickt: zu langsam",
        ] {
            assert_eq!(private().clean(words), words);
        }
    }

    #[test]
    fn colours_and_line_ends_are_taken_out() {
        assert_eq!(
            private().clean("§c§lKicked\\n§7Bye\r\u{7}\u{1b}[31m now"),
            "Kicked / Bye [31m now"
        );
    }

    /// Floodgate has 16 characters for its sign and the name together.
    #[test]
    fn a_name_that_was_cut_to_sixteen_characters_goes_too() {
        let private = Private {
            account: Some("Long Player 1234".into()),
            host: String::new(),
        };
        for written in [
            ".Long_Player_123",
            "*Long_Player_123",
            "Long Player 123",
            "Long_Player_1234",
        ] {
            assert_eq!(
                private.clean(&format!("Bye {written}, see you")),
                "Bye <account>, see you",
                "{written}"
            );
        }
    }

    #[test]
    fn the_accounts_name_goes_in_every_way_a_server_writes_it() {
        for name in [
            "Some Player",
            "Some_Player",
            ".Some_Player",
            "some player",
            "SomePlayer",
            "*Some_Player",
        ] {
            let clean = private().clean(&format!("Bye {name}, see you"));
            assert!(clean.ends_with("Bye <account>, see you"), "{name}: {clean}");
        }
    }

    #[test]
    fn the_servers_name_and_every_address_go() {
        for (words, clean) in [
            ("Join play.mc-example.com again", "Join <server> again"),
            ("Welcome to MC-Example", "Welcome to <server>"),
            ("See https://shop.other.net/appeal?id=5", "See <address>"),
            ("Ask at discord.gg/abcd", "Ask at <address>"),
            ("From 192.0.2.10:25565", "From <address>"),
            ("From 2001:db8::1", "From <address>"),
            ("Mail me@example.org", "Mail <address>"),
        ] {
            assert_eq!(private().clean(words), clean, "{words}");
        }
    }

    #[test]
    fn numbers_and_codes_that_name_somebody_go() {
        for (words, clean) in [
            ("Ban 123e4567-e89b-12d3-a456-426614174000", "Ban <id>"),
            ("Ban ID #A1B2C3D4E5", "Ban ID <id>"),
            ("xuid 2535400000000001", "xuid <id>"),
            ("token eyJhbGciOiJFUzM4NCJ9.eyJ4IjoxfQ.c2ln", "token <id>"),
            ("t=EwAoA8l6BAAUkj1NuJYtTVha/Mogk+HEiPbQo04AAQ==", "<id>"),
        ] {
            assert_eq!(private().clean(words), clean, "{words}");
        }
    }

    #[test]
    fn a_long_text_is_cut() {
        let clean = private().clean(&"so long ".repeat(200));
        assert!(clean.chars().count() <= LONGEST + 1 && clean.ends_with('…'));
    }

    #[test]
    fn an_unknown_account_and_an_empty_one_change_nothing() {
        let nobody = Private {
            account: Some(" ".into()),
            host: "a.b".into(),
        };
        assert_eq!(
            nobody.clean("Kicked by an operator"),
            "Kicked by an operator"
        );
        assert_eq!(
            Private::default().clean("Kicked by an operator"),
            "Kicked by an operator"
        );
    }
}
