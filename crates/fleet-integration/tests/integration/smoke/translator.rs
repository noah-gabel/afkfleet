//! P18.51's stack test: the translator in its cage (ADR-0067, part A).
//!
//! `deploy/compose.bedrock.yaml` puts the translator beside the agent, on a
//! network that leads nowhere else. The whole stack runs here with it on, Caddy
//! included, and the cage is tried from both sides:
//! - **From the inside,** in the translator's own network: one route, no name
//!   but the agent's, and no connection to the server, Caddy, the host or an
//!   address outside. Each of those takes a connection from where it may, in
//!   the same run, so that a target nobody listens on can't pass for a wall.
//! - **From the outside:** the agent reaches the translator's port. The server,
//!   Caddy, the host and a container of nobody's don't.
//! - **What it runs with:** no root, no capability, a read-only root, its limits,
//!   none of `.env`, no mount and no published port.
//! - **What it writes:** players log in with a made-up name through a made-up
//!   address, the translator fails to reach a server for each, and neither is
//!   in its log or in a file. (The image's build tries every way out Java has.)
//! - **What it changes:** a stack's rendered configuration with it on is the one
//!   without it and these additions alone, for a remote agent's folder too.
//! - **Turned off again** as the runbook says, it's gone, and the agent is
//!   healthy on its own network alone. Compose leaves the translator's network
//!   behind, with nobody on it, until the whole stack is uninstalled.
//!
//! The image has no shell and no tools, so what looks from the inside is a
//! container of the test's own that joins the translator's network or its
//! processes, as the same user and with no capability either. The holes are
//! gathered and told together.

use std::fmt::Write as _;
use std::fs;

use serde_json::Value;

use super::RemovedOnDrop;
use super::stack::{ProxyPath, QUICK, SLOW, Spec, Stack};

const PROJECT: &str = "afkfleet-smoke-bedrock";
/// The one container the test starts on the host's own network, by name.
const HOST: &str = "afkfleet-smoke-bedrock-host";
/// Where it listens, on the fleet network's gateway address alone.
const HOST_PORT: u16 = 28_080;
/// The translator's port.
const PORT: u16 = 25_568;
/// A login's made-up name and address, which the translator is told and must
/// keep to itself.
const NAME: &str = "Planted_Player7";
const ADDRESS: &str = "planted.example.com";
/// How many players log in: enough that a line each would show in a file.
const LOGINS: usize = 50;
/// The most the translator's folder may hold: its settings and the plugin.
const FOLDER_KIB: u64 = 256;

/// What is wrong with the cage.
#[derive(Debug, Default)]
struct Holes(Vec<String>);

impl Holes {
    fn unless(&mut self, sound: bool, hole: impl FnOnce() -> String) {
        if !sound {
            self.0.push(hole());
        }
    }
}

/// The stack's containers, and the image of Caddy's, whose shell the test uses.
struct Containers {
    translator: String,
    agent: String,
    server: String,
    caddy: String,
    tools: String,
}

/// What a container of the test's own joins.
#[derive(Clone, Copy)]
enum Joins<'a> {
    /// A container's network.
    Network(&'a str),
    /// A container's processes, and no network.
    Processes(&'a str),
    /// Docker's own default network.
    Nothing,
    /// The host's network.
    Host,
}

#[test]
fn slow_smoke_the_translator_in_its_cage() {
    let mut stack = Stack::prepare_as(Spec {
        path: ProxyPath::Caddy,
        project: PROJECT,
        net: 140,
        make_backups: true,
        ops: false,
        grpc: None,
        translator: true,
        extra: None,
    });
    stack.set_up();
    let ids = containers(&mut stack);
    let mut holes = Holes::default();

    check_what_it_runs_with(&mut stack, &ids, &mut holes);
    check_the_way_out(&mut stack, &ids, &mut holes);
    check_the_way_in(&mut stack, &ids, &mut holes);
    check_what_it_writes(&mut stack, &ids, &mut holes);
    check_what_it_changes(&mut stack, &mut holes);

    assert!(
        holes.0.is_empty(),
        "the cage has {} holes:\n- {}",
        holes.0.len(),
        holes.0.join("\n- ")
    );
    stack.collect_logs();
    check_it_goes_off(&mut stack, &ids);
    stack.collect_logs();
    stack.transcript.assert_clean();
    check_uninstalling_takes_its_network(&mut stack);
}

fn containers(stack: &mut Stack) -> Containers {
    let caddy = stack.container("caddy");
    let image = stack.docker(&["inspect", "--format", "{{.Config.Image}}", &caddy]);
    Containers {
        translator: stack.container("translator"),
        agent: stack.container("agent"),
        server: stack.container("server"),
        caddy,
        tools: image.stdout.trim().to_owned(),
    }
}

/// Runs `script` in a container of the test's own; its stdout.
fn shell(stack: &mut Stack, ids: &Containers, joins: Joins<'_>, script: &str) -> String {
    let (network, processes) = match joins {
        Joins::Network(id) => (format!("container:{id}"), None),
        Joins::Processes(id) => ("none".to_owned(), Some(format!("container:{id}"))),
        Joins::Nothing => ("bridge".to_owned(), None),
        Joins::Host => ("host".to_owned(), None),
    };
    let mut args = vec!["run", "--rm", "--network", &network];
    if let Some(processes) = &processes {
        args.extend(["--pid", processes]);
    }
    args.extend(CONFINED);
    args.extend(["--entrypoint", "sh", &ids.tools, "-c", script]);
    let finished = stack.docker(&args);
    assert!(
        finished.success,
        "the test's own container failed:\n{}",
        finished.stderr
    );
    finished.stdout
}

/// As the translator itself runs.
const CONFINED: [&str; 7] = [
    "--user",
    "65532:65532",
    "--cap-drop",
    "ALL",
    "--security-opt",
    "no-new-privileges:true",
    "--read-only",
];

/// Which of `targets` (`host:port`) take a TCP connection from where `joins` is.
fn open(stack: &mut Stack, ids: &Containers, joins: Joins<'_>, targets: &[String]) -> Vec<String> {
    let script = format!(
        "for target in {}; do nc -z -w 3 \"${{target%:*}}\" \"${{target##*:}}\" 2>/dev/null && echo \"$target\"; done; true",
        targets.join(" ")
    );
    shell(stack, ids, joins, &script)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// `docker inspect` of `id`.
fn inspect(stack: &mut Stack, id: &str) -> Value {
    let finished = stack.docker(&["inspect", "--format", "{{json .}}", id]);
    serde_json::from_str(&finished.stdout).unwrap()
}

/// The addresses of a container, one for each of its networks.
fn addresses(inspected: &Value) -> Vec<String> {
    inspected
        .pointer("/NetworkSettings/Networks")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(_, network)| network.get("IPAddress")?.as_str())
        .map(str::to_owned)
        .collect()
}

/// What Docker was told, and what the kernel says of it.
fn check_what_it_runs_with(stack: &mut Stack, ids: &Containers, holes: &mut Holes) {
    let inspected = inspect(stack, &ids.translator);
    for (at, wanted) in [
        ("/State/Health/Status", serde_json::json!("healthy")),
        ("/Config/User", serde_json::json!("65532:65532")),
        ("/HostConfig/ReadonlyRootfs", serde_json::json!(true)),
        ("/HostConfig/Privileged", serde_json::json!(false)),
        ("/HostConfig/CapDrop", serde_json::json!(["ALL"])),
        ("/HostConfig/CapAdd", Value::Null),
        (
            "/HostConfig/SecurityOpt",
            serde_json::json!(["no-new-privileges:true"]),
        ),
        (
            "/HostConfig/Ulimits",
            serde_json::json!([{ "Name": "core", "Hard": 1, "Soft": 1 }]),
        ),
        ("/HostConfig/Memory", serde_json::json!(1_u64 << 30)),
        ("/HostConfig/MemorySwap", serde_json::json!(1_u64 << 30)),
        ("/HostConfig/NanoCpus", serde_json::json!(1_000_000_000_u64)),
        ("/HostConfig/PidsLimit", serde_json::json!(256)),
        (
            "/HostConfig/RestartPolicy/Name",
            serde_json::json!("unless-stopped"),
        ),
        (
            "/HostConfig/LogConfig/Config",
            serde_json::json!({ "max-file": "5", "max-size": "10m" }),
        ),
        ("/HostConfig/PortBindings", serde_json::json!({})),
        ("/HostConfig/Dns", serde_json::json!(["127.0.0.1"])),
        ("/Mounts", serde_json::json!([])),
        (
            "/HostConfig/Tmpfs",
            serde_json::json!({ "/tmp": "size=64m,noexec,nosuid,nodev" }),
        ),
    ] {
        let found = inspected.pointer(at).unwrap_or(&Value::Null);
        holes.unless(*found == wanted, || {
            format!("{at} is {found}, not {wanted}")
        });
    }
    let networks: Vec<&String> = inspected
        .pointer("/NetworkSettings/Networks")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|networks| networks.keys())
        .collect();
    holes.unless(networks == [&format!("{PROJECT}_bedrock")], || {
        format!("it's on {networks:?}")
    });
    // The image sets two of its own, so none at all would mean that nothing was read.
    let settings = inspected
        .pointer("/Config/Env")
        .unwrap_or(&Value::Null)
        .to_string();
    holes.unless(
        settings.contains("S7_LABEL=0") && !settings.contains("AFKFLEET"),
        || "it was given other settings than its image's".to_owned(),
    );

    let seen = shell(
        stack,
        ids,
        Joins::Processes(&ids.translator),
        "grep -hE '^(Uid|Gid|CapPrm|CapEff|CapBnd|NoNewPrivs):' /proc/1/status; \
         grep '^Max core file size' /proc/1/limits; grep ' / ' /proc/1/mounts | cut -d ' ' -f 2,4 | cut -d , -f 1",
    );
    let words: Vec<Vec<&str>> = seen
        .lines()
        .map(|line| line.split_whitespace().collect())
        .collect();
    for wanted in [
        &["Uid:", "65532", "65532", "65532", "65532"][..],
        &["Gid:", "65532", "65532", "65532", "65532"],
        &["CapPrm:", "0000000000000000"],
        &["CapEff:", "0000000000000000"],
        &["CapBnd:", "0000000000000000"],
        &["NoNewPrivs:", "1"],
        &["Max", "core", "file", "size", "1", "1", "bytes"],
    ] {
        holes.unless(words.iter().any(|line| line == wanted), || {
            format!("the kernel doesn't say {wanted:?}:\n{seen}")
        });
    }
    holes.unless(words.iter().any(|line| line == &["/", "ro"]), || {
        format!("its root can be written:\n{seen}")
    });
}

/// From the inside: one route, one name, and nobody who takes a connection.
fn check_the_way_out(stack: &mut Stack, ids: &Containers, holes: &mut Holes) {
    let inside = Joins::Network(&ids.translator);
    let routes = shell(stack, ids, inside, "ip -4 route; ip -6 route");
    let own = addresses(&inspect(stack, &ids.translator));
    let leads_out = |line: &&str| {
        let mine = own.iter().any(|address| {
            line.ends_with(&format!("src {address} "))
                || line.trim_end().ends_with(&format!("src {address}"))
        });
        !mine && !line.starts_with("fe80::/64")
    };
    let leading_out: Vec<&str> = routes.lines().filter(leads_out).collect();
    holes.unless(leading_out.is_empty(), || {
        format!("routes beyond its own network: {leading_out:?}")
    });

    let names = shell(
        stack,
        ids,
        inside,
        "for name in agent server caddy example.com host.docker.internal; do \
         nslookup \"$name\" >/dev/null 2>&1 && echo \"$name\"; done; true",
    );
    let names: Vec<&str> = names.lines().collect();
    holes.unless(names == ["agent"], || {
        format!("it finds the names {names:?}")
    });

    let gateway = stack.net.fleet_gateway();
    let host = format!("{gateway}:{HOST_PORT}");
    let _ = stack.docker(&["rm", "--force", HOST]);
    let _removed = RemovedOnDrop(HOST);
    let port = HOST_PORT.to_string();
    let mut listens = vec!["run", "--detach", "--name", HOST, "--network", "host"];
    listens.extend(CONFINED);
    listens.extend([
        "--entrypoint",
        "nc",
        &ids.tools,
        "-lk",
        "-s",
        &gateway,
        "-p",
        &port,
        "-e",
        "true",
    ]);
    let started = stack.docker(&listens);
    assert!(started.success, "{}", started.stderr);

    let server = addresses(&inspect(stack, &ids.server));
    let caddy = addresses(&inspect(stack, &ids.caddy));
    let agent: Vec<String> = addresses(&inspect(stack, &ids.agent));
    let with = |addresses: &[String], port: u16| -> Vec<String> {
        addresses
            .iter()
            .map(|address| format!("{address}:{port}"))
            .collect()
    };
    let fleet_server = format!("{}:7443", stack.net.server_address());
    let caddys = with(&caddy, 443);

    // Each of them is there, and answers whom it may.
    let from_agent = open(
        stack,
        ids,
        Joins::Network(&ids.agent),
        &[fleet_server.clone(), host.clone()],
    );
    assert_eq!(from_agent, [fleet_server, host.clone()], "the agent's way");
    let from_server = open(stack, ids, Joins::Network(&ids.server), &caddys);
    assert_eq!(from_server, caddys, "the server's way to Caddy");

    // The agent's other address too: its network with the server isn't the translator's.
    let fleet_agent: Vec<String> = agent
        .iter()
        .filter(|address| address.starts_with(gateway.trim_end_matches(".1")))
        .cloned()
        .collect();
    let targets: Vec<String> = [
        with(&server, 7443),
        with(&server, 8080),
        with(&server, 9480),
        caddys,
        with(&fleet_agent, 9481),
        vec![host, "192.0.2.10:443".to_owned()],
    ]
    .concat();
    let reached = open(stack, ids, inside, &targets);
    holes.unless(reached.is_empty(), || format!("it reaches {reached:?}"));
}

/// From the outside: the agent and nobody else.
fn check_the_way_in(stack: &mut Stack, ids: &Containers, holes: &mut Holes) {
    let by_name = [format!("translator:{PORT}")];
    let from_agent = open(stack, ids, Joins::Network(&ids.agent), &by_name);
    holes.unless(from_agent == by_name, || {
        "the agent doesn't reach the translator".to_owned()
    });
    let mut targets: Vec<String> = addresses(&inspect(stack, &ids.translator))
        .iter()
        .map(|address| format!("{address}:{PORT}"))
        .collect();
    targets.extend(by_name);
    for (who, joins) in [
        ("the server", Joins::Network(&ids.server)),
        ("Caddy", Joins::Network(&ids.caddy)),
        ("the host", Joins::Host),
        ("a container of nobody's", Joins::Nothing),
    ] {
        let reached = open(stack, ids, joins, &targets);
        holes.unless(reached.is_empty(), || {
            format!("{who} reaches the translator at {reached:?}")
        });
    }
    // The agent goes on as before: its way out is its own network's.
    let routes = shell(stack, ids, Joins::Network(&ids.agent), "ip -4 route");
    let default = format!("default via {} ", stack.net.fleet_gateway());
    holes.unless(
        routes.lines().any(|line| line.starts_with(&default)),
        || format!("the agent's way out moved:\n{routes}"),
    );
}

/// A Java client's first two packets, as `printf` takes them: the handshake
/// with the address it was given, and the login with its name.
fn login() -> String {
    fn text(text: &str) -> Vec<u8> {
        let mut bytes = vec![u8::try_from(text.len()).unwrap()];
        bytes.extend(text.as_bytes());
        bytes
    }
    fn packet(body: &[u8]) -> Vec<u8> {
        let mut bytes = vec![u8::try_from(body.len()).unwrap(), 0];
        *bytes.first_mut().unwrap() += 1;
        bytes.extend(body);
        bytes
    }
    // Protocol 769 (1.21.4) as a VarInt; the port; and 2 for a login.
    let handshake = [vec![0x81, 0x06], text(ADDRESS), vec![0x63, 0xdd, 2]].concat();
    let start = [text(NAME), vec![7; 16]].concat();
    let mut escaped = String::new();
    for byte in [packet(&handshake), packet(&start)].concat() {
        write!(escaped, "\\x{byte:02x}").unwrap();
    }
    escaped
}

/// Players log in, and what the translator says and keeps of it is counts.
fn check_what_it_writes(stack: &mut Stack, ids: &Containers, holes: &mut Holes) {
    // Each waits for the translator's answer, which names no server to anybody else.
    let script = format!(
        "for login in $(seq {LOGINS}); do ( ( printf '{}'; sleep 15 ) | nc -w 15 translator {PORT} | tr -cd ' -~' | grep -q 'Connect failed' && echo answered ) & done; wait",
        login()
    );
    let answers = shell(stack, ids, Joins::Network(&ids.agent), &script);
    assert_eq!(
        answers.lines().count(),
        LOGINS,
        "each login fails for want of a server"
    );

    let said = stack.ok(
        &["logs", "--no-color", "--no-log-prefix", "translator"],
        QUICK,
    );
    holes.unless(
        said.lines()
            .any(|line| line.ends_with("server that couldn't be reached (ConnectException)")),
        || format!("the translator didn't say what failed:\n{said}"),
    );
    let not_the_keepers: Vec<&str> = said
        .lines()
        .filter(|line| {
            !["INFO ", "WARN ", "ERROR "]
                .iter()
                .any(|level| line.starts_with(level))
        })
        .collect();
    holes.unless(not_the_keepers.is_empty(), || {
        format!("lines of another's in its log: {not_the_keepers:?}")
    });
    for planted in [NAME, ADDRESS] {
        holes.unless(!said.contains(planted), || {
            format!("its log holds {planted}")
        });
    }

    // Without the bytes that are no text, at which this grep finds nothing. The
    // settings' own words are looked for too, so that a blind search shows.
    let kept = shell(
        stack,
        ids,
        Joins::Processes(&ids.translator),
        &format!(
            "cd /proc/1/root/tmp && du -s -k . | cut -f 1; find . -type f | while read -r file; do \
             for words in blob-cache {NAME} {ADDRESS}; do \
             tr -cd ' -~\\n' <\"$file\" | grep -q -F \"$words\" && echo \"$words in $file\"; done; done; true"
        ),
    );
    let mut kept = kept.lines();
    let size: u64 = kept.next().unwrap().trim().parse().unwrap();
    holes.unless(size <= FOLDER_KIB, || {
        format!("its folder holds {size} KiB, over {FOLDER_KIB}")
    });
    let found: Vec<&str> = kept.collect();
    holes.unless(
        found == ["blob-cache in ./translator/viabedrock.yml"],
        || format!("its files hold: {found:?}"),
    );
}

/// The rendered configuration of `files`, or what compose has against them.
fn rendered(stack: &mut Stack, files: &[&str]) -> Result<Value, String> {
    let mut args = vec!["compose"];
    for file in files {
        args.extend(["--file", file]);
    }
    args.extend(["config", "--format", "json"]);
    let finished = stack.docker(&args);
    if !finished.success {
        return Err(finished.stderr);
    }
    Ok(serde_json::from_str(&finished.stdout).unwrap())
}

/// With the translator's file, a stack is the one without it, the translator,
/// its network, and the agent on that network beside its own.
fn check_what_it_changes(stack: &mut Stack, holes: &mut Holes) {
    for (files, own_network) in [
        (
            &["compose.yaml", "compose.edge.yaml", "compose.caddy.yaml"][..],
            "fleet",
        ),
        (&["compose.yaml", "compose.loopback.yaml"], "fleet"),
        (&["compose.agent.yaml"], "default"),
    ] {
        let without = rendered(stack, files).unwrap();
        let mut with = match rendered(stack, &[files, &["compose.bedrock.yaml"]].concat()) {
            Ok(with) => with,
            Err(fault) => {
                holes.unless(false, || format!("{files:?}: {}", fault.trim()));
                continue;
            }
        };
        let networks: Vec<String> = with
            .pointer("/services/agent/networks")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|networks| networks.keys().cloned())
            .collect();
        holes.unless(networks == ["bedrock", own_network], || {
            format!("{files:?}: the agent is on {networks:?}")
        });
        for (within, name) in [
            ("/services", "translator"),
            ("/networks", "bedrock"),
            ("/services/agent/networks", "bedrock"),
            ("/services/agent/depends_on", "translator"),
        ] {
            let removed = with
                .pointer_mut(within)
                .and_then(Value::as_object_mut)
                .and_then(|part| part.remove(name));
            holes.unless(removed.is_some(), || {
                format!("{files:?}: {within} has no {name}")
            });
        }
        // The remote agent waits for nothing else, and then has no such part.
        if let Some(agent) = with
            .pointer_mut("/services/agent")
            .and_then(Value::as_object_mut)
            && agent.get("depends_on") == Some(&serde_json::json!({}))
        {
            agent.remove("depends_on");
        }
        holes.unless(with == without, || {
            format!("{files:?}: the file changes more than its own parts")
        });
    }
}

/// Its file out of `COMPOSE_FILE`, and the runbook's line: it's gone, nobody is
/// left on its network, and the agent comes back on its own alone. The server
/// comes back too, as after every change of `.env`, which it reads; Caddy,
/// which doesn't, goes on.
fn check_it_goes_off(stack: &mut Stack, ids: &Containers) {
    let settings = stack.dir().join(".env");
    let on = fs::read_to_string(&settings).unwrap();
    let off = on.replace(":compose.bedrock.yaml", "");
    assert_ne!(on, off, "it was on");
    fs::write(&settings, off).unwrap();

    stack.ok(&["up", "--detach", "--wait", "--remove-orphans"], SLOW);

    let services = project_services(stack);
    assert!(!services.contains("translator"), "{services}");
    let network = format!("{PROJECT}_bedrock");
    let left = stack.docker(&[
        "network",
        "inspect",
        "--format",
        "{{len .Containers}} on it, internal: {{.Internal}}",
        &network,
    ]);
    assert_eq!(left.stdout.trim(), "0 on it, internal: true");
    let [agent, server] = ["agent", "server"].map(|service| {
        let id = stack.container(service);
        inspect(stack, &id)
    });
    for service in [&agent, &server] {
        assert_eq!(
            service.pointer("/State/Health/Status"),
            Some(&serde_json::json!("healthy"))
        );
    }
    assert_eq!(addresses(&agent).len(), 1, "the agent's own network alone");
    assert_eq!(stack.container("caddy"), ids.caddy, "Caddy went on");
}

/// The runbook's uninstall, with the translator's file out of `COMPOSE_FILE`
/// already, takes the network it left too.
fn check_uninstalling_takes_its_network(stack: &mut Stack) {
    let before = project_networks(stack);
    assert!(before.contains("bedrock"), "{before}");
    stack.ok(&["down", "--volumes", "--remove-orphans"], SLOW);
    assert_eq!(project_networks(stack), "");
}

/// The label that marks what belongs to the stack.
fn project_filter(stack: &Stack) -> String {
    format!(
        "label=com.docker.compose.project={}",
        stack.compose.project()
    )
}

/// The services with a container of the stack's, one a line.
fn project_services(stack: &mut Stack) -> String {
    let project = project_filter(stack);
    let services = stack.docker(&[
        "ps",
        "--all",
        "--filter",
        &project,
        "--format",
        "{{.Label \"com.docker.compose.service\"}}",
    ]);
    assert!(
        services.stdout.lines().any(|service| service == "agent"),
        "{}",
        services.stdout
    );
    services.stdout
}

/// The stack's networks, one a line.
fn project_networks(stack: &mut Stack) -> String {
    let project = project_filter(stack);
    let networks = stack.docker(&[
        "network",
        "ls",
        "--filter",
        &project,
        "--format",
        "{{.Name}}",
    ]);
    assert!(networks.success, "{}", networks.stderr);
    networks.stdout
}

/// A stack without the translator's file has neither it nor its network.
pub(crate) fn check_its_absent(stack: &mut Stack) {
    let services = project_services(stack);
    assert!(!services.contains("translator"), "{services}");
    let networks = project_networks(stack);
    assert!(networks.contains("_fleet"), "{networks}");
    assert!(!networks.contains("bedrock"), "{networks}");
}
