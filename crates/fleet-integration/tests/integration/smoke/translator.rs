//! P18.51's stack test: the translator in its cage (ADR-0067, part A).
//!
//! `deploy/compose.bedrock.yaml` puts the translator beside the agent, on a
//! network that leads nowhere else. The whole stack runs here with it on, Caddy
//! included, and the cage is tried from both sides:
//! - **From the inside,** in the translator's own network: one route, no IPv6,
//!   no name but the agent's, and no connection to the server, Caddy, the
//!   agent's other address or the host, not even at an address of the host's
//!   that only a way out leads to, and no datagram to the host. Each of those
//!   takes one from where it may, in the same run, so that a target nobody
//!   listens on can't pass for a wall.
//! - **All it does reach** is the agent, at the ports the agent opens to
//!   everybody: its metrics, and a new one would be told here.
//! - **From the outside:** the agent reaches the translator's two ports, the
//!   bots' and the logins'. The server, Caddy, the host and a container of
//!   nobody's reach neither.
//! - **What it runs with:** no root, no capability, a read-only root, its limits,
//!   none of `.env`, no mount and no published port.
//! - **What it writes:** players log in with a made-up name through a made-up
//!   address, the translator refuses each, since no login was handed over for
//!   it, and neither is in its log or in a file. (The image's build tries every way out Java has.)
//! - **What it could write, taken over:** code in it runs as the keeper's user
//!   and among its processes. It writes to Java's own output, of which the
//!   keeper lets nothing out, and can't open the keeper's. Docker's log stays
//!   within its bound, whatever comes.
//! - **What it changes:** a stack's rendered configuration with it on is the one
//!   without it and these additions alone, on every proxy path, beside
//!   `compose.grpc.yaml`, and for a remote agent's folder.
//! - **Turned off** as the runbook says, it's gone with its network, and the
//!   agent is healthy on its own alone. **Turned on** again, for a stack that
//!   runs, it's there as before. **Started anew** by hand, as the runbook says
//!   for one that hangs, it's the only one that restarts. Then the runbook's
//!   uninstall leaves nothing behind.
//!
//! The image has no shell and no tools, so what looks from the inside is a
//! container of the test's own that joins the translator's network or its
//! processes, as the same user and with no capability either. The holes are
//! gathered and told together.

use std::fmt::Write as _;
use std::fs;

use fleet_testkit::docker::docker;
use serde_json::Value;

use super::RemovedOnDrop;
use super::stack::{ProxyPath, QUICK, SLOW, Spec, Stack};

const PROJECT: &str = "afkfleet-smoke-bedrock";
/// The one container the test starts on the host's own network, by name.
const HOST: &str = "afkfleet-smoke-bedrock-host";
/// Where it listens, on the host's addresses on the stack's two networks alone.
const HOST_PORT: u16 = 28_080;
/// The translator's port for the bots.
const PORT: u16 = 25_568;
/// Its port for their logins.
const LOGIN_PORT: u16 = 25_569;
/// A login's made-up name and address, which the translator is told and must
/// keep to itself.
const NAME: &str = "Planted_Player7";
const ADDRESS: &str = "planted.example.com";
/// How many players log in: enough that a line each would show in a file.
const LOGINS: usize = 50;
/// The most the translator's folder may hold: its settings and the plugin.
const FOLDER_KIB: u64 = 256;
/// Says which of the translator's processes is Java, by its folder in `/proc`.
const JAVA: &str = "dirname $(grep -lx java /proc/[0-9]*/comm)";
/// What the test writes where code in the translator could try to.
const PAST: &str = "planted past the keeper";
/// What it writes there with a right that nothing in the translator has.
const TRACED: &str = "planted by who may trace";
/// The most Docker keeps of the translator's log: five files of 10 MiB.
const LOG: usize = 50 << 20;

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
    check_what_it_reaches(&mut stack, &ids, &mut holes);
    check_what_it_changes(&mut stack, &mut holes);

    assert!(
        holes.0.is_empty(),
        "the cage has {} holes:\n- {}",
        holes.0.len(),
        holes.0.join("\n- ")
    );
    stack.collect_logs();
    check_what_a_taken_over_one_writes(&mut stack, &ids);
    check_it_goes_off(&mut stack, &ids);
    check_it_goes_on(&mut stack, &ids);
    check_it_starts_anew_alone(&mut stack);
    stack.collect_logs();
    stack.transcript.assert_clean();
    check_uninstalling_leaves_nothing(&mut stack);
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
    shell_with(stack, ids, joins, &CONFINED, script)
}

/// The same, with `rights` in place of the translator's own.
fn shell_with(
    stack: &mut Stack,
    ids: &Containers,
    joins: Joins<'_>,
    rights: &[&str],
    script: &str,
) -> String {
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
    args.extend(rights);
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

/// As root, with the right to look into every process: more than anything in
/// the translator's container can get.
const TRACING: [&str; 9] = [
    "--user",
    "0:0",
    "--cap-drop",
    "ALL",
    "--cap-add",
    "SYS_PTRACE",
    "--cap-add",
    "DAC_OVERRIDE",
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

/// The address of a container on the stack's network `name`.
fn address_on(inspected: &Value, name: &str) -> String {
    inspected
        .pointer(&format!(
            "/NetworkSettings/Networks/{PROJECT}_{name}/IPAddress"
        ))
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("it isn't on {name}"))
        .to_owned()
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
    // Its base image's two, and none that switches anything of ours.
    let settings: Vec<&str> = inspected
        .pointer("/Config/Env")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|setting| setting.as_str()?.split('=').next())
        .collect();
    holes.unless(settings == ["PATH", "SSL_CERT_FILE"], || {
        format!("it was given the settings {settings:?}")
    });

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
    let leading_out: Vec<&str> = routes
        .lines()
        .filter(|line| {
            !own.iter()
                .any(|address| line.trim_end().ends_with(&format!("src {address}")))
        })
        .collect();
    holes.unless(leading_out.is_empty(), || {
        format!("routes beyond its own network: {leading_out:?}")
    });
    // The host has the kernel's own IPv6 address on the network. What keeps the
    // translator from it is that its own interface has IPv6 switched off.
    let six = shell(stack, ids, inside, "ip -6 addr");
    let six: Vec<&str> = six
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with("inet6 ") && !line.starts_with("inet6 ::1/128 "))
        .collect();
    holes.unless(six.is_empty(), || format!("it has IPv6: {six:?}"));

    // One record type, and the answer read, not the tool's exit code: asked for
    // every type, `nslookup` fails where a resolver has no IPv6 answer to give,
    // which depends on the Docker that runs this. Each name ends in a dot: where
    // the host hands its containers a search domain, as CI's runners do, the
    // tool asks for a bare name under that domain alone and finds nothing.
    let looks = "for name in agent server caddy example.com host.docker.internal; do \
                 nslookup -type=a \"$name.\" 2>/dev/null | grep -q '^Name:' && echo \"$name\"; \
                 done; true";
    // The same look from the agent finds its neighbours, so a look that finds
    // nothing from inside isn't a blind one.
    let from_the_agent = shell(stack, ids, Joins::Network(&ids.agent), looks);
    let from_the_agent: Vec<&str> = from_the_agent.lines().collect();
    holes.unless(from_the_agent.contains(&"server"), || {
        format!("the look for names is blind: from the agent it finds {from_the_agent:?}")
    });
    let names = shell(stack, ids, inside, looks);
    let names: Vec<&str> = names.lines().collect();
    if names != ["agent"] {
        let told = shell(stack, ids, inside, "nslookup -type=a agent. 2>&1; true");
        holes.unless(false, || {
            format!("it finds the names {names:?}; asked for the agent's, it's told:\n{told}")
        });
    }

    let _host = host_listens(stack, ids);
    let [server, caddy, agent] = [&ids.server, &ids.caddy, &ids.agent].map(|id| inspect(stack, id));
    let with = |address: &str, ports: &[u16]| -> Vec<String> {
        ports
            .iter()
            .map(|port| format!("{address}:{port}"))
            .collect()
    };
    let gateway = stack.net.fleet_gateway();
    let mut targets = Vec::new();
    // Each of them is there, and answers whom it may. The agent isn't on the
    // network of the host's second address: only its way out leads there.
    for (who, joins, theirs) in [
        (
            "the agent",
            Joins::Network(&ids.agent),
            [
                with(&address_on(&server, "fleet"), &[7443, 8080, 9480]),
                with(&gateway, &[HOST_PORT]),
                with(&stack.net.edge_gateway(), &[HOST_PORT]),
            ]
            .concat(),
        ),
        (
            "Caddy",
            Joins::Network(&ids.caddy),
            with(&address_on(&server, "edge"), &[7443, 8080]),
        ),
        (
            "the server",
            Joins::Network(&ids.server),
            [
                with(&address_on(&caddy, "edge"), &[80, 443]),
                with(&address_on(&agent, "fleet"), &[9481]),
            ]
            .concat(),
        ),
    ] {
        assert_eq!(open(stack, ids, joins, &theirs), theirs, "{who}'s way");
        targets.extend(theirs);
    }
    let reached = open(stack, ids, inside, &targets);
    holes.unless(reached.is_empty(), || format!("it reaches {reached:?}"));

    // A datagram, which needs nobody's answer: the host hears the first that
    // comes, so the translator's is sent before the agent's.
    for (who, joins) in [
        ("translator", inside),
        ("agent", Joins::Network(&ids.agent)),
    ] {
        let send = format!("echo {who} | nc -u -w 2 {gateway} {HOST_PORT} 2>/dev/null; true");
        shell(stack, ids, joins, &send);
    }
    let heard = stack.docker(&["logs", HOST]).stdout;
    assert!(!heard.is_empty(), "the host heard nobody");
    holes.unless(heard == "agent\n", || {
        format!("the host heard a datagram of {heard:?}")
    });
}

/// The host as a target, until what's answered is dropped: connections on its
/// addresses on the stack's two networks, and datagrams on the fleet's, of which
/// it prints what the first sender says.
fn host_listens(stack: &mut Stack, ids: &Containers) -> RemovedOnDrop {
    let _ = stack.docker(&["rm", "--force", HOST]);
    let removed = RemovedOnDrop(HOST);
    let (fleet, edge) = (stack.net.fleet_gateway(), stack.net.edge_gateway());
    let script = format!(
        "nc -lk -s {fleet} -p {HOST_PORT} -e true & nc -lk -s {edge} -p {HOST_PORT} -e true & \
         nc -u -l -s {fleet} -p {HOST_PORT} & wait"
    );
    let mut listens = vec!["run", "--detach", "--name", HOST, "--network", "host"];
    listens.extend(CONFINED);
    listens.extend(["--entrypoint", "sh", &ids.tools, "-c", &script]);
    let started = stack.docker(&listens);
    assert!(started.success, "{}", started.stderr);
    removed
}

/// All the translator does reach: the agent, the only other one on its network,
/// at every port the agent opens to more than itself. Today that's its metrics.
fn check_what_it_reaches(stack: &mut Stack, ids: &Containers, holes: &mut Holes) {
    let network = format!("{PROJECT}_bedrock");
    let members = stack.docker(&[
        "network",
        "inspect",
        "--format",
        "{{range .Containers}}{{.Name}}\n{{end}}",
        &network,
    ]);
    let mut members: Vec<&str> = members.stdout.split_whitespace().collect();
    members.sort_unstable();
    let expected = ["agent", "translator"].map(|service| format!("{PROJECT}-{service}-1"));
    holes.unless(members == expected, || {
        format!("on its network are {members:?}")
    });

    let sockets = shell(stack, ids, Joins::Network(&ids.agent), "netstat -lntu");
    let opened: Vec<(&str, &str)> = sockets
        .lines()
        .filter(|line| line.starts_with("tcp") || line.starts_with("udp"))
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.nth(2)?))
        })
        .filter(|(_, address)| !address.starts_with("127.") && !address.starts_with("::1:"))
        .collect();
    holes.unless(opened == [("tcp", "0.0.0.0:9481")], || {
        format!("the agent opens to its networks: {opened:?}")
    });
    let agent = inspect(stack, &ids.agent);
    let metrics = [format!("{}:9481", address_on(&agent, "bedrock"))];
    assert_eq!(
        open(stack, ids, Joins::Network(&ids.translator), &metrics),
        metrics,
        "the translator's way to the agent"
    );
}

/// From the outside: the agent and nobody else.
fn check_the_way_in(stack: &mut Stack, ids: &Containers, holes: &mut Holes) {
    let by_name = [PORT, LOGIN_PORT].map(|port| format!("translator:{port}"));
    let from_agent = open(stack, ids, Joins::Network(&ids.agent), &by_name);
    holes.unless(from_agent == by_name, || {
        format!("the agent reaches the translator at {from_agent:?} alone")
    });
    let mut targets: Vec<String> = addresses(&inspect(stack, &ids.translator))
        .iter()
        .flat_map(|address| [PORT, LOGIN_PORT].map(|port| format!("{address}:{port}")))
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
    // Each waits for the translator's answer, which is the plugin's fixed text.
    let script = format!(
        "for login in $(seq {LOGINS}); do ( ( printf '{}'; sleep 15 ) | nc -w 15 translator {PORT} | tr -cd ' -~' | grep -q 'afkfleet-translator: no login' && echo answered ) & done; wait",
        login()
    );
    let answers = shell(stack, ids, Joins::Network(&ids.agent), &script);
    assert_eq!(
        answers.lines().count(),
        LOGINS,
        "a player without a login is refused"
    );

    let said = stack.ok(
        &["logs", "--no-color", "--no-log-prefix", "translator"],
        QUICK,
    );
    holes.unless(
        said.lines()
            .any(|line| line.ends_with("a connection without a login was refused")),
        || format!("the translator didn't say whom it refused:\n{said}"),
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

    // Through Java, since nobody but root sees what the keeper has open.
    // Without the bytes that are no text, at which this grep finds nothing. The
    // settings' own words are looked for too, so that a blind search shows.
    let kept = shell(
        stack,
        ids,
        Joins::Processes(&ids.translator),
        &format!(
            "cd \"$({JAVA})/root/tmp\" && du -s -k . | cut -f 1; find . -type f | while read -r file; do \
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

/// What code in a translator that was taken over could write (ADR-0070): it runs
/// as the keeper's user and among its processes. The keeper's program may be run
/// but not read, so Linux gives what it has open to root, its outputs with it.
///
/// The same try works where it may: at Java's own output, whose text the keeper
/// holds back, and at the keeper's for who may trace it, whose text arrives.
fn check_what_a_taken_over_one_writes(stack: &mut Stack, ids: &Containers) {
    let inside = Joins::Processes(&ids.translator);
    let tried = shell(
        stack,
        ids,
        inside,
        &format!(
            "grep -h '^Uid:' /proc/1/status
java=$({JAVA})
for output in 1/fd/1 1/fd/2 java/fd/1 java/fd/2; do
    path=/proc/$output
    case $output in java*) path=$java${{output#java}} ;; esac
    if why=$( (echo '{PAST}' >\"$path\") 2>&1); then why=written; fi
    echo \"$output ${{why##*: }}\"
done"
        ),
    );
    shell_with(
        stack,
        ids,
        inside,
        &TRACING,
        &format!("echo '{TRACED}' >/proc/1/fd/1"),
    );
    // Not kept with the rest: the second look is tens of megabytes.
    let folder = stack.dir().to_owned();
    let logs = || {
        let kept = docker(&folder, &["logs", &ids.translator], QUICK).unwrap();
        kept.stdout + kept.stderr.as_str()
    };
    let log = logs();
    let of_ours: Vec<&str> = log
        .lines()
        .filter(|line| line.contains("planted"))
        .collect();
    assert_eq!(
        (tried.lines().collect::<Vec<_>>(), of_ours),
        (
            vec![
                "Uid:\t65532\t65532\t65532\t65532",
                "1/fd/1 Permission denied",
                "1/fd/2 Permission denied",
                "java/fd/1 written",
                "java/fd/2 written",
            ],
            vec![TRACED]
        ),
        "what code in it can write to, and what of it is in the log"
    );

    let flood = LOG + (10 << 20);
    shell_with(
        stack,
        ids,
        inside,
        &TRACING,
        &format!(
            "yes \"$(head -c 1000 /dev/zero | tr '\\0' x)\" 2>/dev/null | head -c {flood} >/proc/1/fd/1"
        ),
    );
    let kept = logs().len();
    assert!(
        (LOG / 2..=LOG).contains(&kept),
        "of {flood} bytes Docker keeps {kept}, not {LOG} at most"
    );
}

/// The rendered configuration of `files`, or what compose has against them.
fn rendered(stack: &mut Stack, files: &[&str]) -> Result<Value, String> {
    rendered_with(stack, files, &[])
}

/// [`rendered`], with `settings` read behind the folder's own `.env`.
fn rendered_with(stack: &mut Stack, files: &[&str], settings: &[&str]) -> Result<Value, String> {
    let mut args = vec!["compose"];
    if !settings.is_empty() {
        args.extend(["--env-file", ".env"]);
    }
    for file in settings {
        args.extend(["--env-file", file]);
    }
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
        (&["compose.yaml", "compose.edge.yaml"], "fleet"),
        (&["compose.yaml", "compose.loopback.yaml"], "fleet"),
        (
            &[
                "compose.yaml",
                "compose.edge.yaml",
                "compose.caddy.yaml",
                "compose.grpc.yaml",
            ],
            "fleet",
        ),
        (&["compose.agent.yaml"], "default"),
    ] {
        let without = rendered(stack, files).unwrap();
        // A remote agent's folder names the network its agent is on, which is
        // compose's default one there; without that line compose refuses.
        let settings: &[&str] = if own_network == "default" {
            fs::write(
                stack.dir().join("agent-network.env"),
                "AFKFLEET_AGENT_NETWORK=default\n",
            )
            .unwrap();
            let unnamed = rendered(stack, &[files, &["compose.bedrock.yaml"]].concat());
            holes.unless(unnamed.is_err(), || {
                format!("{files:?}: rendered without the agent's own network named")
            });
            &["agent-network.env"]
        } else {
            &[]
        };
        let mut with = match rendered_with(
            stack,
            &[files, &["compose.bedrock.yaml"]].concat(),
            settings,
        ) {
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

/// Its file out of `COMPOSE_FILE`, and the runbook's two lines: it's gone, and
/// so is its network, which compose leaves behind with nobody on it, and which
/// an uninstall leaves too once no file names it. The agent comes back on its
/// own network alone. The server comes back too, as after every change of
/// `.env`, which it reads; Caddy, which doesn't, goes on.
fn check_it_goes_off(stack: &mut Stack, ids: &Containers) {
    let settings = stack.dir().join(".env");
    let on = fs::read_to_string(&settings).unwrap();
    let off = on.replace(":compose.bedrock.yaml", "");
    assert_ne!(on, off, "it was on");
    fs::write(&settings, off).unwrap();

    stack.typed(&["up", "--detach", "--wait", "--remove-orphans"], SLOW);
    let network = format!("{PROJECT}_bedrock");
    let removed = stack.docker(&["network", "rm", &network]);
    assert!(removed.success, "{}", removed.stderr);

    let services = project_services(stack);
    assert!(!services.contains("translator"), "{services}");
    let networks = project_networks(stack);
    assert!(!networks.lines().any(|name| name == network), "{networks}");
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

/// Its file back in `COMPOSE_FILE`, before the operator's own, and the runbook's
/// line, on the stack that runs: the translator is there, and the agent on its
/// network again beside its own. Caddy goes on once more.
fn check_it_goes_on(stack: &mut Stack, before: &Containers) {
    let settings = stack.dir().join(".env");
    let off = fs::read_to_string(&settings).unwrap();
    let on = off.replace(
        ":compose.override.yaml",
        ":compose.bedrock.yaml:compose.override.yaml",
    );
    assert_ne!(on, off, "it was off");
    fs::write(&settings, on).unwrap();

    stack.typed(&["up", "--detach", "--wait"], SLOW);

    let ids = containers(stack);
    for id in [&ids.translator, &ids.agent, &ids.server] {
        assert_eq!(
            inspect(stack, id).pointer("/State/Health/Status"),
            Some(&serde_json::json!("healthy"))
        );
    }
    assert_eq!(addresses(&inspect(stack, &ids.agent)).len(), 2);
    let translator = [format!("translator:{PORT}")];
    assert_eq!(
        open(stack, &ids, Joins::Network(&ids.agent), &translator),
        translator,
        "the agent's way to the translator"
    );
    assert_eq!(ids.caddy, before.caddy, "Caddy went on");
}

/// The runbook's line for a translator that hangs: it starts anew and is
/// healthy again, and the agent and the server go on.
fn check_it_starts_anew_alone(stack: &mut Stack) {
    let ids = containers(stack);
    let started = |stack: &mut Stack, id: &str| {
        inspect(stack, id)
            .pointer("/State/StartedAt")
            .map(Value::to_string)
            .expect("when it started")
    };
    let translator = started(stack, &ids.translator);
    let others = [&ids.agent, &ids.server, &ids.caddy].map(|id| started(stack, id));

    stack.typed(&["restart", "translator"], SLOW);

    // Waits for its health alone: it runs, so there is nothing to start.
    stack.typed(&["up", "--detach", "--wait", "translator"], SLOW);
    assert_ne!(
        started(stack, &ids.translator),
        translator,
        "it started anew"
    );
    assert_eq!(
        [&ids.agent, &ids.server, &ids.caddy].map(|id| started(stack, id)),
        others,
        "the others went on"
    );
}

/// The runbook's uninstall, as an operator types it, with the translator on:
/// nothing of it is left on the host.
fn check_uninstalling_leaves_nothing(stack: &mut Stack) {
    stack.typed(&["down", "--volumes", "--remove-orphans"], SLOW);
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
