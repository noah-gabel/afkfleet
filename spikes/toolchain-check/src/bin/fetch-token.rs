//! `fetch-token`: the token step of the user's real-account check (`just test-real-account`,
//! `docs/development.md`). **The user runs it; the AI never does.**
//!
//! It signs a Microsoft account in by the device code flow of the pinned azalea's
//! azalea-auth, with azalea-auth's default client ID and no cache file, and writes the
//! account's name, UUID and Minecraft token as `name=`, `uuid=` and `token=` lines to
//! `secrets/p1.8-account.txt` at the repository's root, the file the check reads, or to the
//! file it's given. It's built here, from the pinned azalea and this crate's lockfile, which
//! `scripts/azalea-pin.mjs` and `just deny` read (ADR-0055); the archived spike's own
//! `fetch-token` built azalea 0.16.0 from a lockfile no check read.
//!
//! It prints the address to open, the code and that the file was written: never the name,
//! the UUID or the token, and of a failure only its step and kind, never an error's text,
//! which can carry a service's answer. It installs no logger, so azalea-auth's own `trace!`
//! lines, which hold Microsoft's answers, go nowhere.
//!
//! From the repository's root:
//! `cargo run --locked --manifest-path spikes/toolchain-check/Cargo.toml --bin fetch-token`,
//! with `-- <file>` after it to write another file.

use std::{
    ffi::OsString,
    fmt, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
    time::Duration,
};

use azalea::auth::{self, AuthError, GetMicrosoftAuthTokenError, GetProfileError};

/// How long one request to Microsoft's, Xbox Live's or Minecraft's services may take. The
/// wait for the sign-in itself ends when the code expires, which Microsoft sets.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The usage line, for an argument it doesn't take.
const USAGE: &str = "usage: fetch-token [file]\n\
    Writes the real-account check's file: secrets/p1.8-account.txt at the repository's root,\n\
    or `file`, relative to the folder it runs in.";

/// The file to write: the one argument, relative to the folder it runs in, else the file the
/// real-account check reads, `secrets/p1.8-account.txt` at the repository's root (two folders
/// above this crate's, as it's two above fleet-mc's). `None` for anything else: a second
/// argument, or one that starts with `-`.
#[must_use]
fn target(args: &[OsString]) -> Option<PathBuf> {
    match args {
        [] => Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map(|root| root.join("secrets").join("p1.8-account.txt")),
        [path] if !path.to_string_lossy().starts_with('-') => Some(PathBuf::from(path)),
        _ => None,
    }
}

/// The account file's text: `name=`, `uuid=` and `token=` lines, in the order the
/// real-account check reads them.
#[must_use]
fn account_file(name: &str, uuid: &impl fmt::Display, token: &str) -> String {
    format!("name={name}\nuuid={uuid}\ntoken={token}\n")
}

/// Writes `text` to `path`, creating its folder first; a file already there is replaced.
fn write_account(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, text)
}

/// The step of the sign-in that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Asking Microsoft for a code.
    Code,
    /// Waiting for the sign-in with that code.
    SignIn,
    /// Trading Microsoft's token for Xbox Live's and then Minecraft's.
    Minecraft,
    /// Reading the account's profile: its name and UUID.
    Profile,
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Code => "asking Microsoft for a code",
            Self::SignIn => "waiting for the sign-in",
            Self::Minecraft => "getting Minecraft's token through Xbox Live",
            Self::Profile => "reading the account's Minecraft profile",
        })
    }
}

/// Why `fetch-token` failed: what failed and its kind. No variant holds an error's text, a
/// service's answer or anything of the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Failure {
    /// The runtime or the HTTP client couldn't be built.
    Setup(&'static str),
    /// A step of the sign-in failed, of this kind.
    SignIn(Step, &'static str),
    /// The account file couldn't be written.
    Write(io::ErrorKind),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setup(what) => write!(f, "couldn't build {what}"),
            Self::SignIn(step, kind) => write!(f, "the sign-in failed while {step}: {kind}"),
            Self::Write(kind) => write!(f, "couldn't write the account file ({kind})"),
        }
    }
}

/// The kind of a failed Microsoft step, without its text.
fn microsoft_kind(error: &GetMicrosoftAuthTokenError) -> &'static str {
    match error {
        GetMicrosoftAuthTokenError::Http(_) => "an HTTP error",
        GetMicrosoftAuthTokenError::Json(_) => "an answer it couldn't read",
        GetMicrosoftAuthTokenError::Timeout => "the code expired before the sign-in",
    }
}

/// The kind of a failed trade for Minecraft's token, without its text.
fn minecraft_kind(error: &AuthError) -> &'static str {
    match error {
        AuthError::GetXboxLiveAuth(_) => "Xbox Live's sign-in failed",
        AuthError::GetXboxLiveAuthToken(_) => "Xbox Live's token for Minecraft failed",
        AuthError::GetMinecraftAuthToken(_) => "Minecraft's sign-in through Xbox Live failed",
        AuthError::DoesNotOwnGame => "the account doesn't own the game",
        AuthError::GetMicrosoftAuthToken(_)
        | AuthError::RefreshMicrosoftAuthToken(_)
        | AuthError::GetMinecraftProfile(_)
        | AuthError::CheckOwnership(_) => "an error of another step",
    }
}

/// The kind of a failed profile read, without its text.
fn profile_kind(error: &GetProfileError) -> &'static str {
    match error {
        GetProfileError::Http(_) => "an HTTP error",
        GetProfileError::Json(_) => {
            "an answer it couldn't read (an account without a Minecraft profile answers so)"
        }
    }
}

/// The device code flow, as the archived spike ran it: the account file's text.
async fn sign_in() -> Result<String, Failure> {
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|_| Failure::Setup("the HTTP client"))?;
    let code = auth::get_ms_link_code(&client, None, None)
        .await
        .map_err(|error| Failure::SignIn(Step::Code, microsoft_kind(&error)))?;
    println!(
        "Open {} and enter the code {} (it expires in {} s).",
        code.verification_uri, code.user_code, code.expires_in
    );
    let microsoft = auth::get_ms_auth_token(&client, code, None)
        .await
        .map_err(|error| Failure::SignIn(Step::SignIn, microsoft_kind(&error)))?;
    let minecraft = auth::get_minecraft_token(&client, &microsoft.data.access_token)
        .await
        .map_err(|error| Failure::SignIn(Step::Minecraft, minecraft_kind(&error)))?;
    let profile = auth::get_profile(&client, &minecraft.minecraft_access_token)
        .await
        .map_err(|error| Failure::SignIn(Step::Profile, profile_kind(&error)))?;
    Ok(account_file(
        &profile.name,
        &profile.id,
        &minecraft.minecraft_access_token,
    ))
}

/// Signs in and writes the account file to `path`.
fn fetch(path: &Path) -> Result<(), Failure> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| Failure::Setup("the async runtime"))?;
    let text = runtime.block_on(sign_in())?;
    write_account(path, &text).map_err(|error| Failure::Write(error.kind()))
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some(path) = target(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match fetch(&path) {
        Ok(()) => {
            println!(
                "Wrote {}: the account's name, UUID and token, none of them shown here. Delete it once the check is done.",
                path.display()
            );
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("fetch-token: {failure}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, process};

    use super::*;

    /// A placeholder account's lines, never a real one's.
    const NAME: &str = "AfkBot1";
    const UUID: &str = "00000000-0000-4000-8000-000000000001";
    const TOKEN: &str = "not-a-real-token";

    #[test]
    fn the_file_holds_the_name_the_uuid_and_the_token_in_the_order_the_check_reads() {
        assert_eq!(
            account_file(NAME, &UUID, TOKEN),
            "name=AfkBot1\nuuid=00000000-0000-4000-8000-000000000001\ntoken=not-a-real-token\n"
        );
    }

    #[test]
    fn without_an_argument_it_writes_the_file_the_real_account_check_reads() {
        let file = target(&[]).expect("a default file");
        assert_eq!(
            file.file_name().and_then(|name| name.to_str()),
            Some("p1.8-account.txt")
        );
        let secrets = file.parent().expect("a folder");
        assert_eq!(
            secrets.file_name().and_then(|name| name.to_str()),
            Some("secrets")
        );
        // The repository's root, where fleet-mc's check finds the file two folders above its
        // own crate (`crates/fleet-mc/../../secrets/p1.8-account.txt`).
        let root = secrets.parent().expect("the repository's root");
        let check =
            fs::read_to_string(root.join("crates/fleet-mc/tests/minecraft/real_account.rs"))
                .expect("the real-account check's source");
        assert!(check.contains(r#""/../../secrets/p1.8-account.txt""#));
        assert!(root.join("spikes/toolchain-check/Cargo.toml").is_file());
    }

    #[test]
    fn an_argument_names_the_file_relative_to_the_folder_it_runs_in() {
        assert_eq!(
            target(&["elsewhere/account.txt".into()]),
            Some(PathBuf::from("elsewhere/account.txt"))
        );
    }

    #[test]
    fn a_second_argument_or_an_option_is_refused() {
        assert_eq!(target(&["a.txt".into(), "b.txt".into()]), None);
        assert_eq!(target(&["--help".into()]), None);
        assert_eq!(target(&["-h".into()]), None);
    }

    #[test]
    fn the_file_is_written_with_its_folder_and_replaces_an_older_one() {
        let folder = std::env::temp_dir().join(format!("fetch-token-test-{}", process::id()));
        let path = folder.join("nested").join("account.txt");
        write_account(&path, "old\n").expect("the first write");
        let text = account_file(NAME, &UUID, TOKEN);
        write_account(&path, &text).expect("the second write");
        let written = fs::read_to_string(&path).ok();
        let removed = fs::remove_dir_all(&folder);
        assert_eq!(written.as_deref(), Some(text.as_str()));
        removed.expect("the test's folder removed");
    }
}
