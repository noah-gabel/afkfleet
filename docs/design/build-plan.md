# The plan for building the new interface

- **Status:** proposed on 2027-01-01. Merging this file is the user's go. The Build session builds it, and moves what it starts into `Plan.md`.
- **In total: 75 pull requests, in eight stages.** After number 21 the new interface replaces today's. Numbers 23 to 75 bring what today's app can't do yet, one thing at a time.
- **What to build** is in [decisions.md](decisions.md), **what each screen needs** in [needs.md](needs.md), **where each part of today's app goes** in [from-todays-app.md](from-todays-app.md). This file only says in which order.
- **Not counted:** what `Plan.md` has already planned for Bedrock (G1 and after) and for the live view's way to the app. It goes first where it touches the same files.

## From today's app to the new one
**Recommended: both interfaces in `main`, side by side, with one switch that's set when the app is built.**

1. The new interface grows in a folder of its own, `packages/ui/src/next`. It uses today's tested layer under the screens: the calls to the server, the live updates, the session, the checks.
2. **Until number 21 a release contains only today's interface.** A check fails if anything of the new one is in a release's files. You look at the new one with `just dev-app`.
3. Number 21 turns the switch. That release changes nothing on the server, so the version before still works with it: going back means installing that one by hand, which number 21 tries once. Number 22 deletes today's screens once one release with the new ones has proved itself.
4. **The switch comes early:** as soon as the new interface can do everything today's can. What the server can't do yet isn't shown at all, not even greyed out.

**So `main` can be released on any day:**
- Before the switch, a security fix goes into the shared layer, or into today's screen and, where it's built, the new one.
- After it, a feature's server, agent and engine parts are merged first and nobody sees them. Its screen comes last and turns it on.
- Every server change keeps the last release's app and agent working. What it replaces goes one release later.
- Today's interface gets fixes only from number 1 on. **This changes `Plan.md` in one point:** the live view gets its room in the new interface (number 11), and no card on today's bot page.

**Not recommended:** a long-lived branch (it drifts away from `main`, and a fix has to be made twice), and replacing screen by screen inside today's app (every release in between would be half old, half new).

## The pull requests
**Each is one thing.** One that grows past about 2,500 changed lines with its tests, without generated files and pictures, is split, and the Build session says so. **●** changes shared types, the wire or the database, so it goes alone: no other pull request with Rust code is open beside it, only screens. "First" names what has to be merged before; "today's" means that the server can do it already.

### Stage 1: the new interface, with what the server can do today (22)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 1 | Two interfaces and the switch, with its ADR and the check on releases | `just dev-app` can open an empty new window; a release is as before | – |
| 2 | The look: colours, text sizes, buttons, fields, lists | A page with every part, light and dark | 1 |
| 3 | Windows, menus, "?" and motion, with an "off" for tests | The same page: open, close and turn each around | 2 |
| 4 ● | **Server:** whose a bot is, whether it was ever online, who the Owner and Admins are (D6-28) | Nothing yet | – |
| 5 | The frame: the bots' column, Back, one notice on top, the start and error pages, updates | Your real bots in the new column | 3, 4 |
| 6 | The overview with its cards | Health, hunger, state, Start and Stop for each bot, and which one needs you | 5 |
| 7 | A bot's page: head, band and rooms, why it isn't online, where it plays | Open a bot, start it, move it to another server | 5 |
| 8 | The Inventory room | What a bot carries, live, and each item's window | 7 |
| 9 | The Job room, with today's modes as jobs | Change a bot's job; its timeline; for Admins the script's log and "What a bot sees" | 7 |
| 10 | The Chat room, without kinds yet | Read and write in the new chat | 7 |
| 11 | The Live view room | Watch through the bot's eyes, and the map | 7, the live view's way (`Plan.md`) |
| 12 | Servers, for Admins | The fleet's servers, kick messages and player lines in windows | 5 |
| 13 | Accounts: the short list and the account's window | Share a bot, sign in again, remove or leave | 5 |
| 14 | Admin: people, invites, approvals | Invite and approve somebody | 5 |
| 15 | Admin: machines and the audit log | Add a machine, and look up who did what | 5 |
| 16 | Workshop: the list, and jobs made of steps | Make and save a job from steps | 5 |
| 17 | Workshop: the script editor | Everything today's editor can do, in the new look | 16 |
| 18 | Profile: password, 2FA, sessions, theme, connection, this PC's textures | "Like Windows", "Light", "Dark"; sign out another PC | 5 |
| 19 | The door: invitation, sign-in, 2FA, recovery codes | Sign in, and accept an invitation | 3 |
| 20 | "Add a bot", the greeting and the start card | Link an account and get a bot online | 9, 13 |
| 21 | **The switch,** with the friends' guide | **The next release is the new app** | 1 to 20 |
| 22 | Today's screens are deleted | Nothing | 21, and one release |

### Stage 2: jobs, background tasks and quick actions (12)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 23 ● | **Shared types:** what a job declares (ten controls, tasks, quick actions, sentences, counters) | Nothing yet | – |
| 24 ● | **The wire:** a bot's setup, turns, presses, counters, a try | Nothing yet | 23 |
| 25 | **Script engine:** settings, sentences and counters in a script; a pause, a turn, a press | Nothing yet | 23 |
| 26 | **Agent:** one job and its tasks take turns | Nothing yet | 24, 25 |
| 27 | **Agent:** when a turn comes (inventory full, every so often, from an amount), and "off its spot" | Nothing yet | 26 |
| 28 ● | **Server:** each bot's setup is stored, and today's modes come along | Nothing yet; every bot goes on | 24 |
| 29 | **Server:** read and change a setup, press a quick action, with the rights | Nothing yet | 28 |
| 30 ● | **Server:** schedules, each task's last run, today's numbers | Nothing yet | 29 |
| 31 | AFK, Click-farm, Mine, Place and Eat as jobs of ours, tried on a test server | Nothing yet | 27 |
| 32 | Setting a job up in the app, with the time picker | Give a bot "Mine" and choose the blocks, without a script | 9, 29, 31 |
| 33 | Background tasks, quick actions, the status line, today's numbers | Switch on "Eat"; see what a job did today | 30, 32 |
| 34 | "What it sent and read", and error IDs (server and app) | See what a bot typed; find a fault by its ID | 33 |

### Stage 3: server presets, with Sell, Auction and Pay out (12)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 35 ● | **Shared types:** a preset's form, and HugoSMP's | Nothing yet | 23 |
| 36 ● | **Server and wire:** the shipped preset finds its bots | Nothing yet | 35 |
| 37 | **Agent:** reads a preset's values from the sidebar (its reader exists) | Nothing yet | 36 |
| 38 | Values in the app, and the preset's window | Balance on every card, "Together", stars, ping and play time on the page | 6, 7, 37 |
| 39 | **Agent and our jobs:** Sell, Auction and Pay out, and a payout nobody knows the end of | Nothing yet | 30, 31, 36 |
| 40 | Sell, Auction and Pay out in the app | **Let a bot sell sweet berries and pay out every two days** | 33, 39 |
| 41 ● | **Server and agent:** an Admin's corrections; a job that doesn't fit waits | Nothing yet | 39 |
| 42 | Corrections in the app | Put a renamed menu right with one press | 38, 41 |
| 43 ● | **Server:** presets of one's own, shared, with versions | Nothing yet | 36 |
| 44 ● | **Server and agent:** a look at the sidebar and at a menu | Nothing yet | 26, 36 |
| 45 | The preset maker | Make a preset for another server by pointing at it | 42, 43, 44 |
| 46 ● | Suggested replies and commands (server and app) | Accept a new command with one press | 45 |

### Stage 4: the chat's kinds (4)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 47 ● | **Shared types:** "what is this line", in one place for scripts and the chat; kinds and looks | Nothing yet | 35 |
| 48 ● | **Server:** each line's kind, the three layers of looks, looking further back | Nothing yet | 47 |
| 49 | Chips, colours and folds | See payments alone; adverts are one line | 10, 48 |
| 50 | "Show lines like this as …", for oneself and for the fleet | Change a kind by pressing a line | 49 |

### Stage 5: the first run and this PC (5)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 51 ● | **Server:** confirming 2FA signs in; new recovery codes | Nothing yet | – |
| 52 ● | **Server:** 10 accounts each, a limit per person, who refused a link | Nothing yet | – |
| 53 | **The app on this PC:** finds the launchers and their instances, and starts one | Nothing yet | – |
| 54 | **The app on this PC:** the local port, with "Test it" | Nothing yet | – |
| 55 | The guide's "Your Minecraft", new recovery codes, limits | Set up your Minecraft once and test it | 18, 20, 51 to 54 |

### Stage 6: playing as a bot (8)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 56 ● | **Shared types and the wire:** a game, its end and its result | Nothing yet | 24 |
| 57 | **Agent:** the connection to the server is ours (P18.8, T1). It changes every bot's connection | Nothing, but your check with a real account comes before the merge | 56 |
| 58 | **Agent:** what the server sent is kept for a game that joins (T2) | Nothing yet | 57 |
| 59 | **Agent:** the game plays and gives the bot back (T3) | Nothing yet | 58 |
| 60 | **Agent:** the job waits, and goes on afterwards (T4) | Nothing yet | 27, 59 |
| 61 ● | **Server:** who plays, "Take it back", rights, the tunnel | Nothing yet | 56 |
| 62 | **The app on this PC:** the tunnel from the port to the server | Nothing yet | 54, 61 |
| 63 | "Play as this bot" in the app | **Walk your bot with your own Minecraft and give it back** | 55, 60, 62 |

### Stage 7: making a job (4)

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 64 ● | **Server:** a job's declared parts, the last version, who has it, what a save would change; only Admins and the Owner make jobs | Nothing yet | 29 |
| 65 | "What friends see", with the live preview | Make a job with settings and buttons of its own | 17, 33, 64 |
| 66 | **Server and agent:** a try on one's own bot | Nothing yet | 27, 64 |
| 67 | "Try it", and the window before a save | Try a job before others get it | 65, 66 |

### Stage 8: single things, each on its own (8)
Any of them can come earlier once its "first" is there.

| Nr. | Pull request | What you can see or do after it | First |
|---|---|---|---|
| 68 | The game's own hearts and items, from this PC's Minecraft | Real textures as in your prototype file | 8, 18 |
| 69 ● | Bots' heads from their skins (agent, server, app) | Each bot's real face | 6 |
| 70 ● | A server's icon, text, ping and version (agent, server, app) | Servers look as in Minecraft's own list | 12 |
| 71 ● | The audit log by person and with bots' names, "Who may use whose bots", a server's last kicks (server and app) | See everything one person did | 12, 15 |
| 72 ● | **Server and agent:** moving an item, first tried on a test server | Nothing yet | 27 |
| 73 | Moving items in the app | Drag an item to another slot | 8, 72 |
| 74 ● | **Server:** what works on Bedrock, and two bots of one Microsoft account | Nothing yet | 35, Bedrock's G1 (`Plan.md`) |
| 75 | "What works here", and the warning before the second bot starts | Know before you start what a Bedrock bot can do | 12, 32, 74 |

## What can run side by side
Four lanes that share no files. **Inside a lane one at a time, except the screens: up to three at once,** each in its own folder with its own route and its own row of pictures (number 1 makes that possible).

| Lane | Its files | Its numbers |
|---|---|---|
| **Screens** | `packages/ui/src/next`, a folder for each place | 1 to 3, 5 to 22, 32, 33, 38, 40, 42, 45, 49, 50, 55, 63, 65, 67, 68, 73, 75 |
| **Server** | `fleet-server`, `fleet-api-types`, `fleet-client`, and the app's list of calls, so a screen finds its call ready | 4, 28 to 30, 34, 36, 43, 46, 48, 51, 52, 61, 64, 71, 74 |
| **Agent and engine** | `fleet-script`, `fleet-runtime`, `fleet-mc`, `fleet-agent` | 25 to 27, 31, 37, 39, 57 to 60 |
| **This PC** | Modules of their own in `apps/desktop/src-tauri` | 53, 54, 62 |

- **A ● makes the other Rust lanes wait.** The Build session merges its shared part first where it can, and the rest then runs beside the others.
- **In no lane:** 23, 24, 35, 47 and 56 are shared types and the wire; 41, 44, 66, 69, 70 and 72 touch the server and the agent at once. The other Rust lanes wait for them too.
- **34, 46, 69, 70 and 71 bring a small screen of their own,** so nobody else changes that place meanwhile.
- **"Server" and "This PC" share one file,** the app's list of calls: they merge one after the other.

**In practice:**

| Step | Screens | Beside it |
|---|---|---|
| A | 1, 2, 3 | 4, then 23 and 24 |
| B | 5, then 6 to 18, three at a time | 25 to 27 and 31 in the agent's lane; 28 to 30 in the server's |
| C | 19, 20, 21 | 35 to 37, then 39 |
| D | 22, 32, 33, 38, 40, 68 | 47 and 48; 53 and 54 |
| E | 49, 50, 42 | 41, 43, 44, 51, 52 |
| F | 45, 55, 65 | 56 to 61, 64 |
| G | 63, 67, 73, 75 | 62, 66, 69 to 72, 74, 46, 34 |

## What comes late because the friends' test could still change it
What the friends find goes into this table and into the numbers named here. Nothing else waits for them.

| Their task | Could change | So |
|---|---|---|
| 1, get in | 19, 20, 55 | The last screens before the switch |
| 2, give a job | 32, 33, 40 | After the switch. What's under them (23 to 31, 39) stays the same |
| 3, read the chat | 49, 50 | After the switch. 10 is only the plain chat |
| 4, fix it | The sentences and buttons of 6 and 7 | Built early, with every sentence in one file, and put right before 21 |
| 5, play as a bot | 63 | Nearly the last |

**Safe to start now:** 1 to 5, 8, 9, 11 to 18, and everything in the lanes of the server, the agent and this PC. Jobs are made by Admins alone, so stage 7 waits for what the user finds and not for the friends.

## What only the user can do
- Merge each pull request, and look at the new interface in `just dev-app` before number 21.
- Check number 57 with a real account before its merge (`just test-real-account`).
- Start the first real launcher for 53, and the first real game for 63.
