//! What holds a host port `setup.sh` found taken (P17.21). On CI's path
//! (`Setup::Script`), when `setup.sh` says port 80 or 443 is taken, the
//! test's failure carries what tells a runner's program from a Docker
//! leftover. It's gathered at once, before anything is torn down: a holder
//! may be gone a second later.
//!
//! - **The sockets on the port with their processes** (`ss`), first.
//! - **Docker's own view:** the `docker-proxy` processes with their start
//!   times and arguments, and every container's name, image, ports and
//!   status, never its command.
//! - **Docker's own answer:** `setup.sh`'s probe again, with its exit status
//!   and stderr, which names the address and so its family.
//! - **The daemon's log** of the last 10 minutes, its last lines.
//!
//! Every command is bounded. One that can't start or fails says so in its
//! own section, and hides neither the others nor `setup.sh`'s failure.
//! Nothing else of the host is printed: no environment, no file, and no
//! command line but `docker-proxy`'s and the ones `ss` shows for the port.
//!
//! [`of_taken`] runs the commands, on CI's runners alone (Linux, `sudo -n`);
//! what reads and writes text is kept apart from it and tested on every
//! machine.

use core::fmt::Write as _;
use core::time::Duration;

use fleet_testkit::docker::{Finished, finish};

use super::stack::SERVER_IMAGE;

/// `setup.sh`'s two sentences for a taken port, after `port <N> `, word for
/// word from its `port_free`: Docker's allocator's answer, then the kernel's.
const TAKEN: [&str; 2] = [
    "is taken by another container",
    "is taken by a program on the host",
];

/// How long each command may take.
const BOUND: Duration = Duration::from_secs(30);

/// How many of the daemon log's last lines the report shows.
const JOURNAL_LINES: usize = 200;

/// `docker ps -a`'s columns: names, images, ports and status, never the
/// command a container runs.
const CONTAINERS: &str = r"table {{.Names}}\t{{.Image}}\t{{.Ports}}\t{{.Status}}";

/// The ports `output` (`setup.sh`'s) names as taken, each once, in the order
/// it names them: a whole line `port <N> <one of TAKEN>`.
pub(crate) fn taken_ports(output: &str) -> Vec<u16> {
    output
        .lines()
        .filter_map(|line| {
            let (number, sentence) = line.trim().strip_prefix("port ")?.split_once(' ')?;
            if TAKEN.contains(&sentence) {
                number.parse::<u16>().ok()
            } else {
                None
            }
        })
        .fold(Vec::new(), |mut ports, port| {
            if !ports.contains(&port) {
                ports.push(port);
            }
            ports
        })
}

/// What of a command's output the report shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Show {
    /// Its stderr: Docker's answer to the probe.
    Stderr,
    /// Its whole stdout.
    Stdout,
    /// `ps`'s header and its lines whose program is `docker-proxy`.
    DockerProxy,
    /// Its stdout's last lines.
    Last(usize),
}

/// One command of the report and what of its output it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ask {
    pub(crate) argv: Vec<String>,
    pub(crate) show: Show,
}

impl Ask {
    fn new(argv: &[&str], show: Show) -> Self {
        Self {
            argv: argv.iter().map(|arg| (*arg).to_owned()).collect(),
            show,
        }
    }
}

/// How a command ended, or why it gave no answer.
pub(crate) type Answer = Result<Finished, String>;

/// The commands for `ports` on a stack of `image`, in the order they run:
/// what may be gone soonest first, and the probe after `ps`, so its own
/// `docker-proxy` is never taken for the holder.
pub(crate) fn asks(ports: &[u16], image: &str) -> Vec<Ask> {
    let sockets = ports.iter().map(|port| {
        Ask::new(
            &["sudo", "-n", "ss", "-Htanp", &format!("sport = :{port}")],
            Show::Stdout,
        )
    });
    let probes = ports.iter().map(|port| {
        Ask::new(
            &[
                "docker",
                "run",
                "--rm",
                "-p",
                &format!("{port}:8080"),
                image,
                "--version",
            ],
            Show::Stderr,
        )
    });
    sockets
        .chain([
            // `-ww`: the whole of each line, however wide.
            Ask::new(
                &["ps", "-ww", "-eo", "pid,ppid,lstart,args"],
                Show::DockerProxy,
            ),
            Ask::new(
                &["docker", "ps", "-a", "--format", CONTAINERS],
                Show::Stdout,
            ),
        ])
        .chain(probes)
        .chain([Ask::new(
            &[
                "sudo",
                "-n",
                "journalctl",
                "-u",
                "docker",
                "--since",
                "-10min",
                "--no-pager",
            ],
            Show::Last(JOURNAL_LINES),
        )])
        .collect()
}

/// The report of `answered`, each command in its order: the command, how it
/// ended, then what of its output [`Show`] says, and its stderr too when it
/// failed.
pub(crate) fn report(answered: &[(Ask, Answer)]) -> String {
    let mut text = String::from(
        "What holds the port setup.sh named as taken, gathered at once after it (P17.21):\n",
    );
    for (ask, answer) in answered {
        let _ = writeln!(text, "\n$ {}{}", shown(&ask.argv), note(ask.show));
        let finished = match answer {
            Ok(finished) => finished,
            Err(why) => {
                let _ = writeln!(text, "didn't run: {why}");
                continue;
            }
        };
        let _ = match finished.code {
            Some(code) => writeln!(text, "exit {code}"),
            None => writeln!(text, "no exit code: a signal ended it"),
        };
        if ask.show != Show::Stderr {
            push_lines(&mut text, &selected(ask.show, &finished.stdout));
        }
        if ask.show == Show::DockerProxy {
            let _ = match others_naming_docker_proxy(&finished.stdout) {
                0 => Ok(()),
                1 => writeln!(
                    text,
                    "(1 other line names docker-proxy, not as its program: not shown)"
                ),
                others => writeln!(
                    text,
                    "({others} other lines name docker-proxy, not as their program: not shown)"
                ),
            };
        }
        if ask.show == Show::Stderr || !finished.success {
            text.push_str("stderr:\n");
            push_lines(&mut text, &finished.stderr.lines().collect::<Vec<_>>());
        }
    }
    text
}

/// What the `$` line says of the output beside the command.
fn note(show: Show) -> String {
    match show {
        Show::Stderr | Show::Stdout => String::new(),
        Show::DockerProxy => "  # docker-proxy's lines alone".to_owned(),
        Show::Last(lines) => format!("  # its last {lines} lines"),
    }
}

/// `argv` as a shell line, an argument with anything but letters, digits
/// and `-_.,:=/@%+` in single quotes.
fn shown(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| {
            let plain = !arg.is_empty()
                && arg
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.,:=/@%+".contains(c));
            if plain {
                arg.clone()
            } else {
                format!("'{arg}'")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines of `stdout` that `show` shows.
fn selected(show: Show, stdout: &str) -> Vec<&str> {
    let lines: Vec<&str> = stdout.lines().collect();
    match show {
        Show::Stderr => Vec::new(),
        Show::Stdout => lines,
        Show::Last(count) => {
            let skip = lines.len().saturating_sub(count);
            lines.into_iter().skip(skip).collect()
        }
        Show::DockerProxy => {
            let header = lines
                .iter()
                .copied()
                .filter(|line| line.split_whitespace().next() == Some("PID"));
            let proxies: Vec<&str> = lines
                .iter()
                .copied()
                .filter(|line| is_docker_proxy(line))
                .collect();
            if proxies.is_empty() {
                header.chain(["(no docker-proxy is running)"]).collect()
            } else {
                header.chain(proxies).collect()
            }
        }
    }
}

/// Whether `line` of `ps -eo pid,ppid,lstart,args` is a process whose
/// program is `docker-proxy`: its eighth field, after the pid, the ppid and
/// lstart's five (`Sun Dec 21 11:18:28 2026`). Another process's command
/// line that names it is never shown.
fn is_docker_proxy(line: &str) -> bool {
    line.split_whitespace()
        .nth(7)
        .and_then(|program| program.rsplit('/').next())
        == Some("docker-proxy")
}

/// How many lines of `ps`'s `stdout` name `docker-proxy` without being one.
fn others_naming_docker_proxy(stdout: &str) -> usize {
    stdout
        .lines()
        .filter(|line| line.contains("docker-proxy") && !is_docker_proxy(line))
        .count()
}

/// `lines` into `text`, one a line, or `(nothing)`.
fn push_lines(text: &mut String, lines: &[&str]) {
    if lines.is_empty() {
        text.push_str("(nothing)\n");
    }
    for line in lines {
        let _ = writeln!(text, "{line}");
    }
}

/// Runs each of `asks` in turn, each within [`BOUND`].
fn run(asks: Vec<Ask>) -> Vec<(Ask, Answer)> {
    asks.into_iter()
        .map(|ask| {
            let answer = match ask.argv.split_first() {
                Some((program, args)) => {
                    let mut command = std::process::Command::new(program);
                    command.args(args);
                    finish(command, None, BOUND).map_err(|error| error.to_string())
                }
                None => Err("no command".to_owned()),
            };
            (ask, answer)
        })
        .collect()
}

/// When `output` (`setup.sh`'s) names a port as taken, the report of what
/// holds it, gathered now; `None` when it names none.
pub(crate) fn of_taken(output: &str) -> Option<String> {
    let ports = taken_ports(output);
    (!ports.is_empty()).then(|| report(&run(asks(&ports, SERVER_IMAGE))))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::stack::repo;
    use super::*;

    /// `port_free`'s body in `deploy/setup.sh`, up to its closing brace.
    fn port_free() -> String {
        let text = fs::read_to_string(repo().join("deploy/setup.sh")).unwrap();
        let start = text.find("\nport_free() {\n").unwrap();
        text[start..]
            .lines()
            .skip(1)
            .take_while(|line| *line != "}")
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// The sentence `port_free` says, after `port $1 `, when Docker's answer
    /// holds `answer`.
    fn sentence_for(answer: &str) -> String {
        let arm = format!("*\"{answer}\"*) say \"port $1 ");
        let body = port_free();
        let line = body
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with(&arm))
            .unwrap_or_else(|| panic!("no arm for {answer:?} in:\n{body}"));
        let rest = &line[arm.len()..];
        rest[..rest.find('"').unwrap()].to_owned()
    }

    /// A command that exited with `code`, having printed the texts given.
    fn ran(code: i32, stdout: &str, stderr: &str) -> Finished {
        Finished {
            success: code == 0,
            code: Some(code),
            stdout: stdout.to_owned(),
            stderr: stderr.to_owned(),
        }
    }

    fn ask(argv: &[&str], show: Show) -> Ask {
        Ask::new(argv, show)
    }

    /// `slow_smoke_with_caddy`'s `setup.sh init` on CI (2026-12-20 and
    /// 2026-12-21), word for word: stdout, then stderr.
    const REFUSED: &str = "ok: Docker 28.0.4 and Compose 2.38.2
ok: .env: the caddy proxy path and compose.override.yaml
ok: the release's files are readable by the containers
ok: the images are here
port 443 is taken by a program on the host
ports 80 and 443 aren't both free: run afkfleet behind your existing proxy
free here isn't reachable from outside: open 80 and 443 in your provider's firewall and the host's

afkfleet setup: COMPOSE_FILE picks the Caddy path, but 80 and 443 aren't both free
";

    /// Docker 28's answer when the kernel refuses the bind, in the shape
    /// moby's `bindTCPOrUDP` gives it.
    const ADDRESS_IN_USE: &str = "docker: Error response from daemon: failed to set up container networking: driver failed programming external connectivity on endpoint quirky_name (0123abcd): failed to bind host port for 0.0.0.0:443:192.0.2.10:8080/tcp: address already in use";

    #[test]
    fn finds_the_port_in_each_of_setup_shs_two_taken_sentences() {
        let sentences = [
            sentence_for("already allocated"),
            sentence_for("address already in use"),
        ];

        for sentence in &sentences {
            assert_eq!(
                taken_ports(&format!("port 443 {sentence}\n")),
                [443],
                "{sentence:?}"
            );
        }
        assert_eq!(sentences, TAKEN);
    }

    #[test]
    fn finds_the_port_ci_refused_in_setup_shs_whole_output() {
        assert_eq!(taken_ports(REFUSED), [443]);
    }

    #[test]
    fn finds_every_taken_port_once_in_the_order_named() {
        let output = format!(
            "port 80 {}\nport 443 {}\nport 80 {}\n",
            TAKEN[0], TAKEN[1], TAKEN[1]
        );

        assert_eq!(taken_ports(&output), [80, 443]);
    }

    #[test]
    fn finds_no_port_when_setup_sh_found_both_free_or_couldnt_check_one() {
        let output = "ports 80 and 443 are free here: the Caddy path fits
port 80 couldn't be checked: docker: port is already allocated
port 443 needs a Docker that may bind ports below 1024
the port 443 is taken by a program on the host, it says
";

        assert_eq!(taken_ports(output), Vec::<u16>::new());
    }

    #[test]
    fn the_probe_is_setup_shs_own_for_each_port() {
        let body = port_free();
        let line = body
            .lines()
            .find(|line| line.contains("docker run"))
            .unwrap();
        let probe = &line[line.find("$(").unwrap() + 2..line.find(" 2>&1)").unwrap()];
        let argv = |port: &str| -> Vec<String> {
            probe
                .split_whitespace()
                .map(|word| {
                    word.trim_matches('"')
                        .replace("$1", port)
                        .replace("$SERVER_IMAGE", SERVER_IMAGE)
                })
                .collect()
        };

        let probes: Vec<Vec<String>> = asks(&[80, 443], SERVER_IMAGE)
            .into_iter()
            .filter(|ask| ask.show == Show::Stderr)
            .map(|ask| ask.argv)
            .collect();

        assert_eq!(probes, [argv("80"), argv("443")]);
    }

    #[test]
    fn asks_each_ports_sockets_and_probe_and_docker_and_its_log_once() {
        let asks = asks(&[80, 443], "afkfleet-server:dev");

        assert_eq!(
            asks,
            [
                ask(&["sudo", "-n", "ss", "-Htanp", "sport = :80"], Show::Stdout),
                ask(
                    &["sudo", "-n", "ss", "-Htanp", "sport = :443"],
                    Show::Stdout
                ),
                ask(
                    &["ps", "-ww", "-eo", "pid,ppid,lstart,args"],
                    Show::DockerProxy
                ),
                ask(
                    &[
                        "docker",
                        "ps",
                        "-a",
                        "--format",
                        r"table {{.Names}}\t{{.Image}}\t{{.Ports}}\t{{.Status}}",
                    ],
                    Show::Stdout
                ),
                ask(
                    &[
                        "docker",
                        "run",
                        "--rm",
                        "-p",
                        "80:8080",
                        "afkfleet-server:dev",
                        "--version"
                    ],
                    Show::Stderr
                ),
                ask(
                    &[
                        "docker",
                        "run",
                        "--rm",
                        "-p",
                        "443:8080",
                        "afkfleet-server:dev",
                        "--version"
                    ],
                    Show::Stderr
                ),
                ask(
                    &[
                        "sudo",
                        "-n",
                        "journalctl",
                        "-u",
                        "docker",
                        "--since",
                        "-10min",
                        "--no-pager"
                    ],
                    Show::Last(JOURNAL_LINES)
                ),
            ]
        );
    }

    #[test]
    fn the_report_shows_each_command_with_its_exit_and_what_it_printed() {
        let socket = "LISTEN 0 4096 0.0.0.0:443 0.0.0.0:* users:((\"holder\",pid=4321,fd=3))";
        let answered = [
            (
                ask(
                    &["sudo", "-n", "ss", "-Htanp", "sport = :443"],
                    Show::Stdout,
                ),
                Ok(ran(0, &format!("{socket}\n"), "")),
            ),
            (
                ask(
                    &[
                        "docker",
                        "run",
                        "--rm",
                        "-p",
                        "443:8080",
                        "afkfleet-server:dev",
                        "--version",
                    ],
                    Show::Stderr,
                ),
                Ok(ran(125, "", &format!("{ADDRESS_IN_USE}\n"))),
            ),
        ];

        let report = report(&answered);

        let ss = report.find("\n$ sudo -n ss -Htanp 'sport = :443'\nexit 0\n");
        let probe = report
            .find("\n$ docker run --rm -p 443:8080 afkfleet-server:dev --version\nexit 125\n");
        assert!(ss.is_some() && probe.is_some(), "{report}");
        assert!(ss < probe, "{report}");
        assert!(report.contains(&format!("\n{socket}\n")), "{report}");
        assert!(
            report.contains(&format!("\n{ADDRESS_IN_USE}\n")),
            "{report}"
        );
    }

    #[test]
    fn a_command_that_couldnt_start_or_failed_says_so_and_hides_no_other() {
        let answered = [
            (
                ask(
                    &["sudo", "-n", "ss", "-Htanp", "sport = :443"],
                    Show::Stdout,
                ),
                Err("\"sudo\" \"-n\" \"ss\" couldn't start: No such file or directory".to_owned()),
            ),
            (
                ask(&["docker", "ps", "-a"], Show::Stdout),
                Ok(ran(0, "", "")),
            ),
            (
                ask(
                    &["sudo", "-n", "journalctl", "-u", "docker"],
                    Show::Last(JOURNAL_LINES),
                ),
                Ok(ran(1, "", "sudo: a password is required\n")),
            ),
            (
                ask(&["docker", "run", "--rm"], Show::Stderr),
                Ok(Finished {
                    success: false,
                    code: None,
                    stdout: String::new(),
                    stderr: String::new(),
                }),
            ),
        ];

        let report = report(&answered);

        let sections: Vec<&str> = report.split("\n$ ").skip(1).collect();
        assert_eq!(sections.len(), 4, "{report}");
        assert!(
            sections[0].contains("didn't run: \"sudo\" \"-n\" \"ss\" couldn't start"),
            "{report}"
        );
        assert!(sections[1].contains("exit 0\n(nothing)"), "{report}");
        assert!(
            sections[2].contains("exit 1\n")
                && sections[2].contains("\nsudo: a password is required"),
            "{report}"
        );
        assert!(sections[3].contains("no exit code"), "{report}");
    }

    #[test]
    fn only_docker_proxys_own_lines_of_ps_are_shown() {
        let header = "    PID    PPID                  STARTED COMMAND";
        let proxy = "   9001    4242 Sun Dec  7 11:18:28 2026 /usr/bin/docker-proxy -proto tcp -host-ip 0.0.0.0 -host-port 443 -container-ip 192.0.2.10 -container-port 8080 -use-listen-fd";
        let ps = format!(
            "{header}
      1       0 Sun Dec 21 11:10:01 2026 /sbin/init
   4242       1 Sun Dec 21 11:10:05 2026 /usr/bin/dockerd -H fd://
{proxy}
   9002       1 Sun Dec 21 11:18:29 2026 sh -c echo docker-proxy secret-word
"
        );
        let answered = [(
            ask(
                &["ps", "-ww", "-eo", "pid,ppid,lstart,args"],
                Show::DockerProxy,
            ),
            Ok(ran(0, &ps, "")),
        )];

        let report = report(&answered);

        assert!(
            report.contains(&format!("\n{header}\n{proxy}\n")),
            "{report}"
        );
        for hidden in ["/sbin/init", "dockerd", "secret-word"] {
            assert!(!report.contains(hidden), "{hidden}: {report}");
        }
        assert!(
            report.contains("1 other line names docker-proxy"),
            "{report}"
        );
    }

    #[test]
    fn the_daemons_log_is_cut_to_its_last_lines() {
        let log = "line 1\nline 2\nline 3\nline 4\nline 5\n";
        let answered = [(
            ask(&["sudo", "-n", "journalctl"], Show::Last(3)),
            Ok(ran(0, log, "")),
        )];

        let report = report(&answered);

        assert!(report.contains("\nline 3\nline 4\nline 5\n"), "{report}");
        assert!(!report.contains("line 2"), "{report}");
    }
}
