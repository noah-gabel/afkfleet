//! The translator's container: ViaProxy with the plugin (compose.yaml). The tool talks to it by its
//! standard input, with the console commands below and nothing else, and reads its output through
//! [`crate::filter`].

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};

use tokio::{
    io::{AsyncBufReadExt as _, AsyncRead, AsyncWriteExt as _, BufReader},
    process::{Child, ChildStdin, Command},
    sync::mpsc,
    time::timeout,
};

use crate::{args::Visit, filter};

/// Where the bot finds it: compose.yaml publishes the port on this PC alone.
pub const ADDRESS: &str = "127.0.0.1:25582";
const NAME: &str = "afkfleet-s7-login-translator";
/// The rig's own settings (rig/run.sh), so that the tool can be tried without a server and without
/// Microsoft. The tool says so when it's set.
pub const RIG: &str = "S7_LOGIN_RIG";

/// The only lines that ever go in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// ViaProxy's own: a login by Microsoft's device code, for Bedrock.
    AddAccount,
    /// ViaProxy's own: use the first saved account.
    SelectAccount,
    /// The plugin's: ask the server's status, as a client's server list does.
    Look,
    /// The plugin's: its question, now.
    Ask,
    /// The plugin's: try the first of its two questions once more.
    Again,
    /// The plugin's: count the server's commands and name a proxy's.
    Commands,
}

impl Order {
    const fn line(self) -> &'static str {
        match self {
            Self::AddAccount => "account add bedrock\n",
            Self::SelectAccount => "account select 0\n",
            Self::Look => "s7 look\n",
            Self::Ask => "s7 ask\n",
            Self::Again => "s7 again\n",
            Self::Commands => "s7 commands\n",
        }
    }
}

pub struct Translator {
    child: Child,
    input: Option<ChildStdin>,
}

fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// `docker compose` with this folder's file. It starts in a group of its own: Ctrl-C is the tool's to
/// handle, which ends the container itself.
fn compose(visit: Option<&Visit>, account: &Path, keep: bool) -> Command {
    let mut command = Command::new("docker");
    command
        .arg("compose")
        .arg("--project-directory")
        .arg(here())
        .arg("-f")
        .arg(here().join("compose.yaml"));
    if let Some(rig) = std::env::var_os(RIG) {
        command.arg("-f").arg(PathBuf::from(rig));
    }
    command
        .env("S7_ACCOUNT", account)
        .env("S7_KEEP", if keep { "1" } else { "0" })
        .env(
            "S7_LABEL",
            if visit.is_none_or(|visit| visit.label) {
                "1"
            } else {
                "0"
            },
        )
        .env(
            "S7_HOST",
            visit.map_or("unset", |visit| visit.host.as_str()),
        )
        .env("S7_PORT", visit.map_or(0, |visit| visit.port).to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(false);
    #[cfg(windows)]
    command.creation_flags(0x0000_0200); // CREATE_NEW_PROCESS_GROUP
    command
}

/// A new one for each run. The plugin puts it into every line it writes, and the filter takes a line for
/// the plugin's only with it.
fn word() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Builds the image. No login exists by then, so what the build says goes into a file as it is.
pub async fn build(visit: &Visit, account: &Path, out: &Path) -> Result<(), &'static str> {
    let log = std::fs::File::create(out.join("build.log"))
        .map_err(|_| "the build's log can't be written")?;
    let errors = log
        .try_clone()
        .map_err(|_| "the build's log can't be written")?;
    let status = compose(Some(visit), account, false)
        .args(["build", "translator"])
        .stdout(log)
        .stderr(errors)
        .status();
    match timeout(Duration::from_secs(20 * 60), status).await {
        Ok(Ok(status)) if status.success() => Ok(()),
        Ok(Ok(_)) => Err(
            "the translator's image can't be built: target/s7-login/build.log says why (does Docker run?)",
        ),
        Ok(Err(_)) => Err("`docker` can't be started: is Docker Desktop installed and running?"),
        Err(_) => Err("the translator's image wasn't built within 20 minutes"),
    }
}

impl Translator {
    /// Starts it. What it says comes out of the channel, already read by the filter.
    pub fn start(
        visit: &Visit,
        account: &Path,
    ) -> Result<(Self, mpsc::Receiver<filter::Line>), &'static str> {
        let word: Arc<str> = word().ok_or("Windows gives no random number")?.into();
        let mut child = compose(Some(visit), account, visit.keep)
            .env("S7_WORD", &*word)
            .args([
                "run",
                "--rm",
                "-T",
                "--service-ports",
                "--name",
                NAME,
                "translator",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|_| "the translator can't be started")?;
        let (lines, read) = mpsc::channel(1024);
        let (out, errors) = (child.stdout.take(), child.stderr.take());
        tokio::spawn(pass(out, lines.clone(), Arc::clone(&word)));
        tokio::spawn(pass(errors, lines, word));
        let input = child.stdin.take();
        Ok((Self { child, input }, read))
    }

    pub async fn order(&mut self, order: Order) -> Result<(), &'static str> {
        const GONE: &str = "the translator is gone";
        let input = self.input.as_mut().ok_or(GONE)?;
        input
            .write_all(order.line().as_bytes())
            .await
            .map_err(|_| GONE)?;
        input.flush().await.map_err(|_| GONE)
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Ends it: closing its input is enough (translator/run.sh), and if it isn't, Docker removes it.
    pub async fn stop(mut self) {
        drop(self.input.take());
        if timeout(Duration::from_secs(15), self.child.wait())
            .await
            .is_err()
        {
            remove().await;
            let _ = self.child.kill().await;
        }
    }
}

/// Whatever a start, a crash or a cut-off left of the container and its network.
pub async fn remove() {
    let _ = timeout(Duration::from_secs(30), docker(&["rm", "--force", NAME])).await;
}

/// The project's network, which `docker compose run` made. It holds nothing.
pub async fn tidy(account: &Path) {
    let _ = timeout(
        Duration::from_secs(30),
        compose(None, account, false)
            .args(["down", "--remove-orphans"])
            .status(),
    )
    .await;
}

async fn docker(args: &[&str]) {
    let mut command = Command::new("docker");
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(0x0000_0200);
    let _ = command.status().await;
}

/// The one place where the translator's own output is read. A line that isn't UTF-8 is held back like
/// any other the filter doesn't know, and one of more than 64 KiB is cut.
async fn pass(
    from: Option<impl AsyncRead + Unpin>,
    to: mpsc::Sender<filter::Line>,
    word: Arc<str>,
) {
    let Some(from) = from else { return };
    let mut from = BufReader::with_capacity(64 * 1024, from);
    loop {
        let mut line = Vec::new();
        loop {
            let Ok(part) = from.fill_buf().await else {
                return;
            };
            if part.is_empty() {
                break;
            }
            let end = part.iter().position(|byte| *byte == b'\n');
            let taken = end.map_or(part.len(), |end| end + 1);
            if line.len() < 64 * 1024 {
                line.extend_from_slice(part.get(..taken).unwrap_or_default());
            }
            from.consume(taken);
            if end.is_some() {
                break;
            }
        }
        if line.is_empty()
            || to
                .send(filter::read(&String::from_utf8_lossy(&line), &word))
                .await
                .is_err()
        {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn label(visit: Option<&Visit>) -> Option<String> {
        compose(visit, Path::new("account"), false)
            .as_std()
            .get_envs()
            .find(|(name, _)| *name == "S7_LABEL")
            .and_then(|(_, value)| value?.to_str().map(str::to_owned))
    }

    #[test]
    fn the_translator_leaves_the_devices_name_out_only_where_the_switch_was_given() {
        let mut visit = Visit {
            host: "mc.example.com".into(),
            port: 19132,
            stay: Duration::from_secs(120),
            trial: None,
            keep: false,
            label: true,
        };
        assert_eq!(label(Some(&visit)).as_deref(), Some("1"));
        assert_eq!(label(None).as_deref(), Some("1"));
        visit.label = false;
        assert_eq!(label(Some(&visit)).as_deref(), Some("0"));
    }
}
