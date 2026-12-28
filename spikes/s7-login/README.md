# S7, work package 1: one visit with a real Bedrock login

A throwaway tool of spike S7 ([`docs/spikes/S7.md`](../../docs/spikes/S7.md), Plan.md P18.43). It joins one server once with a real Bedrock account, through ViaProxy and the spike's plugin, stays two minutes, leaves, and writes down whether the server answers the plugin's question. It's part of no release.

**Only the user runs it.** Everything in it was tried against the rig alone ([`rig/`](rig/), [`spikes/s7-bedrock`](../s7-bedrock/)); it has never talked to Microsoft or to a real server.

## Before you start

- **You must be allowed to do this on that server.** Many servers forbid bots and changed clients, and some ban for them. Read its rules or ask its team. The tool does nothing to look like a person or to get past a server's checks: the login names its device "afkfleet bot", which the server can read. ViaBedrock fills in the rest, and that calls it a Windows PC with a mouse.
- **Use a spare account you can afford to lose.**
- Docker Desktop must run, with about 10 GB of memory free.
- For the menu trial, let the account hold **only cheap items**: some menus sell as soon as something lies in them, or when they're closed.

## Running it

In this folder:

```
cargo run --locked -- --server mc.example.com
```

The port is 19132 unless you add one (`mc.example.com:19133`). What happens:

1. It says what it's about to do and waits for you to type `yes`.
2. It builds the translator's image (a few minutes the first time) and starts it.
3. It asks the server for its version, without an account. A server that can't be reached this way ends the run here, and no login is asked for.
4. It shows Microsoft's address and a code. Open the address in a private browser window, log in with the spare account and confirm. You have five minutes. ViaProxy logs in with the Android game's client ID, so the page and the account's list of devices presumably speak of Minecraft on Android.
5. The bot joins and stays 120 seconds (`--stay 30` to `--stay 900`). It doesn't chat, walk or mine. The plugin asks its question, four times if the server answers. If it doesn't, the bot runs the one command `/geyser statistics`, which is the plugin's way in reserve.
6. It leaves, deletes the login and prints the summary.

Ctrl-C ends it at any point, and the login is deleted then too. If you go again straight away, a server may say that the account is still logged in; wait half a minute.

### The menu trial

Only with a switch, and best as a second visit:

```
cargo run --locked -- --server mc.example.com --menu /sell --stacks 2
```

First put exactly that many stacks (2 or 3) of **one** cheap item into the account's inventory. After 26 seconds in the world the bot runs your command, moves the stacks into the menu's free slots and takes them back, once as a batch and once one by one, and closes the menu. The summary lists each step with its fate and its time. `rejected` alone is no failure there: a menu that moves the stacks itself reads so. Where the stacks are afterwards is what counts. It never clicks a slot that held something when the menu opened, so it never presses a button. It refuses commands that look as if they sell at once, such as `/sellall`; it can't know every plugin's, so name one that only opens a menu.

### Two visits with one login

`--keep` leaves the login on the PC for the next run, which uses it without asking Microsoft for a code. That run deletes it, unless it has `--keep` too. `cargo run --locked -- --forget` deletes it at once.

## The login on your PC

It's ViaProxy's own Bedrock login: Microsoft's device code. Neither this tool nor ViaProxy sees the password.

- **Where:** one folder, `target/s7-login/account/`, from the repository's root. Git ignores it. It's mounted into the translator's container and into nothing else.
- **What ViaProxy saves there,** in `saves.json`, unencrypted: Microsoft's access and refresh tokens, the device's and the session's private keys, and Xbox's, PlayFab's and Minecraft's tokens, with the account's name and Xbox ID inside. Whoever has the file can use the account in Minecraft until the tokens end.
- **When it goes:** at the end of every run without `--keep`, after a fault and after Ctrl-C too. If the tool is killed, the container ends by itself and deletes the file; what a crash still leaves is deleted at the next start.
- **By hand:** `cargo run --locked -- --forget`, or delete the folder `target/s7-login/account`.
- **Deleting takes away this PC's copy alone.** To make the tokens worthless as well, change the account's password, or sign out everywhere on Microsoft's security page.

ViaProxy logs to its console and to `logs/` in its own folder. That folder is in the container's memory and ends with it, and Docker keeps no log. Its console can hold the account's name, the server's address, chat, and in an error the whole answer of a login service. So the tool shows none of it as it comes: `src/filter.rs` has a list of the lines that may pass and rebuilds those from their numbers and known words. Everything else is only counted, as "a warning of such a kind".

## What it writes

Into `target/s7-login/`:

- `summary-<time>.md`: the answers, without the account's name or IDs, the server's name or address, chat or players' names. A kick's words are in it, cleaned of all of those as far as the tool can recognise them.
- `raw-<time>.log`: the steps with their times, through the same filter. The code isn't in it.
- `build.log`: the image's build.

**Read both before you pass them on, delete them when you're done, and never commit either.** A kick's words are the server's own, and another player's name in them wouldn't be recognised.

Whether a proxy such as Velocity stands in front of the server is **a guess**: from a proxy's own commands among those the server offers, from the wording of a kick, and from a change of world right after the join. No sign of one proves nothing.

## The network

- The translator's container calls Microsoft's, Xbox's, PlayFab's and Minecraft's login services, and the server you name. Resource packs are declined, so no pack's address is called. ViaVersion inside ViaProxy would also ask its own server for updates at every start; that name leads back into the container.
- It listens on `127.0.0.1:25582` alone, and the bot connects only there.
- Building needs the crates in `Cargo.lock`, ViaProxy 3.5.1 from GitHub and a Java image, both by the checksums the rig uses.

## What can go wrong at a real server

Most likely first. None of it could be tried with a real server or a real account; for 1, 3 and 4 the tool's own words were tried on the rig.

1. The server doesn't take connections this way. ViaProxy speaks only the newest transport: TCP on the Bedrock port to find the server, then WebRTC over UDP. An older Geyser speaks only the old one, and a firewall may leave the TCP port closed. Step 3 finds this before any login.
2. The server isn't on Bedrock 1.26.70, the one version ViaProxy 3.5.1 speaks. The tool warns and tries.
3. The server is on ViaBedrock's list of servers that ban who joins this way. The tool respects the list and stops.
4. The account has no Xbox profile yet, belongs to a child, or lacks something else Xbox asks for. The tool names the known reasons. Logging in once at xbox.com mostly helps.
5. UDP doesn't get out of the container through the PC's router, and the join times out.
6. The server sends the bot to another address, which the tool doesn't follow, or into a lobby where the answers are the lobby's and not the game server's.
7. The server checks its players in a way the translator fails, and kicks it. The summary has the words.
8. Microsoft refuses the login: ViaProxy uses the Android game's own client ID, which is out of our hands.
9. The PC's clock is wrong by minutes, and the tokens count as expired.

## The rig

`rig/run.sh` tries all of it without an account: a stand-in for Microsoft (`rig/Microsoft.java`) hands out made-up tokens with markers in them, on a network without a way out. It starts containers and refuses to run while another job has them.

```
bash rig/run.sh up all               # Paper, Geyser and the stand-in, and every case
bash rig/run.sh down proxied proxy   # the same server behind Velocity
bash rig/run.sh down plugin neither  # Geyser as a plugin in the server, which refuses /geyser
bash rig/run.sh down
```

Each run's output is in a new folder under `target/s7-login-tests/`.
