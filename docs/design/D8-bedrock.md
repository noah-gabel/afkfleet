# D8: Bedrock accounts

- **Status:** decided, 2027-01-01 (D8-1 to D8-10): option C, "What works here", built into the app's own screens with Java and Bedrock bots in one fleet (T-11). The user has looked at it there and approved its look (D8-10).
- **Every server in this document is made up,** Lantern Vale and the others, and so is every bot's name. No example here is about a real server, and none has a real date.
- **Date:** 2026-12-29
- **Builds on:** T-7, T-8 and T-9 (Bedrock is in the big release; its first version has no anvils, no signs and no windows with buttons, and no playing and no live view), the build track's plan [ADR-0067](../adr/0067-bedrock-accounts-through-a-translator.md), [D1](D1-structure.md) ("Add a bot", a bot's picture: D1-5), [D6](D6-setup.md) (linking an account at Microsoft, the account's sentence, a Member's limit: D6-21, D6-23, D6-29), [D9](D9-presets.md) (a preset holds a server's address and its texts), [D3](D3-modes.md) (jobs), [D4](D4-bot-page.md) (the edition stands on every bot: D4-7), [D5](D5-chat.md) and [D7](D7-view-and-takeover.md) (what chat, the view and playing lose on a Bedrock bot), and the build track's spike [S7](../spikes/S7.md).
- **Prototype:** `prototypes/`: option C in the one app, with the Bedrock bots beside the Java ones and always on a made-up server. Option A is taken out.

## The problem
The wish is that a Bedrock account is added and used like any Java account: the same page, jobs and presets. Mostly that holds, because to the app a Bedrock bot is the same bot behind a translator. **But it differs in ways a person has to know before they're bitten,** and nearly none of them is visible on a bot that works:

1. **It can't open every window.** Chest menus work, with items that are clicked like buttons too. Anvils, signs and windows whose buttons aren't items don't, in the first version (T-8): a server's popup forms, the stonecutter, the loom, the enchanting table. A job that needs one can't run.
2. **It doesn't fit every server.** The server needs a door for Bedrock players. A menu that keeps what's put into it works only on a server built on Paper, which only trying shows. Worlds through Xbox friends or Realms don't work at all (ADR-0067).
3. **The owner can't push it aside.** Somebody who joins with Bedrock on the same account is turned away while the bot is on, and the bot hears nothing of it. On Java the bot steps aside, or the person is refused, depending on the server (D6-29).
4. **A kick in words nobody knows stops it.** A Java bot tries again; a Bedrock bot stops and asks, because the app can't tell a ban from a restart there (S7).
5. **It's only for servers that allow bots.** That's the sentence the user wants at a Bedrock account (T-9). Some servers refuse the translator by name, and the app promises nothing about a server's anti-cheat.
6. **Its machine needs something more:** a translator beside the agent, about 740 MB for the first bot. A machine without one can't run a Bedrock bot.
7. **It can't be played as, and it has no live view,** in the first version (T-9).
8. **A new Bedrock version can keep it off a server for days or weeks,** until the translator speaks that version. That isn't in the app's hands (ADR-0067).

So the topic isn't a second set of screens. **It's where and how the app says these eight things:** early enough to matter, and without burying a Java-only friend in text about an edition they don't use.

## What is fixed
- **"Java" or "Bedrock" stands beside every bot's name,** on its page and its card (D4-7).
- **The first version has no anvils, no signs and no windows with buttons** (T-8), **and no playing and no live view for a Bedrock bot** (T-9).
- **The sentence at a Bedrock account:** that it's only for servers that allow bots (T-9). Its exact words are open.
- **The edition is chosen when the account is linked,** and the account carries it (T-9).
- **A kick in words the app doesn't know stops a Bedrock bot, and "already logged in" pauses it.** Neither tries again by itself (T-9).
- **Friends get Bedrock in a later step than the host's owner.** Before that it's off, and an admin alone links a Bedrock account, for servers the host's owner entered. This topic designs what friends get.
- **Linking is Microsoft's own sign-in with a code,** as for a Java account. The app never sees a password, and the user's own sentence stands at the code, whole: "Only enter a code you started yourself here. Never enter a code someone sent you, it would hand them your Minecraft account."
- **A Bedrock bot's items, menus and jobs read the same** as a Java bot's (S7): the same page, the same rooms.
- **The app says nothing about being hidden or not.** The user's rule is that nothing is built whose purpose is to hide from a server's anti-cheat; the one exception they decided is the device's name, which stays the translator's own (ADR-0067).
- **A stack goes from slot to slot,** two clicks a stack, as a Bedrock player's does (the user's decision of 2026-12-27 in S7). In the build track's rig 27 stacks took about two seconds; a Java bot's 36 took a quarter of one.
- **Look 2, motion 2,** sheets for choosing and inline confirming (D2).

## What the build track has shown, and what it hasn't
From S7 and the user's word that Bedrock works on a real server (T-8):

| | State |
|---|---|
| Standing AFK, walking, mining, eating, chat, commands, respawn, chest menus, selling | works, measured in the rig; the real server takes the login |
| Anvils, signs, furnaces, forms, the stonecutter, the loom, the enchanting table, every other window that isn't a chest | don't work: the window closes at once and the bot hears nothing |
| Chest menus that keep what's put in, on a server not built on Paper | don't work |
| Dropping items, minecarts | not tried yet; the build track measures them first |
| A true shift-click, a right-click on one item, dragging | don't exist over Bedrock |
| The owner joining with Bedrock while the bot is on | turned away; the bot isn't told |
| The owner joining with Java on a linked account | the bot is put off and stays away, as a Java bot does |
| The live view and playing as the bot | not in the first version (T-9) |
| A server on a newer Bedrock version than the translator speaks | turns the bot away; the app says that the server runs another version |
| A translator that dies | all its bots go with it and come back after 20 to 32 seconds |
| **Whether an account linked today can be used, or must be linked again** | not known until the user's own check with a real account (ADR-0067, "The login through the vault") |
| **Whether the app can tell which editions an account owns** | no: the edition is chosen at linking. An account without an Xbox profile can be told apart. Whether "doesn't own Bedrock Edition" can be told isn't known before that same check; a Bedrock login may not check ownership at all |
| **Whether a Bedrock account has a head to show** (D1-5) | no. Nothing public serves a Bedrock skin by the account, and the bot joins with the translator's default skin anyway, so a head from the real skin would show what the server never sees |
| One Microsoft account, linked once for each edition | works: two accounts in the app, each with its own sign-in, two bots, each counting towards the limit. A Java account linked today stays untouched |
| Two such bots on a server that links a player's Java and Bedrock accounts | they're the same player there, so only one can be on at a time: the second to join puts the first off |
| Whether a server answers the plugin's question (whether menus keep their items) | can be known shortly after the join, after the early version: yes, no, or not known yet |
| The name the server shows for the bot | probably readable from the bot's own entry in the player list; not measured yet |

The rows from the third-last on are the build track's answers of 2026-12-30 to the design track's questions, as its session summed them up.

## Who does what
| | Member | Admin |
|---|---|---|
| Links a Bedrock account of their own, within their limit (D6-23) | does | does |
| Reads what a Bedrock bot can't do, before and after linking | sees | sees |
| Puts it on a server and gives it a job | does | does |
| Sees which machines can run Bedrock bots | - | sees |
| Reads that a machine's translator fell over, and what it took along | sees the bot's state | sees the machine's |

On a shared bot, View, Control and Manage are as on a Java bot.

## What every option shares
- **A kick the app doesn't know** leaves the bot stopped with the server's words shown as the server's, never as the app's: "Lantern Vale sent BerryFan away. It said: '…'. The app doesn't know these words, so it didn't try again." with "Start it again" and "Leave it stopped". A restart's words and a proxy's own sentences are known, and the bot comes back after those by itself.
- **"Already logged in"** pauses the bot: "Somebody is playing on BerryFan's account. The bot waits until you start it again."
- **A server on another Bedrock version:** "Lantern Vale runs a newer Bedrock version than afkfleet can speak yet. BerryFan can't join until an update of afkfleet." Nothing the person can do, and the sentence says so.
- **"Play as this bot" and the "Live view" room** say on a Bedrock bot that they aren't there in this version, in one sentence each, and offer nothing.
- **"Stop the bot first"** is said to the account's owner wherever the account's sentence stands (D6-29), in the Bedrock form: "While the bot is online you can't join with this account yourself. Stop the bot first."
- **A machine without a translator** refuses a Bedrock bot with a reason an admin can act on: "This machine can't run Bedrock bots yet. An admin has to set that up."
- **A translator that fell over** is one line on each of its bots ("Its machine's Bedrock connection restarted. BerryFan is coming back."), and one on the machine for the admin, with how many bots it took.
- **A server on the translator's list of servers that ban** is refused before the bot ever joins, with that reason.
- **The sentence about servers is said where the account is linked:** "A Bedrock account is only for servers that allow bots." (proposed words for the user's sentence, T-9).
- **The edition's mark is also the way to what it means:** a press on "Bedrock" opens what this bot can't do.

## What the user decided before the options were built (D8-1 to D8-5)
On 2026-12-30; the words are in [decisions.md](decisions.md).
- **One Microsoft account with both editions** is two accounts and two bots. Linking the second says in one sentence that on some servers both bots may be the same player, so only one can be online there. Starting the second one on the same server warns first and lets the person decide.
- **The edition is chosen at linking.** Option B is left out (below).
- **A Bedrock bot's picture is the drawn head.**
- **Whether a menu keeps its items** (yes, no, not known yet) is shown at the sell job, and nowhere else.
- **The name a server shows for the bot** is left out until the build track has measured it. The app shows the account's own name.

## The options
The two differ in **when a person learns what a Bedrock bot can't do.** In both, the edition is chosen on two cards when the account is linked.

### Option A: told once, before linking
"Add a bot" starts with two cards, **Java** and **Bedrock**. Bedrock's card leads to one page, "What a Bedrock bot can do", with the list of what works and what doesn't, the sentence about servers, and the machine it needs. Then the same code at Microsoft. From there on a Bedrock bot is treated like any other, and its mark opens that page again.
- **For it:** nobody links an account and finds out afterwards; one place holds everything, so it can be read to a friend; a Java-only person never sees a word of it; least to build, and nothing has to be worked out per server or per job.
- **Against it:** the list is read before any of it means something, and forgotten by the time a job fails; it can't say whether *this* server and *this* job work; the user took a page of this kind out of "Add a bot" in D6.

### Option B, left out (D8-2)
It let the app find the edition after the sign-in and said each limit only at the step where it bites. The build track chooses the edition at linking and can't find it, so the finding is gone. What was left, saying a limit where it bites, is what option C does too, with its list on top. "A job it can't do: dimmed, with the reason" stays as a switch in both options, so that A can be tried with and without it.

### Option C: a check for this bot, on this server, with this job
The two cards as in A, without A's page. Instead, once account, server and job are picked, the app shows **"What works here"**: a short list worked out for exactly this bot.

> **BerryFan on Lantern Vale, selling sweet berries**
> - Joins: yes, through Lantern Vale's door for Bedrock players.
> - Sells in `/sell`: yes, a stack at a time. A full inventory takes a few seconds. Whether this server's menu keeps the items: not known yet.
> - Pays out with `/pay`: yes.
> - Auction house: only `/ah sell <price>`. Not the sign.
> - You, on this account: stop the bot before you join yourself.
> - Playing as it, and its live view: not for a Bedrock bot in this version.

The same list stays behind the bot's "Bedrock" mark, and it changes when the job or the server does. A Java bot has the list too, shorter. Each limit also stands at the step where it bites (a server without a door for Bedrock players, a job that needs a sign).
- **For it:** it answers the one question a person has ("will my bot do its job there?"); it stays true when the job changes; it's the only option that can say "not tried" honestly, per server; it's the same for both editions, so Bedrock isn't a special case on the screen.
- **Against it:** the most to build: a preset must say which windows each of its jobs opens, and whether the server was tried with a Bedrock bot; a list of "yes" lines reads like a promise the app can't keep (a server's own anti-cheat, a plugin that changed yesterday); on a server without a preset there's little to work out.

## Side by side
| | A: told once, before linking | C: a check for this bot |
|---|---|---|
| The limits are learnt | before linking, all at once | once server and job are known, and at each step |
| Says whether this server and job work | no | yes, in one place |
| A Java-only person sees | one card more | one card more, and a short list of their own |
| Needs from presets | a Bedrock address | a Bedrock address, each job's windows, and "tried with Bedrock" |
| To build | least | most |

## Recommendation
**Draft, before any prototype or review: C.**

- **The eight differences aren't equally the person's business.** Whether the job runs on that server is; the translator's memory isn't. A's page gives all of them the same weight, a week before any applies.
- **"Will it do its job there" depends on three things together** (edition, server, job), and only C puts them together.
- **C's risk is promising too much.** So its lines say what was tried and when ("tried 12 days ago") and never "safe", and a server without a preset gets the short honest form: what a Bedrock bot can't do anywhere.

Most of this track's first recommendations didn't survive their reviews. The reviews and the user's own try decide whether this one does.

## The options, as first built
*This is the build the user tried before deciding. It's no longer in the prototype; what replaced it is "Option C inside the app's own screens", below.*

Built on 2026-12-31 as a topic of its own in the prototype, "D8 · Bedrock accounts", with a small world of its own: two Java bots, six servers, eight jobs. Microsoft's page is three buttons.

**The same in both options**
- **Two cards when an account is linked,** Java and Bedrock, with one sentence: "A Microsoft account that has both can be linked once as Java and once as Bedrock: that's two bots."
- **At the code,** the user's sentence whole, and for Bedrock: "A Bedrock account is only for servers that allow bots."
- **An account without an Xbox profile** ends the linking: "This Microsoft account has no Xbox profile, so it can't play Bedrock. Nothing was linked."
- **The same Microsoft account a second time:** "On some servers your Java and your Bedrock bot are the same player, so only one of them can be online there." Starting the second where the first is online asks first, inline: "MossyFox is online on Lantern Vale. There the two may be the same player. Starting MossyFox7 can put MossyFox off, and it then stays stopped." with "Start it anyway" and "Leave it".
- **The bot's page:** a drawn head, "Bedrock" beside the name, "A Bedrock bot can't be played as in this version." in the button's place, "A Bedrock bot has no live view in this version." in the room, and below: "Before the account's owner plays on it themself: stop the bot first. With Bedrock they'd be turned away by the server, and the bot wouldn't notice."
- **At the sell job, and nowhere else:** "The sell menu on Lantern Vale keeps the items: not known yet. It shows at the first sale.", then "yes" or "no".
- **A kick in words afkfleet doesn't know:** the bot is stopped. The server's words stand in a box of their own, in quotation marks, under "Lantern Vale wrote this. afkfleet didn't, and can't check it:", cut at 140 characters with "Show all of it". Under it: "afkfleet doesn't know these words, so BerryFan doesn't try again by itself."
- **"Already logged in":** the bot waits, pushes nobody out, and tries again on Start.
- **A server on the list of servers that ban, without a way in for Bedrock players, or on a newer Bedrock version:** the bot doesn't join, and says which of the three.
- **The owner tries to join:** with Bedrock the page shows nothing, since the bot hears nothing of it.

**A, told once.** After the Bedrock card comes one page, "What a Bedrock bot can do": eight lines (what works; no anvils; no signs; no windows whose buttons aren't items; no playing and no live view; slower selling; a new Bedrock version; when the owner plays). It fits 800×600 without scrolling. After it every server and job can be chosen; what doesn't work shows at the start or when the job has waited: "It waited for a window that a Bedrock bot can't open. The job is stopped." Five steps to a bot.

**C, "What works here".** No such page. A server it can't join and a job it can't do are dimmed where they're chosen, with why, and with what helps ("“Auction, with a price” does the same with a command."). Before the bot is added, "What works here" lists what's known for exactly this account, server and job: six lines for the friend's sell bot on Lantern Vale, among them "Tried with a Bedrock bot 12 days ago." It never says safe, guaranteed or always. It stays behind the word "Bedrock" on the bot's page. Five steps to a bot as well.

**The task in both:** "can it also put items into the auction house?" is answered in A by the page's line about signs (one has to remember it), and in C at the job's step, where "Auction, by the sign" is dimmed and names "Auction, with a price". "What must your friend do first?" is answered on the bot's page in both, and on A's page and C's list before.

### Checked
`pnpm typecheck`, `npx biome ci prototypes`, `pnpm mine` and `pnpm single` ("Nothing of Mojang's in it"), each exit 0. `node scripts/look-d8.mjs` in the user's own file at 800×600 in dark and in the friends' file at 1100×720 in light: the task in A and in C, the owner's try, two kicks, the same account on the same server, an account without an Xbox profile, and a Java account's way, "Nothing failed." `node scripts/look-all.mjs mine`: every topic opens. No reviewer, no contrast run and no run by the keys alone (T-10).

### What the build track would have to deliver for C, and not for A
Told to the user before they choose.
- **What a job needs:** an anvil, a sign, or a window that isn't a chest. Today nothing says that of a job before it runs. A job's script would have to declare it, and the app would have to trust that.
- **What a preset knows of its server for Bedrock:** whether it has a way in for Bedrock players, and when somebody last tried it with a Bedrock bot.
- A needs neither. Both need the list of servers that ban, the Bedrock version before the join, and whether the sell menu keeps its items as a fact that's learnt.

### Not built at that point
The machine's page for an admin; the list of servers the host's owner entered, for the early version; changing a bot's job afterwards; and the app's real screens around it (the rail, the bot's page with its rooms).

## The decision
On 2027-01-01, after the user had tried A and C. The words are in [decisions.md](decisions.md).

- **D8-7. Option C,** and A is deleted: "I couldn't judge its look, because it isn't the redesign. Build C into the real redesign, with Java and Bedrock bots side by side. I'll look at it once there."
- **D8-8. The recommendation on questions 2 to 9** below, each as written.
- **D8-10. The look is approved, and the Auction job isn't dimmed:** "D8's look is fine." And: "The auction job uses the command \"/ah sell {price}\" and needs no anvil. So it isn't dimmed for a Bedrock bot. It says \"not known\", because nobody has tried it on Bedrock. Use a made-up job that writes a sign as the example of a dimmed one."
- **D8-9. Where the list gets its knowledge:**
  - "What a job needs (anvil, sign, a window with buttons) is found in the script itself where possible, otherwise \"not known\"."
  - "A preset in the repository says only whether Bedrock players can join. When it was last tried stays in the own fleet's data."

**What D8-9 changes in C as it was built:**
- **A job has three states for a Bedrock bot:** it works, it doesn't (with the window it needs), or "not known". Only "doesn't" dims it. "Not known" can be chosen and says that nobody can tell before it runs.
- **When a server was tried is the fleet's own record,** and says so: "A Bedrock bot of this fleet last joined 12 days ago." A server no bot of the fleet has joined is "not tried in this fleet", whatever its preset says.
- **A preset says one thing about Bedrock:** whether Bedrock players can join.

## Option C inside the app's own screens
Built on 2027-01-01 by the design track itself (T-10, T-11). The small world of the first build is gone, and so is option A. Nothing here is a screen of Bedrock's own: it's what a Bedrock account adds to the screens that are decided.

**The fleet** is the other topics', with two more bots, both on Lantern Vale, a made-up server that somebody in the fleet made a preset for. MossyFox7 is a Bedrock bot that stands AFK there; MossyFox is the Java edition of the same Microsoft account, linked and never started. **No Bedrock bot of the prototype plays on a real server.** "Java" or "Bedrock" stands beside every name, in the column's page, on the overview's cards and under Accounts.

| Where | What a Bedrock account adds |
|---|---|
| "Add a bot" (D6), before Microsoft's code | Two cards, **Java** and **Bedrock**, and under them: "A Microsoft account that has both can be linked once as Java and once as Bedrock: that's two bots." In the early version a Member has no cards and comes to the code at once |
| The code's page | For a Bedrock account, under the user's own sentence: "A Bedrock account is only for servers that allow bots." |
| "Signed in as" | For the second edition of one Microsoft account: "This is the same Microsoft account as SpareAlt. On some servers your Java and your Bedrock bot are the same player, so only one of them can be online there." |
| An account without an Xbox profile | An end of linking of its own: "This Microsoft account has no Xbox profile. So it can't play Bedrock, and nothing was linked." |
| "Where does it play?" | Lantern Vale says that a preset has everything set up and that Bedrock players can join, and "A Bedrock bot of this fleet last joined 12 days ago." "Another server" lists the servers the fleet knows, each with what's known, and takes any other address. Three of the four are dimmed, each with its reason. One nobody tried says "not tried" and can be chosen. All of them are made up |
| "What is its job?" (D3's catalogue) | A job that's known not to work is dimmed. The example is a made-up job of the made-up server's preset, "Shop sign": "Not for a Bedrock bot here. Its script writes on a sign, and a Bedrock bot can't write on signs in this version." A job nobody can tell of says "Not known for a Bedrock bot", with why, and can be chosen: Auction ("Its script types a command, /ah sell with the price, and opens no window. But nobody has tried it with a Bedrock bot yet.") and Click-farm |
| The last step, "BerryFan is ready" | **What works here**, under the server and the job: eight lines for the friend's sell bot, each with a tick, a cross or a question mark |
| The bot's page, beside its name | "Bedrock" is a small button that opens the same list |
| The page's head | "A Bedrock bot can't be played as in this version." in the button's place, and in the "Live view" room that it has none (both are D7's) |
| The Job room, at the Sell job | "The sell menu on Lantern Vale keeps the items: not known yet. It shows at the first sale." |
| Under the page's head, when it stands still | A kick in words afkfleet doesn't know, with the server's words in their own lines and "Start it again"; "Somebody is playing on BerryFan's account."; "Its machine's Bedrock connection restarted."; a job that met a window it can't open |
| Start, on the second edition of one account | The question of D8-1, under the head, with "Start it anyway" and "Leave it". After "Start it anyway" the other one is put off and stays stopped, and says why |

**What changed against the first build**
- **The app's jobs are D3's six,** not the small world's eight. Auction types a command, `/ah sell {price}`, and needs no anvil, so it isn't dimmed (D8-10). The one dimmed job is made up, "Shop sign", and nothing "does the same" as it; the sentence about what helps stays in the design for a preset that has such a job.
- **"Not known" is new** (D8-9), and has two grounds. Click-farm's script presses whatever is in front of the bot, so nobody can tell which window opens. Auction's script opens none of the three, but nobody has tried it with a Bedrock bot (D8-10). A job is said to work only once it has been tried.
- **"Tried" names the fleet** and a date, and is written down when a Bedrock bot of the fleet is started on a server.
- **A server's choice has no long list.** The step has one server with a preset and "Another server"; the servers the fleet knows are under the second. For a Bedrock account every one of them is made up.

**Built when the topics were joined (2027-01-01):** an admin's page of a machine (D8-8), under Admin → Machines: whether it can run Bedrock bots, what that takes in memory, where the guide for setting it up is, and its bots.

**Not built:** a head that's drawn differently for a Bedrock account, since every head in the prototype is drawn from the name; changing what "Bedrock" is allowed for from inside the app ("Make it happen" has the early version, in the place of the host's setting).

**Checked:** `pnpm typecheck`, `npx biome ci prototypes`, `pnpm mine` and `pnpm single` ("Nothing of Mojang's in it"), each exit 0. `node scripts/look-d8.mjs` in the user's own file at 800×600 in dark and in the friends' file at 1100×720 in light, 21 steps, "Nothing failed.": the fleet with both editions, the two cards, the code, the servers, the jobs, the task to its end, the list in both places, the room without a view, three kicks, "online already", the restarting translator, the question before the second edition starts, a Member in the early version, an account without an Xbox profile, the second edition of one account, and a Java account's way without the word "Bedrock". `look-d7.mjs`, `look-d5.mjs` and `look-all.mjs` in the user's own file, each "Nothing failed.", since D8 changed files the other topics share. Seven pictures looked at. After D8-10 and the change to made-up servers, the same four scripts ran again, and `look-d8.mjs` now also fails if a Bedrock account's way, its list or its page names a real server or a date; two pictures looked at. No reviewer, no contrast run and no run by the keys alone (T-10).

## The questions, as they were asked
All at once, after both options were tried, each with the design track's recommendation. The user took each recommendation.

1. **Which option.** Recommended: **C.** Nobody has to remember a page: each limit stands where it bites, and the list is about this bot alone. It costs the build track the two things named above; without them C can only say what's true of every Bedrock bot.
2. **A job a Bedrock bot can't do:** dimmed with why, and what helps (recommended); or shown like every job; or not shown.
3. **A running job that meets a window it can't open:** it stops after its wait and says so (recommended).
4. **A server nobody tried with a Bedrock bot:** allowed, with "not tried" (recommended); or only servers whose preset says it works.
5. **"A Bedrock account is only for servers that allow bots.":** where the account is linked and behind the word "Bedrock" on the bot's page (recommended); or where it's linked alone.
6. **Slower selling:** said once, in the list or on A's page (recommended); or nowhere.
7. **For admins, a machine that can't run Bedrock bots:** its page says whether it can, what it costs in memory, and where the guide for setting it up is (recommended).
8. **The early version, for admins alone:** a Member's "Add a bot" has no Bedrock card at all (recommended); or the card is there and says who can.
9. **The second bot of one Microsoft account on the same server:** the warning's words as built (recommended), or other words.

Settled without asking: the limit of 10 accounts is one for both editions, since D8-1 says each bot counts; a job that drops items or rides a minecart waits for the build track's measuring.

## What the build track would have to deliver
The list as it stood before the decision. What option C needs is in [needs.md](needs.md), "D8: Bedrock accounts"; where the two differ, that file counts. There a preset carries no date and no list of a job's windows (D8-9).

- **An account's edition.** The name a server shows for the bot only once the build track has measured that it can be read (D8-5).
- **Answers the design still waits for:** whether the sign-in can tell that an account doesn't own Bedrock Edition (the user's own check after the plan's part D), and whether the name a server shows for the bot can be read (the rig).
- **"This account has no Xbox profile"** as an end of linking of its own.
- **Whether the bot's server keeps a menu's items,** as a live fact with three states.
- **Linking's ends for Bedrock,** each one the app can tell apart: the account has no Bedrock profile, the sign-in for Bedrock was refused, and the ones linking has today.
- **In a preset:** the server's address for Bedrock players, for each job the windows it opens (chest, anvil, sign, a window with buttons), and whether and when the server was tried with a Bedrock bot.
- **A machine's ability to run Bedrock bots,** as a fact the app reads (the plan has it in the agent's hello), and the translator's state (running, restarting, how many bots it carries).
- **Reasons a Bedrock bot doesn't start or stopped,** each told apart: no translator on its machine, the server is on the translator's list, an unknown kick with the server's words, "already logged in" (the owner is on, or its own translator died), an address that isn't allowed, a server on another Bedrock version.
- **A job's end "it waited for a window it can't open",** if the engine can tell that from any other wait running out.
- **"Stop the bot first" as a fact, not a guess:** that this account can't be joined beside the bot.

## How this will be tested
**Acceptance criteria**

1. The edition is chosen when an account is linked, and stands on every bot as "Java" or "Bedrock".
2. The user's sentence at the code is there whole, and for a Bedrock account "A Bedrock account is only for servers that allow bots." Nothing in the app says that a bot is hidden, or that it isn't.
3. An account without an Xbox profile links nothing and says why. The app never says that an account owns Bedrock Edition.
4. The second bot of one Microsoft account never starts on the server where the first is online without the warning, and "Leave it" changes nothing.
5. A Bedrock bot's page offers no way to play as it and no live view, and says of each that it isn't in this version. The words "Java Edition" stand nowhere on it.
6. A server's words at a kick never stand in the app's own look, are cut, and a line that reads like the app's own is still shown as the server's. After such a kick the bot never starts again by itself.
7. A server on the list of servers that ban is never joined.
8. Whether a menu keeps its items stands at the sell job alone, as "not known yet", "yes" or "no".
9. A Java account's way through "Add a bot" has the word "Bedrock" on the one card and nowhere else.
10. No machine's name is shown to a Member.
11. Java and Bedrock bots stand in the same column, on the same overview and on the same page with the same rooms. Until a limit bites, only the word beside the name and the drawn head tell them apart.
12. "Add a bot" has no page about what a Bedrock bot can't do.
13. Where a server is chosen, one a Bedrock bot can't join is dimmed and says which of three reasons it is: no way in for Bedrock players, on the list of servers that ban, or a newer Bedrock version. A server no Bedrock bot of this fleet has joined can be chosen and says "not tried".
14. Where a job is chosen, one that's known not to work is dimmed, names the window it needs, and names a job that does the same where one is known. A job that's "not known" can be chosen and says so. A job that opens none of the three windows still says "not known" until it has been tried with a Bedrock bot.
15. Before the bot is added, "What works here" lists what's known for exactly this account, server and job. The same list opens from the word "Bedrock" on the bot's page, and changes when the server or the job does.
16. The list never says "safe", "guaranteed" or "always". A line about trying names this fleet and a date, never the preset.
17. A running job that meets a window a Bedrock bot can't open stops after its wait and says so.
18. That a full inventory sells slower is said once, in the list.
19. While Bedrock is for admins alone, a Member's "Add a bot" has no Bedrock card.
20. An admin's page of a machine says whether it can run Bedrock bots, what that costs in memory, and where the guide is.

**The task a friend must manage without help:** "Your friend plays Bedrock. Add their account as a bot on Lantern Vale and let it sell sweet berries. Then find out: can it also put items into the auction house, and what must your friend do before they play on that account themselves?"
