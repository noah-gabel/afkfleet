# 0030. The fuzz targets

- **Status:** Accepted
- **Date:** 2026-11-11
- **Related:** Plan.md Phase 13 (P13.2), §4, §5; ADR-0010 (the value objects' proptests), ADR-0012 (license exceptions), ADR-0015 (`testkit-check`), ADR-0019 (S25, group G), ADR-0020 (S80, R138), ADR-0022 (S9), ADR-0025, ADR-0027 (group C)

## Context
P13.2 asks for fuzz targets over what the fleet reads from outside: the value-object parsers, the chat sanitizer, mode definitions, the proto to core conversions and the vault's envelope parser. Earlier phases added to the list: `read_hello` and the codec's check of a hello's bots (ADR-0019, S25), `IpNet`'s parser and `PrivateTargets::problems` (group G), `ChatFormats::try_new` and `sender_of` (ADR-0020, S80, R138), and the agent's metrics responder (ADR-0022, S9).

Plan.md §5 named the tools: cargo-fuzz with `libfuzzer-sys` and `arbitrary`. Two things about them shaped the design:
- **cargo-fuzz builds with sanitizer and coverage flags, on nightly, in a crate of its own.** Nothing of that may reach the workspace's build or its lockfile.
- **Its own documentation disagrees about Windows:** the book says it works through MSVC's AddressSanitizer, the README says Unix only. Tried here on the development PC: it builds; a target exits with `0xc0000135` unless MSVC's `clang_rt.asan_dynamic-x86_64.dll` is on its PATH; with that folder on PATH it runs. Without a sanitizer (`--sanitizer none`) it doesn't link on MSVC.

Everything below is decided under ADR-0025.

## Decision

### Two crates
- **`crates/fleet-fuzz`, a workspace member, holds every target's body:** a plain `pub fn(&[u8])` that panics when a property breaks. Its own tests run every target over its seeds, the empty input, proptest's bytes and text, and its seeds with a stretch of bytes replaced. So `just check` and CI's test jobs hold every property on Windows and Linux, with 1000 cases in CI, and the targets can't rot between fuzz runs.
- **`fuzz/`, the cargo-fuzz crate, is a workspace of its own** (`exclude` in the root manifest), with its own `Cargo.lock` and `libfuzzer-sys` as its one dependency besides fleet-fuzz. Each target there is one line that calls its body by name. `just scripts-test` fails when `fuzz/fuzz_targets/`, `fuzz/Cargo.toml`'s binaries and fleet-fuzz's `TARGETS` disagree.
- **fleet-fuzz is test tooling:** nothing but `fuzz/` depends on it. It depends on what its targets read, fleet-server and fleet-agent among them, so it isn't one of `stable_crates`. It implements its own counting `SecureRandom` for the vault target: fleet-testkit may only ever be a dev-dependency (ADR-0015).
- **The targets take bytes and cut them themselves** (text as lossy UTF-8, lists a line each, two parts at the first zero byte), so `arbitrary` isn't used; it stays libfuzzer-sys's own dependency.

### The targets and what each holds
None may panic. Beyond that:

| Target | Reads | Holds |
|---|---|---|
| `value_objects` | Every string parser of fleet-core: the nine value objects, IDs, `IpNet`, `ModeName`, `CertFingerprint`, `AuditAction`, the small enums; `ChatMessage`, `EnrollmentBundle`, `NewPassword`, `TotpCode`, the allowlist and the conflict texts | A value that's accepted and can be written reads back as itself |
| `chat_sanitizer` | `sanitize_untrusted` at any cap, and a received system line | Within its cap; no control character or `§`, and no line break in a log line; sanitizing again changes nothing |
| `chat_formats` | `ChatFormats::try_new` over any list | An error as shown is plain ASCII and no longer than its own wording with its numbers, so it can't hold an entry's text; accepted formats read back as themselves |
| `chat_sender` | `sender_of` over any valid formats and any line | A sender is in the characters a format may read; a player's line never has one |
| `private_targets` | `IpNet`'s parser, `PrivateTargets::problems` | No problem exactly when the list is accepted |
| `mode_definition` | A stored definition's JSON; the API's create and update requests | A definition reads back as itself; a request garde accepts has a name `ModeName` takes and steps `definition()` takes, which the handlers assume |
| `agent_message` | What the server reads: the codec's check, `AgentMessage`, `read_hello`, `EnrollRequest` | A hello the check lets through lists at most 1000 bots; a message the core accepts reads back from what the core sends |
| `server_message` | What an agent reads: `ServerMessage`, `EnrollResponse`, `RenewResponse` | No panic |
| `vault_envelope` | `Vault::open` and `key_id_of` over any bytes; a sealed secret with one byte changed | Nothing the vault didn't seal opens; both call the same envelopes malformed; a secret opens only unchanged, for its record and purpose |
| `agent_metrics` | The agent's metrics endpoint, through its own `serve` over an in-memory pipe, time paused | The answer is nothing, or one whole response with one of the responder's four statuses; the series only for a `GET` of `/metrics` |

**Since Phase 15's group B, five more** for scripted modes, in `fleet-fuzz`'s `script` module: `script_compile`, `script_run`, `script_api`, `message_template` and `chat_pattern`. What each reads and holds is in [ADR-0040](0040-fleet-script-as-built.md), E12.

**Since P18.21, two more that reach azalea,** in `fleet-fuzz`'s `minecraft` module: `minecraft_packet` and `minecraft_identifier`. Until then no target read a packet. What each reads and holds is in [ADR-0064](0064-azaleas-pin-at-the-shadow-colours-fix-and-ring.md), "The fuzz targets".

**Since P18.54, two more over a Bedrock account's sign-in** ([ADR-0072](0072-a-bedrock-accounts-sign-in.md)), in `fleet-fuzz`'s `bedrock` module. `bedrock_answer` reads any body, with eight statuses and Xbox Live's codes, as the answer to each of the six requests: a session is one only with a header that can't end a line and with a minute left, and a refusal's text is plain ASCII of at most 160 characters. `bedrock_token` reads any text, and any claims in the middle of one, as a multiplayer token: a login is made only from that very text, for the key it was asked for, and with an end between a minute and the service's own. fleet-server's `fuzzing` feature, which only fleet-fuzz turns on, opens the adapter's readers.

**Since P18.55, two more over the gate to a Bedrock server** ([ADR-0073](0073-the-gate-to-a-bedrock-server.md)), in `fleet-fuzz`'s `gate` module. `gate_answer` reads any text as a server's answer, for a server on a public and on a private address: what's left to dial passes the agent's own policy, is never the agent or the translator and never a private address from a public server, and the text the translator gets has the gate's lines and the gate's addresses alone. `gate_offer` reads any text as the translator's offer: no line that could name an address goes on, and the login's two lines go on as they came. Both also run over made-up descriptions from seeded randomness, mostly right ones, which chance alone never draws.

**Since P18.9, two more over the live view,** in `fleet-fuzz`'s `textures` and `live_view` modules. `textures_jar` ([ADR-0077](0077-the-live-views-textures.md)) reads any bytes as a client jar that passed its check, as a whole stored file, and as the files in a stored one whose head and hash are right, and any lines as names of block states: whatever is read gives a pack that its layout's text allows, the same one from what's stored of it. `live_view_message` ([ADR-0076](0076-the-live-views-form.md)) cuts an input into several messages for one viewer: one that's too long is refused, a viewer that followed and refuses one waits for the next picture, and it holds no more than a picture may have; until that picture, one message's entities and block entities more. Its seeds are the form's golden files, read from their folder by name.

**Each property's check has a test that shows it failing** on a value built to break it (a type that writes what its parser refuses, a hello over the bound that was let through, an answer with another status), so a target that silently checks nothing fails the build.

### Seeds
**The seeds are built in code** (`fleet_fuzz::seeds`), from the real types: an encoded hello, a welcome, a valid mode, an envelope's header. A folder of binary files would go stale with the first wire change. fleet-fuzz's `seeds` example writes them into `fuzz/corpus/<target>/seed-<n>`, which `just fuzz` runs first; it only adds those files. `fuzz/corpus/` and `fuzz/artifacts/` are ignored by git.

### Where it runs
- **Every pull request:** fleet-fuzz's tests, in `just check` and CI's test jobs.
- **`just fuzz [target] [seconds]`:** the seeds, then `scripts/fuzz.mjs`, which runs `cargo fuzz run <target> -- -max_total_time=<seconds>` for one target or all. On Windows it asks vswhere for the folder of the AddressSanitizer runtime and puts it first on the target's PATH.
- **The Fuzz workflow:** weekly, on demand, and on pull requests that touch `fuzz/`, `crates/fleet-fuzz/`, the script or the workflow: `just fuzz all`, 300 s a target (60 s on a pull request). It isn't a required check: it builds the server and the agent with a sanitizer. A failing input is printed into the log as Base64 by a step of its own; nothing is uploaded.
- **A failing input is kept by the target itself,** as `fuzz/artifacts/<target>/failing-input`. libFuzzer saves a crash only when the process dies in a way it handles. A Rust panic ends a fuzz target through `abort`, which on Windows is a fast-fail: the target exits with `0xc0000409` and libFuzzer saves nothing, as the first long run here showed. So every target runs through `fleet_fuzz::kept::run`, which remembers its input, and a panic hook installed in the target's `init` writes that input to the path `scripts/fuzz.mjs` hands over in `AFKFLEET_FUZZ_KEEP_AT`, before libfuzzer-sys's own hook aborts. On Linux libFuzzer's `crash-<hash>` is there too.
- **A finding** becomes a regression test in the crate it broke, and a seed if it's a new kind of input.

### cargo-deny
**`just deny` gains a third pass, over `fuzz/Cargo.toml`.** Its lockfile is its own, so the first two passes never saw `libfuzzer-sys` or `arbitrary`. Like the desktop pass it allows an ignore that matches nothing (`-A advisory-not-detected`): its graph has no dev-dependency.

**`deny.toml` gains one license exception: `libfuzzer-sys@0.4.13` may be `NCSA`** (its license is `(MIT OR Apache-2.0) AND NCSA`, the last being libFuzzer's own). NCSA is OSI-approved and GPL-compatible. It's per crate and version, as ADR-0012's two are, and the crate is linked only into fuzz binaries, which are never shipped. It's listed under **Weakened** in the pull request.

### Versions
cargo-fuzz 0.13.2 (2026-06-09) and libfuzzer-sys 0.4.13 (2026-06-04) are still the newest, re-checked on 2026-11-11. `arbitrary` resolves to 1.5.0 (2026-10-06) in `fuzz/Cargo.lock`; Plan.md §5 had 1.4.2 for a direct use that never came.

## What the runs found
**No defect in the code under test.** On the development PC (Windows, with AddressSanitizer), on 2026-11-11:
- **fleet-fuzz's tests with 30,000 proptest cases** a property instead of 256: clean.
- **Every target for 60 s:** clean, 11.8 million inputs.
- **Every target for 300 s** (`just fuzz all 300`): clean, 36.5 million inputs, from 1.3 million (`agent_metrics`, which builds a runtime for each) to 7.1 million (`server_message`).

**Two findings about the fuzzing itself,** both from a first 300 s run that stopped at its third target:
- **A property of the target's own was wrong.** `chat_formats` checked that an error never contains an entry of 12 characters or more. Within a minute the fuzzer wrote an entry that spells a piece of the error's fixed wording ("chat format "), which the error then "contains". The error type holds only numbers, so the claim was true and its check wasn't. It now checks the error's shape: plain ASCII, and no longer than its wording with its numbers.
- **The failing input was gone.** The target had panicked and exited with `0xc0000409`, and `fuzz/artifacts/` was empty: see "A failing input is kept by the target itself" above. The check afterwards, with the sanitizer temporarily keeping `§`: the target fails within seconds and its four-byte input is in `failing-input`.

**Three temporary mutations of the code under test,** each restored by checksum, each caught by fleet-fuzz's own tests, without a fuzzer: the sanitizer keeping `§` (`chat_sanitizer`, on its seeds and on proptest's text), the codec letting 1001 bots through (the bound's edge test), the metrics responder answering the series to a `POST` (`agent_metrics`, on its seeds).

## Consequences
- **A new parser of untrusted input gets a target**, or joins one: a function, a line in `TARGETS`, seeds, a one-line file and a `[[bin]]`.
- **`fuzz/Cargo.lock` is a second lockfile.** It started as a copy of the workspace's, and cargo keeps it resolving the same path crates; a dependency bump updates it when the fuzz crate is next built, and the third deny pass reads it meanwhile.
- **A fuzz build is about 2.5 GB in `fuzz/target/`** on Windows, built in about four minutes after the workspace's own crates are cached.
- **The workflow's failing input is only in its log,** as Base64: decoded into a file, `cargo fuzz run <target> <file>` reproduces it.
- **Windows needs one more Visual Studio component** to fuzz locally; without it `just fuzz` says which.

## Alternatives considered
- **The bodies in `fuzz/` alone,** as cargo-fuzz lays a project out: the properties would then run only where cargo-fuzz does, weekly on Linux, and a target broken by a refactor would show a week later.
- **Committed seed files:** stale at the first change to a message or a format, and binary files in git.
- **`arbitrary`'s derived inputs** (a `Vec<String>` for the formats, a struct for the vault's input): another dependency in the workspace for what a split at a zero byte does, and inputs that no longer are what an attacker sends.
- **Fuzzing in a Linux container on the development PC:** it works everywhere Docker does, but its build would live in Docker's own disk, which doesn't shrink again; the native build is a folder under the repository that can simply be deleted.
- **The fuzz job on every pull request:** some twenty minutes of build for a run fleet-fuzz's tests already approximate.
- **Adding NCSA to the license allowlist:** broader than the one crate needs.

## Amendment (2026-11-26): no fake stack frames
**What happened.** Group D's first Fuzz workflow run (PR #139) failed in `menu_snapshot`, on the empty input libFuzzer tries first: the reader script was stopped by fleet-script's stack guard (`Limit(Stack)`), though it nests nothing. The guard measures a hook's stack by how far a local of its own is from where the hook started (ADR-0040). With AddressSanitizer's detection of a stack used after its function returned, every local whose address is taken lives in a fake stack frame on the heap, so that distance is noise far past the 1 MiB budget, and the guard ends every hook at its first operation. Linux's sanitizer runtime has had that detection on by default since LLVM 15; rustc builds the code for it either way.

**Shown on the development PC** with the same target: `ASAN_OPTIONS=detect_stack_use_after_return=1` gives CI's failure word for word, and `=0` runs 1,752 inputs clean in 20 s.

**Decision.** `scripts/fuzz.mjs` runs every target with `detect_stack_use_after_return=0`, placed before any options already in `ASAN_OPTIONS`, so a deliberate setting still wins (`scripts/fuzz.test.mjs`). The guard stays as it is: production builds have no sanitizer, and a stack that ran out would end the agent.

**What it weakens.** The fuzz runs no longer catch a use of a stack after its function returned. Only `unsafe` code can do that, which the workspace forbids; its dependencies' `unsafe` code keeps every other check of the sanitizer.

**What it showed about earlier runs.** `script_run` and `script_api` (P15.9) accept a hook that a limit stopped, so on CI's Linux runner their hooks ended at their first operation without a failure. `menu_snapshot` asserts that its reader runs to its end, which is how this showed. The workflow's 60 s runs, before (group C's, PR #138) and after (PR #139's fix):

| Target | Edges before | Edges after |
| --- | --- | --- |
| `script_run` | 6,072 | 10,325 |
| `script_api` | 3,819 | 9,219 |
| `script_compile` (runs no hook) | 5,709 | 5,776 |
| `message_template` (runs no hook) | 2,721 | 2,776 |

The two targets that run no hook gained what group D's code adds; the two that do gained thousands of edges, the hooks' own.

**Alternatives considered.**
- **Reading the stack pointer itself** (the `psm` crate, as `stacker` does): a new dependency with assembly in its build, for what only a sanitizer breaks.
- **The guard off under `cfg(fuzzing)`:** the fuzzed code would differ from what runs, and the guard would be fuzzed nowhere.
- **The option for the script targets alone:** a list to keep in step, and a new script target that missed it would fail the same way.
