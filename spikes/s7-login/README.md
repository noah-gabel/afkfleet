# S7, work package 1: one visit with a real Bedrock login

A throwaway tool of spike S7 ([`docs/spikes/S7.md`](../../docs/spikes/S7.md), Plan.md P18.43). It joins one server once with a real Bedrock account, through ViaProxy and the spike's plugin, stays two minutes, leaves, and writes down whether the server answers the plugin's question. It's part of no release.

**Only the user runs it.** No session ever starts it against Microsoft or a real server: those try it on the rig alone ([`rig/`](rig/), [`spikes/s7-bedrock`](../s7-bedrock/)). The user made three real logins with it on 2026-12-28. Microsoft's part worked each time, and the server kicked the bot before it was in the world ([`docs/spikes/S7.md`](../../docs/spikes/S7.md)).

## Before you start

- **You must be allowed to do this on that server.** Many servers forbid bots and changed clients, and some ban for them. Read its rules or ask its team. By default the tool does nothing to look like a person or to get past a server's checks: the login names its device "afkfleet bot", which the server can read. With `--no-device-label` that isn't so (next point). ViaBedrock fills in the rest, and that calls it a Windows PC with a mouse.
- **With `--no-device-label` the login doesn't say that a bot joins.** In place of our name stands ViaBedrock's fixed text for a device, the name of a PC's mainboard. It isn't a statement about the real device. Nothing else changes, and the tool says at its start which of the two it sends. The user ordered the switch for one login, on a server whose team had allowed the bot.
- **Use a spare account you can afford to lose.**
- Docker Desktop must run, with about 10 GB of memory free.
- **Don't let the PC sleep or hibernate during a run,** and start no rig run (`rig/run.sh`) beside it: both use the same container's name, and the rig would end the real run.
- **The first run is best without `--menu` and without `--keep`.** It answers the question, holds nothing that could be sold, and leaves no login behind.

## Running it

In this folder:

```
cargo run --locked -- --server mc.example.com
```

The port is 19132 unless you add one (`mc.example.com:19133`). In a fresh worktree cargo compiles the tool first, and only then does it say its first line. What happens:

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

ViaProxy logs to its console and to `logs/` in its own folder. That folder is in the container's memory and ends with it, and Docker keeps no log. Its console can hold the account's name, the server's address, chat, and in an error the whole answer of a login service. So the tool shows none of it as it comes: `src/filter.rs` has a list of the lines that may pass and rebuilds those from their numbers and known words. Everything else is only counted. A warning or an error is counted under a name of the tool's own, such as "unknown sound": `src/kinds.rs` has the names, and beside each the fixed words of the lines it stands for and their place in the translator's source. What changes in a line, such as a name or an address, goes nowhere. A warning that fits none is "a warning of another kind". The tool takes Microsoft's page, the code, the login's end and the account's name only while it has asked for a login, each once, and the plugin's lines only with a word that it makes for each run. **So a run shows one page and one code, in step 4 above. Never enter a code at any other time.**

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

## What the login says

ViaBedrock's login, with these put right by the spike's plugin (`Current.java` in [`s7-bedrock`](../s7-bedrock/)), as ViaBedrock had them outdated or wrong:

- **The server's address** has the scheme and the port twice (`http://mc.example.com:19132:19132`), as the game writes it. The scheme is the one the server really answered on.
- **`SelfSignedId` is empty,** as the game sends it.
- **There's no `IsEditorMode` and no made-up `Certificate`:** the game sends neither.
- **Before the login,** the question for the server's status says which version and protocol ask. It doesn't name a platform.

Everything else stays as ViaBedrock has it: device, skin, settings, the claims' order. `claims/rig/points.json` holds the game's form of each point, and the rig holds our login against it.

## What can go wrong at a real server

Most likely first, as it was thought before any real login. The user's three on 2026-12-28 all ended with a kick before the world, which is 8. For 1, 3, 4, 6 and 11 the tool's own behaviour was tried on the rig.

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
11. **A server with a certificate:** the join goes over HTTPS then. That worked in the rig, with Geyser and a certificate only the rig trusts.
12. The PC's clock is wrong by minutes, and the tokens count as expired.
13. The join is refused although the server answered a moment before: "the translator couldn't connect to the server (ConnectException)". The rig saw that once in 118 joins, and the cause isn't known. The login is deleted then, and the tool never tries again by itself. **Starting it again is another login:** if you were told to make one login, stop here and report. If not, try once more; a second time in a row it's the server.

## The real game's login beside ours

A tool of its own, in [`claims/`](claims/) (Plan.md P18.45). It takes **one** login of Minecraft for Windows on this PC, writes down which claims the login has and whether they're the same as our translator's, and ends. It needs no spare account, joins no server and passes nothing on. **Only the user runs it with the real game.** Every try before that was with made-up logins.

**Where it listens.** The game finds the listener on `127.0.0.1` (TCP). The connection itself (WebRTC, over UDP) can't come from there: a program that has bound another address of the PC's can't send to `127.0.0.1`. So that part listens on the address of Docker's and WSL's own network adapter, which only this PC has. It takes only the two names that WSL gives this adapter, and never the address from which Windows reaches the outside. The tool finds the address by itself, gives it to Docker for that one start, and says it to nobody: not on the screen, not in the report, not in a file. If it doesn't find exactly one, it says so and starts nothing.

### Running it

- **The game must be Minecraft 26.70 or 26.71.** Its title screen shows the version. The listener says that it's a server of 1.26.70. 26.71 worked too, on 2026-12-29: it has the same protocol, 2259.
- **Docker Desktop must run.** If the PC slept since you started it, restart it first: its clock can be wrong after that, and the listener then turns a good login down.

In PowerShell, in the repository's folder:

```
node spikes/s7-login/claims/run.mjs
```

1. Wait until it says **Ready**. The first time it builds its image, which takes some minutes.
2. In Minecraft: Play, Servers, Add Server. Any name, the address `127.0.0.1`, the port `19132`. Join it.
3. The game may say that it doesn't know this server or that the connection isn't secure, because the listener has no certificate and makes itself a new key at each start. For `127.0.0.1` you can go on. (From Mojang's guide for servers; not seen.)
4. The game is disconnected with "Read. You can close this." If it says "That login couldn't be read", the tool says what kind of fault it was.
5. The tool says where the file is: `target/s7-claims/login-<time>.md`. **Read it yourself first,** strike what you don't want to say, and only then pass it on. Remove the server from Minecraft's list again.
6. If it names a firewall rule that Windows made, remove it with the line it shows ([below](#if-windows-asks-about-the-firewall)).

Ctrl-C stops it at any time, also while it builds. If the listener ran by then, the tool still takes some seconds to end its container and to look at the firewall. By itself it ends after one login, or after half an hour (the exception: five minutes).

### If the game doesn't get through

The last thing the tool says shows how far the game came:

- **Nothing after "Ready":** the game never asked. A Minecraft that is still an app from the Microsoft Store of the old kind may not reach any address of its own PC, and then no address helps. Don't use the exception for that.
- **The game looked whether the server is there, and no more, though you joined it:** the game has probably updated itself to a version after 26.71 and calls the server outdated. (From reading; not seen.) Then this listener is too old for it, and no other address changes that.
- **"The listener turned the game's offer … down":** the game's token is valid for a certain time only, and the listener looks at that by Docker's clock, to the second. Restart Docker Desktop and run it once more. If it says again that the token isn't valid at this time, restart the PC, as restarting Docker Desktop alone may not set its clock right. If it's turned down without a word on the clock, the reason is another one, and the tool doesn't know which. The exception helps with none of this.
- **The game asked to join and wasn't turned down, but nothing connected:** the connection's own part didn't come through on that address. For this alone there's the exception.

**The exception** opens that part on your home network's address, for one run. The user allowed it under these conditions:

> - I start it myself with a separate option, never as the default.
> - It takes one login and then ends by itself, after five minutes at the latest.
> - It only listens on my home network's address, never on all addresses, and opens no port on the router.
> - If Windows asks about the firewall, tell me beforehand what to click. Any rule it makes is removed afterwards.
> - The address never goes into the report, git or the PR.

```
node spikes/s7-login/claims/run.mjs --open-to-my-home-network-once
```

It says what it opens and for how long, and waits for `yes`. Nothing else turns it on, and the tool never takes it by itself. The home network's address is the one from which Windows reaches the outside, and its adapter has to be one that Windows calls a physical one; over any other it starts nothing.

**Switch every VPN off first.** A VPN whose adapter passes for a real card would be taken for your home network, and the tool can't tell the two apart. It asks you before it opens anything.

After one run it refuses the next, in every worktree of this repository: the note of it lies in the git folder they share.

### If Windows asks about the firewall

Docker's program `com.docker.backend.exe` holds the port, so Windows may ask whether "Docker Desktop Backend" may be reached from public and private networks. If it already has a rule for that program, it doesn't ask.

- **Click Cancel,** in both ways of running it. The game is on this PC, and what a PC sends to one of its own addresses never passes the firewall. Nobody else has to get in.
- **Cancel leaves rules too:** usually two that block Docker, one for TCP and one for UDP. They'd keep other devices from every port of Docker's later on. The tool compares the rules before and after its run and shows the line that removes exactly the new ones, for a PowerShell opened as administrator. It changes no rule itself.
- **If you answer Windows only after the run has ended,** the tool can't see it any more. This shows all rules for Docker and changes nothing; remove only what you know is new:

```
Get-NetFirewallApplicationFilter | Where-Object Program -like '*\com.docker.backend.exe' | Get-NetFirewallRule | Format-List Name, DisplayName, Action, Profile
```

### What's in the file

- **For each claim of the client data:** its name, its type, its format in words such as "a uuid, version 4" or "a whole number, 0 to 20", lengths as one of four classes, and whether it's missing, extra, the same or different beside ours. **Values for two claims alone: `GameVersion` and `ServerAddress`.**
- **"Same" says something too:** ours can be looked up, so whoever reads "same" beside a language or a setting knows it.
- **"Different" can say as much.** Where a claim has only two values, it tells the other one: "different" beside `PremiumSkin` means a bought skin, as ours says no. The report names these claims in part 2 (the yes/no ones, and `ArmSize`). Where a claim has a few values, "different" narrows it down.
- **Strike a claim in both places:** in the table, and in the lists above it.
- **A claim's name** isn't shown if it's also a value in the login, or looks like a number or an ID. Another person's player name as a claim's name would be shown. No claim is known to have one.
- **The names, types and formats in the login's other tokens,** without a value. That part wasn't ordered; strike it if you don't want to pass it on.
- **The HTTP requests before the login** (part 4): how each request is built, the name of each header, the fields of its body, in their order and beside our translator's, with types and formats. No value at all, not even a version. Strike it if you don't want to pass it on.
- **The way up to the login** (part 5): the packets by name and order, with the protocol version.

### What happens to the login

- **The listener never writes it down and sends it nowhere.** It's a small program on the libraries of Geyser's own build, and Geyser itself isn't started: no server, no log, no debug mode. It reads the login in memory, writes the report, and its container ends seconds later. The container's network leads nowhere outside this PC. What's left is Docker's own virtual machine: it answers, and refused every port the rig tried. A port that another container opens on `127.0.0.1` can't be reached through it. One that's open on all addresses perhaps can; the rig doesn't open such a port, so that wasn't tried. Nothing in the listener looks for any of these. Its file system is read-only, Docker keeps no log of it, and it makes no dump of its memory and has no swap file.
- **What keeps values out of the report is how it's written:** only from names, types and formats, and the two values you allowed. Before it writes, the listener also looks through the finished text for the login's values, and writes nothing if it finds one. That's a second net, for whole values: it misses one of under 6 characters, one of 6 to 11 letters and nothing else (many player names are like that), a part of a value, and one in another form, such as base64.
- All that comes out of the container is a fixed word at a time ("ready", "the login arrived", the kind of a fault). The tool shows no other line.
- **No address of this PC is in the report.** The listener refuses to write one that has the address it told the game. Docker Desktop's own logs may name the address it opened a port on; this tool doesn't write those.
- **On the way from the game to the container the first step is plain HTTP,** with the login's Minecraft token in it. It doesn't leave the PC, but another program with administrator's rights could read it there, as it could read the game itself.
- **Windows may write parts of any program's memory into its page file,** and hibernation writes all of it to the disk. Don't let the PC sleep during a run.
- A real run and a run of the rig have separate folders. Each says in its file `kind` which it is, and the listener refuses the rig's made-up login in a real run, and any other login in a run of the rig.

### Its tests

```
node --test spikes/s7-login/claims/adapters.test.mjs spikes/s7-login/claims/run.test.mjs spikes/s7-login/claims/rig/rig.test.mjs
node spikes/s7-login/claims/rig/run.mjs image all            # made-up logins, with a mark in their values
node spikes/s7-login/claims/rig/run.mjs ours keep image compared   # our translator's own login, as the baseline
node spikes/s7-login/claims/rig/run.mjs points label         # the six points in the game's form, and the login without our device's name
node spikes/s7-login/claims/rig/run.mjs adapter              # the same login by the user's own way
node spikes/s7-login/claims/rig/run.mjs down
```

**What has no mark in a made-up login:** the yes/no values, the words `alg`, `typ` and `kid` of the tokens, and `AuthenticationType`. The search can't look for a "true". That's no hole: they go through the same lines of code as the values beside them that have one. What the report does tell of a yes/no value stands above, and the others say how a token is signed and what kind of login it is, not whose. `rig.test.mjs` holds the list.

All but the first start containers and refuse to run while another job has them. **Nobody joins from Minecraft while the rig runs:** the second half of `adapter` is a real run, so the listener would take a real login there, and its report would lie in the rig's folder. The rig stays on `127.0.0.1` and in Docker's own networks, but for `adapter`: there the tool finds the address of Docker's and WSL's own adapter as it does for the user, and our translator's login goes there from a program on Windows, once as a run of the rig and once as a real run, by the user's own start. That one's report goes into a folder of the rig's, never into `target/s7-claims/`; only another program can name a folder, the command line can't. A container can't reach that address, so that program stands in for the game's own network part. Whether the game itself takes that way, only the user's run shows. `claims/baseline.json` is our translator's login from the rig: names, types, formats, and digests of what our translator made up there.

## The rig

`rig/run.sh` tries all of it without an account: a stand-in for Microsoft (`rig/Microsoft.java`) hands out made-up tokens with markers in them, on a network without a way out. It starts containers and refuses to run while another job has them.

```
bash rig/run.sh up all               # Paper, Geyser and the stand-in, and every case
bash rig/run.sh down proxied proxy   # the same server behind Velocity
bash rig/run.sh down second lobby    # and a second server, to be moved to from the first
bash rig/run.sh down secure https    # Geyser with a certificate
bash rig/run.sh down plugin neither  # Geyser as a plugin in the server, which refuses /geyser
bash rig/run.sh up kinds lively busy # which kinds of warnings come, at a stay of half an hour too
bash rig/run.sh down
```

Its made-up login has a folder of its own, `target/s7-login-rig/`, and the rig refuses to start while `target/s7-login/account` exists: no test ever comes near a real login. It looks for that once, at its start, so don't start a real run while it's on. Each run's output is in a new folder under `target/s7-login-tests/`.

`bash rig/run.sh dump` is the control for the crash dumps, with programs that hold no login: it shows that the limit in `compose.yaml` holds, and that neither a limit of 0 nor Java's own switch does. It leaves dumps in `%TEMP%\wsl-crashes`; it names them, and you delete them.
