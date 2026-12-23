# D1: structure and navigation

- **Status:** draft for review. Nothing here is decided except what [decisions.md](decisions.md) lists.
- **Date:** 2026-12-23
- **Prototype:** `prototypes/` (`README.md` there says how to run it and how to build the one HTML file).

## The problem
Today's app grew one screen at a time. Its sidebar has ten entries, grouped by what the server stores (modes, accounts, servers, agents) and not by what people come to do.

- **A normal user's frequent things are spread out.** "Is my bot online, what is it doing, do something now, read the chat" takes Home, then a bot's page, then scrolling.
- **Rare things take the same room as frequent ones.** "Server" (the address the app connects to) and "Profile" sit beside Home.
- **Two names collide.** "Server" is the fleet's own server; "Minecraft servers" is where bots play. A new friend can't tell them apart.
- **Half the sidebar is the admin's.** Five of ten entries, always open.
- **A lot more is coming,** and none of it has a place yet: jobs with background tasks and quick actions, health, hunger and the inventory, the HUD values (balance, stars), the live view, the takeover, server presets, Bedrock accounts and a first run.

D1 decides where things live and how people move between them. It doesn't decide how a single screen looks inside: that is D2 (look and motion), D3 (modes), D4 (the bot page) and the others.

## What the app is for
> Keep my few bots working on a Minecraft server, see what they have and what they earn, and step in when one needs me.

Everything else (accounts, servers, people, agents, the audit log, scripts) exists to make that possible, and is visited far less often.

**The decided scale** (D1-1): 1 to 5 bots per person. The window is often small, beside Minecraft: 800×600 is the minimum.

## Who does what

| Who | How often | What they come to do |
|---|---|---|
| **A new friend** | Once | Connect with an invite, sign in with 2FA, say where the bots play, link a Minecraft account (Java or Bedrock), see the first bot start |
| **A normal user** | Daily, for a minute or two | See that every bot is online and what it's doing; see balance and inventory; start or stop; run a quick action ("sell now"); change what a bot does; read and send chat; take a bot over |
| **An admin** | Weekly, or when something is wrong | Invite a friend; approve a linked account; set who may use which bot; see why an agent is offline; read the audit log; add or edit a Minecraft server |
| **A script author** | Rarely, but for an hour | Write or change a script; check it; try it on a bot and read its log; make it available to others |

One person can be several of these. The owner is all four.

## What needs a place

| Thing | Who | How often |
|---|---|---|
| My bots and their state | everyone | every visit |
| One bot: what it does, its health, hunger, inventory, HUD values, chat, timeline, live view, takeover | everyone | every visit |
| Quick actions | everyone | often |
| Choosing and setting up what a bot does (D3) | everyone | sometimes |
| Minecraft accounts: link, state, sharing | everyone | rarely |
| Minecraft servers: the saved list, presets | everyone picks one; admins edit | rarely |
| Scripts and custom modes | script authors | rarely |
| People: users, invites, rights | admins | rarely |
| Agents | admins | when something is wrong |
| The audit log | admins | when something is wrong |
| My profile: theme, password, 2FA, sessions, updates | everyone | rarely |
| The connection to the fleet's server | everyone | once |

## What all three options share
These don't differ between the options, so they don't help to choose. Each is still open and gets its own question.

- **One word per thing.** "Servers" always means Minecraft servers. The fleet's own server is called "Connection" and moves out of the main navigation.
- **Rare things leave the top level.** Profile, Connection and updates sit behind the user's name.
- **The admin's screens become one area,** "Admin", with its own inner navigation: People (users, invites and rights together), Agents, Audit log. A normal user never sees it.
- **Servers are a saved list** with each server's icon, MOTD, ping, a version check and its preset (the brief's polish target). Everyone can read it, because everyone picks a server for a bot; only admins edit.
- **The audit log is a timeline:** grouped by day, an icon per kind of event, plain sentences, with filters for the person, the bot and the kind.
- **"What a bot does" has one working name, "Job",** until D3 decides. Scripts and custom modes live in a "Workshop" that only script authors see.
- **Java and Bedrock look the same everywhere.** An account carries a small edition mark, and nothing else changes.
- **The first run** (welcome, connect, sign in, "Where do your bots play?", link an account, ready) is the same in all three. D6 designs it; here it's a stub.

## The options

### Option A: "Bots home"
The list of bots is the home screen, and a bot's page is the hub.

- **Navigation:** a short sidebar with **Bots**, **Accounts**, **Servers**, then **Workshop** and **Admin** for those who have them. The user's name at the bottom opens Profile and Connection.
- **Home:** one large card per bot: its state, its job, health and hunger, the balance, and one or two quick actions right on the card.
- **A bot:** a click opens its page, with a way back. The page has sections for the job, the inventory, the chat and the timeline.
- **For 1 bot:** home still shows one card.

**Good:**
- Familiar: it's today's app with the clutter removed, so nobody has to relearn it.
- Every bot's details are readable at one glance, without a click.
- It still reads well with 20 bots.

**Bad:**
- Every visit costs a click and a way back; moving from one bot to the next goes through home.
- The sidebar takes about 200 px of a small window (or collapses to icons, as today).
- The cards and the bot's page show the same facts twice, and both need polish.

### Option B: "Bot rail"
There is no home. The bots themselves are the navigation.

- **Navigation:** a narrow rail at the left edge shows one tile per bot, with its picture and a state dot. Under them is **+** (add a bot), and at the bottom one **gear** for everything else.
- **A bot:** the app always shows one bot's page, filling the window. Switching bots is one click on the rail and never needs a way back. The app opens on the bot you looked at last.
- **Everything else:** the gear opens a settings-like area with its own list: Accounts, Servers, Workshop, Admin, Profile, Connection.
- **For 0 bots:** the rail shows only **+**, and the page is the invitation to link an account.

**Good:**
- No click to reach what you came for, and the bot's page gets the whole window. That matters as the page gains the inventory, the HUD values and the live view.
- The rail takes about 56 px. Every bot's state stays visible on every screen, the settings included.
- The fewest things to learn: bots on the left, everything else under the gear.

**Bad:**
- No glance over all bots' details. The rail shows a state, not a balance or a job.
- It stops working at about 8 bots: the rail scrolls and the pictures look alike.
- Admins and script authors go through the gear each time, one click more than today.
- The tiles need a picture that tells bots apart. Player heads come from Mojang's skin servers, so that needs its own decision (see the open questions).

### Option C: "Server board"
The place where the bots play is the frame, and everything about it is on one board.

- **Navigation:** a bar at the top names the server ("HugoSMP") and has three tabs: **Board**, **Activity** and **Setup**. There is no sidebar.
- **Board:** at the top, the server's totals (the balance of all bots together, how many are online) and quick actions that go to one bot or to all. Below, the bots as a column of compact rows. A click opens that bot **beside** the list, so the others stay visible; in a small window the list shrinks to a strip.
- **Activity:** what happened while you were away, across all your bots: sales, payouts, kicks, restarts. For admins it's also the audit log.
- **Setup:** Accounts, Servers, Workshop, Admin, Profile, Connection.
- **For two servers:** the name in the bar becomes a switcher.

**Good:**
- The best overview: the totals, every bot and the open bot on one screen.
- The preset has a natural home. A HugoSMP user sees HugoSMP's actions and values first, which is what the brief's "the choice changes the navigation" asks for.
- "What happened while I was away" has its own place.

**Bad:**
- It's cramped at 800×600: two columns don't fit, so the list becomes a strip and the option loses its point there.
- The server as the frame is weight nobody needs while all friends play on one server, and it's awkward with bots on two.
- The most new things to build and polish: the totals, actions on all bots, the two-column bot page, the feed.
- Actions on all bots at once go against D1-1 (nothing is designed for acting on many bots).

## Side by side

| | A: Bots home | B: Bot rail | C: Server board |
|---|---|---|---|
| Clicks to my bot when the app opens | 1 | 0 | 1 |
| Switching to another bot | 2 (back, then the bot) | 1 | 1 |
| All bots' details at a glance | yes | no, only their state | yes |
| Room for the bot's page at 800×600 | 736 px (the sidebar as icons) | 744 px | 800 px, under a strip of tiles |
| Good up to | 20 bots and more | about 8 | about 10 |
| For a new friend | familiar | least to learn | most to take in |
| An admin's way to the audit log | 2 clicks | 3 clicks | 1 click |
| New things to build | few | some | most |

## What building the prototypes showed
Found while the three were built (2026-12-23), before any review. The screenshots are made by `prototypes/scripts/shots.mjs`.

**Option A**
- At 800×600 an admin's five cards don't fit: two rows show and the fifth card is cut off. Three bots fit.
- With the sidebar as icons, the count that says "something waits" sits on a small icon and is easy to miss.
- A bot's page also opens from Accounts, Admin and the audit log, so Back leads to where you came from and not always to Bots.

**Option B**
- **The rail can't show that an online bot needs its person.** A bot whose Microsoft sign-in has ended has a green dot like any other; only the gear gets a dot, and that doesn't say what waits.
- For an admin the gear's area has three levels: the rail, the list, then Admin's own tabs. At 800 px that leaves 584 px for the screen.
- The logo and the app's name have no place after the first run.

**Option C**
- **An admin with bots on two servers never sees all of them at once:** the board shows one server's bots, and the others are behind the switcher.
- **The server's name in the bar is wrong for two of the three tabs.** Setup belongs to no server, and the audit log is the whole fleet's.
- At 1100×720 with a bot open, the same three quick actions stand on the screen twice: for all bots and for this one.
- At 800×600 with a bot open, the totals and the actions for all bots have to go. The option then looks like B with a bar on top.
- A server without a preset has no totals and no actions, so its board is a bare list.

## Recommendation
**Option B, the bot rail,** with one thing taken from A if the reviews and the friends miss it: a first tile on the rail that shows all bots at a glance.

Why:
1. The decided scale is 1 to 5 bots. A rail holds that easily, and a home screen for three cards is a detour.
2. The window is small and the visits are short. B spends the least room on navigation and no click on getting there.
3. The bot's page is about to carry much more (inventory, HUD values, the job, the live view, the takeover). It should get the whole window.
4. It hides everything a normal user doesn't need behind one gear, which is what "a normal user must never feel the system underneath" asks for.

What speaks against it, and what the reviews and the friends' test must show: whether people find the gear, whether the missing overview hurts, and whether bots can be told apart on the rail.

This is a recommendation before anyone has clicked through the prototypes. It may change after the reviews.

## Open questions for the user
Asked one at a time, after the reviews.
1. Which option, or which mix.
2. Is the server preset chosen per app user or per fleet? (The brief proposes per user.)
3. May a normal user read an activity feed of their own bots, or does the audit log stay the admin's only?
4. What tells bots apart in a list or on a rail: the account's player head (fetched from Mojang's skin servers, so a new outside connection and a privacy question), a colour and initials we draw ourselves, or a picture the user picks?
5. The names: "Job", "Workshop", "Connection", "Admin", "People".
6. Where the saved servers live for a normal user: a top-level entry, or only inside a bot's setup.

## What this needs from the build track
Nothing new for the structure itself. Two of the open questions would, if answered that way:
- an activity feed for normal users needs the audit log (or the bots' timelines) readable by non-admins, filtered to what they may view;
- player heads need a fetch from Mojang's skin servers. The app's window can't make it (its CSP allows images only from the app itself), so the Rust side or the fleet's server would fetch them: a new outside connection either way.

Both go to the user before they decide, as the track's rules say.
