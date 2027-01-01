//! What the user typed.

use std::time::Duration;

pub const USAGE: &str = "\
usage, in spikes/s7-login: cargo run --locked -- --server <host[:port]> [more]
    --server <host[:port]>  the server; its Bedrock port is 19132 if none is given
    --stay <seconds>        how long to stay in the world: 120, from 30 to 900
    --menu </command>       try this menu too, e.g. /sell; never done without this switch
    --stacks <2 or 3>       how many stacks to move there and back: 2
    --keep                  keep the login for one more run (else it's deleted at the end)
    --no-device-label       leave our own name for the device out of the login
  or, by itself:
    --forget                delete a login that was kept, and do nothing else
Read spikes/s7-login/README.md first.";

/// A menu's command and how many stacks to move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial {
    pub command: String,
    pub stacks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    pub host: String,
    pub port: u16,
    pub stay: Duration,
    pub trial: Option<Trial>,
    pub keep: bool,
    /// Whether the login's device is named "afkfleet bot", or as `ViaBedrock` names it.
    pub label: bool,
}

impl Visit {
    /// Which device's name the login has, for the user to read before the yes.
    pub const fn device(&self) -> &'static str {
        if self.label {
            "The login names its device \"afkfleet bot\", which the server can read."
        } else {
            "The login does NOT name its device \"afkfleet bot\" (--no-device-label): it has ViaBedrock's own name, a Windows PC's."
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wish {
    Visit(Visit),
    Forget,
}

/// Bedrock's own port.
const PORT: u16 = 19132;
/// Words behind a menu's command that would make it sell at once.
const AT_ONCE: &[&str] = &[
    "all",
    "hand",
    "inventory",
    "inv",
    "confirm",
    "yes",
    "now",
    "accept",
];

/// The longest stay, in seconds. The rig's is an hour, to see what grows; a real server gets no such visit.
const LONGEST: u64 = 900;
const LONGEST_IN_THE_RIG: u64 = 3600;

pub fn read(args: impl Iterator<Item = String>, rig: bool) -> Result<Wish, String> {
    let longest = if rig { LONGEST_IN_THE_RIG } else { LONGEST };
    let mut args = args.peekable();
    if args.next_if(|arg| arg == "--forget").is_some() {
        return match args.next() {
            None => Ok(Wish::Forget),
            Some(_) => Err("--forget goes by itself".into()),
        };
    }
    let (mut server, mut stay, mut menu, mut stacks) = (None, None, None, None);
    let (mut keep, mut label) = (false, true);
    while let Some(arg) = args.next() {
        if arg == "--keep" {
            keep = true;
            continue;
        }
        if arg == "--no-device-label" {
            label = false;
            continue;
        }
        let slot = match arg.as_str() {
            "--server" => &mut server,
            "--stay" => &mut stay,
            "--menu" => &mut menu,
            "--stacks" => &mut stacks,
            _ => return Err(format!("there is no {arg}")),
        };
        let value = args
            .next_if(|value| !value.starts_with("--"))
            .ok_or(format!("{arg} needs a value"))?;
        if slot.replace(value).is_some() {
            return Err(format!("{arg} is there twice"));
        }
    }
    let (host, port) = address(&server.ok_or("--server is missing")?)?;
    let stay = match stay {
        None => 120,
        Some(stay) => stay
            .parse()
            .ok()
            .filter(|stay| (30..=longest).contains(stay))
            .ok_or("--stay takes 30 to 900 seconds")?,
    };
    let trial = match (menu, stacks) {
        (None, None) => None,
        (None, Some(_)) => return Err("--stacks goes with --menu".into()),
        (Some(menu), stacks) => Some(Trial {
            command: command(&menu)?,
            stacks: match stacks.as_deref() {
                None | Some("2") => 2,
                Some("3") => 3,
                Some(_) => return Err("--stacks takes 2 or 3".into()),
            },
        }),
    };
    Ok(Wish::Visit(Visit {
        host,
        port,
        stay: Duration::from_secs(stay),
        trial,
        keep,
        label,
    }))
}

/// A host name or an IPv4 address, and nothing that could mean more to a shell or a URL.
fn address(server: &str) -> Result<(String, u16), String> {
    const WRONG: &str =
        "--server takes a host name, or a host name and a port: mc.example.com:19132";
    let (host, port) = match server.split_once(':') {
        Some((host, port)) => (
            host,
            port.parse().ok().filter(|port| *port != 0).ok_or(WRONG)?,
        ),
        None => (server, PORT),
    };
    let label = |label: &str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    if host.len() > 253 || !host.split('.').all(label) {
        return Err(WRONG.into());
    }
    Ok((host.to_ascii_lowercase(), port))
}

fn command(menu: &str) -> Result<String, String> {
    let words = menu.strip_prefix('/').unwrap_or_default();
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | ':');
    if words.trim().is_empty()
        || words.starts_with(' ')
        || words.len() > 60
        || !words.chars().all(plain)
    {
        return Err("--menu takes the command that opens the menu, e.g. /sell".into());
    }
    let low = words.to_ascii_lowercase();
    let mut parts = low.split_whitespace();
    let first = parts.next().unwrap_or_default();
    if matches!(first, "sellall" | "sellhand" | "sellinv" | "sellinventory")
        || parts.any(|word| AT_ONCE.contains(&word))
    {
        return Err(
            "--menu must only open a menu: that command looks as if it sells at once".into(),
        );
    }
    Ok(menu.trim_end().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(line: &str) -> Result<Wish, String> {
        typed_in(line, false)
    }

    fn typed_in(line: &str, rig: bool) -> Result<Wish, String> {
        // `_` stands for a space inside one argument.
        read(
            line.split(' ')
                .filter(|word| !word.is_empty())
                .map(|word| word.replace('_', " ")),
            rig,
        )
    }

    fn visit(line: &str) -> Visit {
        match typed(line) {
            Ok(Wish::Visit(visit)) => visit,
            other => panic!("{line}: {other:?}"),
        }
    }

    #[test]
    fn a_server_alone_is_a_stay_of_two_minutes_without_a_menu_and_the_login_is_not_kept() {
        assert_eq!(
            visit("--server mc.example.com"),
            Visit {
                host: "mc.example.com".into(),
                port: 19132,
                stay: Duration::from_secs(120),
                trial: None,
                keep: false,
                label: true
            }
        );
    }

    #[test]
    fn every_switch_is_read() {
        assert_eq!(
            visit(
                "--server mc.example.com:19133 --stay 300 --menu /sell --stacks 3 --keep --no-device-label"
            ),
            Visit {
                host: "mc.example.com".into(),
                port: 19133,
                stay: Duration::from_secs(300),
                trial: Some(Trial {
                    command: "/sell".into(),
                    stacks: 3
                }),
                keep: true,
                label: false
            }
        );
        assert_eq!(
            visit("--server mc.example.com --menu /shop_sell").trial,
            Some(Trial {
                command: "/shop sell".into(),
                stacks: 2
            })
        );
        assert_eq!(typed("--forget"), Ok(Wish::Forget));
    }

    #[test]
    fn only_the_rig_takes_a_stay_of_more_than_a_quarter_of_an_hour() {
        let stay = |seconds: u64, rig| {
            typed_in(&format!("--server mc.example.com --stay {seconds}"), rig).is_ok()
        };
        assert!(stay(900, false) && stay(900, true) && stay(1800, true) && stay(3600, true));
        assert!(!stay(901, false) && !stay(1800, false) && !stay(3601, true) && !stay(29, true));
    }

    #[test]
    fn it_says_which_devices_name_the_login_has() {
        assert_eq!(
            visit("--server mc.example.com").device(),
            "The login names its device \"afkfleet bot\", which the server can read."
        );
        assert_eq!(
            visit("--server mc.example.com --no-device-label").device(),
            "The login does NOT name its device \"afkfleet bot\" (--no-device-label): it has ViaBedrock's own name, a Windows PC's."
        );
    }

    #[test]
    fn what_cannot_be_meant_is_refused() {
        for line in [
            "",
            "mc.example.com",
            "--server",
            "--server --keep",
            "--server mc.example.com:0",
            "--server mc.example.com:99999",
            "--server https://mc.example.com",
            "--server mc.example.com/x",
            "--server mc..example.com",
            "--server -mc.example.com",
            "--server mc.example.com --stay 5",
            "--server mc.example.com --stay 901",
            "--server mc.example.com --stacks 2",
            "--server mc.example.com --menu /sell --stacks 1",
            "--server mc.example.com --menu /sell --stacks 4",
            "--server mc.example.com --menu sell",
            "--server mc.example.com --menu /",
            "--server mc.example.com --server mc.example.com",
            "--server mc.example.com --what",
            "--forget --keep",
            "--forget --no-device-label",
            "--server mc.example.com --no-device-label yes",
            "--forget --server mc.example.com",
        ] {
            assert!(typed(line).is_err(), "{line}");
        }
    }

    #[test]
    fn a_command_that_would_sell_at_once_is_refused() {
        for command in [
            "/sell_all",
            "/sell_hand",
            "/SELL_ALL",
            "/sellall",
            "/sellhand",
            "/shop_sell_confirm",
        ] {
            assert!(
                typed(&format!("--server mc.example.com --menu {command}")).is_err(),
                "{command}"
            );
        }
    }
}
