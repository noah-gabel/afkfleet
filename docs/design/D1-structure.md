# D1: structure and navigation

- **Status:** decided on 2026-12-23: option E, as the broad layout (see "What was decided"). The options, the reviews and the first recommendations stay below as the record of how it got there.
- **Date:** 2026-12-23
- **Prototype:** five clickable options with fake data, kept on the design track's local branch (`design/work`, folder `prototypes/`) and not in this repository: nothing of it ships. It builds into one HTML file that opens from the disk. Where this document names a file under `prototypes/`, it means that branch. Since 2027-01-01 all topics are one app there, with what was chosen alone.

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

**What that scale doesn't cover:** the Owner sees every bot of the fleet, and an Admin every Member's bot. Six friends with three bots each are 18 bots on the Owner's screen. So every option shows a person's own bots first and other people's apart, and must still work with 20.

## Who does what

| Who | How often | What they come to do |
|---|---|---|
| **A new friend** | Once | Connect with an invite, sign in with 2FA, say where the bots play, link a Minecraft account (Java or Bedrock), see the first bot start |
| **A normal user** | Daily, for a minute or two | See that every bot is online and what it's doing; see balance and inventory; start or stop; run a quick action ("sell now"); change what a bot does; read and send chat; take a bot over |
| **An admin** | Weekly, or when something is wrong | Invite a friend; approve a linked account; set who may use which bot; see why an agent is offline; read the audit log; add or edit a Minecraft server |
| **A script author** | Rarely, but for an hour | Write or change a script; check it; try it on a bot and read its log; make it available to others |

One person can be several of these. The owner is all four. There is no "script author" role today: writing a script needs an Admin's rights.

## What needs a place

| Thing | Who | How often |
|---|---|---|
| My bots and their state | everyone | every visit |
| One bot: what it does, its health, hunger, inventory, HUD values, chat, timeline, live view, takeover | everyone | every visit |
| Quick actions | everyone | often |
| What needs me: a bot's sign-in that ended, wrong 2FA codes on my account, recovery codes running low, a link waiting for approval | everyone | when it happens, and then it must not be missed |
| Choosing and setting up what a bot does (D3) | everyone | sometimes |
| Minecraft accounts: link, state, sharing | everyone | rarely |
| Minecraft servers: the saved list, presets | everyone picks one; admins edit | rarely |
| My own step modes; scripts and shared modes | everyone; admins | rarely |
| People: users, invites, rights | admins | rarely |
| Agents | admins | when something is wrong |
| The audit log | admins | when something is wrong |
| My profile: theme, password, 2FA, sessions, updates | everyone | rarely |
| The connection to the fleet's server | everyone, also before signing in | once |

## What all options share
These don't differ between the options, so they don't help to choose. Each is still open and gets its own question.

- **One word per thing.** "Servers" always means Minecraft servers. The fleet's own server is called "Connection" and moves out of the main navigation. It stays reachable before signing in.
- **Rare things leave the top level.** Profile, Connection and updates sit behind the user's name.
- **The admin's screens become one area,** "Admin", with its own inner navigation: People (users and invites), Agents, Audit log. A normal user never sees it. Hiding it protects nothing: the server decides who may read what, as today.
- **Servers are a saved list** with each server's icon, MOTD, ping, a version check and its preset (the brief's polish target). Who may read it is an open question: see "Conflicts with recorded decisions".
- **The audit log is a timeline:** grouped by day, an icon per kind of event, a plain sentence per event, with filters. An entry opens to show what today's table shows: the address it came from, the outcome and the details.
- **"What a bot does" has one working name, "Job",** until D3 decides. A person's own step modes stay theirs to edit, as today; scripts and shared modes are the admins'. Where both live is a question for D3.
- **Java and Bedrock bots sit side by side.** The edition is shown on the bot's page, in Accounts, while linking, and wherever two bots would otherwise look the same (a Java name and a Bedrock gamertag can be equal).
- **A bot that needs its person says so everywhere it appears,** with a second mark beside its state, and the things that need the person (the list above) have one fixed place.
- **The first run** (welcome, connect, sign in, "Where do your bots play?", link an account, ready) is the same in all. D6 designs it; here it's a stub.

## The options

### Option A: "Bots home"
The list of bots is the home screen, and a bot's page is the hub.

- **Navigation:** a short sidebar with **Bots**, **Accounts**, **Servers**, then **Workshop** and **Admin** for those who have them. The user's name at the bottom opens Profile and Connection. In a narrow window the sidebar shows only icons.
- **Home:** one large card per bot: its state, its job, health and hunger, the balance, and one or two quick actions right on the card.
- **A bot:** a click opens its page, with a way back.

**Good:** familiar; every bot readable by name at one glance; Start and Sell now one click from the home screen, with no way to hit the wrong bot; still reads well with 20 bots.

**Bad:** moving from one bot to the next goes through home; in a small window the navigation is icons without words, and the mark that something waits sits on a small icon; five cards don't fit at 800×600.

### Option B: "Bot rail"
There is no home. The bots themselves are the navigation.

- **Navigation:** a narrow rail at the left edge shows one tile per bot, with a state dot. Under them is **+** (add a bot), and at the bottom one **gear** for everything else.
- **A bot:** the app always shows one bot's page. Switching bots is one click and never needs a way back.
- **Everything else:** the gear opens a settings-like area with its own list.

**Good:** the bot's page is there when the app opens, chat box included; switching is one click; the best option for someone with exactly one bot.

**Bad:**
- It doesn't answer "are they all running?" in words. Bots are two letters and a dot, and a name is only in a tooltip.
- No total, no overview, and no place for the warnings today's Home shows.
- For an admin, the gear's area has three levels, and the audit log is three clicks away instead of one.
- It breaks first for the Owner, whose rail holds everyone's bots: about 10 tiles fit.
- "Opens on the bot you looked at last" needs something stored, which the app's rules don't allow today.
- It gains 8 px for the bot's page over A in a small window, and loses 150 px on every other screen.

### Option C: "Server board"
The place where the bots play is the frame, and everything about it is on one board.

- **Navigation:** a bar at the top names the server ("HugoSMP") and has three tabs: **Board**, **Activity** and **Setup**. There is no sidebar.
- **Board:** the server's totals, quick actions that go to one bot or to all, and the bots as rows. A click opens that bot beside the list; in a small window the list shrinks to a strip.
- **Activity:** what happened across your bots; for admins also the audit log.

**Good:** one line answers "is everything fine, and how much do we have?"; the preset has a natural home; switching bots is easy in a wide window; "Activity" is the word people look for.

**Bad:**
- "Sell now" and "Pay out now" are set to all bots by default, and in a wide window the same buttons stand on the screen twice. People will press the wrong one.
- A person with bots on two servers never sees all of them at once, and a bot shared with View only has no board at all: its server isn't told to that person.
- The server's name stands over Setup and the audit log, which belong to no server. In the prototype the audit log even lost the other server's entries.
- "Setup" hides the password, the accounts and the servers behind a word that sounds like something done once.
- The most to build: a stored activity feed, actions on several bots with partial results, totals that say how old they are.

### Option D: "Bots list" (the mix)
A's home, with the three things the reviews asked for.

- **Navigation:** A's sidebar, **always with words**. Under **Bots** it lists the person's own bots by name, each with its state and a mark when it needs its person; bots shared by others follow under a small heading. More than eight are reached through the home screen.
- **Home:** one line on top ("Online 2 of 3 · Together 136,76M · 1 bot needs you"), then the cards, those that need their person first, with the button that fixes it on the card ("Sign in again").
- **A bot:** one click from anywhere, as on B's rail, and by name.

**Good:**
- It answers the first question (all running? anything need me?) in words on the home screen and in the sidebar on every other screen.
- Switching is one click, as in B; a name is always written out; nothing has to be stored to open the app.
- It keeps the home screen for the warnings and for the Owner's long list, and the audit log at two clicks.
- It keeps the sidebar and the home screen the user already decided on (see the conflicts below), so the least has to be re-decided.

**Bad:**
- The sidebar takes 176 px at 800×600, so the bot's page gets 624 px there. That matters less than it sounds: by the app's own rule a bot's page stacks into one column under 848 px in every option.
- An admin with five bots just fits; about eleven entries fit in the sidebar at 600 px of height.
- With exactly one bot, the home screen is a detour. (The app could open on the bot then.)
- It is the least new of the four. If the app should feel like a new app, this doesn't.

### Option E: "Rail and list" (the user's combination)
The user's idea after seeing A to D (2026-12-23): B's rail and D's list as one thing. Not reviewed yet.

- **Navigation:** the left column belongs to the bots. Each bot has its **head** (the user's wish: the account's skin, in place of initials). In a wide window the column also shows each bot's name, state and job; in a narrow one, or when the person folds it with the button on top, it's a rail of heads with a state dot and a mark when the bot needs its person.
- **All bots** on top of the column opens D's overview: the summary line and the cards. The app opens there, or on the bot when the person has exactly one. Nothing is remembered between visits.
- **Everything else** (Accounts, Servers, Workshop, Admin, the person's name) sits at the column's foot, as words or as icons, never behind a gear.

**Good:**
- It holds D when unfolded and B's rail when folded, and the person chooses. Folded, the bot's page gets 744 px of an 800 px window.
- A head tells bots apart far better than two letters, to the person who knows their own skins.
- The overview keeps the place for warnings, and the first question is still answered in words on the first screen.
- The audit log stays two clicks away; nothing sits behind a gear.

**Bad:**
- **Heads need something new:** the skin comes from Mojang's skin servers, a new outside connection, and those have no head for a Bedrock account. So there are two kinds of pictures, and a drawn one must exist anyway.
- Folded, it has B's weakness outside the overview: no names, only in tooltips. Two bots with the default skin look the same.
- Two states of the column to design, build and polish instead of one.
- The fold isn't remembered after a restart unless the app may store a second thing (S92).
- Unfolded at 800×600, an admin's five bots and the foot just fit; "Add a bot" scrolls.

## Side by side
(E unfolded is D in every row but the room it takes: 208 px. E folded is B's 744 px with D's first screen.)

| | A: Bots home | B: Bot rail | C: Server board | D: Bots list |
|---|---|---|---|---|
| "Are they all running?" when the app opens | yes, by name | only dots and letters | yes, with a total | yes, by name, with a total |
| Clicks to a bot when the app opens | 1 | 0 if it's the one that opens, else 1 | 1 | 1 |
| Switching to another bot | 2 | 1 | 1 | 1 |
| Start a stopped bot from the first screen | 1 click | 2 | 2 | 1 click |
| Room for the bot's page at 800×600 | 736 px | 744 px | 800 px, under a strip | 624 px |
| Room for every other screen at 800×600 | 736 px | 584 px | 800 px | 624 px |
| Good up to | 20 bots and more | about 10 tiles | about 10 rows | 8 named, then the home screen |
| An admin's way to the audit log | 2 clicks | 3 clicks | 1 click, to a mixed feed | 2 clicks |
| Needs something new stored or sent | no | the last bot, a colour per bot | a feed, the bots' servers, actions on several bots | no |
| Conflicts with recorded decisions | Back | sidebar, Home, Back | sidebar, one scroller, Back, column switching | none found |

## What building the prototypes showed
Found while the first three were built (2026-12-23). The screenshots are made by `prototypes/scripts/shots.mjs`.

- **A:** five cards don't fit at 800×600. With the sidebar as icons, the count that says "something waits" is easy to miss. A bot's page also opens from Accounts, Admin and the audit log, so Back leads to where you came from.
- **B:** a bot whose Microsoft sign-in has ended has a green dot like any other. For an admin the gear's area has three levels, with 584 px left for the screen. The logo has no place.
- **C:** an admin with bots on two servers never sees all of them. The server's name is wrong for two of three tabs. The same quick actions stand on the screen twice. At 800×600 with a bot open it looks like B with a bar on top. A server without a preset has a bare list.

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-23. Both reviewed A, B and C; D came out of their reports.

**A friend who has never seen the app and can't code** (from 96 screenshots with the clicks that led to each, not from clicking; in the order B, C, A):
- **Ranking for a normal user in a small window: A, C, B.** A because looking, starting and selling take no click or one, with no way to hit the wrong bot. C is the fastest to read and the only one with the total. B is last because it's the only one that doesn't say in words whether all bots run; "with just one bot, I'd put B first".
- **What they'd change in A:** words on the menu; C's line on top; a jump from one bot to another; bots with a problem first, with the button that fixes it.
- **Words they didn't understand:** agent, preset, audit log ("History would do"), Take over ("do I play as the bot? does it stop its job?"), Pay out now ("to whom?"), Check balance ("it's already there"), Link an account ("I wanted 'add a bot'"), Setup, Connection, Workshop, and the dot in `.SpareAlt`.
- **Questions nobody answers:** "Every bot plays with an account of its own: do I have to buy a second one? Can I still play myself?" and "Will an admin have to approve my account?"
- **Numbers:** `120,50M` and `1.284` read the wrong way round beside English words.

**Architecture, security, and Java and Bedrock alike:**
- **Ranking: A with the bots in its sidebar, then A, then B, then C.** That mix is option D.
- Its findings on the options are in "Bad" above. Those on the shared parts are in the next two sections.
- **Checked and found right:** hiding Admin changes no protection; B's live data is cheap; "Connection" and "Servers" solve a real clash; the prototype requests nothing from a network.

## Conflicts with recorded decisions
Each of these is a decision of the user's in ADR-0020 or the threat model. A conflict isn't a veto; the user may change a decision. None is changed until they say so.

| Decision | What it says | Where D1 touches it |
|---|---|---|
| S75 | Only Admins read servers' settings; a list for everyone was rejected, because it shows where other people's bots play | "Everyone can read the saved servers." If Members get a list, it's a new, smaller answer: the name, icon, version check and preset of servers an admin published. Never an address, and never a row made from other people's bots |
| S92 | The app keeps exactly one thing on the PC: the theme | B's "the bot you looked at last", and the first run's "Where do your bots play?" |
| U91, U98 | A sidebar, with Profile in it and Log out at its foot | B and C drop the sidebar. All options move Log out behind the user's name |
| U35, U88 | Home is the dashboard, and where warnings can't be missed | B removes it |
| U111, S126 | One Back, in the frame | The prototype draws its own back links. Whichever option wins uses the frame's Back |
| U105, U113 | A bot's page stacks under 848 px, and widening never goes back to stacked | The prototype switches earlier, so its 800×600 pictures show two columns where the app would stack. C switches back and forth |
| S11, S54 | A bot's owner and its agent's name aren't told to everyone who sees the bot | The prototype's "Shared by sam" and "agent-2 went offline" on a bot's page |

## What this needs that doesn't exist
**Told to the user before they decide,** as the track's rules say. The build track delivers the bots' live facts (health, hunger, inventory, position); everything below is beyond that.

**In every option:**
- **A status question to a Minecraft server** (ping, MOTD, icon, version) is a new outside connection: nothing in the system asks a server for its status today. Someone has to ask: an agent (which already refuses internal addresses), the fleet's server, or the app. The icon is a picture a stranger's server chose and needs its own limits.
- **A servers list for everyone** (see S75 above): a permission, a route, and a name, an icon and a preset per server, none of which a server's settings hold today.
- **Quick actions:** a route, a permission, a limit, an audit entry, a message to the agent, progress and a result. **Who may press "Pay out now"** is open: a command that gives money away needs Manage today, a plain action only Control.
- **The audit log's filters** by person and by kind, and bots' names in its sentences (the log holds IDs).
- **The edition of an account** and its name in the game (`.Name` isn't a valid Minecraft name to the app today).
- **Three more states** than the prototype shows: paused (someone is playing on the account, which a takeover also causes), failed (banned, wrong version, crash loop), and "last known" while live updates are down.

**Only if chosen:**
- **An activity feed for normal users** ("what happened while I was away"). It can't be the audit log opened up: that holds addresses, other people's names and failed logins, and it has no sales, payouts or kicks in it. The bots' timelines exist only in the app's memory. A feed is a new stored thing with its own rights and retention.
- **Player heads** as bots' pictures: a fetch from Mojang's skin servers, which don't have Bedrock accounts' heads at all. That rules heads out as the thing that tells bots apart.
- **A stored "last bot",** and a colour or picture per bot that stays when bots are added (B).
- **Totals and actions over several bots** with per-bot rights, limits, audit entries and partial results (C).

## What the user said after seeing A to D
2026-12-23, in their words, shortened:
- D1 is "only the basic structure, where to find what". The items' textures, moving items in the inventory, the bot's page and its layout, and the animations are reworked later. (Yes: D4 and D2.)
- **A wish for D4:** moving items inside the app's inventory to move them on the bot.
- **A wish for the bots' pictures:** fetch the bot's skin and show its head instead of the short name.
- "I don't yet really like the full layout of the examples. I like the idea of a combination of bot rail and bot list": option E.

## Recommendation
**Option D, the bots list, or E, which contains it.** Between the two it's the user's taste: E adds the heads and the fold, and costs the skin fetch and a second state of the column.

Before the reviews this document recommended B. Both reviews ranked B third or last, for a reason the first draft got wrong: the first thing a person wants to know is whether all their bots are running and whether one needs them, and B is the only option that doesn't say it in words. B's advantage, one click to any bot, can be had in a sidebar that names the bots.

Why D:
1. It answers the first question in words, on the first screen and beside every other screen.
2. It makes the frequent actions (start, sell now, sign in again) one click from the first screen.
3. It needs nothing new stored and nothing new from the server beyond what every option needs.
4. It conflicts with none of the decisions already made, so the user re-decides the least.

What speaks against it: it's the least new of the four, and 176 px of sidebar is a lot of an 800 px window. If the user wants the app to feel new, the place to get that is the bot's page (D4) and the look and motion (D2), not the navigation.

**What only friends can show:** whether people find Profile behind their name, whether "Link an account" reads as "add a bot", and whether the sidebar's list is noticed at all.

## What was decided
On 2026-12-23, question by question. Each is in [decisions.md](decisions.md) with its reason.

| | Decision |
|---|---|
| D1-1 | The app is built and polished for 1 to 5 bots per person |
| D1-2 | **The structure is option E, "Rail and list",** accepted as the broad layout. Colours, textures and motion (D2) and the bot's page (D4) are decided separately |
| D1-3 | A server preset is switched on by each app user for themselves; what it adds shows only for them |
| D1-4 | A bot reads its preset's values (balance, stars) by itself, whoever has the preset on |
| D1-5 | A bot's picture is the head of its skin, fetched by the agent; a drawn head where there's none |
| D1-6 | Under "Servers" a Member sees the presets and their own bots' servers. S75 stays |
| D1-7 | An agent asks a Minecraft server for its icon, MOTD, ping and version |
| D1-8 | A feed across bots comes later, not in the first build |
| D1-9 | The column's fold is remembered on the PC, which amends S92 |
| D1-10 | "Add a bot", "Connection" and "Workshop"; the audit log keeps its name |

What the build track has to deliver for it is in [needs.md](needs.md).

## Carried to later topics
- **D2:** how the drawn head looks; the column's fold as motion; the mark for "needs you".
- **D3:** the word "Job"; what lives in the Workshop, and whether a Member's own step modes sit there; who may use a quick action that pays money out (Control or Manage).
- **D4:** whether a bot's row and card show money; health and hunger on the cards; numbers as the server writes them (`120,50M`) or in the app's own form; moving items in the app's inventory to move them on the bot (the user's wish); where the edition is shown.
- **D6:** what a new friend is told before linking: that a bot needs a Minecraft account of its own, and whether an admin has to approve it.
- **D7:** what "Take over" says before it's pressed, also to someone who owns only Bedrock.
- **D9:** where a person's switched-on presets are kept (the fleet's server or the PC).
- **When the UI is built:** the frame's one Back (U111) in place of the prototype's own back links; a bot's page stacking under 848 px (U105); Log out, which U98 put at the sidebar's foot and E puts behind the person's name; the place of the sign-in warnings (wrong 2FA codes, recovery codes running low), which is the overview.
- **Not reviewed:** option E was built after the two reviews. Its two states get reviewed with D2's and D4's prototypes, which sit inside it.

## How this will be tested
### Acceptance criteria
The structure is right when all of these hold, in both themes, at 800×600 and at 1100×720.

1. **The first screen answers the first question in words.** With two or more bots, the app opens on "All bots", which says how many are online and how many need the person. With exactly one bot it opens on that bot.
2. **Any bot is one click away from anywhere,** by its name when the column is open, by its head when it's folded.
3. **A bot that needs its person is marked** in the column in both of its states, on its card and on its page. The overview lists such bots first, with the action that fixes it where one exists.
4. **Folded, nothing is lost:** every entry of the column still has a name for a screen reader and a tooltip, and is reached by keyboard in the same order.
5. **The fold is remembered** after closing and opening the app. Before the button was ever used, the column is open from about 960 px of window width and folded below.
6. **The foot of the column** holds Accounts, Servers, the Workshop and Admin for those who have them, and the person's name, which opens Profile and Connection. Nothing sits behind a gear.
7. **Everything in Admin is at most two clicks from anywhere:** People, Agents, Audit log.
8. **A Member sees no Admin,** and under Servers only the presets and the servers of their own bots.
9. **Five own bots and one shared one fit at 800×600** with the column open; the foot never scrolls away. With twenty bots the list of bots scrolls and the foot stays.
10. **The words:** "Add a bot", "Servers" only for Minecraft servers, "Connection", "Workshop", "Audit log".
11. **A bot's picture** is its skin's head where one was fetched and a drawn head otherwise; a Java and a Bedrock bot of the same name can be told apart.

### The task a friend must manage without help
Given to a friend who has never seen the app, signed in as a normal user with three bots, one of them stopped and one whose sign-in has ended, in an 800×600 window:

> "Tell me how many of your bots are running. Start the one that isn't. One of your bots needs something from you: find out which and what. Then show me what a third bot has in its inventory."

**It's managed when** the friend does all four without a hint, in under two minutes, with at most two clicks that led nowhere. What they hesitate at and the words they stumble over are written down, whatever the outcome.
