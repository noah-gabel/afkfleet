//! The desktop app's ACL and IPC contract (P8.3, P8.4, ADR-0017), on Tauri's mock
//! runtime with the real `tauri.conf.json`, capabilities and app manifest:
//! - no command reaches the app, and no core command runs, unless a capability grants it
//! - tauri-plugin-opener's own commands don't exist for the webview: the app calls only
//!   its free `open_url`, from Rust (ADR-0018)
//! - tauri-plugin-updater is registered, but none of its commands is granted: only the
//!   app's own `check_update` and `install_update` reach it, from Rust (ADR-0022, S27);
//!   `app_version` answers the app's own version, with no network call (U37)
//! - the live view's textures have three commands of the app's own, and the dialog one of
//!   them opens is no plugin: the webview has no command for files (ADR-0079)
//! - a bot's live view is one command with four acts, and has no channel (ADR-0081)
//! - every command the app registers and grants answers exactly as
//!   `tests/ipc-contract.json` says, with the arguments `TauriApiClient` sends
// Integration tests are test code, but clippy only applies the test allowances
// of clippy.toml (unwrap, panic, …) inside `#[cfg(test)]`; without this, the
// helper functions below would count as library code.
#![cfg(test)]

use core::time::Duration;
use std::collections::BTreeSet;
use std::net::TcpListener;
use std::sync::{Arc, mpsc};

use afkfleet_desktop::keychain::KeychainFactory;
use afkfleet_desktop::profile::PROFILE_FILE;
use afkfleet_desktop::state::{AppState, LinkOpener, OpenError};
use afkfleet_desktop::textures::{JarPicker, Picked, TEXTURES_FOLDER, Textures};
use fleet_api_types::app::{
    AppVersion, CommandError, LiveViewNews, LogoutResponse, ScriptCheck, ScriptConversion,
    ServerProfileState, TexturesState, TexturesStatus, UpdateCheck,
};
use fleet_client::VerifiedLink;
use rstest::rstest;
use serde_json::Value;
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
use tauri::webview::InvokeRequest;
use tauri::{Manager as _, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tempfile::TempDir;

/// How long a test waits for a command's answer.
const WAIT: Duration = Duration::from_secs(10);

/// The contract fixture, shared with the TypeScript tests.
const CONTRACT: &str = include_str!("ipc-contract.json");

/// An app command that only this test registers, so no capability can grant it.
#[tauri::command]
fn probe() -> &'static str {
    "reached"
}

/// The app built from the real context with only `probe` registered, and its main
/// window.
fn probe_window() -> WebviewWindow<MockRuntime> {
    let app = mock_builder()
        .invoke_handler(tauri::generate_handler![probe])
        .build(tauri::generate_context!(test = true))
        .unwrap();
    WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .unwrap()
}

/// An opener that fails the test if anything reaches it: no contract entry may open a
/// link, so none ever starts a browser.
struct NeverOpens;

impl LinkOpener for NeverOpens {
    fn open(&self, link: &VerifiedLink) -> Result<(), OpenError> {
        panic!("the ACL test opened {}", link.as_str())
    }
}

/// A dialog that's closed without a file, as soon as it opens.
struct ClosesAtOnce;

impl JarPicker for ClosesAtOnce {
    fn pick(&self) -> Picked<'_> {
        Box::pin(async { None })
    }
}

/// The textures as `run` manages them, on a PC without a launcher and with nobody at
/// Mojang's address: a port that was free a moment ago. No test reaches Mojang.
fn textures(dir: &TempDir) -> Textures {
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("https://{}/client.jar", free.local_addr().unwrap());
    Textures::new(
        dir.path().join(TEXTURES_FOLDER),
        Vec::new(),
        &address,
        ClosesAtOnce,
    )
}

/// The app as `run` builds it, with the real commands and the updates (off in a test
/// build), over a profile path in `dir`
/// (no file there: no server is set up), keyring-core's in-memory mock store, an
/// opener that must never be called and [`textures`], and its main window.
fn app_window(dir: &TempDir) -> WebviewWindow<MockRuntime> {
    let app = afkfleet_desktop::configure(mock_builder())
        .build(tauri::generate_context!(test = true))
        .unwrap();
    afkfleet_desktop::manage_updates(&app);
    let factory =
        KeychainFactory::new(keyring_core::mock::Store::new().unwrap(), "io.example.test");
    app.manage(AppState::load(
        dir.path().join(PROFILE_FILE),
        factory,
        Arc::new(NeverOpens),
    ));
    app.manage(textures(dir));
    WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .unwrap()
}

/// Sends `cmd` with `args` from the main window's own page, the local origin, and
/// returns the IPC layer's answer: the JSON of a command's Ok, or its error value.
/// The call runs on a thread, so a command that never answers fails the test.
fn invoke(window: &WebviewWindow<MockRuntime>, cmd: &str, args: Value) -> Result<Value, Value> {
    let request = InvokeRequest {
        cmd: cmd.to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: window.url().unwrap(),
        body: InvokeBody::Json(args),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: INVOKE_KEY.to_owned(),
    };
    let window = window.clone();
    let (answer, answered) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = answer.send(get_ipc_response(&window, request));
    });
    match answered
        .recv_timeout(WAIT)
        .expect("the command didn't answer in time")
    {
        Ok(InvokeResponseBody::Json(json)) => Ok(serde_json::from_str(&json).unwrap()),
        Ok(InvokeResponseBody::Raw(bytes)) => {
            Ok(Value::String(format!("{} raw bytes", bytes.len())))
        }
        Err(error) => Err(error),
    }
}

/// What kind of rejection `value` is, for a failure's message: Tauri rejects with a
/// plain string, never with a `CommandError`.
fn rejection_kind(value: &Value) -> &'static str {
    let text = value.as_str().unwrap_or_default();
    if text.contains("not allowed") {
        "the ACL refused it"
    } else if text.contains("invalid args") || text.contains("invalid channel value") {
        // A channel argument that's a string, but not `__CHANNEL__:<id>`, is
        // refused with the channel's own message, before the command runs.
        "Tauri couldn't read its arguments"
    } else if text.contains("not found") {
        "no handler is registered for it"
    } else {
        "an unknown rejection"
    }
}

#[test]
fn an_app_command_no_capability_grants_is_refused_by_the_acl() {
    let window = probe_window();

    let answer = invoke(&window, "probe", Value::Object(serde_json::Map::new()));

    let error = answer.expect_err("the command ran, so app commands aren't behind the ACL");
    assert!(error.to_string().contains("not allowed"), "{error}");
}

#[test]
fn a_core_command_is_refused_since_no_core_permission_is_granted() {
    let window = probe_window();

    let answer = invoke(
        &window,
        "plugin:event|listen",
        Value::Object(serde_json::Map::new()),
    );

    let error = answer.expect_err("a core command ran without a grant");
    assert!(error.to_string().contains("not allowed"), "{error}");
}

#[test]
fn the_opener_plugins_command_is_refused() {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(
        &window,
        "plugin:opener|open_url",
        serde_json::json!({ "url": "https://www.microsoft.com/link" }),
    );

    let error = answer.expect_err("the opener plugin's command ran");
    assert_eq!(rejection_kind(&error), "the ACL refused it", "{error}");
}

#[rstest]
#[case::check("plugin:updater|check")]
#[case::download("plugin:updater|download")]
#[case::install("plugin:updater|install")]
#[case::download_and_install("plugin:updater|download_and_install")]
fn the_updater_plugins_commands_are_refused(#[case] command: &str) {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(&window, command, serde_json::json!({}));

    let error = answer.expect_err("the updater plugin's command ran");
    assert_eq!(rejection_kind(&error), "the ACL refused it", "{error}");
}

/// What a page could try with a file's path: none of the commands takes one.
#[rstest]
#[case::choose(serde_json::json!({ "change": "choose_file", "path": "C:\\path\\to\\client.jar" }))]
#[case::download(serde_json::json!({ "change": "download", "address": "https://example.com/" }))]
fn a_path_or_an_address_from_the_page_changes_nothing(#[case] args: Value) {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(&window, "change_textures", args).unwrap();

    let status: TexturesStatus = serde_json::from_value(answer).unwrap();
    assert_eq!(status.now, TexturesState::NotAsked);
    for (command, with_a_path) in [
        (
            "change_textures",
            serde_json::json!({ "change": { "choose_file": "x" } }),
        ),
        (
            "texture_pack",
            serde_json::json!({ "request": { "states": [], "path": "x" } }),
        ),
    ] {
        let error = invoke(&window, command, with_a_path).expect_err("a path was taken");
        assert_eq!(rejection_kind(&error), "Tauri couldn't read its arguments");
    }
}

/// An act the page makes up, or takes from the other command, never gets as far as the
/// command: without a server that would answer `no_server`, as the contract's entries do.
#[rstest]
#[case::made_up(serde_json::json!("delete"))]
#[case::in_capitals(serde_json::json!("START"))]
#[case::with_more_in_it(serde_json::json!({ "start": "x", "restart": "x" }))]
#[case::several(serde_json::json!(["start", "restart"]))]
#[case::a_number(serde_json::json!(0))]
#[case::nothing(Value::Null)]
fn an_act_on_a_bot_that_isnt_a_word_of_its_command_is_refused_before_it_runs(#[case] act: Value) {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);
    let id = "01900000-0000-7000-8000-00000000000b";

    for (command, others) in [
        ("set_bot_running", "restart"),
        ("send_bot_lifecycle", "start"),
    ] {
        for args in [
            serde_json::json!({ "id": id, "act": act }),
            serde_json::json!({ "id": id, "act": others }),
            serde_json::json!({ "id": id }),
        ] {
            let error = invoke(&window, command, args).expect_err("the act was taken");
            assert_eq!(rejection_kind(&error), "Tauri couldn't read its arguments");
        }
    }
}

/// What the page makes up for a live view never gets as far as the command either: an
/// act it doesn't have, one without its view or with another's fields, and a number or a
/// bot's ID that's none.
#[rstest]
#[case::made_up(serde_json::json!({ "act": "list" }))]
#[case::no_act(serde_json::json!({ "view": 1 }))]
#[case::a_word_alone(serde_json::json!("next"))]
#[case::without_a_view(serde_json::json!({ "act": "next" }))]
#[case::a_negative_view(serde_json::json!({ "act": "next", "view": -1 }))]
#[case::a_view_past_the_last(serde_json::json!({ "act": "close", "view": 4_294_967_296_u64 }))]
#[case::with_more_in_it(serde_json::json!({ "act": "picture", "view": 1, "ticket": "x" }))]
#[case::without_a_word_on_taking_over(
    serde_json::json!({ "act": "open", "bot_id": "01900000-0000-7000-8000-00000000000b" })
)]
#[case::a_bot_that_is_none(
    serde_json::json!({ "act": "open", "bot_id": "../me", "take_over": false })
)]
fn an_act_on_a_live_view_that_isnt_one_is_refused_before_it_runs(#[case] act: Value) {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(&window, "live_view", serde_json::json!({ "act": act }));

    let error = answer.expect_err("the act was taken");
    assert_eq!(rejection_kind(&error), "Tauri couldn't read its arguments");
}

/// The five commands that the two took the place of.
#[rstest]
#[case::start("start_bot")]
#[case::stop("stop_bot")]
#[case::restart("restart_bot")]
#[case::reset("reset_bot")]
#[case::resume("resume_bot")]
fn a_bots_act_has_no_command_of_its_own(#[case] command: &str) {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(
        &window,
        command,
        serde_json::json!({ "id": "01900000-0000-7000-8000-00000000000b" }),
    );

    let error = answer.expect_err("the old command ran");
    assert_eq!(rejection_kind(&error), "the ACL refused it", "{error}");
}

#[test]
fn every_contract_command_passes_the_acl_and_answers_as_the_contract_says() {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);
    let contract: Value = serde_json::from_str(CONTRACT).unwrap();
    let entries = contract["commands"].as_array().unwrap();

    for entry in entries {
        let command = entry["command"].as_str().unwrap();
        let answer = invoke(&window, command, entry["args"].clone());

        match (entry["expect"].get("ok"), &entry["expect"]["error"], answer) {
            // A command that answers nothing: `set_window_theme`.
            (Some(Value::Null), Value::Null, Ok(Value::Null)) => {}
            (Some(expected), Value::Null, Ok(value)) if !expected.is_null() => {
                assert_ok(command, expected, &value);
            }
            (None, Value::String(code), Err(value)) => {
                let error: CommandError = serde_json::from_value(value.clone())
                    .unwrap_or_else(|_| panic!("{command}: {} ({value})", rejection_kind(&value)));
                assert_eq!(
                    serde_json::to_value(error.code).unwrap(),
                    Value::String(code.clone()),
                    "{command}: {error:?}"
                );
            }
            (_, _, answer) => panic!("{command}: unexpected answer {answer:?}"),
        }
    }
    assert_eq!(entries.len(), 83);
    // A command with several acts has an entry for each.
    let commands: BTreeSet<_> = entries
        .iter()
        .map(|entry| entry["command"].as_str())
        .collect();
    assert_eq!(commands.len(), 77);
}

/// The version the contract's answers name. The TypeScript tests' fakes answer it; the
/// app answers its own, which every release's version PR changes (found at v0.1.1, the
/// first one).
const CONTRACT_VERSION: &str = "0.1.0";

/// `expected`, with the contract's version, wherever an answer names the app's own,
/// replaced by this app's.
fn at_this_apps_version(expected: &Value) -> Value {
    let mut expected = expected.clone();
    for field in ["current", "version"] {
        if expected.get(field).and_then(Value::as_str) == Some(CONTRACT_VERSION) {
            expected[field] = Value::String(env!("CARGO_PKG_VERSION").to_owned());
        }
    }
    expected
}

/// An Ok answer must parse as `command`'s own response type and equal the expected
/// value. The two answers that name the app's own version are held to this app's.
fn assert_ok(command: &str, expected: &Value, value: &Value) {
    let expected = &at_this_apps_version(expected);
    match command {
        "server_profile" => assert_eq!(
            serde_json::from_value::<ServerProfileState>(value.clone()).unwrap(),
            serde_json::from_value::<ServerProfileState>(expected.clone()).unwrap(),
            "{command}"
        ),
        "logout" => assert_eq!(
            serde_json::from_value::<LogoutResponse>(value.clone()).unwrap(),
            serde_json::from_value::<LogoutResponse>(expected.clone()).unwrap(),
            "{command}"
        ),
        "check_update" => assert_eq!(
            serde_json::from_value::<UpdateCheck>(value.clone()).unwrap(),
            serde_json::from_value::<UpdateCheck>(expected.clone()).unwrap(),
            "{command}"
        ),
        "app_version" => assert_eq!(
            serde_json::from_value::<AppVersion>(value.clone()).unwrap(),
            serde_json::from_value::<AppVersion>(expected.clone()).unwrap(),
            "{command}"
        ),
        "check_script" => assert_eq!(
            serde_json::from_value::<ScriptCheck>(value.clone()).unwrap(),
            serde_json::from_value::<ScriptCheck>(expected.clone()).unwrap(),
            "{command}"
        ),
        "convert_to_script" => assert_eq!(
            serde_json::from_value::<ScriptConversion>(value.clone()).unwrap(),
            serde_json::from_value::<ScriptConversion>(expected.clone()).unwrap(),
            "{command}"
        ),
        "live_view" => assert_eq!(
            serde_json::from_value::<LiveViewNews>(value.clone()).unwrap(),
            serde_json::from_value::<LiveViewNews>(expected.clone()).unwrap(),
            "{command}"
        ),
        "textures" | "change_textures" => assert_eq!(
            serde_json::from_value::<TexturesStatus>(value.clone()).unwrap(),
            serde_json::from_value::<TexturesStatus>(expected.clone()).unwrap(),
            "{command}"
        ),
        // Bytes, of which `invoke` says how many there are.
        "texture_pack" => assert_eq!(value, expected, "{command}"),
        other => panic!("{other}: the contract expects no Ok answer from it"),
    }
}

#[test]
fn a_command_with_an_unknown_argument_shape_is_refused_before_it_runs() {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(
        &window,
        "login",
        serde_json::json!({ "request": { "username": "AfkBot1", "password": "x", "token": "y" } }),
    );

    let error = answer.expect_err("an unknown field reached the command");
    assert!(
        serde_json::from_value::<CommandError>(error.clone()).is_err(),
        "{error}"
    );
    assert_eq!(
        rejection_kind(&error),
        "Tauri couldn't read its arguments",
        "{error}"
    );
}

#[rstest]
#[case::a_number(serde_json::json!(5))]
#[case::a_string(serde_json::json!("x"))]
#[case::a_channels_prefix_without_an_id(serde_json::json!("__CHANNEL__:x"))]
fn a_watch_whose_updates_arent_a_channel_is_refused_before_it_runs(#[case] updates: Value) {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(
        &window,
        "watch_events",
        serde_json::json!({ "updates": updates }),
    );

    let error = answer.expect_err("a watch ran without a channel");
    assert!(
        serde_json::from_value::<CommandError>(error.clone()).is_err(),
        "{error}"
    );
    assert_eq!(
        rejection_kind(&error),
        "Tauri couldn't read its arguments",
        "{error}"
    );
}

/// Tauri hands a channel's updates of 8 KiB and more to the webview through
/// its own fetch command, which the ACL lets through without a core grant:
/// it answers its own refusal here (no channel to read), never the ACL's.
#[test]
fn the_channels_own_fetch_needs_no_core_grant() {
    let dir = TempDir::new().unwrap();
    let window = app_window(&dir);

    let answer = invoke(
        &window,
        "plugin:__TAURI_CHANNEL__|fetch",
        Value::Object(serde_json::Map::new()),
    );

    let error = answer.expect_err("a fetch without a channel answered");
    assert_ne!(rejection_kind(&error), "the ACL refused it", "{error}");
    assert!(error.to_string().contains("channel id"), "{error}");
}
