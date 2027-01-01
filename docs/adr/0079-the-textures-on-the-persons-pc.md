# 0079. How the live view's textures get onto the person's PC

- **Status:** Accepted. The app's Rust side and its client methods are built; no screen uses them yet
- **Date:** 2027-01-01
- **Related:** P18.9 (group 4d) in [the archived plan](../archive/Plan-2026-12-31.md), whose rules on where the jar comes from are the maintainer's; [ADR-0077](0077-the-live-views-textures.md) (what's read from a jar, and how); [the design's "This PC"](../design/D6-setup.md); [the threat model](../threat-model.md), "Desktop app"

## Context
`fleet-textures` reads Minecraft's client jar and opens nothing itself. So the desktop app has to find the jar, fetch it or ask for it. That brings three things the app never did: it looks into another program's folder, it connects to Mojang, and it lets a person pick a file. Each is asked for by the page, which is the part of the app that's trusted least.

The maintainer's rules (2026-12-23): ask once; then only the known places of the one version's jar, and nothing else in those folders; else a download from Mojang's fixed address, only on a click; a file of the person's own as the last way; every jar checked by size and hash first; plain colours in every other case; nothing leaves the PC.

## Decision
**`textures` in the desktop crate does it, behind three commands that name nothing.** `textures` tells the state. `change_textures` takes one of five words: yes, no, download, cancel it, open the file dialog. `texture_pack` takes a list of block states. No argument and no answer has a place for a path, a file's name or an address, in Rust and in TypeScript, and nothing is logged.

- **P1. Nothing before a yes.** Until the person's answer is a yes, no launcher's folder is touched, nothing is downloaded and no dialog opens, whatever the page asks for. A download and the dialog also need a yes that gave no jar. The answer is stored; a no ends a download and removes what's kept, so "remove" is a no and has no word of its own. **A no outlives whatever interrupts it:** the stored yes is emptied first, which needs no free space; the no is written beside it, where it counts already; it takes the answer's place; and the pictures go, whatever became of the steps before. Stopped after any of them, the next start reads "not asked" or a no. What's kept always has a yes stored before it.
- **P2. Two known places,** each asked for by its whole name: the official launcher's and Prism's. No folder is listed. What stands there must be a file of the jar's very size before it's opened; a link in its place is refused, a linked folder above it isn't.
- **P3. The download has a client of its own:** one address compiled in, https alone with the certificates Windows trusts, no redirect, no proxy, no cookie, no user agent, nothing of the session. Connecting gets 5 s, a silence 20 s, the whole 15 minutes, and reading ends with the piece that goes past the jar's size. It can be cancelled.
- **P4. The jar itself is never written.** A download stays in memory until it's checked and unpacked, about a second; what's stored is the 1.2 MB the view needs, in `textures` in the app's local data, beside the answer. So there's no half-written jar to clean up and no 43 MB nobody needs again. Each file is written beside itself and renamed; whatever is wrong with the stored one, the known places are looked at again, and a download only ever starts on a click.
- **P5. Rust opens the dialog,** over the app's window, through `rfd`. The page learns only what became of the file.
- **P6. What's under way is a state,** so nothing else starts beside it and a second call answers how things stand. Commands run to their end in their own call; the page sees progress by asking again. Failures are six words, not errors: none of them is about the server. Reading, hashing and packing run off the async runtime, one at a time.
- **P7. A pack goes to the page as raw bytes,** for at most as many names as one picture of the live view can have, and is never kept in a query's cache. Without textures it's the same pack in plain colours.

**Dependency:** `rfd` 0.18, Windows' dialog alone. Tauri's dialog plugin builds on it, but brings the file-system plugin and commands for the webview, which would hand the path to the page. Neither the CSP nor a Tauri capability beyond the three commands changes, and `just tauri-check` holds that the app's `fleet-textures` can't be given another jar.

## Consequences
- A person behind a proxy that alone reaches the internet can't download, and picks a file instead. The calls to the fleet's server have the same limit.
- Prism's place is worked out from how it names its libraries, not seen on a PC. If it's wrong, the jar isn't found and the download is offered.
- **A Minecraft bump moves the address** with `MINECRAFT`, **and has to keep the last version's identity for reading the stored file.** The maintainer decided that the old pictures stay in use until the new ones are fetched, and that "This PC" names the version they came from ([D6-25](../design/decisions.md)). Nothing here does that yet, since there is no older version: an app that knew only the new jar would draw plain colours. The stored file names its jar by its hash, so the bump can tell them apart, and it's a step there ([Releasing](../releasing.md)).
- **A no that can't be stored, or carried out, is told as a failure and is still no yes:** nothing is looked at, downloaded or picked until the person answers again, and a restart asks them, or reads the no where only the pictures couldn't be removed, and removes them then. **One case is left:** another program lets nobody read or write the answer's file, and the no can't be written beside it either (a full disk, or the PC stops in that moment). The no then counts until the app ends, and the pictures go; once the file is free, a restart reads the old yes and looks at the known places again.
- A yes that can't be stored counts for this run alone: a restart asks again, or reads the no from before.
- An uninstall leaves the folder `textures` behind, as it leaves the server profile.

## Alternatives considered
- **Keeping the downloaded jar** in the app's data folder, where the maintainer's rules would have it: a later app that needs another file of it wouldn't download again. 43 MB on everyone's disk for that, and a second file whose state can go wrong.
- **A command for each of the five words:** the same again in six commands. Each command makes the frame in which Tauri builds its context about 1.1 KB larger, and clippy's limit for one (512,000 bytes, `large_unopt_stack_frames`) is reached at 80 commands when the whole workspace is linted. The frame has an 8 MiB stack of its own, so it's no danger, but the limit is a gate, and the next commands of the app will meet it.

  > Note (2027-01-01; P18.9): **a bot's five acts are two commands since,** each with a word for the act: `set_bot_running` (start, stop) and `send_bot_lifecycle` (restart, reset, resume). Measured again with the whole workspace linted: 508,219 bytes at 79 commands, 501,289 at 76, so about 2.3 KB a command rather than 1.1. The 80th still fits (510,533), the 81st doesn't (512,841).
- **Progress through a channel:** smoother by a little, and a second thing to end and to get wrong beside the state.
- **The page fetching the jar:** a remote origin in the CSP, and the bytes in the webview.
