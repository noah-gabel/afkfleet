# S7, work package 1: one visit with a real Bedrock login

A throwaway tool of spike S7 ([`docs/spikes/S7.md`](../../docs/spikes/S7.md), Plan.md P18.43). It joins one server once with a real Bedrock account, through ViaProxy and the spike's plugin, stays two minutes, leaves, and writes down whether the server answers the plugin's question. It's part of no release.

**Only the user runs it.** Everything in it was tried against the rig alone ([`rig/`](rig/), [`spikes/s7-bedrock`](../s7-bedrock/)); it has never talked to Microsoft or to a real server.

## Before you start

- **You must be allowed to do this on that server.** Many servers forbid bots and changed clients, and some ban for them. Read its rules or ask its team. The tool does nothing to look like a person or to get past a server's checks: the login names its device "afkfleet bot", which the server can read. ViaBedrock fills in the rest, and that calls it a Windows PC with a mouse.
- **Use a spare account you can afford to lose.**
- Docker Desktop must run, with about 10 GB of memory free.
- **Don't let the PC sleep or hibernate during a run,** and start no rig run (`rig/run.sh`) beside it: both use the same container's name, and the rig would end the real run.
- **The first run is best without `--menu` and without `--keep`.** It answers the question, holds nothing that could be sold, and leaves no login behind.

## Running it

In this folder:

```
cargo run --locked -- --server mc.example.com
```

The port is 19132 unless you add one (`mc.example.com:19133`). What happens:

1. It says what it's about to do and waits for you to type `yes`.
2. It builds the translator's image (a few minutes the first time) and starts it.
3. It asks the server for its version, without an account. A server that can't be reached this way ends the run here, and no login is asked for.
4. It shows Microsoft's address and a code. Open the address in a private browser window, log in with the spare account and confirm. You have five minutes. **Enter one code only: the one shown right after "Open this page in a private browser window". Never enter one that turns up later, for example in a kick's words.** ViaProxy logs in with the Android game's client ID, so the page and the account's list of devices presumably speak of Minecraft on Android.
5. The bot joins and stays 120 seconds (`--stay 30` to `--stay 900`). It doesn't chat, walk or mine. The plugin asks its question, four times if the server answers. If it doesn't, the bot runs the command `/geyser statistics`, which is the plugin's way in reserve. When the server puts the bot into another world, all of that begins anew: behind a proxy it may be another server.
6. It leaves, deletes the login and prints the summary.

Ctrl-C ends it, and the login is deleted then too. **Not during the menu trial, though:** then nothing is taken back. If you go again straight away, a server may say that the account is still logged in; wait half a minute.

### What the answer means

**Yes** stands in the summary only when the last question in every world the bot was in was answered. **No** takes at least two questions without an answer in the last world, and no yes in another one.

The summary counts each world by itself, and behind a proxy each may be another server. **The tool can't tell a lobby from the game server.** So when the worlds don't agree, the summary says "the worlds differ" or "not known for every world", and the line for each world below it is what counts: the last one may be a lobby that the game server threw the bot back to.

It says "unclear" when a question was still open as the bot left, or when only one was asked and nothing came. And it says so when the server couldn't be asked at all: because it named no view distance, or shows fewer than 3 chunks. "Yes, 1 of 1" is weak, because a server that changes its distance by itself just then looks the same; "4 of 4" isn't.

### The menu trial

Only with a switch, and best as a second visit, once the first one said yes:

```
cargo run --locked -- --server mc.example.com --menu /sell --stacks 2
```

First put exactly that many stacks (2 or 3) of **one** cheap item into the account's inventory, and nothing else you'd miss. After 26 seconds in the world the bot runs your command, moves the stacks into the menu's free slots and takes them back, once as a batch and once one by one, and closes the menu. The summary lists each step with its fate and its time. `rejected` alone is no failure there: a menu that moves the stacks itself reads so. Where the stacks are afterwards is what counts.

**It can cost you the stacks.** Some menus sell as soon as something lies in them. Others sell **when they're closed**, and then whatever is still in it is sold: when the menu didn't give a stack back, when the server kicks the bot or loses it, and when the tool is stopped halfway.

- **Don't press Ctrl-C and don't close the window while it runs.** The tool says when it begins. It takes nothing back then, and leaving closes the menu.
- **Look into the account's inventory afterwards, whatever the summary says.** The summary has only what the bot saw, and it asks for that look too.

When it doesn't begin, or stops:

- **The server didn't answer the plugin's question.** There the first click would only close the menu, so your command isn't even sent.
- **A menu was already open** that the bot hadn't asked for, or yours was still changing after ten seconds.
- **The menu shows an item like the bot's** in a slot that isn't free. A stack would land on it, and that is a click on the menu's button.
- **Another menu takes its place,** also while yours still settles, or it closes. The clicks stop. One that was already on its way may still land in the new menu, and nothing can call it back.

It clicks no slot that held something when the menu had opened. Two things it can't tell: a button of the very same item that a menu puts into a free slot later, and a menu that the server opens anew with the same title and size, which looks like the same one to a Bedrock client. Each stack goes slot to slot, two clicks a stack, as a Bedrock client sends it, and never several in one request. It refuses commands that look as if they sell at once, such as `/sellall`; it can't know every plugin's, so name one that only opens a menu.

### Two visits with one login

`--keep` leaves the login on the PC for the next run, which uses it without asking Microsoft for a code. That run deletes it, unless it has `--keep` too. `cargo run --locked -- --forget` deletes it at once. As long as it's there, everything under "The login on your PC" holds for it.

## The login on your PC

It's ViaProxy's own Bedrock login: Microsoft's device code. Neither this tool nor ViaProxy sees the password.

- **Where:** one folder, `target/s7-login/account/`, in the checkout you run the tool from. In a git worktree that's the worktree's own `target/`, not the main checkout's. Git ignores it. It's mounted into the translator's container and into nothing else.
- **What ViaProxy saves there,** in `saves.json`, unencrypted: Microsoft's access token and **refresh token**, the device's and the session's private keys, and Xbox's, PlayFab's and Minecraft's tokens, with the account's name and Xbox ID inside.
- **What whoever has that file can do:** log in as the account **for a long time, not just until today's tokens end**, because the refresh token gets new ones again and again. And not only in Minecraft: what the login was made for is Xbox Live as a whole. It doesn't hold the password.
- **When it goes:** at the end of every run without `--keep`, after a fault and after Ctrl-C too. If the tool is killed, the container ends by itself and deletes the file; what a crash still leaves is deleted at the next start. **With `--keep` nobody does that:** when the tool is killed, the login stays until the next start of the tool, or until you delete it.
- **By hand:** `cargo run --locked -- --forget`, or delete the folder `target/s7-login/account`.
- **Deleting isn't erasing.** The file is gone from the folder, and it's not overwritten: the disk or a backup of the folder could still have a copy.
- **Windows may write parts of the translator's memory, with the login in it, into its page file** when memory is short, and hibernation writes the PC's whole memory to the disk. No setting of the container prevents that, so don't let the PC sleep or hibernate during a run.
- **Deleting takes away this PC's copy alone.** Changing the account's password, or signing out everywhere on Microsoft's security page, should make the refresh token worthless. It doesn't call back what was already handed out: Xbox's and Minecraft's tokens mostly live on until they end by themselves, which can take hours and for some of them days. (Concluded, not tried.)
- **While the tool runs, any program on this PC can join the named server as that account,** through `127.0.0.1:25582`. That port leads to the one server and nowhere else, and it closes with the tool.

### A crash's copy of the memory

Docker Desktop's Linux writes the whole memory of a program that crashes into a folder of Windows', **`%TEMP%\wsl-crashes`**, and keeps the last ten. (With `crashDumpFolder` in your `.wslconfig` it's the folder named there.) A crash of ViaProxy would have the login in it, and the tool deletes only its own folder. So the container forbids such a dump (`ulimits` in `compose.yaml`). In the rig none appeared when its Java was killed; without that limit one did, with a limit of 0 too. **If a run ended oddly, look into that folder all the same:** a file from the time of your run with `java` in its name is one, so delete it. Files from other times and of other programs aren't this tool's.

### Its log

ViaProxy logs to its console and to `logs/` in its own folder. That folder is in the container's memory and ends with it, and Docker keeps no log. Its console can hold the account's name, the server's address, chat, and in an error the whole answer of a login service. So the tool shows none of it as it comes: `src/filter.rs` has a list of the lines that may pass and rebuilds those from their numbers and known words. Everything else is only counted, as "a warning of such a kind". The tool takes Microsoft's page, the code, the login's end and the account's name only while it has asked for a login, each once, and the plugin's lines only with a word that it makes for each run. **So a run shows one page and one code, in step 4 above. Never enter a code at any other time.**

## What it writes

Into `target/s7-login/`:

- `summary-<time>.md`: the answers, without the account's name or IDs, the server's name or address, chat or players' names. A kick's words are in it, cleaned of all of those as far as the tool can recognise them.
- `raw-<time>.log`: the steps with their times, through the same filter. The code isn't in it.
- `build.log`: the image's build.

**Read both before you pass them on, delete them when you're done, and never commit either.** A kick's words are the server's own. Another player's name in them wouldn't be recognised, and **your account's own name can stay half readable**: the tool looks for the whole name and for it cut to 16 characters with a sign in front, as Floodgate cuts it, and a server can shorten or change it in other ways.

Whether a proxy such as Velocity stands in front of the server is **a guess**: from a proxy's own commands among those the server offers, from the wording of a kick, and from a change of world right after the join. No sign of one proves nothing.

## The network

- The translator's container calls Microsoft's, Xbox's, PlayFab's and Minecraft's login services, and the server you name. Resource packs are declined, so no pack's address is called. ViaVersion inside ViaProxy would also ask its own server for updates at every start; that name leads back into the container.
- It listens on `127.0.0.1:25582` alone, and the bot connects only there.
- **Over plain HTTP the login's Minecraft token crosses the network unencrypted.** Most servers have no certificate, so the first step of the join goes that way; the summary names it. The token holds the account's name and Xbox ID, which whoever listens in on the way can read. It's bound to a key that isn't sent, so it's of no use for a login by itself.
- Building needs the crates in `Cargo.lock`, ViaProxy 3.5.1 from GitHub and a Java image, both by the checksums the rig uses.

## What can go wrong at a real server

Most likely first. None of it could be tried with a real server or a real account; for 1, 3, 4, 6 and 11 the tool's own behaviour was tried on the rig.

1. The server doesn't take connections this way. ViaProxy speaks only the newest transport: TCP on the Bedrock port to find the server, then WebRTC over UDP. An older Geyser speaks only the old one, and a firewall may leave the TCP port closed. Step 3 finds this before any login.
2. The server isn't on Bedrock 1.26.70, the one version ViaProxy 3.5.1 speaks. The tool warns and tries.
3. The server is on ViaBedrock's list of servers that ban who joins this way. The tool respects the list and stops.
4. The account has no Xbox profile yet, belongs to a child, or lacks something else Xbox asks for. The tool names the known reasons. Logging in once at xbox.com mostly helps.
5. UDP doesn't get out of the container through the PC's router, and the join times out.
6. The server sends the bot to another address, which the tool doesn't follow, or into a lobby. A bot that is never moved on from the lobby has only the lobby's answers, and the summary can't know that it was one. **Or the game server throws the bot out, and the proxy puts it back into the lobby.** The connection goes on then, and the last world is the lobby again: go by the line for the world before it.
7. **The server asks for something first:** a password for its own login plugin, a captcha, rules to accept, a form. The bot answers nothing. It stands in a waiting room, whose answers aren't the game server's either, and may be kicked after a minute.
8. The server checks its players in a way the translator fails, and kicks it. The summary has the words.
9. **Microsoft stops a new spare account** and wants a phone number or another check (concluded, not seen). The tool only says that the login failed. Log in at xbox.com with it first.
10. Microsoft refuses the login: ViaProxy uses the Android game's own client ID, which is out of our hands.
11. **A server with a certificate:** the join goes over HTTPS then. That worked in the rig, with Geyser and a certificate only the rig trusts, and has never been tried with a real one.
12. The PC's clock is wrong by minutes, and the tokens count as expired.
13. The join is refused although the server answered a moment before: "the translator couldn't connect to the server (ConnectException)". The rig saw that once in 118 joins, and the cause isn't known. The login is deleted then, so start again; a second time in a row it's the server.

## The rig

`rig/run.sh` tries all of it without an account: a stand-in for Microsoft (`rig/Microsoft.java`) hands out made-up tokens with markers in them, on a network without a way out. It starts containers and refuses to run while another job has them.

```
bash rig/run.sh up all               # Paper, Geyser and the stand-in, and every case
bash rig/run.sh down proxied proxy   # the same server behind Velocity
bash rig/run.sh down second lobby    # and a second server, to be moved to from the first
bash rig/run.sh down secure https    # Geyser with a certificate
bash rig/run.sh down plugin neither  # Geyser as a plugin in the server, which refuses /geyser
bash rig/run.sh down
```

Its made-up login has a folder of its own, `target/s7-login-rig/`, and the rig refuses to start while `target/s7-login/account` exists: no test ever comes near a real login. It looks for that once, at its start, so don't start a real run while it's on. Each run's output is in a new folder under `target/s7-login-tests/`.

`bash rig/run.sh dump` is the control for the crash dumps, with programs that hold no login: it shows that the limit in `compose.yaml` holds, and that neither a limit of 0 nor Java's own switch does. It leaves dumps in `%TEMP%\wsl-crashes`; it names them, and you delete them.
