# The design track's decisions

Every decision here is the user's unless its entry says "the design track's". Each entry has the date, what was chosen, the reason, and what it binds. Newest last within a topic. Until 2026-12-30 the user was asked one question at a time; since T-10 all open questions of a topic at once.

## For whoever builds the interface from this
Nobody who reads this needs the conversations it came from. What there is, and in which order to read it:

1. **This file** says what was decided, in the user's words where they're quoted. Begin with the tables below. Then read the topics in the order of the screens, which isn't the order they stand in: D1 (where things are), D2 (how it looks and moves), D4 (a bot's page), D3 (what a bot does), D5 (its chat), D7 (its live view, and playing as it), D6 (the first run and "Add a bot"), D9 (server presets), D8 (Bedrock accounts), D10 (making a job).
2. **A topic's own document** has the problem, every option with why it wasn't chosen, what building and reviewing it showed, the acceptance criteria, and one task a person must manage without help.
3. **[needs.md](needs.md)** says what each screen needs from the server, the bots' machines and the app's own side, and what it shows while that's missing. Where it and [`docs/ui-contract.md`](../ui-contract.md) disagree about what exists, the contract is right.
4. **[from-todays-app.md](from-todays-app.md)** goes through today's app place by place and says where each part is in the new one. Whoever replaces a screen reads its part.
5. **[build-plan.md](build-plan.md)** says in which pull requests it's built, in which order, and how `main` stays ready for a release meanwhile.
6. **The prototype** shows all of it as one app with made-up data, to click through: the folder `prototypes/` on the branch `design/work`. It isn't on `main`, and nothing of it ships. Its README says how to build its one HTML file, which five tasks it has, and what's only pretended.

**Where the prototype and this file disagree, this file is right.** Since 2027-01-01 the prototype has the chosen options alone, and every screen shows what the later topics decided. What was settled on the way is under [T-12](#t-12-one-prototype-that-feels-like-the-finished-app-2027-01-01).

**An entry marked "the design track's reading", "not asked" or "settled by the design track" is not the user's word.** It stands unless the user objects.

### The words this file uses
- **The user** decides here. They own the fleet and run its host.
- **Owner, Admin, Member:** a person's role in a fleet. **View, Control, Manage:** what a person may do with one bot that's shared with them; each includes the one before.
- **A bot** is one Minecraft account that the fleet keeps online. **Its machine** (in the code, its agent) is the computer that runs it.
- **A preset** is what's known about one Minecraft server: its address, its commands, and the texts its plugins show.
- **A job** is what a bot does all the time (AFK, Sell, Auction and so on). **A background task** takes turns with it (a payout, eating). **A quick action** is one press ("Sell now").
- **The band and the rooms** are the two parts of a bot's page (D4): what never scrolls away, and under it Job, Inventory, Chat and Live view.
- **Look 2 and motion 2** are the look and the motion style chosen in D2, out of three each.
- **T-1 to T-15** are decisions for the whole track; **D1-1** and so on belong to a topic. The topics are numbered as they were planned and stand here as they were decided: D1, D3, D2, D9, D6, D4, D5, D7, D8, D10.

## Where each topic stands
What is decided, where it's written, and where it can be tried.

| Topic | Stands | Its decisions | Its document | In the prototype |
|---|---|---|---|---|
| D1, structure and navigation | Decided | D1-1 to D1-12 | [D1-structure.md](D1-structure.md) | The column and the overview |
| D2, the look and the motion | Decided | D2-1 to D2-11 | [D2-look-and-motion.md](D2-look-and-motion.md) | Every screen |
| D3, what a bot does | Decided | D3-1 to D3-16 | [D3-modes.md](D3-modes.md) | The room "Job" on a bot's page; task 2, "Give a job" |
| D9, server presets | Decided | D9-1 to D9-15 | [D9-presets.md](D9-presets.md) | "Servers" |
| D6, the first run | Decided | D6-1 to D6-32 | [D6-setup.md](D6-setup.md) | The bar's "A new friend"; task 1, "Get in" |
| D4, the bot's page | Decided | D4-1 to D4-14 | [D4-bot-page.md](D4-bot-page.md) | Any bot's page; task 4, "Fix it" |
| D5, the chat | Decided | D5-1 to D5-18 | [D5-chat.md](D5-chat.md) | The room "Chat"; task 3, "Read the chat" |
| D7, the live view and playing as a bot | Decided | D7-1 to D7-3, and the list between them | [D7-view-and-takeover.md](D7-view-and-takeover.md) | The room "Live view"; task 5, "Play as a bot" |
| D8, Bedrock accounts | Decided, and its look inside the app's own screens approved (D8-10) | D8-1 to D8-11 | [D8-bedrock.md](D8-bedrock.md) | MossyFox7's page, "Add a bot", and a machine's page under "Admin" |

| D10, making a job | Decided | D10-1 to D10-5 | [D10-making-a-job.md](D10-making-a-job.md) | The Owner's "Workshop" |

What the build track has to deliver for all of it is in [needs.md](needs.md).

### What a later decision replaced
An entry stays where it was written. These are the ones that no longer stand as written:

| Entry | What replaced it |
|---|---|
| T-1, Bedrock is on hold | Lifted by T-7, with T-8 and T-9 for what a Bedrock bot's first version lacks |
| "One question at a time" | T-10: all open questions at once |
| Coders and reviewers in panes, long checks before a hand-over | T-10: the design track builds itself, and checks for 15 minutes at most |
| D5-5's first sentence, "the server wrote the line for certain" | D5-17: a filled chip means the line looks exactly like the server's own message |
| The design track's reading of D3-12, "a payout's receiver and amount are Manage's in every view" | D5-11: in the chat everyone who sees the bot reads them |
| D1-5's clause about a Bedrock account's skin | D8-3: the app draws a Bedrock bot's head itself |
| D9-9, "a private preset shows its name alone below Manage" | Widened three times: the names of the commands a job types reach Control (D9-14), its values' labels reach View (D4-12), and so do its kinds of chat line with their colours (D5-15) |
| D9-7's "a line the server's chat formats class as the server's own" (a reading) | D5-7: no kind of line acts; the build track's guard for a payout's reply is a declared whole line in the payout's own window |
| D6-23's limit, changed in the person's row | D5-16: changed in a sheet for the person |
| D4-2, the live view's room | D7-1: two pictures, the bot's eyes large and a map small; nothing of the game's own screen lies over them |
| D6-27's reading "Restart is the same as Stop" while somebody plays | D7's list: Restart then needs Manage, since it ends the game and lets the bot go on, which is "Take it back" |
| D6's texts that name "Minecraft: Java Edition" for playing as a bot | Unchanged for a Java bot; a Bedrock bot offers no playing in its first version (T-9) |
| T-10's "A stays a press away inside them" (D7's pictures) | D7-1: both pictures are in the room at once |
| D8's option A, a page of limits before linking | D8-7: option C alone; A is taken out of the prototype |
| D8's "tried with a Bedrock bot on …" as a fact of the preset, and each job's windows declared in the preset | D8-9: a preset says only whether Bedrock players can join; when it was tried is the fleet's own data; what a job needs is read from its script, or "not known" |
| D2-3's open point, which theme a new PC starts in | D2-11: as Windows is |
| D4-1 and D4-13, "the band never changes" | D4-14: the job's line leaves it while the room "Job" is open |
| D8-10's open point, whose trying counts for a job | D8-11: the own fleet's, as for a server |
| The three quick actions on a bot whose job is AFK (D4's list) | D3-16: none |

### What is still open
- **The name on Microsoft's page for Java** (D6-32): the user gave "Minecraft for Nintendo" from memory. The one for Bedrock has been seen.
- **With the build track:** whether a sign-in can tell that an account doesn't own Bedrock Edition; whether the name a server shows for a bot can be read (D8-5); whether a Bedrock bot can drop items and ride minecarts.

## For the whole track

### T-1. Bedrock is on hold (2026-12-23)
- **Chosen:** "Leave room for an account's edition, but design nothing that depends on it."
- **What it binds:** an account may carry an edition mark, and nothing more. No screen, step, text or choice is about Bedrock; topic D8 (the screens for Bedrock accounts) rests; reviews no longer check "Java and Bedrock alike". In D1-5, the clause about Bedrock accounts' skins rests with it: a bot without a fetchable skin gets a drawn head, whatever the reason.
- **Lifted on 2026-12-28 by T-7.**

### T-2. What every prototype has (2026-12-23)
- **Chosen:** every prototype has a tuning panel (speed, spring, spacing, colours, light and dark, reduce motion) with "Copy settings"; a way to click an element and copy its name; and fake data that moves like the real thing.
- **Reason:** the user tunes the look and the motion by hand and reports back with values and names instead of descriptions.
- **What it binds:** a prototype isn't shown to the user without them. Settings the user pastes back are recorded with the topic they belong to.

### T-3. The user plays before any question (2026-12-23)
- **Chosen:** for D3, the user plays all three options with one task before any question is asked: **"make this bot sell sweet berries, and pay out every two days".**
- **What it binds:** the task is D3's test task, in place of the brief's shorter one. Paying out by time ("every two days") must exist in every option, and a prototype needs a way to let two days pass.

### T-4. The order after D3 (2026-12-23)
- **Chosen:** D2, the look, comes right after D3, before the other topics.

### T-5. Real textures in the user's own prototype file, and nowhere else (2026-12-23)
- **Chosen:** in the file the user plays themselves, hearts, hunger and items use Mojang's own textures, read from the 26.4.1 client jar downloaded from Mojang's server by the URL and hash in its version manifest (as spike S3 did), into a gitignored `target/`. The pixels stay sharp, never smoothed.
- **The limits, in the user's words:** "Never open a launcher's folder." "Nothing of Mojang's goes into git, a PR or a file for friends; the friends' file gets our own icons."
- **What it binds:** two builds of every prototype file from the same source, the user's and the friends'. This replaces, for the user's own file only, the earlier rule that a prototype uses no Mojang texture. Screenshots that show such a texture stay local too.

### T-6. Motion is chosen by comparing styles on the same moments (2026-12-23)
- **Chosen:** "The current animations aren't good enough." D2 shows two or three motion styles side by side on the same six moments: a sheet opens and closes; an item arrives in a slot; an item moves between slots; hearts change; "Pay out now" goes from button to progress to result; a line is added to a list. Calm, Apple-like, interruptible, and "Reduce motion" respected.
- **What it binds:** D2's motion isn't decided from a description or from one implementation. A motion style is a choice of its own, beside the look.

### T-7. Bedrock is no longer on hold (2026-12-28)
Said while D4's question about the edition's mark was asked.
- **Chosen, in the user's words:** "Bedrock is no longer on hold so both need to be able to be shown".
- **What it binds:** T-1 is lifted. A screen shows a bot's or an account's edition, Java or Bedrock (D4-7).
- **The design track's readings, not asked:** topic D8 (the screens for Bedrock accounts) is back, after D7. Reviews check "Java and Bedrock alike" again from D5 on. What D1, D3, D9 and D6 decided while Bedrock rested stays as it is until D8 looks at it: D1-5's clause about a Bedrock account's skin, and the texts of the first run that name "Minecraft: Java Edition" (D6-29). What a Bedrock bot can't do in its first version is the build track's to say, and D8 takes it from the contract.

### T-8. Bedrock is in the big release, D8 comes after D7, and its first version has three gaps (2026-12-29)
Said after the build track's real login.
- **Chosen, in the user's words:** "Bedrock works on the real server and is back for the big release. D8 comes after D7. The first version has no anvils, no signs and no windows with buttons."
- **What it binds:** D8 no longer waits for the build track. Its screens say what a Bedrock bot can't do in its first version: nothing that needs an anvil, a sign or a window with buttons. T-7's reading that D8 follows D7 is now the user's own.
- **What "windows with buttons" means, in the user's words (2026-12-30):** "windows whose buttons aren't items: Bedrock's popup forms, the stonecutter, the loom, the enchanting table. Chest menus with items you click, like the green \"Verkaufen\" in /sell, do work." This replaces the design track's own reading of 2026-12-29, which named the forms alone.

### T-9. What the build track's plan for Bedrock binds here (2026-12-30)
The user pointed the design track at [ADR-0067](../adr/0067-bedrock-accounts-through-a-translator.md) on `main` before D8: "It has the early version just for me, what comes later for friends, and what Bedrock bots can't do." These are the user's decisions as that ADR records them; none was asked here.
- **"No takeover and no live view for Bedrock bots in the first version."** (2026-12-30) So "Play as this bot" and the "Live view" room say on a Bedrock bot that they aren't there yet. What D7 built for a Bedrock bot is for a later version.
- **"The app says at a Bedrock account that it's only for servers that allow bots."** (2026-12-29) This is the sentence about the risk. Nothing in the app says that the bot is hidden or that it isn't.
- **An early version, for the host's owner alone:** off by default, an admin alone links a Bedrock account, and only for servers the host's owner entered. "No friend gets Bedrock before C and F are done." D8 designs what friends get; the early version's screens are the edition's label, the choice at linking and that one sentence.
- **The edition is chosen at linking,** and an account carries it.
- **What a Bedrock bot does and doesn't** is the ADR's table ("What the first version is"): chest menus on a server built on Paper; no anvils, signs, forms or any window that isn't a chest; no true shift-click, right-click on one item or dragging; no servers on the translator's own list of servers that ban; no worlds through Xbox friends or Realms. Whether dropping items and minecarts work isn't known yet.
- **The design track's readings, not asked:** T-7's "both editions must be shown" stays true of every screen a Bedrock bot has; for the view and for playing it now means showing that they're missing. An unknown kick stops a Bedrock bot and asks, and "already logged in" pauses it (the ADR's part F): D8 takes both as fixed.

### T-10. Lighter from now on (2026-12-31)
Said while D7's mending round ran, with D5's third round and D8 still to build. The words are the user's: "Lighter from now on. This replaces the old rules on coders and reviewers."
- **"Build the prototypes yourself, without reviewers. I'm the review."** No coder and no reviewer is started for a prototype any more. The coder that was building D7's mending round finishes what it had begun, with short last checks.
- **"Before I play, only check that every screen opens and the main buttons work, 15 minutes at most."** This replaces the long runs before a hand-over: the controls of every screen, the contrast of every screen, every earlier topic's checks and a whole set of pictures.
- **"At most two options per topic."** D8 has two. D7 was built with three pictures for the view; the user is given B and C to try, and A stays a press away inside them ("Its eyes"), as both reviews had it.
- **"Ask me all open questions at once, each with your recommendation."** This replaces "one question at a time". T-3 stays: the user plays first.
- **The order:** "Finish D7, mend D5 in one go, then D8. After that, bring docs/design/decisions.md up to date, so that somebody who never saw our chats can build the interface from it."
- **The design track's readings, not asked:** T-2 (the tuning panel, copying a name, fake data that moves) and T-5 (two files, nothing of Mojang's in the friends') stay, since the user didn't name them. The acceptance criteria and a friend's task are still written for each topic. Where the earlier rounds' check scripts exist they're kept in the repository but no longer run before every hand-over.

### T-11. A new topic is shown inside the real redesign (2027-01-01)
Said with D8's decision. D8's two options had been built as a small world of their own, with screens that weren't the app's.
- **Chosen, in the user's words:** "I couldn't judge its look, because it isn't the redesign." and "From now on, always show a new topic inside the real redesign."
- **What it binds:** a topic's prototype is built into the screens that are decided: D1's rail and list, D2's look and motion, D4's page with its band and rooms, D6's "Add a bot". A topic's own screens are only what the topic adds. D8's option C is rebuilt that way first (D8-7).
- **Said again the same day:** "Lighter from now on: no reviewers, a short check before I play, at most two options per topic." (T-10).

### T-12. One prototype that feels like the finished app (2027-01-01)
Said when all nine topics were decided.
- **Chosen, in the user's words:** "One prototype that feels like the finished app, and a plan for building it." And about its quality: "Calm, clear and polished, like a good Apple app, with real Minecraft items and textures in my own file. A friend who can't code knows on every screen what's going on and what to press next."
- **How:** "Follow D2's look and motion everywhere: the same spacing, sizes, colors and buttons, and the same word for the same thing on every screen." "Show what a screen looks like when it's empty, loading, or something failed." "Take away before you add: a text or button nobody needs goes."
- **What it binds:** the real interface is built from the joined prototype. What's the same there is the same in the app.

**Settled by the design track while it joined them, not asked.** Each stands unless the user objects.
- **One word for one thing.** The computers bots run on are "Machines" on every screen (D1's "Agents"). "Sign in" and "Sign out". "Leave" for giving up a bot somebody shares; "Give it back" only for the end of a game. A right is said as "may see it", "may control it", "may manage it".
- **One filled button.** A sheet has its main button at the right, filled, and "Cancel" or "Back" beside it. A sheet with nothing to decide has only its X. What a page offers in its head ("Add a bot", "New preset") is outlined, so that the filled button is always what comes next.
- **Widths.** A page of settings or a list is at most 54 rem wide, the overview and a bot's page at most 98 rem, in the middle of the window. The overview has one, two or three cards beside each other.
- **Empty, loading, failed.** While something loads, its page stands there in grey shapes, with what's known already (its title, the bot's name). If the fleet's server doesn't answer, one card says "This didn't load", that the bots go on without the app, and "Try again". An empty place says what comes there and has the button that fills it.
- **The overview:** a bot that needs somebody comes first, and its card says what happened and has the button that helps. The strip over the cards is hidden while there's one bot alone.
- **The band names a payout whose end isn't known** ("Its last payout needs your word") and leads to the question.
- **"Pause updates" stands in the head of what it pauses,** the timeline and the audit log.
- **Changing the password, setting up 2FA again and new recovery codes** ask for the password first, in the same sheet. Under "Sessions" stands when each PC was signed in and last used, with "Sign it out" for every other one.
- **On a card in a small window** the badge "Shared" is left out; the bot's page has it.

**Two decisions that don't sit well together,** given to the user with a picture: the job's line stands in the band (D4-1, and D4-13: "the band never changes") and again in the card "Job" right under it when that room is open (D3). Built as decided, and answered by D4-14.

### T-13. The joined prototype was played, and what was said then (2027-01-01)
- **In the user's words:** "I played the joined prototype. The general design is very good." Eight open questions were answered in the same message, and three things were asked for.
- **The answers** stand with their topics: D2-11 (the theme of a new PC), D3-16 (quick actions), D4-14 (the job's line, and D4's five points), D1-12 (no title beside the greeting), D6-32 (the names on Microsoft's page), D8-11 (when a job counts as tried) and D9-15 (which presets ship).
- **Short lists:** "Accounts is too cluttered. The list shows only the head, name, edition and state. A click opens the account in a window of its own, with everything else: who may use it, sign in again, its bot, remove or leave. Nothing unfolds inside the list, and long explanations go behind a \"?\". Check the other lists for the same problem."
- **What it binds:** a row of any list has a picture, a name, one fact and a state, and opens a window with the rest. Built so for accounts, servers, presets, people, machines, invites, sessions and jobs.
- **Nothing of today's app is forgotten:** "Nothing \"stays as in today's app\". Go through today's app screen by screen, list what the prototype doesn't have yet, and design it in the new look. The script editor is one of them." The list, and where each part is now, is [from-todays-app.md](from-todays-app.md).
- **A new topic, D10, making a job.** "I play D10 before you write the plan for the real interface." They did, the same day.
- **The design track's readings, not asked:** a bot's states "Paused" and "Failed" with their buttons "Resume" and "Reset" are one state now, "Stopped", with "Start", and a sentence that says why and what helps.

### T-14. The plan for the real interface comes before the friends' test (2027-01-01)
- **In the user's words:** "Don't wait for my friends' test: write the plan for the real interface now. My friends try the prototype meanwhile, and what they find goes into the plan afterwards." And: "The Build session builds it, not you."
- **What it binds:** the plan is [build-plan.md](build-plan.md). It named which pull requests the friends' test could still change (T-15: none did).

### T-15. The friends tried the prototype, and the design track is done (2027-01-01)
- **In the user's words:** "My friends tried the prototype. They like the design and have no new points." And: "Then the design track is done."
- **What it binds:** nothing in [build-plan.md](build-plan.md) waits for the friends any more. The interface is built from these documents; the prototype stays on the branch `design/work`.

## D1: structure and navigation

### D1-1. The app is built and polished for a few bots per person (2026-12-23)
- **Chosen:** one person typically runs 1 to 5 bots. That case gets the structure and the polish.
- **Not chosen:** one bot each (opens straight on the bot); 10 or more each (a dense list with actions on several bots); few and many equally.
- **Reason:** the friends are the normal users, and the polish goes to their case. The user took the recommendation without a note.
- **What it binds:** a bigger fleet must still work (nothing breaks at 20 bots), but no option is judged by it, and nothing is designed for acting on many bots at once.

### D1-2. The structure is option E, "Rail and list" (2026-12-23)
- **Chosen:** the left column belongs to the bots: a rail of heads that opens into a list with name, state and job; "All bots" on top is the overview; Accounts, Servers, Workshop and Admin sit at the column's foot. In the user's words: "Rail and list is the best layout. […] the layout of the sidebar and the structure of admin and workshop is good."
- **How it came about:** asked first among A, B, C and D, the user chose none ("I don't yet really like the full layout of the examples. I like the idea of a combination of bot rail and bot list") and asked for that combination as a new example. E is it.
- **Not chosen:** A (Bots home), B (Bot rail), C (Server board), D (Bots list).
- **Reason:** the user's own preference among five clickable options. Both reviews had ranked B low for not saying in words whether all bots run; E keeps the words when open and the overview as its first screen.
- **What it binds, and what it doesn't:** "I only accept it in the broad overview." Bound: the column with the bots, the overview as "All bots", the foot with the other places, Admin as one area with People, Agents and the audit log, and the Workshop as its own place. **Not bound:** textures, colours and animations (D2), the layout of the bot's page (D4), and "the rest can be still improved".

### D1-3. A server preset is switched on by each app user for themselves (2026-12-23)
- **Chosen:** "a server preset can be activated on each client user of the app separately and the quick actions and such sorts only appear for them if they activate it."
- **Not chosen:** one choice for the whole fleet.
- **Reason:** the user's; it's also what the brief proposed.
- **What it binds:** what a preset adds to the screen (quick actions, the HUD values' widgets, the jobs' server-specific parts) shows only for a person who switched that preset on. A preset still belongs to a server: it applies to the bots that play there.
- **In the same answer:** "Also the bots themselves must get the information of the money etc." Asked back the same day: D1-4.
- **Replaced on 2026-12-24 by D9-3:** there is no switch; a preset shows for everyone who may see the bot.

### D1-4. A bot reads its preset's values by itself, whoever has the preset on (2026-12-23)
- **Chosen:** every bot on a server that has a preset reads its balance, stars and the like by itself, whether or not anyone switched the preset on in their app. Switching it on only decides what a person sees.
- **Not chosen:** that the sentence was about the layout (money on a bot's row and card); both.
- **Reason:** the user's meaning, confirmed. A value must not depend on who has a preset on; scripts and payouts rely on it.
- **What it binds:** reading the values is the bot's and the fleet's business (the build track: which bots read, how often, what's stored); showing them is each person's switch (D1-3). Whether a row or a card shows money is open, for D4.

### Wishes noted for later topics (2026-12-23)
Not decisions. Each gets its question in its topic.
- **The bots' pictures:** the head of the bot's skin in place of initials. Needs a fetch from Mojang's skin servers; Bedrock accounts have no head there.
- **D4:** moving items in the app's inventory moves them on the bot.
- **Scope, confirmed:** D1 is only where things are found. The bot's page, the inventory's textures and the motion are D4 and D2.

### D1-5. A bot's picture is the head of its skin, fetched by the agent (2026-12-23)
- **Chosen:** the agent, which already talks to Mojang's servers to log bots in, fetches the bot's skin, cuts out the face and sends only that on. The app contacts nobody new. A bot without a fetchable skin gets a drawn head.
- **Not chosen:** the app fetching skins itself; drawn pictures only; a picture the person picks.
- **Reason:** the user's wish for real heads, with the fewest new outside connections: none from the app, and its CSP unchanged.
- **What it binds:** the build track adds the fetch, the face as a small piece of data on a bot, and its limits (it's a picture a stranger chose). Whether a Bedrock account has a skin to fetch waits for spike S2; until then a drawn head is its picture. The drawn head must exist in any case, and D2 decides how it looks.

### D1-6. Under "Servers" a Member sees the presets and their own bots' servers (2026-12-23)
- **Chosen:** the presets that ship with the app, each with its switch (D1-3), and the servers the person's own bots play on. A bot's server is still set on the bot, by picking a preset or typing an address.
- **Not chosen:** also servers an admin publishes for the fleet; the whole saved list for everyone.
- **Reason:** it leaves decision S75 (ADR-0020: only admins read servers' settings) as it is, and shows nobody where other people's bots play.
- **What it binds:** the admins' saved servers, with their texts and chat settings, stay under Admin's rights. "Servers" is two screens by role behind one name: the presets and one's own for everyone, the fleet's settings for admins.

### D1-7. An agent asks a Minecraft server for its status (2026-12-23)
- **Chosen:** the icon, MOTD, ping and version of a server in the list come from an agent, which asks the server as a client's server list does and passes the answer on.
- **Not chosen:** the app asking by itself; no live status.
- **Reason:** the ping shown is the bots' own; the agent already refuses internal addresses; no friend's PC contacts a Minecraft server.
- **What it binds:** the build track adds the question between the fleet's server and an agent, with limits on how often and how much. The icon and the MOTD are a stranger's content: cleaned and bounded like chat. What the list shows while no agent is online, or for a server no agent has asked yet, goes into `needs.md`.

### D1-8. A feed across bots comes later, not in the first build (2026-12-23)
- **Chosen:** the first new UI shows each bot's own timeline on its page, as today, and the job's counters from D3. A feed of "what happened while I was away" across a person's bots is a later idea.
- **Not chosen:** in the first build; never.
- **Reason:** it would be a new stored thing with its own rights and retention; the counters answer most of "what did I miss". It can't be the audit log opened up, which holds other people's names, addresses and failed logins and has no sales or kicks in it.
- **What it binds:** the audit log stays the admins', under Admin. Nothing in the first build depends on a stored history of a bot's events. The idea stays in D1's document.

### D1-9. The column's fold is remembered on the PC (2026-12-23)
- **Chosen:** the app starts as the person left it, folded or open. Until they've used the fold button once, the window's width decides (names from about 960 px).
- **Not chosen:** the width deciding every time; always open with names.
- **Reason:** an app that forgets how it was arranged feels unfinished.
- **What it binds:** **it amends decision S92** (ADR-0020: the app keeps exactly one thing in `localStorage`, the theme). The second is a flag, open or folded: a closed list, no secret, nothing personal. The amendment is written into the ADR when the UI is built, with the guard that holds the list of keys. Nothing else is stored: not the last bot, not the first run's answers.

### D1-10. Three words change (2026-12-23)
- **Chosen:** "Add a bot" for the button that starts linking a Minecraft account (the steps behind it still say a Microsoft account is linked); "Connection" for the fleet server's address, so "Servers" always means Minecraft servers; "Workshop" for the place of scripts and custom modes.
- **Not chosen:** "History" for the admins' audit log: it stays "Audit log".
- **Reason:** the reviewer who played a new friend looked for "add a bot" and couldn't tell the two "servers" apart; only admins see the audit log, and its name says what it is.
- **What it binds:** the three words, wherever the new UI is built. "Job" for what a bot does is D3's question; what lives in the Workshop is too.

### D1-11. The Back button stays as it is in the app today (2026-12-23)
- **Chosen:** "Please keep the back button in the UI like it is already."
- **What it is today** (ADR-0020, U111, S126): one row over the content, which never scrolls away and keeps its height; in it, "← Back" when there's somewhere to go back to; also Alt+Left and the mouse's side button; never past the first screen after signing in. No screen has a back link of its own.
- **What it binds:** the new structure (D1-2) keeps that row over the content, beside the bots' column. The prototype's own back links ("← Accounts" over a bot's page) are replaced by it. U111 stands unchanged.

### D1-12. No title "Bots" while the greeting is there (2027-01-01)
- **Chosen:** the design track's recommendation ("as you recommend"). While "Welcome, robin" stands over the overview (D6-16), the title "Bots" isn't drawn. It comes once the greeting is gone.

## D3: what a bot does

All of 2026-12-23, after the user had played the three options with the task "make this bot sell sweet berries, and pay out every two days".

### D3-1. Option A: jobs, background tasks and quick actions
- **Chosen:** "I like option A (jobs) the most. Build on that. The line that says what the bot is doing is good, keep it. Balance and stars are fine where they are."
- **Not chosen:** B (templates with settings) and C (the routine). Both reviews had ranked C first; the user played all three and chose A.
- **What it binds:** a bot has one job, picked from a catalogue; background tasks run beside it; quick actions are buttons. The status line stays. Balance and stars stay where the prototype shows them.

### D3-2. Sell: when the inventory is full
- **Chosen:** "My bot sells as soon as the inventory is full, many times a minute." **"When the inventory is full" is the default** for when to sell; "every X minutes" stays as a choice.
- **With "when full":** no countdown and no progress bar. The line reads like "Farming sweet berries · 1,2M per hour · last sale 6 s ago". "Sold today" and "earned today" stay.
- **The timeline sums up the current hour in one line that updates,** as it does for past hours. If the server sends a chat line for every sale, those are grouped too.
- **It only stands out when something is wrong,** for example no sale for 5 minutes although it should be selling.
- **What it binds:** a sale is no event worth a person's eye; the rate and the last sale are. "Full" means the inventory has no free slot (the design track's reading; the build may refine it to "no room for what it farms").

### D3-3. A payout at a real time of day, and one time picker everywhere
- **Chosen:** besides "from an amount", a payout has a **schedule:** every day, every X days, or chosen weekdays, at a time the person picks, for example "every 2 days at 18:00".
- **The picker:** a spinner with two wheels, hour and minute, 24 hours. Scroll, drag, arrow keys and typing all work.
- **The time zone:** next to it, searchable. The default is the PC's time zone, or Europe/Berlin if it can't be read. No location lookup.
- **In plain words:** "Next payout: Friday 25 Dec, 18:00 (Berlin), in 2 days".
- **Summer time:** a time that doesn't exist that day runs at the next possible moment; a time that comes twice runs once.
- **"Use this same picker everywhere a time of day is set."**
- **What it binds:** "every X days" counts from the day it's set, so the first payout is X days later at that time (the user's example, read on a Wednesday 23 Dec). The zone is stored with the schedule, as a name.

### D3-4. The script decides what the app shows
- **Chosen:** a job's script declares its settings, the background tasks that can run beside it (Pay out, Eat, Stars to spawners) and its quick actions (Sell now, Pay out now), as it already declares its commands and reply patterns. **The app shows exactly those.** "A job without payout shows no payout toggle and no 'Pay out now', not even greyed out. A job that declares nothing shows neither box."
- **A fixed set of controls:** switch, number, amount, item, time of day, duration, choice, player name. "It never brings its own layout or code, and its labels are plain text. The server checks every value against the declaration."
- **Changing the job:** tasks the new job doesn't support are off, but their settings are kept for when the person switches back.
- **What it binds:** this is option B's declaration underneath option A's screens. Nothing a script declares can add a control, a layout or markup.

### D3-5. A job's picture is a real item in an inventory slot
- **Chosen:** "Remove the hand-drawn pictures. Each job shows a real Minecraft item in an inventory slot: Sell the item it sells, Mine a pickaxe, Place the block it places. The script declares which item."
- **Also:** "Hearts, hunger and all items use the real textures, our own drawings are only the fallback. Buttons get one clean icon set."
- **What it binds:** with T-5: in the app the textures are the person's own Minecraft's; in the user's own prototype file Mojang's; in a file for friends and in git, our drawn fallback.

### D3-6. A schedule survives, and a missed payout pays once
- **Chosen:** "The schedule must survive a stop, a job change and a restart. If a payout was due while the bot was offline, it pays once when it's back, never several times."
- **What it binds:** the fleet's server keeps, per task of a bot, when it last ran, how that ended and when it's next due. **This narrows D1-8,** which said nothing in the first build depends on a stored history: one record per task is stored; a feed of events still isn't.

### D3-7. A change restarts only what was changed
- **Chosen:** "A change restarts only the job or task that was changed. A payout that's already running finishes first."

### D3-8. On a shared bot, what gives something away needs Manage
- **Chosen:** "On a shared bot, only Manage can change the receiver, prices, amounts and the schedule. Control can start, pause and use 'Sell now'. 'Pay out now' needs Manage."
- **What it binds:** **it amends the user's guard 4 of ADR-0037** (a receiver or any other name is always fixed in the declared message): a receiver becomes a setting, typed by someone who holds Manage, checked by the server as a player's name, and never taken from chat. The amendment is written into the ADR when this is built.

### D3-9. The user's tuning values are D2's starting point
- **Chosen:** `{"speed":1,"bounce":0.35,"stiffness":0.5,"spacing":1,"hue":262,"tint":"cool","radius":8,"reduceMotion":false,"theme":"light"}`
- **What it binds:** every look of D2 starts from these: the accent's hue, a cool background, 8 px corners, this spring.

### D3-10. Two more controls: an item with a price, and the bot's spot
Asked because D3-4's set of eight had neither, while the prototype's jobs use both.
- **Chosen:** both join the set. "Item with a price" as proposed, for the auction. **The spot,** with the user's rules:
  1. **Off its spot, the job pauses. It doesn't stop.** Once the bot is back, it waits a set time and goes on by itself. "My own scripts work like this today: a server restart or world change moves the bot, and it must not click or sell in the lobby."
  2. **Setup takes no extra step:** the spot is filled with the bot's current position; "Use current position" updates it. The wait before it goes on is a duration, 10 seconds by default.
  3. **A spot is the world plus coordinates with some room around them,** 1 block by default. Coordinates can be decimals and are never compared exactly.
  4. **The same control can also take a block:** "Use the block it's looking at". Place and Mine need that.
  5. **The script declares whether a job has a spot.** AFK doesn't need one.
  6. **The coordinates are shown only to people with Manage.** Everyone else sees "On its spot" or "Paused, not on its spot".
  7. **The app says honestly that the bot doesn't walk back by itself.**
- **Not chosen:** dropping the spot (the design track's recommendation, because a script can't walk a bot back); adding neither.
- **Reason:** the spot isn't about walking back. It keeps a bot from clicking or selling where it doesn't belong.
- **What it binds:** "paused, not on its spot" is a state of a job, beside running and paused for a task. While it holds, the job's tasks that act in the world (Sell, the auction) rest too. The fixed set has ten controls.

### D3-11. On a shared bot, Control changes everything but the four
Asked because D3-8 named what Control can't change and what it can do, and left the job and its other settings open.
- **Chosen:** someone with Control may change the job and every setting except the receiver, prices, amounts and the schedule, "exactly as you wrote it". Those four, and "Pay out now", need Manage (D3-8).
- **Not chosen:** Control changing nothing (the design track's recommendation: one sentence, and almost any setting can move goods); Control only switching between jobs someone with Manage had set up.
- **What it binds:** which items a bot sells, drops or lists, when it sells, and its spot are Control's to change. The server judges each setting by its kind: a receiver (player name), a price, an amount or a schedule needs Manage; everything else Control. With D3-10's rule 6, someone with Control can set the spot ("Use current position") without being shown its coordinates.

### D3-12. A normal user sees what a job sent and read, as plain activity
Asked because "a normal user never sees a script" met the user's guard 5 of ADR-0037 (every match and every send is a line in the script's log in the app).
- **Chosen:** the bot's page keeps a quiet "What it sent and read" view behind a link: each command the job sent and each server line it reacted to, with the time, as plain lines. No script text, no line numbers, no internals. The script's own log is only for whoever may edit the script. Guard 5 stays true in other words. With three additions:
  1. **Repeats are grouped:** "/sell sent 214 times this hour", which can be opened to see the single times. "Otherwise my berry bot fills the list within minutes."
  2. **Today's rule stays:** people without the right to edit see a command as its name only, for example "/pay", because a command can hold a password. **One exception:** someone with Manage on the bot also sees the receiver and the amount of a payout, since they set those themselves.
  3. **An error is one plain sentence** for a normal user: what stopped and what they can do, for example "Selling stopped because of a fault in the job. Tell an admin." The link next to it copies the time and an error ID, nothing from the script. The admin finds the full log with that ID.
- **Not chosen:** no view at all for normal users; the full log as today.
- **What it binds:** a receiver and an amount are shown only to Manage, on the payout's settings as in this view (the design track's reading of addition 2: everyone else sees that a payout exists and when it's next due, not to whom or how much). Every error of a job gets an ID that the script's full log carries too.

### D3-16. A job has exactly the quick actions its maker gave it (2027-01-01)
- **Chosen, in the user's words:** "A job has exactly the quick actions its maker gave it (D3-4). Our AFK job has none."
- **What it binds:** on the bot's page and on its card on the overview alike. A background task that runs beside the job ("Pay out") brings no button of its own. A job without quick actions has no such card. This closes what D4's list had left open.

## D2: the look and the motion

All of 2026-12-23, after the user had tuned the prototype in their own file, with both reviews in.

### D2-1. Look 2 and motion 2, with the user's values as the defaults
- **Chosen:** "Look 2 and motion 2 as they are in the prototype, with these values as the new defaults":
  `{"look":2,"motion":2,"density":"auto","theme":"dark","speed":1,"bounce":0.35,"stiffness":0.5,"spacing":1,"radius":8,"hue":262,"tint":"cool","type":1.07,"shadow":1,"blur":5,"state":1,"reduceMotion":false}`
- **In words:** look 2, "Soft depth" (cards on a ground with a short soft shadow, layers for what floats); motion 2, "Settle" (things are set down where they belong, with a little depth); accent hue 262 on a cool ground; 8 px corners as the base; a spring with 35 % bounce at stiffness 0.5; type at 1.07; shadow 1; state colours at 1.
- **One change to Settle:** "Leave out scaling the whole page while a sheet is open, as the review advises."
- **Not chosen:** look 1 (Graphite), look 3 (Quiet); motion 1 (Travel), motion 3 (Dissolve).
- **What it binds, and what it replaces:** this look replaces the direction chosen in Phase 11 (ADR-0020): U91 ("Bridge": small corners, hairlines), U92 (cool graphite and blue), U100 (4 px corners); and U101's corner scale changes (cards and sheets are rounder than controls, and small labels are pills). The typefaces, the wordmark and the logo stay (U93 to U95). The ADR's amendment is written when the look is built.

### D2-2. Blur behind sheets, at 5, with a way to turn it off
- **Chosen:** "Blur: I do want it, at 5. […] Measure it in a visible window, with Minecraft running next to it. It needs a setting to turn it off, and everything must stay readable without it."
- **What it binds:** the measurement is owed before the build: in a window on the screen, beside a running Minecraft, blur on against blur off (the first measurement compared nothing: both runs had blur on, in a window nobody saw). The switch is one more thing the app keeps on the PC (S92, already amended by D1-9). Without blur, what's behind a sheet is dimmed enough that the sheet reads as on top.

### D2-3. Dark is the preferred theme; light is as finished
- **Chosen:** "Dark is my preference. Light stays available and has to look just as finished."
- **What it binds:** dark is the theme the design is judged in first, and the prototype's default. Both themes pass every check; neither is derived carelessly from the other. Which theme the app starts in on a new PC (dark, or Windows' own setting as today) isn't said here.

### D2-4. Density adapts to the window by itself
- **Chosen:** "Density 'auto' adapts to the window size by itself. No separate setting for it in the first version."
- **What it binds:** a small window gets the compact form without anyone choosing; nothing is stored for it.

### D2-5. Contrast is checked with these values, also where it wasn't
- **Chosen:** "Check the contrast in both themes with these values, also for placeholders, disabled text, text over textures and focused controls, since those weren't measured."
- **What it binds:** "none below AA" may only be said of what was measured, and this is the list. Disabled text is measured and reported even though the standard exempts it.

### D2-6. A value that causes a real problem is shown with its alternative
- **Chosen:** "If one of these values causes a real problem, tell me which one and show me the alternative in the prototype."

### D2-7. Sheets for choosing, inline for confirming
Asked because the prototype opens sheets, the app has none, and ADR-0017 records "inline confirmations, no dialog" as the user's choice.
- **Chosen:** a sheet opens where something is picked or set up (items, a job, a schedule, adding a bot). A confirmation (stop, remove, pay out) stays in place on the page, as today. A sheet that shows a secret, such as a Microsoft link's code, closes at once with no fade.
- **Not chosen:** sheets for everything; no sheets.
- **What it binds:** ADR-0017's decision stands in what it was about, confirmations. The sheet is a component of the app's own (the usual library's adds styles the app's policy blocks): focus kept inside, the page behind inert, Escape, focus back to what opened it.

### D2-8. Nothing moves by itself under the pointer
Asked because a bot that starts to need its person moved to the front by itself, and could put another bot's button under a press.
- **Chosen:** the order of cards and rows changes by itself only while the pointer and the keyboard focus are elsewhere. While the person is on the list it stays still, and a small line offers the new order ("1 bot needs you: show it first"). A number that changes by itself changes in place without rolling; it rolls only after the person's own action. Chat and timeline get one "Pause updates" control.
- **Not chosen:** an order that never changes; everything moving as in the prototype.
- **What it binds:** no motion may change what is under a press. It also answers the standard's rule that content updating by itself can be paused (WCAG 2.2.2).

### D3-13. On a shared bot, Control sees the balance
Asked because building D3-12 showed that the balance gives a payout's amount away: it drops by exactly that much.
- **Chosen:** accept it. Someone with Control sees the balance as before. Hidden from them stay the receiver, the amount as a number in the settings and views, and a command's arguments.
- **Not chosen:** hiding the balance, the earnings and the totals from Control; showing Control the amount too.
- **Reason:** the balance is what a friend running a bot most needs to see; the receiver is the sensitive part.

### D3-14. Control may switch a payout on and off
Asked because D3-11's four things Control can't change don't include the switch, while switching it on sends money.
- **Chosen:** Control switches the Pay out task both ways. It can only ever pay the receiver, and by the amount or the schedule, that someone with Manage set.
- **Not chosen:** Control only switching it off (the design track's recommendation); only Manage touching it.
- **What it binds:** with D3-8, "Pay out now" still needs Manage: Control can let a payout that Manage set up run, and can't cause one at a moment of its own choosing.

### D3-15. "The schedule" means the schedule of what moves money or items away
Asked because D3-8 gives "the schedule" to Manage, and a job can have other times.
- **Chosen:** Manage is needed for the schedule of anything that gives something away: a payout's, and the auction's listing time, since a listing hands items to whoever buys. A time that gives nothing away (when a bot eats) is Control's. The server judges by what the task does, not by the kind of control.
- **Not chosen:** only the payout's; every time and schedule.
- **What it binds:** it refines D3-11: the four things (receiver, prices, amounts, schedule) are judged by what they belong to. A task or job declares, and the server decides from the declaration, whether it gives something away.

### As built, by the design track: the auction has a spot
D3-10 says the auction rests while the bot is off its spot, and the first list of the auction's settings had none. It has one now, or it could never rest.

### D2-9. Of the five problems, only the result's time changes (2026-12-23)
Shown as "Problems and alternatives" in the prototype, each with its measured case (D2-6).
- **Chosen:** "For everything except the last problem I take my own values. Only the 4 s result can change to 8 seconds."
  - **A result stays 8 seconds,** or until another screen opens, in place of 4.
  - **Kept as the user has it:** the overview at 800×600 (a third card cut off; two whole bots of an admin's five); a bot's page at 800×600 with the inventory below the fold; "Start" in the accent on a stopped bot's card while "Sign in again" is quiet; labels and states on a grey ground like buttons.
- **Not chosen:** the tighter overview for small windows; the inventory first in a small window; the accent on the button that fixes a bot; labels without a ground.
- **What it binds:** these four are decided, not open faults: a later review that finds them again is answered with this entry. The bot's page is D4's topic, which may place the inventory anew for its own reasons.

### D2-10. The blur isn't measured beside Minecraft (2026-12-24)
- **Chosen:** "The blur I won't test. I mean people can disable or enable it in settings and it seems fine at the moment."
- **What it binds:** it lifts D2-2's condition that the blur be measured in a visible window with Minecraft running. Blur at 5 stays the default, with its switch, and everything stays readable without it. What was measured stands as it is: once, in a visible window without the game, one late frame in about 1,080 with the blur on.

### D2-11. A new PC starts as Windows is (2027-01-01)
- **Chosen, in the user's words:** "A new PC follows Windows: light if Windows is light, dark if it's dark. Profile offers "Like Windows", "Light" and "Dark"."
- **What it binds:** it closes D2-3's open point. Dark stays the theme the design is judged in first. "Like Windows" follows a change of Windows while the app is open. The choice is kept on the PC.

## D9: server presets

### D9-1. Presets are values in three steps, and people can have their own (2026-12-24)
Asked among: the order both reviews proposed; the fleet's own copy as the prototype shows it; values from the repository only; presets that bring their own jobs.
- **Chosen:** the reviews' order, "plus people's own presets, with these rules":
  1. **The shipped preset is never edited itself.** An admin can correct what bots read in it (menu titles, button names, replies) for the whole fleet, but no commands.
  2. **Everyone can make their own preset:** from scratch for any server, or with "Make my own copy" from a shipped one such as HugoSMP. In their own preset they can change everything, commands included. "It's their own responsibility."
  3. **A preset applies only to bots where someone with Manage has picked it.** "So nobody can change what other people's bots do."
  4. **A person can share their preset with the fleet.** If its owner changes it later, other people's bots keep the old version until someone with Manage on them accepts the new one. Show what changed.
  5. **A copy doesn't update by itself.** If the original changes, show "The HugoSMP preset has changed" with the differences, and let the person take over single values.
  6. **A preset holds only values, never code, and no personal data:** receivers, amounts and coordinates stay in the bot's own settings. The server checks every value.
  7. **Every correction by an admin is in the audit log,** the app shows who changed what and when, and "Back to the shipped value" undoes it. If a new release brings its own value for something that was corrected, an admin picks one.
  8. **A payout whose reply isn't recognised is never sent again by itself.** The bot stops that payout and asks.
  9. **If a job holds because a menu changed, say so in plain words and who can fix it.**
- **The order:** "first the shipped presets, then the admin's corrections, then own presets and copies. Keep the first two steps simple, but choose the file format so that step three doesn't need a new one."
- **Not chosen:** presets that bring their own jobs (B); a fleet copy an admin edits for everyone, commands included (C as drafted).
- **What it binds:** a preset is one form of file for all three kinds (shipped, a person's own, a copy), and a bot's setup names which preset it uses and at which version. Rule 7 means the audit log holds a corrected value's old and new text, which it doesn't for a server's settings today. Rule 8 makes "sent, and the answer wasn't understood" an end of its own for a payout.

### D9-2. A shipped preset applies by itself; a person's own is picked (2026-12-24)
Asked because D9-1's rule 3 (a preset applies only where someone with Manage picked it) met D1-4 (every bot on a preset's server reads its values by itself).
- **Chosen:** a bot on a server with a shipped preset uses it by itself, by the server's address, with the admin's corrections to what it reads. Picking is for a person's own preset, a copy or a shared one: only someone with Manage on a bot can put one of those on it, in place of the shipped one.
- **Not chosen:** every preset picked, the shipped one included; the shipped one applying by itself with a "No preset" choice per bot.
- **Reason:** a new friend's bot just works, and the rule's reason holds: nobody can change the commands another person's bot types.
- **What it binds:** D1-4 stands. A bot's setup holds "the shipped preset of its server" or a picked preset with its version.

### D9-3. No switch: a preset shows for everyone who may see the bot (2026-12-24)
Asked because both reviewers found the per-person switch misleading: with it off a bot still sells and pays out, and what a preset types stood at a switch that changes nothing on the account.
- **Chosen:** no switch at all. A bot on a preset's server shows what the preset brings to everyone who may see that bot.
- **Not chosen:** a view switch said plainly (the design track's recommendation); a switch that also stops the person's bots.
- **What it binds:** **it replaces D1-3** (a preset is switched on by each app user for themselves) and the switch in D1-6: under "Servers" a person sees the presets and their own bots' servers, with nothing to switch. Nothing is stored per person for presets. What a job types on an account, and the note on the server's rules, are shown where a job is set on a bot. The first run's "Where do your bots play?" only says where the first bot will play.

### D9-4. Someone with View sees everything about a bot's preset (2026-12-24)
Asked because S54 (ADR-0019) keeps a bot's server from someone who may only view it, and a preset's name and values tell where a bot plays.
- **Chosen:** a viewer sees the preset's name, its values and its timeline lines, as everyone else who may see the bot.
- **Not chosen:** the values without the preset's name (the design track's recommendation); none of it below Control.
- **What it binds:** **it lifts S54 for a bot whose server has a preset:** which preset a bot uses, and so where it plays, is told to everyone who may view it. The server's address itself, and a bot on a server without a preset, stay as S54 has them. The ADR's amendment is written when it's built.

### D9-5. Making a preset by pointing, not by a "Look now" button (2026-12-24; confirmed in the prototype on 2026-12-25)
Asked because making one's own preset needs the sidebar's lines and a menu's texts, and spike S5's rule is that a sidebar line nobody asked about never leaves the agent.
- **The user's answer:** yes, on a bot the person holds Manage on, on demand, "but without a 'Look now' button. It doesn't fit the design. Picking works as everywhere else in the app":
  1. **The person first chooses which of their bots to use,** one they Manage on that server. If there's only one, it's already chosen.
  2. **The sidebar:** a field such as "Money" opens a sheet that shows the bot's sidebar right away, drawn as in the game. Click the line, and the app fills in its label and shows the value it reads ("Money: 120,50M"). No extra button, and the bot's job goes on, since only the sidebar is read.
  3. **A menu:** the person enters the command, for example `/sell`, and presses "Open menu". The sheet shows the menu as a Minecraft grid with the real textures. Click the button in it, and the title and the button's name are filled in. The app says beforehand that the bot types the command and pauses its job for a moment. It only looks, it never clicks anything, and it waits until a running payout is finished.
  4. **Every field can also be typed by hand,** for example when no bot is online.
  5. Only with Manage, nothing stored, limited and audited.
- **"Use look 2 and motion 2, and show it in the prototype before it counts as decided."** Shown on 2026-12-25, in the user's own file with the game's textures: "The preset maker is right."
- **What it binds:** it amends spike S5's rule for this one case: while a person fills in a preset's sidebar field, the chosen bot's whole sidebar is shown to them, and to nobody else.
- **A figure in the user's example** came from a real account and is replaced here by a made-up one (ADR-0060, T6).

### D9-6. "Open menu" types any bare command name, and says so first (2026-12-25)
Asked because the bot really types the command a person enters in the preset maker, and some commands act without a menu: one that takes the bot somewhere moves it off its spot, and its job then rests until someone brings it back (D3-10).
- **Chosen:** a warning is enough. Any bare command name is taken (no player, no amount), with a clearer sentence before the press: "BerryBot types /sell. If this command does more than open a menu, that happens too." If no menu opens, the app says so.
- **Not chosen:** a second, inline confirmation at every look; only commands a shipped preset already names.
- **Reason:** by D9-1's rule 2 the same person may put any command into their own preset anyway, and no list can know every server's commands.
- **What it binds:** D9-5's bounds stay: only with Manage on that bot, a limit on how often, an audit entry for every look, and the app never clicks. When the command opened no menu and the bot is off its spot afterwards, the sheet says that too (the design track's addition).

### D9-7. A payout's unknown reply is suggested to who can add it (2026-12-25)
Asked because building D9-1's rule 8 showed that "It arrived: go on" doesn't teach the preset anything: the next payout stops again, until an admin acts.
- **Chosen:** "'It arrived' also suggests the reply to the admins, who add it with one click. Only a line from the server counts, never a player's chat."
- **What it binds:**
  - The suggestion goes to whoever may change that preset: the admins for a shipped one (it becomes a correction of theirs, rule 1), its owner for a person's own or a shared one.
  - **Only a line the server itself wrote** can be suggested or matched as a payout's reply: one the server's chat formats (D5) class as the server's own. A line in a player's chat form never counts, and a line that can't be told from one isn't suggested.
  - **The receiver and the amount leave the bot's holder as blanks** (the design track's addition): the server knows what it sent, and puts `{player}` and `{amount}` in their place before anyone else sees the line. A receiver is Manage's alone (D3-8), and a preset holds nothing of a person (rule 6).
  - Adding it is one click, an audit entry as every correction (rule 7), and reaches every bot at its next turn. The same sentence suggested twice is one suggestion.
  - **The admin's click is the check:** a reply that's added decides from then on what counts as "paid". The screen shows the whole sentence and who suggested it.
  - **Found while it was built, the design track's additions:** "Add it" adds the sentence beside the ones the preset knows, as the user's word says, so a preset can know several answers to a payout and a server that uses both keeps working. A suggestion can be turned down ("Don't add it", an audit entry), and a turned-down sentence isn't suggested for that preset again.

### D9-8. A renamed command: an admin suggests, the bots' holders accept (2026-12-25)
Asked because rule 1 keeps commands out of an admin's corrections, so a renamed command left everyone waiting for a release or making a copy each.
- **Chosen:** "an admin can suggest the new one. A bot uses it only once someone with Manage on it accepts, with one click for all their bots."
- **What it binds:**
  - A suggestion is a bare command name for one of the preset's commands, checked by the server like a command in a person's own preset, and an audit entry with the old and the new name.
  - Until it's accepted a bot keeps the shipped command. If that no longer works, its job holds and says that an admin suggests another command, with the one press to accept.
  - **"All their bots" is every bot the person holds Manage on that uses this preset.** An Admin holds Manage on Members' bots as the rights are today, so an Admin's own accept covers those; the Owner's and other Admins' bots wait for their own holders. Each accept is an audit entry, and which bots took the suggestion is stored with their setup.
  - A release that brings the same command ends the suggestion. One that brings another is an admin's to pick, as in rule 7 (the design track's reading).
  - **Found while it was built, the design track's addition:** an admin can take a suggestion back. Nobody is offered it any more; a bot whose holder had accepted keeps the command and says so, with a way back to the shipped one for someone with Manage.
- **Reason:** rule 3 stands: nobody changes what a bot types but someone who holds Manage on it.

### D9-9. A private preset shows its name alone below Manage (2026-12-25)
Asked because D9-4 lets everyone who may see a bot see its preset's values, so a preset marked "Only you see it" could be read by anyone with View on a bot that uses it.
- **Chosen:** "people with View or Control see only its name. The values need Manage on the bot."
- **What it binds:** **it narrows D9-4** to shipped and shared presets. Of a preset its owner hasn't shared, someone with View or Control on a bot gets the name; what it holds (commands, titles, button names, labels, replies) is sent only to someone with Manage on a bot that uses it, and to its owner.
- **Refined the same day by D9-14:** where a job is set, someone with Control sees the names of the commands that job will type, and nothing else of the private preset.
- **Widened on 2026-12-28 by D4-12:** the values such a preset reads are shown with their labels to everyone who may see the bot.
- **The design track's reading, not asked:** what the bot *reads* with it (a balance) stays shown as before (D3-13, D9-3). And "What it sent and read" still names a command it typed ("/sell") to everyone who may see the bot (D3-12): what an account typed is the business of everyone it's shared with.

### D9-10. A person can delete their own preset (2026-12-25)
Asked because the prototype had "Stop sharing" and no way to delete, and no rule said what happens to the bots that use it.
- **Chosen:** "yes. Show which bots use it first. They go back to the shipped preset, or the job holds if there is none. Others keep the version they accepted."
- **What it binds:**
  - Before the delete, the bots the person put it on are listed by name. Afterwards each uses its server's shipped preset; on a server without one, a job that needs a preset holds and says why. A payout that's running finishes first (D3-7).
  - **Bots of other people who picked the shared preset keep the version they accepted.** The fleet's server keeps that version for as long as a bot uses it. The list names only bots the person may see; of the others it says only that they keep their version (the design track's addition: a count would tell of bots they may not see).
  - **The design track's addition, not asked:** on such a bot the preset's line says that its owner deleted it, and someone with Manage can keep it, pick another or make it their own copy. Otherwise nobody could ever correct it again.
  - The delete is an audit entry.

### D9-11. "Keep the old one" may stay for good (2026-12-25)
Asked because a bot that keeps an old version of a shared preset, or a copy that leaves a change of its original aside, had no end and was asked again at every change.
- **Chosen:** it "may stay forever, with a small hint that there's a newer one."
- **What it binds:** the question comes once per change. After "Keep the old one" the bot's preset line carries a quiet hint ("There's a newer version"), which opens what changed, with the same two choices, at any time. The server keeps an old version for as long as a bot uses it.

### D9-12. How numbers are read, and the texts for someone else's login, change only with a release (2026-12-25)
Asked because an admin's corrections cover titles, button names, labels and replies, and not how a number is written (1,25M or 1.25M) nor the texts that mean "someone else logged in".
- **Chosen:** these two "change only with a release."
- **What it binds:** an admin's corrections to a shipped preset are exactly: a menu's title, a button's name, a sidebar's label, a reply. In a person's own preset, how a number is read is theirs to set (rule 2).
- **The design track's reading, not asked:** the fleet's own settings per server, which an admin edits today (its login texts among them), stay as they are, and their texts count beside a preset's. No preset and no correction can take a login text away: one text more only makes a bot pause once more, one less could make it reconnect into a person's login.

### D9-13. No fleet-wide "off" for a preset in the first build (2026-12-25)
Asked because a shipped preset applies by itself (D9-2) and nobody has a switch of their own (D9-3), and the architecture review had proposed a fleet's "don't use this preset here".
- **Chosen:** no, not in the first build.
- **Not chosen:** a brake any admin can pull; one only the Owner can pull.
- **Reason:** nothing a preset brings runs until someone sets a job on a bot; a job whose menu doesn't fit holds by itself; an admin can already stop the bots they manage. The switch would let an Admin hold the Owner's and other Admins' bots, which today's rights refuse. It keeps the first two steps simple.

### D9-14. Where a job is set, Control sees the names of the commands a private preset types (2026-12-25)
Asked because building D9-9 showed that it meets D9-3: someone with Control can set Sell on a shared bot that uses a private preset, and wasn't told what it will type.
- **Chosen:** "where a job is set, someone with Control sees the names of the commands it will type, and nothing else of the private preset."
- **Not chosen:** nothing, with a line saying that the preset decides; Control not being able to set such a job.
- **Reason:** whoever sets a job on an account should know what it types, and these names show anyway in "What it sent and read" once the bot has typed them.
- **What it binds:** it refines D9-9: of a private preset, the names of the commands a job types are sent to everyone who may set that job on the bot. Its titles, button names, labels and replies stay with Manage.

### D9-15. HugoSMP alone ships at first, and the user looks at every proposed preset (2027-01-01)
- **Chosen:** the design track's recommendation ("as you recommend"). One preset ships with the first release that has them. A preset somebody proposes for the repository is a pull request, and the user looks at it before it's merged.

## D6: the first run

### D6-1. Option E, the guide and then a card, with the new first screens (2026-12-26)
Asked nothing: the user chose after trying options A to D on 2026-12-25, asking for a fifth of their own, and trying that one with the first screens as a switch of their own.
- **Chosen:** "I choose D6 option E, the guide, with the new first screens."
- **Not chosen:** A (one guide up to a running bot), B (the door, then a list), C (asked when first needed), D (when needed, with one card), which was the design track's recommendation; the first screens as they were.
- **Reason, in the user's words when they asked for it (2026-12-25):** "I like the basic idea of the guide." The first screens as they were were "too messy" and had no "personality that hooks you in the startup".
- **What it binds:**
  - **The order:** in the guide, the invitation is pasted, the sign-in is made and 2FA is set up; then, still in the guide, this PC's connections (your Minecraft, how items look). Then the main window, with a card that leads to the first bot.
  - **The guide holds no bot.** "Add a bot" is the same sheet for the first bot and every later one, and it begins at Microsoft's code.
  - **How the account is handled is said once, in the guide,** and never again when a bot is added.
  - **A welcome** leads from the guide's last page into the main window. Any click or key ends it at once.
  - **The small motions of the guide** (the connection found, the digits, the codes, the rail) run on the decided motion (D2-1), and stand still with less motion.
  - **The first screens:** the mark with one line, two equal ways in ("I have an invitation", "I have a sign-in already"), and the pasted invitation answered by the server's name.
- **Known when chosen:** E takes more pages and clicks than the other four (a Member: 20 pages and 20 clicks with the new first screens; A 18 and 19; B, C and D 15 and 16 with the first screens as they were). It asks about the launcher before there's a bot.

### D6-2. A bot can be set up and started before its account is approved (2026-12-26)
Asked because both reviews showed that the wait for an admin needn't sit in the middle: the server already lets a person choose the server and the job and press Start while the account waits, and the bot then starts by itself (ADR-0019, S50).
- **Chosen:** yes, all of it: server, job and Start before the approval.
- **Not chosen:** setting up before and Start only afterwards; nothing before the approval.
- **Reason (the design track's, accepted):** "Add a bot" is one sitting, and the wait comes last, where the start card can say who it waits for. Nothing new is needed from the server.
- **What it binds:** the bot starts by itself when an admin approves, at whatever hour. The card and the bot's row say that it waits, and for whom.

### D6-3. Playing as a bot needs Manage (2026-12-26)
Asked because the security review found that "anyone with Control may take over a shared bot" (the user's decision of 2026-12-23, Plan.md P18.8) gets around three later decisions: whoever plays can type any command, and so with Control alone pays money away (D3-8), sees the coordinates (D3-10) and types commands off the allowlist (D3-11).
- **Chosen:** Manage only.
- **Not chosen:** Control, with the share sheet saying plainly what playing allows and the gap accepted; a tick per share ("may play as it"), a new right on the server.
- **Reason (the design track's, accepted):** D3-8, D3-10 and D3-11 mean nothing if Control can play.
- **What it binds:** **it changes the user's decision of 2026-12-23:** the takeover is an action under Manage, not Control. "Play as this bot" shows only for someone who holds Manage; with Control it isn't offered, and the server refuses it. A friend who should play gets Manage. The takeover stays audited at its start and its end, and the account's owner sees who plays.

### D6-4. Everyone with Manage may take a bot back from whoever plays as it (2026-12-26)
Asked because the prototype let only the account's owner end someone else's game, and nobody else could if the owner was away.
- **Chosen:** everyone who holds Manage on the bot.
- **Not chosen:** the account's owner alone; the account's owner and the fleet's Owner.
- **Reason (the design track's, accepted):** it's who may play (D6-3), so one rule covers both, and an Admin can already stop a Member's bot.
- **What it binds:** everyone who may see the bot reads who plays as it. "Take it back" ends that person's game, lets the bot go on with its job, and is an audit entry.

### D6-5. The page about the account names who else can use it, in full (2026-12-26)
Asked because the security review found that the sentences before linking left out who gets power over the account: the fleet's Owner, and for a Member every Admin, holds Manage on it.
- **Chosen:** keep it in full, as built: "The fleet's owner and its admins can start it, stop it, send commands and play as it, as you can." An Admin reads the same about the owner alone; the Owner reads "Nobody but you, until you share it."
- **Not chosen:** a shorter sentence ("can use the bot too"); nothing.
- **Reason (the design track's, accepted):** it's true today, and a friend should know it before they hand over a Minecraft account.

### D6-6. Confirming 2FA signs the person in; no page for the next six digits (2026-12-26)
Asked because the server signs nobody in when 2FA is confirmed: the confirming code is used up, and the server asks for the next one (ADR-0016), which is a page more in the guide and up to 30 seconds of waiting.
- **Chosen:** change the server.
- **Not chosen (the design track's recommendation):** keep the page, as the server works today.
- **What it binds:**
  - The guide has no page "Type the next six digits": after the six digits that confirm 2FA and the recovery codes, the person is signed in.
  - **It changes a rule of ADR-0016** and needs an ADR of the build track's: confirming 2FA and signing in become one step with one code.
  - **The design track's reading, not asked:** the rule's purpose stays. A code is still used once: the confirming code's step is still recorded as used, so it can't sign in a second time. The recovery codes are still shown before the app lets the person on.
- **Until it's built:** the app keeps the page, since today's server asks for it.

### D6-7. One fixed port for "Play as this bot" (2026-12-26)
Asked because the security review proposed a new port each time for launchers the app starts directly: whatever connects first becomes the bot.
- **Chosen:** one fixed port for every launcher.
- **Not chosen:** a fresh port where a launcher is started directly, the fixed one only for the saved entry.
- **Reason (the design track's, accepted):** a fresh port hides little from a program on the same PC, and it would be two paths to build, test and explain.
- **What it binds:** the review's other rules hold with it: the port is bound on `127.0.0.1` alone and exclusively, open only after the click, takes one login, has limits and a deadline on the first bytes, and closes again. The app shows the name the game arrived with.
- **The design track's reading, not asked:** this settles what the game shows when "AfkFleet" is clicked without the app. The port is closed then, so the game says in its own words that it couldn't connect. The prototype's second sentence (afkfleet's own line) goes.

### D6-8. The guide has no "Ready" page (2026-12-26)
Asked because the guide's last page asked for nothing but a press on "Open afkfleet", and made E the longest of the five options.
- **Chosen:** drop it.
- **Not chosen:** keep it, as tried.
- **Reason (the design track's, accepted):** the greeting in the app already says where the things left for later are; it saves a page and a click.
- **What it binds:** the answer on the guide's last connection page plays the welcome. The rail's last stage goes with the page, or stands for the welcome alone; the prototype shows which.

### D6-9. The page about the account can't be put off (2026-12-26)
Asked because the guide had "Finish later" on every page after the sign-in, so someone could link an account later without having seen "How your account is handled", which "Add a bot" no longer shows (D6-1).
- **Chosen:** no "Finish later" on that page.
- **Not chosen:** letting it be skipped and showing it once before the first bot; letting it be skipped with only a hint in the greeting, as built.
- **Reason (the design track's, accepted):** it asks for one press, and it's the one thing a friend should have seen before handing over an account.
- **What it binds:** "Finish later" begins at this PC's connections. The greeting's line "How your account is handled is under Accounts" goes: nobody arrives without having seen it.
- **The design track's reading, not asked:** the page comes in every run of the guide, so also once on a second PC. The server then needn't keep who has read it.

### D6-10. The welcome plays whenever the guide ends (2026-12-26)
Asked because the welcome also played after "Finish later", and it could have been kept for those who went to the guide's end.
- **Chosen:** always.
- **Not chosen:** only at the guide's end.
- **Reason (the design track's, accepted):** it's the way from the guide into the app whichever button ends it; one way to build. It takes about a second and a half, and any click or key ends it.

### D6-11. "You're invited" names no role (2026-12-26)
Asked because the new first screen showed "For a Member" beside the server's name, which the app can't know: today's invitation names no role, and the role is the server's to say once the invite is used.
- **Chosen:** drop the tick.
- **Not chosen:** a line in the invitation's text that the app repeats; a new answer of the server's for whoever holds a code.
- **Reason (the design track's, accepted):** the app could only repeat what a pasted text claims, and whoever writes that text can claim anything.
- **What it binds:** the role shows after the sign-in, when the server has said it. Nothing is asked of the build track for it.

### D6-12. The first page's line stays (2026-12-26)
Asked because the coder wrote the line under the mark, and it could have been plainer.
- **Chosen:** keep it: "You go to bed. Your bots keep playing Minecraft."
- **Not chosen:** "Minecraft bots that stay online for you."; no line.
- **Reason (the design track's, accepted):** it says what afkfleet is for in a picture a friend understands at once, and it's the only sentence on the page.

### D6-13. The drawn heads on the first page stay (2026-12-26)
Asked because three drawn bot heads stand at the first page's bottom edge, half out of sight, and the mark alone would have been calmer.
- **Chosen:** keep them.
- **Not chosen:** the mark alone.
- **Reason (the design track's, accepted):** they're the only thing on the page that says Minecraft without words, and they move a little.
- **What it binds:** they are the app's own drawings. Nothing of Mojang's is on a screen that shows before anyone has signed in.

### D6-14. The guide's rail begins on the second page (2026-12-26)
Asked because, with the new first screens, the first page has no rail and it comes in when the invitation is pasted.
- **Chosen:** from the second page, as built.
- **Not chosen:** no rail until after the sign-in; a rail from the first page.
- **Reason (the design track's, accepted):** the first page is a choice and not a step; from the second page on the rail tells a friend how far it still is.

### D6-15. "Where's your sign-in?" asks for the address alone (2026-12-26)
Asked because a friend at a new PC may not know the server's address any more, and the reviewer who played one got stuck there.
- **Chosen:** the hint as built: "Like https://fleet.example.com. It stood in your invitation, or you gave it to your own server."
- **Not chosen (the design track's recommendation):** the page also taking the whole old invitation and saying so.
- **What it binds:** the page asks for an address and promises nothing else. Whoever lost it asks the person who invited them.

### D6-16. The greeting stays until the person leaves the overview (2026-12-26)
Asked because "Welcome, robin" could also have stayed for the first day, or until the first bot is online.
- **Chosen:** until they leave the overview once, as built; then it's gone for good.
- **Not chosen:** the whole first day; until the first bot is online.
- **Reason (the design track's, accepted):** it greets the arrival and then makes room; the start card carries what comes next.

### D6-17. The launchers the friends use: all of them, CurseForge too (2026-12-26)
Asked because the features brief left open which launchers are polished first.
- **Answered:** the official launcher, Prism or MultiMC, Modrinth, Lunar or NoRisk, and CurseForge.
- **What it binds:** no way is a rare one. The saved entry "AfkFleet" (the official launcher, CurseForge) is as finished as the direct start, since several friends will only ever see that one.

### D6-18. The instance is picked from a list of folder names; the typed name is the fallback (2026-12-26)
Asked because the app has to know the instance to start Prism, MultiMC, NoRisk or Modrinth straight into a bot. The design track had offered a typed name and a dropped shortcut, and had ruled a list out as "reading the launchers' own files".
- **Chosen, the user's own idea:** "Can't we just look at the existing profiles in the launcher and read them from the folders? I mean the folders tell you nothing but you know where they lie, so nothing else would be read right?" Confirmed as: yes, list the names, "but also try to do it for NoRisk, it should also work". And: "Modrinth can be manual for now but write down to fix that later on."
- **Not chosen:** the typed name alone (the design track's first recommendation, with the shortcut later); the shortcut from the start.
- **What it binds:**
  - **It widens a rule.** "The app opens no launcher's folder" becomes: the app lists the names of the folders inside a launcher's `instances` folder, opens no file there, and looks nowhere else in the launcher's folder. The sign-in tokens lie beside `instances`, not in it (S4).
  - **Prism, MultiMC, ATLauncher:** an instance's ID is its folder's name, so the list is what the start needs. It shows folder names, which are the launcher's shown names unless an instance was renamed.
  - **The typed name stays** for whoever's list is empty: a moved instances folder or a portable install, whose place is written in a file the app doesn't open.
  - **A folder's name is untrusted text:** checked against the same strict pattern as a typed one before it's handed to the launcher.
  - **NoRisk: to be tried.** S4 found its profiles in one file, `profiles.json`, which the rule doesn't open. If its profiles also lie as folders whose names its start accepts, it gets the same list; otherwise the typed name. The build track checks it.
  - **Modrinth: by hand for now,** with the saved entry "AfkFleet". Its instances are in the same database file as its sign-in. **Noted to fix later:** the shortcut (S4's way), or whatever Modrinth offers by then.
  - The dropped shortcut isn't built in the first build.

### D6-19. "Test it" stays in the guide (2026-12-26)
Asked because in option E the launcher is set up before any bot exists, so the test needs a local port that answers a game without a bot behind it, which the build track doesn't plan today.
- **Chosen:** keep the test.
- **Not chosen:** no test in the guide, with the first "Play as this bot" as the test.
- **Reason (the design track's, accepted):** without it the guide could only write a choice down, and a wrong version or a wrong instance would show days later, at the moment the friend wants to play.
- **What it binds:** the build track adds a port that answers a game without a bot: it tells the game's version, the name it arrived with and "the port is taken" apart, answers the server list's status request properly, and counts only a login as "arrived" (D6-7's rules hold for it).

### D6-20. "Start when approved" while the approval is open (2026-12-26)
Asked because the last page of "Add a bot" said "Start AfkBot1" also when nothing starts at the press (D6-2).
- **Chosen:** while the account waits for approval the button reads "Start when approved", with a line under it naming who approves; once approved, and for the Owner, "Start AfkBot1".
- **Not chosen:** one wording always.
- **Reason (the design track's, accepted):** a button says what the press does.

### D6-21. The page says what happens to the account, not which one to use (2026-12-26)
Asked because "Use your second account, not the one you play on" left a friend with one account without an answer.
- **Chosen, in the user's words:** "I would remove the saying of use your second account and focus more on what's happening to one account, like saying whilst in use you can't play on the account while afking it or something more fitting."
- **Not chosen:** adding a sentence for people with one account (the design track's recommendation); the sentence as built; "a bot needs an account of its own".
- **What it binds:** "Use your second account" goes, here and wherever else the first run says it. The page says what holds for any account a bot plays on.
- **The design track's wording, to be shown in the prototype before it counts:** "A bot plays on an account that owns Minecraft: Java Edition. While the bot is online, you can't play on that account yourself: stop the bot first, or use 'Play as this bot'. What happens if you join anyway is said where you choose the server."

### D6-22. Recovery codes that were never saved are said until new ones are made (2026-12-26)
Asked because someone can close the app on the page that shows the recovery codes: 2FA is on then, and the codes were never saved.
- **Chosen:** say it until fixed: after the next sign-in the start card says that no recovery codes are saved, with a button that makes new ones.
- **Not chosen:** nothing; the codes' page again at once, in the way.
- **What it binds:** the server knows whether the person confirmed the codes as saved, and the app can ask it. **To check against today's server:** whether that's kept, and how a person makes new recovery codes today.

### D6-23. A Member's limit is 10 accounts, said before linking, and an admin can raise it per person (2026-12-26)
Asked because someone at the limit went through Microsoft's sign-in and was told only afterwards that it's one too many.
- **Chosen, in the user's words:** "The limit should be way higher like 10 per member. Say so before the linking process so the user saves the time and add a feature for the admins to set that limit higher per user."
- **What it binds:**
  - **The default becomes 10.** Today it's 3, one value for the whole fleet in the server's configuration (`max_per_member`, 1 to 100), set by the host.
  - **"Add a bot" says it before its first page** when the person is at their limit: how many they have, and that an admin can raise it or an account can be removed under Accounts. No sign-in at Microsoft is started for nothing. The app gets the person's limit and count for it.
  - **New on the server: a limit per person,** which an admin sets, with an audit entry. It's the build track's to plan.
- **The design track's readings, not asked:** "admins" means the fleet's Owner and its Admins; the limit can only be raised above the fleet's default, up to the bound the configuration has today (100); where it's set is the user's row under Admin, which is drawn with that screen (D5).

### D6-24. "They're the same" stays at the certificate (2026-12-26)
Asked because a certificate file and the invitation's fingerprint usually come from the same person, so their agreeing shows that they belong together and not that they're honest.
- **Chosen:** as built: "They're the same."
- **Not chosen (the design track's recommendation):** "The file fits the invitation", with a line that both came from whoever invited the person.

### D6-25. After a new Minecraft version, "This PC" speaks about the launcher and the pictures (2026-12-26)
Asked because a finished setup is out of date in two ways after a version bump, and "This PC" spoke only about the launcher.
- **Chosen:** both in one notice, each with its own button: test your Minecraft again, and get the new pictures.
- **Not chosen:** the launcher alone.
- **What it binds:** until the new pictures are fetched the old ones stay in use, and an item they don't have shows the app's own drawing. "This PC" keeps the version the pictures came from, beside the version the test passed with.

### D6-26. "Make new codes" asks for the password again (2026-12-27)
Asked because the review of the decided way found that D6-22's button is a new way to replace a login credential: in the prototype one press made ten new recovery codes and made the saved ones worthless. Whoever sits at an unlocked PC, or holds a stolen session, would get ten valid codes.
- **Chosen:** the password again, as replacing the authenticator asks for it.
- **Not chosen:** sending the person through "Replace authenticator" (safe, and much more work for someone who only closed a page too early); one press, as built.
- **What it binds:** a third action that steps up. **It changes the rule of ADR-0028** ("exactly two routes step up"; a new one needs the user's word, and this is it). The build track writes it down, with the route's limit class and audit entry, whether other sessions end, and what "saved" is on the server. It answers D6-22's "to check": today the server keeps no such mark and has no route for codes alone.

### D6-27. Stop works while somebody plays as the bot, and says whose game it ends (2026-12-27)
Asked because Stop and Restart need only Control, while playing and "Take it back" need Manage (D6-3, D6-4): someone with Control could end a game they couldn't start, and nobody had decided that.
- **Chosen:** Stop works for everyone with Control. Before it stops, the button says inline whose game it ends ("This ends sam's game"), and the audit log names both.
- **Not chosen:** Stop under Manage while somebody plays; nobody but the player.
- **Why:** a bot that's misused can always be stopped.
- **The design track's readings, not asked:** Restart is the same. "Take it back" stays under Manage (D6-4): it ends the game and lets the bot go on, where Stop ends both.

### D6-28. Names are shown as built: who plays, who shared, who approves (2026-12-27)
Asked because the prototype shows names that the server hides today. Below Manage nobody learns who owns an account or who sent a line (ADR-0018, ADR-0020), and a Member can't read who the admins are. These are login names.
- **Chosen:** names everywhere, as built. Everyone who may see a bot reads who plays as it and who shared it; everyone in the fleet reads who approves.
- **Not chosen:** names only for who can act on them (the design track's recommendation: approvers for everyone, the player from Control up, the owner hidden below Manage as today); no names below Manage.
- **What it changes:** ADR-0018's and ADR-0020's rule on who reads an owner's name, and the threat model's row about it. A View grant on one bot then tells who shared it, and a new Member reads who the fleet's Owner and Admins are. The lockout and 2FA stand behind a known name. The build track records it as a control that's loosened.
- **The design track's reading, not asked:** who *sent a command* (ADR-0020, U3) isn't part of this; it stays as it is.

### D6-29. The account's sentence stays, with "or the bot steps aside" (2026-12-27)
Asked because the review called D6-21's sentence false ("you can't play on that account yourself": joining works, and the bot is thrown out or steps aside), and the newcomer never learned whether one account is enough.
- **Chosen, in the user's words:** "keep it the way it is and add an or the bot steps aside. This depends on the server the player plays on because for example HugoSMP doesn't let you join while your account is online. So the statement is true and is enough for users. The reviewer is too nitpicky about that."
- **Not chosen:** "don't join with that account: you and the bot would throw each other out", with or without "One account is enough" (the design track's recommendation).
- **The wording, to be shown in the prototype:** "A bot plays on an account that owns Minecraft: Java Edition. While the bot is online, you can't play on that account yourself, or the bot steps aside for you: that depends on the server. Stop the bot first, or use 'Play as this bot'. What happens if you join anyway is said where you choose the server."
- **What follows:** the fifth acceptance criterion and the friend's question about it say the same. The review's case of a bot that joins on approval while its person plays on that account is covered by this sentence, and gets no line of its own.

### D6-30. afkfleet opens CurseForge on a click (2026-12-27)
Asked because the prototype has "Open CurseForge" and nobody had been asked. CurseForge's terms forbid using its services "with any automated means" (S4).
- **Chosen:** keep the button. afkfleet starts CurseForge's program when the person clicks, and nothing more; the game is joined through the saved entry.
- **Not chosen:** no button (the design track's recommendation: the person opens it themselves).
- **What it rests on:** the reading that a click by the user isn't "automated means". S4 says the terms don't allow it in words; the user accepts that.

### D6-31. The daily cap on link tries becomes 20, and "Add a bot" says what's left (2026-12-27)
Asked because the server's cap on sign-in tries at Microsoft is 10 a person and day by default (`link_flows_per_user_per_day`), and counts failed and repeated ones. With a limit of 10 accounts (D6-23), one mistyped try refuses the tenth account that day.
- **Chosen:** the default becomes 20, and when few tries are left today, "Add a bot" says so before the code.
- **Not chosen:** the cap at 10 with the note alone; no change.
- **What it changes:** a rate limit is loosened, which the build track records as such, beside D6-23's own loosening (the default from 3 to 10, and an admin going past the host's value).
- **The design track's reading, not asked:** "few" is three or fewer.

### D6: settled without a question (2026-12-26)
Open points of `D6-setup.md` that an answer above settled, or that only concerned an option not chosen:
- **Which option; the invitation as one text to paste; whether the first run mentions the game's pictures:** D6-1. "This PC" lives under Profile, as built.
- **Two connections before there's a bot:** it's the order the user asked for (D6-1). Each can be put off with "Later".
- **What the game shows when "AfkFleet" is clicked without the app:** D6-7.
- **Whether the fleet's Owner or an Admin may take a bot back:** D6-4.
- **The sentences before linking:** D6-5 and D6-21. Their other words are as the user tried them.
- **Only for options not chosen:** whether B and C nudge after a day, D's first offer on the card, A's rail of twelve steps.
- **Decided by the design track:** the Owner's very first sign-in (2FA, recovery codes) is shown in the joined prototype; it's the guide's own pages without the invitation.
- **Left with the user:** the name of the app on Microsoft's real page, and the way to take the access away there, are checked nowhere. Somebody has to look at the real page once, with their own account.

### D6: settled without a question, after the review (2026-12-27)
The design track's own decisions on what the two reviews of the decided way found. Each is shown in the prototype before it counts.
- **When the person is signed in (D6-6):** after "I've saved them" on the recovery codes' page, as the pictures show. Closing the app on that page asks for name, password and six digits again, and D6-22's card follows. The record said both; this one counts.
- **"They're the same" (D6-24) compares the whole set:** every certificate in the file against the invitation's fingerprints. A file with one more isn't "the same".
- **A sign-in at a fleet with its own certificate:** "I have a sign-in already" tells "this server's certificate isn't trusted" apart from "nobody answers", and offers "Choose the certificate file" with its fingerprints to compare by hand. Without it a friend at a new PC couldn't get back in. Pasting a certificate as text stays possible, as today.
- **The page about the account (D6-5, D6-9) says three more things,** since each is true and a friend would want to know: the sign-in is kept from the moment of linking, and deleted if an admin refuses; private messages to that account can be read by everyone who may see the bot; the fleet's owner and its admins can also share the bot, send it to another server and remove it. The page still fits the small window without scrolling.
- **The fleet's address is named again at Microsoft's code:** "It's linked at fleet.example.com."
- **An account that's linked already** reads "This account is already linked in this fleet", and "it's yours" only where the server says so. Never "somebody else".
- **"Only you" under Accounts** becomes true: the fleet's owner and its admins are named there too (D6-5).
- **With Control and no play button,** the bot's page says why: playing as it needs Manage (D6-3).
- **The folder rule (D6-18) is written tightly in `needs.md`:** the exact folder per launcher, no links followed, a pattern for names, a cap, a time limit, and "Mine isn't in the list" beside a full list too.
- **The small window:** nothing a person has to do lies below the edge while "Next" is lit (ATLauncher's address; "Press 'Play as this bot' here first").
- **The setup's ten minutes:** if the six digits come too late, the page says "This took too long. Sign in again, and scan the new picture."
- **Not changed, though the newcomer would have:** the launcher and the pictures stay in the guide, before the first bot. That order is the user's own (D6-1).
- **Still with the user:** which name Microsoft's real page shows. The newcomer read "names another app, that's right" as what a scam would say.

### D6: settled while the answers were built (2026-12-27)
The design track's own decisions on what building D6-26 to D6-31 left open. Each is in the prototype, and counts once the user has seen it there.
- **The account's page was shortened to fit** (D6-5, D6-9): its title is "How your account is handled", and three of its sentences are shorter, so that the three new facts fit both window sizes without scrolling. D6-5's sentence, D6-29's and the warning about codes are word for word.
- **The tries left** (D6-31): "2 more tries today.", "This is your last try today.", and with none left no code is fetched: "No more tries today. Tomorrow you can add another." Under it: "Every code from Microsoft is a try, used or not. There are 20 a day." After the last try's failure nothing offers a new code.
- **Stop asks the person who plays themselves too** (D6-27): "This ends your game."
- **"They're the same" is a button** wherever no invitation names a fingerprint: one press accepts that file alone (D6-24).
- **"The fleet is full"** is said on the card and the bot's page, with whom to ask: the Owner or an Admin for a Member; "Stop another bot, or add a machine." for the Owner.
- **After "This took too long."** the next attempt has a new picture and key, and a quiet line says to delete the old entry in the phone's app.
- **The notice after a new version names what the launcher needs** (D6-25): "Choose the instance and test it", "Choose the profile and test it" (NoRisk), "Choose 26.5 in Lunar and test it", "See how to start 26.5, and test it" (the saved entry).
- **An invitation is at most 8,000 characters.** A longer text isn't read: "This text is too long for an invitation. Paste only the message your admin sent, from its first line to its last."
- **Plain http only for this PC's address** (`127.x.x.x`, `[::1]`), never for the name `localhost`: the rule of the app's own client. The helper's brief had said otherwise, and was wrong.
- **"Copy the invitation" stands before the invitation's text** in the admin's sheet, so it stays in sight when a fleet's own certificate makes the text long.
- **Left for D4:** the status card of a bot that was never online, and a sale's amount passing over the stars' number in the small window.
- **Left for D7:** whether "Play as this bot" is offered on a bot that waits for a free place.

### D6-32. The names on Microsoft's page are said before the person goes there (2027-01-01)
- **Chosen, in the user's words:** "As far as I remember, Microsoft's page says "Minecraft for Nintendo" for Java and "Minecraft for Android" for Bedrock. afkfleet isn't named. So your sentence is true. Name the right one before the person goes to that page, and say that it's expected."
- **What it binds:** over the button that opens Microsoft's page stands which name it will show for the edition chosen, and that this is expected. afkfleet isn't named there.
- **Seen since:** Microsoft's page names "Minecraft for Android" for Bedrock (the user's check of 2027-01-01, [ADR-0072](../adr/0072-a-bedrock-accounts-sign-in.md)).
- **To check:** the name for Java comes from the user's memory. Whoever builds it takes both from what the server really asks Microsoft with, one place for both, so the sentence can't drift from it.

## D4: the bot's page

The user tried options A, B and C on 2026-12-28 with the task "BerryBot is selling. Is it healthy? How much money does it have? Put its bread into the hand it doesn't use. And what did the server last tell it?" (T-3), after two reviews and a second round that mended what they found. The questions were asked afterwards, one at a time.

### D4-1. The page is option C: one glance, then rooms (2026-12-28)
- **Chosen, in the user's words:** "I like C the most out of the 3 options. I played through all of them".
- **Not chosen:** A, the board (today's page, put in order); B, the game's screen.
- **What it binds:** a band under the head that never scrolls away, with health, hunger, the preset's values, the hotbar and the job in one line; under it four rooms, one in sight at a time: Job, Inventory, Chat and Live view. The design track had recommended C, as had the architecture reviewer; the player reviewer had wanted B.

### D4-2. What C's "Live view" room holds is decided in D7 (2026-12-28)
Asked because the two reviewers disagreed and one combination answered both: C as the page, and B's stage (hearts, hotbar and the last chat lines over the picture) as its "Live view" room.
- **Chosen:** "Decide it in D7".
- **Not chosen now:** B's stage in the room (the design track's recommendation); the picture alone.
- **What it binds:** D4 fixes only that the live view has a room of its own. D7 designs what is in it, and asks this again.

### D4-3. The page shows balance, stars, ping and play time (2026-12-28)
Asked as the track's prompt says: HugoSMP's sidebar shows balance (rounded), gems, stars, kills, deaths, clan, ping, a Keyall countdown and play time.
- **Chosen:** balance, stars, ping, play time.
- **Not chosen:** gems and the Keyall countdown (the design track had recommended both, and neither ping nor play time); kills, deaths, clan.
- **What it binds:** HugoSMP's shipped preset names these four for the page. Nothing about it is stored per person or on the PC: each preset says for itself which of its lines shows where (D9-3, D1-9). The ping changes about once a second, so the reader needs a shortest interval per value.

### D4-4. A bot's card on the overview shows the balance alone (2026-12-28)
- **Chosen:** balance alone.
- **Not chosen:** balance and stars (the design track's recommendation); the same four as the page; none.
- **What it binds:** HugoSMP's shipped preset names the balance for the card. No value that changes every second is on a card.

### D4-5. Items can be moved under Control, by the rules the second round built (2026-12-28)
Asked because the architecture review found that a move as first drafted can drop the item and stops a farm that holds a button.
- **Chosen:** as built, under Control. Two slots swap, and nothing is ever laid onto a stack. The move waits for the job, and the job stands still for it. The slot the job uses is refused while it uses it. The page asks before armor or the offhand's item comes off. Nothing can be thrown away. Nothing moves while somebody plays as the bot.
- **Not chosen:** the same under Manage only; earlier, on bots whose job holds nothing; not in the first build.
- **The condition the user accepted with it:** it ships only once the job arbiter (S6) exists and the move built from swaps has passed its test on a Paper server. Until then the inventory is shown and can't be moved.
- **The design track's readings, not asked:** a slot that isn't known can't be moved from or onto. A move ends as "there", "put back" or "not clear", each with a line. The app decides nothing about what may lie where; the server does.

### D4-6. A bot's card shows its health and hunger (2026-12-28)
- **Chosen:** yes, both.
- **Not chosen:** only while one of them is low; no.
- **Why:** a bot that's being hit or starving is seen without opening its page, and one watch covers every bot.

### D4-7. The edition stands on every bot, always (2026-12-28)
Asked first as "only once a fleet has both, or always", while Bedrock was on hold. The user's answer lifted the hold (T-7); the question was then asked again.
- **Chosen:** always, on every bot: "Java" or "Bedrock" beside its name, on its page and its card.
- **Not chosen:** only once a fleet has both.

### D4-8. The live view starts when its room is opened (2026-12-28)
- **Chosen:** opening "Live view" starts the picture, leaving the room stops it. No second switch.
- **Not chosen:** a switch in the room, off at first (as the prototype was built); leaving it to D7.
- **What it binds:** never more than one view runs for a person from this page. Changing bots while the room is open starts the next bot's view. What the room says when the view is refused (the agent's limit, a person's three connections) is D7's.

### D4-9. Where a bot stands is behind a click, with "Copy" (2026-12-28)
Asked because coordinates tell where a base is, a screen can be shared or filmed, and the review noted that "Copy" puts the place into a clipboard that has a history and can sync.
- **Chosen:** behind a click, with "Copy".
- **Not chosen:** behind a click without "Copy" (the design track's recommendation); always in sight, with or without "Copy".
- **What it binds:** for Manage alone, as before. One rule for every place on the page, the job's card included: nothing shows a coordinate until the person asks for it.
- **The design track's readings, not asked:** "Copy" appears once the place is shown. The place is hidden again when the person leaves the page.

### D4-10. The live view of a shared bot needs Manage (2026-12-28)
Asked because the view draws the base itself, and no right was named for it.
- **Chosen:** only people with Manage.
- **Not chosen:** Control and up; everyone who sees the bot.
- **What it binds:** the same rule as for the coordinates. Below Manage the room says who can give the right ("To see its live view you need Manage. sam can give it to you.").

### D4-11. A stopped bot says that it isn't online, and shows nothing it had (2026-12-28)
- **Chosen:** "It isn't online. Its health and what it carries show once it's back."
- **Not chosen:** what it last carried, with the time.
- **Why:** the server keeps none of it once a bot has left its world; nothing new is stored.

### D4-12. A private preset's values are shown with their labels to everyone who sees the bot (2026-12-28)
Asked because D9-9 keeps what a private preset holds for Manage, and a value's label is a part of the preset.
- **Chosen:** numbers and labels.
- **Not chosen:** nothing of them (the design track's recommendation); the numbers without their labels.
- **What it changes:** it widens D9-9. Of a preset its owner hasn't shared, everyone who may see a bot now gets its name, the values it reads and their labels. Its commands, titles, button names and replies stay for Manage, and D9-14 still holds for the commands' names. The build track records it: a label of a private preset reaches View.
- **The design track's reading, not asked:** the review's bounds on a value hold for every preset, so that this opens no more than a label and a number: each line has a kind from a closed list, a line that reads as coordinates is never a value, and a preset has at most about 12 lines.

### D4-13. The band keeps its hotbar while the Inventory room is open (2026-12-28)
- **Chosen:** keep both.
- **Not chosen:** hiding the band's hotbar in that room; leaving the hotbar out of the room's grid.
- **Why:** the band never changes, whichever room is open.

### D4: settled without a question (2026-12-28)
The design track's own decisions on what the draft, the reviews and the two rounds left open. Each is in the prototype or named as not built, and counts once the user has seen it.
- **By the keys:** the grid is one Tab stop, the arrows go over all 41 slots, Space or a click pins an item's description, and Enter lifts it where it may be moved. A pinned item has "Move it", for a touchpad.
- **A machine too old for live facts** says so in one notice, shows health, items and values as not known, and keeps "Sold today" and "Earned today", which the server counts itself.
- **A bot that isn't doing its job** says so in the warning colour in the band ("Paused, not on its spot. It isn't selling."), before anything else about the job.
- **Without a connection to the fleet** the bot "Was online", everything is the last known and looks it, the place is "Stood at …", and nothing can be pressed that would change something.
- **Health:** ten hearts against the most the bot can have now; where the server names no most, it's 20.
- **A value's text** is at most 24 characters on the page; the rest is behind its "?". A value that can't be read shows the server's own text, a label that isn't found a dash that says why.
- **The server's name on a bot whose server has no preset** is shown from Control up, not to View, as the server's rule is today.
- **A room's mark** means something new of a kind not seen before, not every new line. The open room stays open from one bot to the next.
- **Sentences name an item's kind,** never the name a server gave it; that name stands in the item's description, in quotes.
- **What a person may not do says who can change it** ("You can see Miner_2, but not control it. sam can change that."), which rests on D6-28.
- **Proposed, not built yet:** after an unclear end the line says where the item is once the slots are known again; the notice about a lost connection stands over every page, the overview too; a job's sheet that is open when the connection drops stays open with its buttons off; the server's long text behind a "?" opens at the value; taking the tool out of a paused job's slot asks first, as a worn slot does.
- **Left for D3's next look:** whether a bot whose job is AFK has the three quick actions at all.
- **Left for D7:** what the "Live view" room holds (D4-2), and what it says when a view is refused.

### D4-14. The job's line leaves the band while the room "Job" is open (2027-01-01)
- **Chosen:** the design track's recommendation ("as you recommend"), after the joined prototype had shown the same line twice, in the band and in the card right under it.
- **What it binds:** it changes D4-1 and D4-13 in this one point. In the other rooms the band has the job's line as before, and a press on it leads to the room "Job".
- **The five points under "Proposed, not built yet"** of the list below D4-13 are built with the real app, all of them, also as recommended.

## D5: chat, its classes and their styles

### D5-1 to D5-9. What the chat does in whichever option is chosen (2026-12-30)
Said after both rounds' reviews and before the options were tried: "What I want in whichever option I choose", with "Drop every question these already answer. If one of them doesn't work well, show me why instead of leaving it out." The option itself is asked once the user has tried the four. The words are the user's.

- **D5-1. A colour and a chip for every kind of line.** "Every kind of line has its own color and chip, so I can tell them apart at a glance: payments, player info, TPA requests, private messages, auctions, clan, server messages, adverts and so on. The server's preset brings good defaults."
- **D5-2. All of it can be changed, by pressing a line.** "I can customize all of it: color, icon, the chip's name, whether a kind stands out, looks normal, is quiet or is put away, and kinds of my own. The easiest way is to press a line and say \"show lines like this as ...\", with a preview on real lines. Colors come from a palette that stays readable in light and dark."
- **D5-3. The look is personal.** "An admin sets the fleet's default, and each person can change it for themselves."
- **D5-4. The chips filter.** "I can filter by kind with the chips, \"Payments\" included."
- **D5-5. A filled chip and an outlined one.** "A filled chip means the server wrote the line for certain. An outlined chip in the same color means a player could have written it. A line known to be a player's, a /say included, never gets the payment chip. Explain this in one short sentence in the app."
  - **What doesn't hold as said, and is shown to the user and not left out:** the app is never certain that the server wrote a line. A plugin can print a player's own text as a line by itself (a paid broadcast, a message of the day), and that line is then letter for letter the server's. What the app can know is narrower: the whole line fits a form the preset declares for the server, and no player's line on that server can look so. The mended build fills the chip for exactly that, shows the one case it can't tell, and the sentence in the app says what "filled" means. The user decides on the words when they've seen it.
- **D5-6. A line that only mentions the bot.** "A line that only mentions the bot gets a small extra mark, never a louder look than a real payment."
- **D5-7. Looks are only looks.** "Colors and chips are only looks. Changing them never changes what scripts may react to. What counts as a player's line is changed only by an admin in the server's settings, who first sees which lines would change."
- **D5-8. What putting away never hides.** "Drop the rule that refuses a start \"a player's line has begun with\". Putting away never hides a restart or shutdown warning, a private message or a line that names the bot. It folds lines away with a count, and one press shows them again."
- **D5-9. The balance, the Job room, more lines, and a way on.** "The balance stays visible at the top, a payment line links to the Job room, the chat gets more lines, and a refused rule says what to do instead."

- **What they bind together:** kinds are free, with four ways to look (stands out, normal, quiet, put away), a preset's as the default, the fleet's over that, a person's own over the fleet's. A kind never acts: no job, script or payout asks for it. So D9-7's condition "a line the server's chat formats class as the server's own" can't stand; what replaces it is the build track's own guard for a reply (a whole declared line inside the payout's own window), which is the design track's reading and not asked.
- **What they answer of the document's questions:** the kinds (2), what folds (3), who may make a rule (4 and 19: a Member changes their own look and suggests nothing), the palette (6), where rules are made (8), the payments filter (15), a line that mentions the bot (16), where "did it arrive" is answered (17), what a refused rule offers (18) and the room's height (20).
- **What they touch in an earlier topic:** D4's band stays in sight with the balance in it, and the Chat room gets more lines; how the two fit at 800×600 is shown in the mended build before it counts.

### D5-10. Option B, the channels (2026-12-30)
Asked after the user had tried the four options; both second-round reviewers would have chosen D.
- **Chosen, in the user's words:** "I like D5s option B the most it fits well with my vision of having clear structures and still a complete chat view with colors and so on."
- **Not chosen:** A (marked lines, rules in a form), C (a folded stream with a closed set of classes), D (folded, by pointing).
- **Reason (the user's):** clear structures, and still a whole chat with its colours.
- **What it binds:** one stream under a row of chips, one chip for each kind, each a filter (D5-4). D5-1 to D5-9 are built into B once: what's put away folds with a count where B only made it grey (D5-8); a person changes their own look and suggests nothing to the admins (D5-3); B's one-press "This isn't how a player's line looks" goes, since a player's form is changed in the server's settings alone (D5-7).
- **What B costs that the others don't, said to the user with the choice:** the chips take a row, so B shows the fewest lines at 800×600 before D5-9's "more lines" is built; and a chip that looks through earlier pages needs a bounded look-back from the server.

### D5-11. Everyone who sees a bot reads its payment lines whole (2026-12-30)
Asked because D3-12 shows a payout's receiver and amount to Manage alone, which the design track had read as "in every view" (needs.md), while the server's own line in the chat tells both to everyone with View, and the "Payments" chip leads straight to it.
- **Chosen:** everyone who sees the bot.
- **Not chosen:** Manage only, with the name and the amount held back on lines that fit the preset's payment form (the design track's recommendation); Control and up.
- **What it binds:** the chat stays whole for everyone with View. **It narrows the design track's reading of D3-12:** the receiver and the amount are Manage's in the job's settings, in "What it sent and read" and in the app's own words about a payout, not in the server's lines in the chat. The share sheet says that whoever sees the bot reads its chat, payments included.

### D5-12. Everyone who sees a bot reads what's whispered to it (2026-12-30)
- **Chosen:** everyone who sees the bot, as today.
- **Not chosen:** Control and up; Manage only.
- **Reason (the design track's, accepted):** one rule for the whole chat is easier to understand than a chat with holes.
- **What it binds:** a private message and its count show to everyone with View. The share sheet's sentence names private messages too.

### D5-13. A person's own look is kept with their account (2026-12-30)
- **Chosen:** with the account.
- **Not chosen:** on this PC; on this PC with export and import.
- **Reason (the design track's, accepted):** it follows the person to another PC and survives a reinstall; customising is real work.
- **What it binds:** the server stores, per person and server, what that person changed over the fleet's default (D5-3).

### D5-14. The chosen chip and the open folds are kept while the app is open (2026-12-30)
- **Chosen:** kept while the app is open; after a restart every chat starts on "All" with its folds closed.
- **Not chosen:** always "All" when the room is opened; kept on the PC for good.
- **Reason (the design track's, accepted):** a chat that opens on "Payments" a day later looks empty or broken.

### D5-15. A private preset's kinds show their names and colours to everyone who sees the bot (2026-12-30)
- **Chosen:** names and colours, for everyone who sees the bot.
- **Not chosen:** only the shipped kinds below Manage.
- **Reason (the design track's, accepted):** as D4-12 has it for a private preset's values. The preset's rules stay hidden.

### D5-16. An admin raises a person's limit in a sheet for the person (2026-12-30)
Left over from D6-23, which D6 handed to this topic.
- **Chosen:** a sheet for the person, with their role, their accounts and the limit.
- **Not chosen:** one line in the person's row, as the D6 prototype had it (the design track's recommendation).
- **What it binds:** the people screen's row opens a sheet; the limit is changed there. The D6 prototype's row is changed when the topics are joined.

- **Not asked, the design track's reading:** today's chat formats become the rules for "a player's line" by themselves, so no admin types them again.

### D5-17. What a filled chip means (2026-12-31)
Said with T-10, among the user's decisions for D5. It replaces D5-5's first sentence, which couldn't be kept as said.
- **Chosen, in the user's words:** "a filled chip means the line looks exactly like the server's own message, an outlined one means a player could have written it".
- **What it binds:** the app's one sentence says exactly this, and nowhere says that the server wrote a line. The one case it can't tell (a plugin prints a player's own text as a line by itself) stays filled, and the sentence is true of it. The rest of D5-5 stands: a line known to be a player's, a `/say` included, never gets the payment chip.
- **Said again the same day, as already recorded:** a colour and a chip for every kind, both changeable (D5-1, D5-2); a default look for the fleet and everyone's own (D5-3); the chips filter, "Payments" included (D5-4); "mentions get a quiet mark" (D5-6); "looks never change what scripts react to" (D5-7); "what's put away folds up and shows a count" (D5-8); "the balance is always visible", and "a payment line links to the Job room" (D5-9).

### D5: settled by the design track's own recommendation (2026-12-31)
"For D5's other questions, take your own recommendation and list them for me, so I can object." The list was given to the user with the mended build. They tried it and objected to none of it (D5-18), so these stand as decided.
- **A row of many chips at 800×600:** one row. The chips that don't fit are under "More", which says how many kinds it holds and shows a dot when one of them has new lines. The order is the preset's and never changes by itself (D2-8). Not chosen: a row that scrolls sideways, which a mouse wheel doesn't do on Windows; two rows, which cost the chat a line.
- **The band in the chat's room** is one row with the balance and the stars; "Health, hotbar and job" shows it whole. This is how D5-9's "more lines" and "the balance stays visible" fit at 800×600: ten lines, where three were.
- **"Exactly like the server's own message"** means that the whole line fits a form the server's preset declares. A line that's only told by how it begins is outlined, a server's message too.
- **How the preset's kinds look at first:** payments, private messages and warnings stand out; sales, the server's answers, TPA requests, players' and clan chat are normal; lines about players and the server's messages are quiet; auctions and adverts are put away.
- **What a person sorts themself:** lines no player wrote and the preset has no exact form for, by how they begin. A player's line stays a player's, a payment that fits exactly stays one, a warning stays one; the look of their kind can still be changed.
- **A warning can't be made quiet or put away, and a private message can't be put away** (from D5-8).
- **A person's own look of a kind covers the fleet's whole:** an admin's later change doesn't show for them until "Back to the fleet's look".
- **The sentence about filled chips** stands above the chat until it's closed once; after that it's each chip's tip, and it stands in "Kinds of line".
- **"To the bot"** is a chip of its own, for private messages and mentions together, and the only chip whose count stands out.
- **A line that fits no kind** has no chip and is only under "All".
- **Twelve colours and sixteen icons** to choose from; a chip's name has at most 16 characters.
- **Decided, and built when the topics were joined (2027-01-01):** Servers → "How a player's line looks" for admins (D5-7); the share sheet's sentence (D5-11, D5-12); a private preset's kinds for somebody with View (D5-15).

### D5-18. The chat is done as built (2027-01-01)
Said after the user had tried the mended build, with the list above in hand.
- **Chosen, in the user's words:** "D5: perfect the way it is. Done."
- **What it binds:** the mended build is D5's design, and the list above is decided as written. Its last line has been in the prototype since the topics were joined.

## D7: the live view, and playing as a bot

### D7-1. Option C, with the bot's eyes large and the map small (2027-01-01)
Asked after the user had tried the mended build's pictures and both ways of playing.
- **Chosen, in the user's words:** "option C, with one change: the bot's eyes are the big picture and the map is the small one, by default. A click on the small one swaps them, and the app remembers my choice. If a PC can't draw the eyes view, the map is big."
- **Not chosen:** A, the bot's eyes alone; B, from outside, which the design track and the architecture review recommended; C as it was built, with the map large.
- **What it binds:** the room always has two pictures: what the bot sees, and a map from straight above. The large one is moved by hand (looking around; moving and zooming the map). The small one is one button that makes it the large one. Which one is large is the person's choice and is kept. A PC that can't draw in 3D has the map large.
- **It closes D4-2:** nothing of the game's own screen (hearts, hotbar, chat) lies over either picture. The band above the rooms has them.
- **The design track's readings, not asked:** the choice is kept on this PC and counts for every bot, as the column's fold does (D1-9), since it's the PC that draws well or doesn't. On a PC that can't draw in 3D the map has the whole room, one line says why, and the kept choice isn't touched. A PC that draws slowly keeps the eyes large and shows less of them, as built.

### D7-2. The map shows only what's open to the sky or to the bot (2027-01-01)
- **Chosen, in the user's words:** "The map shows only what's open to the sky or to the bot, never ores or caves inside rock, because servers send fake blocks there."
- **What it binds:** in each place the map draws the highest block that has open sky over it. Where the bot stands under a roof or underground, it also draws the space the bot stands in, inside the roof's outline. It draws nothing else that the server sent: no block closed in by rock, and no cave the bot isn't in.
- **Reason (the user's):** servers that guard against x-ray send made-up blocks where no player can see. A map that drew them would show ores that aren't there, and where they are there it would be an x-ray tool.
- **The design track's readings, not asked:** "open to the bot" is the space that air joins to where the bot stands, within the view's reach. The picture through the bot's eyes needs no rule of its own: it never leaves the bot's head, so it shows what a player standing there would see. The rule is about blocks; which players and mobs are shown is in the list below.

### D7: settled by the design track's own recommendation (2027-01-01)
"For D7's other questions, take your own recommendation and list them, so I can object." The recommendations were given to the user with the mended build on 2026-12-31; this is the list, brought in line with D7-1. The user accepted it on 2027-01-01 with two changes (D7-3), which are in the lines below.

**The view**
- **Who's near stands in words under the pictures,** for Manage alone: "Fieldmouse, 6 blocks behind it", or "BerryBot sees nobody within 32 blocks."
- **Players the game hides by invisibility are left out** of both pictures and of the words, and no setting shows them. The app shouldn't see more than the game does.
- **When there are too many names:** players first, then the nearest others, twelve at most, each cut at 32 characters. A name from the server never looks like the app's own words.
- **The machine already sends as many views as it can:** "BerryBot's machine can't send another live view right now. Try again in a moment." No waiting line.
- **The view pauses only while its window can't be seen,** for example minimised, and then after a minute. Behind another window or on a second monitor it goes on (D7-3).
- **A view nobody touches** asks "Are you still watching?" after 60 minutes (D7-3), and ends 30 seconds later.
- **At 800×600 the room opens as it is.** "Fill the window" is one press.
- **While somebody plays as the bot, nobody watches its live view,** its owner included. The page says who plays and since when.

**Playing**
- **Playing is a state of the bot's page,** not a screen of its own. Things go wrong afterwards, and only the page shows where the bot stands.
- **"Give it back" stands in the page's head,** where "Play as this bot" was.
- **After a hand-back away from its spot the job waits,** and the page offers "Play again" and "Use where it stands now". The bot doesn't walk back by itself (D3-10).
- **"Use where it stands now"** is one press, with "Undo" for 2 minutes. Undo gives the job its old spot back, and the page says again that the bot is away from it. It isn't offered after a death or in another world.
- **A bot left away from its spot** counts among the bots that need somebody until it's brought back. Nothing reminds later.
- **A payout that falls due during a game waits for the game's end.** It's then paid if the bot is in its world, also away from its spot, and waits while the bot is in another world.
- **The person's own game ends by itself:** they come back to a notice on the page.
- **After somebody else played as a person's bot,** one line says what changed in its balance and its items.
- **The sentence about the game's notice on chat messages** stands there every time, as the game's own notice does.
- **The notice about a game keeps one height** while a game is on its way, is played and is ended by somebody else (D2-8). At 800×600 it covers most of the pictures then, which are off anyway.
- **"Play as this bot" on a bot that waits for a free place** is offered, and says why it can't be played now.
- **No Minecraft: Java Edition on this PC:** the button stays and says what's missing.
- **"Choose an instance"** stays on the card about the person's Minecraft version. It's the launchers' own word.

**Who may do what while somebody plays**
- **Stop needs Control** and says whose game it ends (D6-27). **"Take it back" needs Manage** (D6-4).
- **Restart needs Manage then.** It ends the game and lets the bot go on, which is "Take it back" by another name. This replaces D6-27's reading that Restart is the same as Stop.
- **Others with Manage keep "Show where it stands".**
- **Below Manage, the chat of a time somebody played** is one line: "sam played from 14:02 to 14:20". What a person types and reads in their own game isn't the bot's chat.
- **Somebody whose right to play was just taken away** still reads how the bot is doing if they still see it, and nothing about where it stands.

**Not in the first version:** all of this topic on a Bedrock bot (T-9). Its room and the button's place say so in one sentence each.

### D7-3. The list stands, with two changes (2027-01-01)
Said after the user had read the list above.
- **Chosen, in the user's words:** "Your D7 list is fine too, with two changes":
  - "The view pauses only when its window can't be seen, for example minimised. On a second monitor it keeps running while I do something else."
  - "\"Are you still watching?\" comes after 60 minutes, not 10."
- **Not chosen:** a pause for every window in the background, and the question after 10 minutes (the design track's recommendations).
- **What it binds:** a window that has lost the focus, lies behind another one or stands on a second monitor keeps its view. Only a window nobody can see gives the view back. A view can so hold one of its machine's few places for an hour without a touch.
- **The design track's readings, not asked:** the minute before a pause and the 30 seconds after the question stay as they were.

## D8: Bedrock accounts

### D8-1 to D8-5. Said before the options were built (2026-12-30)
Said after the build track's answers to five questions ([ADR-0067](../adr/0067-bedrock-accounts-through-a-translator.md) and its message of 2026-12-30). The words are the user's.

- **D8-1. One Microsoft account with both editions.** "Say at linking, in one sentence, that on some servers both bots may be the same player, so only one can be online there. If someone starts the second one on the same server, warn first and let them decide." They're two accounts and two bots, each counting towards the limit, as the build track builds it.
- **D8-2. The edition is chosen at linking.** "Leave option B out if hardly anything is left of it." **Left out:** what was left of B without finding the edition is saying each limit where it bites, which option C does too and adds its list. The prototype has A and C, and "a job it can't do: dimmed with the reason" as a switch in both.
- **D8-3. A Bedrock bot's picture is the drawn head.** "Drawn head: fine."
- **D8-4. Whether a menu keeps its items** is shown "(yes, no, not known yet) only at the sell job."
- **D8-5. The name the server shows for the bot:** "leave it out until Build has measured it." The app shows the account's own name.

### D8-6. Said again with T-10, and one thing more (2026-12-31)
- **In the user's words:** "one Microsoft account can be linked once as Java and once as Bedrock. The edition is chosen when linking. The head is drawn by us. Playing and watching need \"Manage\"."
- **What is new:** the right for playing as a Bedrock bot and for its live view is Manage, as for a Java bot (D6-3, D4-10). T-9 stands: the first version offers neither on a Bedrock bot, and says so.
- **The rest** is D8-1, D8-2 and D8-3.

### D8-7. Option C, "What works here", built into the app's own screens (2027-01-01)
Asked after the user had tried A and C in the prototype's small world.
- **Chosen, in the user's words:** "D8: option C, and your recommendation on questions 2 to 9. Delete A. I couldn't judge its look, because it isn't the redesign. Build C into the real redesign, with Java and Bedrock bots side by side. I'll look at it once there."
- **Not chosen:** A, one page of limits before linking.
- **What it binds:** there's no page of limits. A server a Bedrock bot can't join and a job it can't do are dimmed where they're chosen, each with why. "What works here" lists what's known for this account, this server and this job, before the bot is added and behind the word "Bedrock" on its page.
- **What isn't approved yet:** how it looks. The prototype's C is rebuilt inside the decided screens, with Java and Bedrock bots in one fleet (T-11), and the user looks at it there.

### D8-8. The eight smaller answers (2027-01-01)
The user took the design track's recommendation on each ("your recommendation on questions 2 to 9").
- **A job a Bedrock bot can't do** is dimmed where it's chosen, with why, and with what does the same where the preset has such a job (in the build the user tried: "“Auction, with a price” does the same with a command.").
- **A running job that meets a window it can't open** stops after its wait and says so: "It waited for a window that a Bedrock bot can't open. The job is stopped."
- **A server nobody tried with a Bedrock bot** can be chosen, and says "not tried" (D8-9 says whose trying counts).
- **"A Bedrock account is only for servers that allow bots."** stands where the account is linked, and behind the word "Bedrock" on the bot's page.
- **Slower selling** is said once, in "What works here": a stack at a time, a full inventory in a few seconds.
- **For admins, a machine that can't run Bedrock bots:** its page says whether it can, what that costs in memory, and where the guide for setting it up is.
- **The early version, for admins alone:** a Member's "Add a bot" has no Bedrock card at all.
- **The second bot of one Microsoft account on the same server** warns in the words as built, here with the prototype's made-up server: "MossyFox is online on Lantern Vale. There the two may be the same player. Starting MossyFox7 can put MossyFox off, and it then stays stopped." with "Start it anyway" and "Leave it".
- **Settled without asking, the design track's:** the limit of 10 accounts is one limit for both editions, since each bot counts (D8-1). A job that drops items or rides a minecart waits for the build track's measuring.

### D8-9. Where "What works here" gets its knowledge (2027-01-01)
Said because option C needs two things the build track doesn't have, which the user was told before choosing. "For what C needs, write into needs.md for later:"
- **"What a job needs (anvil, sign, a window with buttons) is found in the script itself where possible, otherwise \"not known\"."**
- **"A preset in the repository says only whether Bedrock players can join. When it was last tried stays in the own fleet's data."**
- **What it binds:** for a Bedrock bot a job is in one of three states: it works, it doesn't (with the window it needs), or "not known". Nobody writes that down by hand: it's read from the job's script. Only "doesn't" dims a job. "Not known" can be chosen, and says that nobody can tell before it runs. A shipped preset carries one fact about Bedrock, whether Bedrock players can join its server. "Tried with a Bedrock bot on …" is this fleet's own record of its own bots, and a server is "not tried" until one of them has joined it.
- **The design track's readings, not asked:** "whether Bedrock players can join" comes with the address they join at, where that differs from the Java one. The line about trying names the fleet ("A Bedrock bot of this fleet last joined 12 days ago."), so nobody takes it for a promise of the preset's.

### D8-10. The look is approved, and the Auction job isn't dimmed (2027-01-01)
Said after the user had looked at option C inside the app's own screens.
- **Chosen, in the user's words:** "D8's look is fine." And: "The auction job uses the command \"/ah sell {price}\" and needs no anvil. So it isn't dimmed for a Bedrock bot. It says \"not known\", because nobody has tried it on Bedrock. Use a made-up job that writes a sign as the example of a dimmed one."
- **What it binds:** D8-7's open point is closed. "Not known" has two grounds: the script can't tell which window a job opens, or the job opens none of the three and nobody has tried it with a Bedrock bot. A job is said to work only once it has been tried.
- **The design track's reading, not asked:** whose trying counts for a job, the build track's before a release or the fleet's own as for a server (D8-9), is open, and needs.md lists it.

### D8-11. A job counts as tried once a bot of the own fleet has done it (2027-01-01)
- **Chosen:** the design track's recommendation ("as you recommend"): as for a server (D8-9). It closes the point D8-10 had left open.
- **What it binds:** "not known" turns into "works" in the fleet whose Bedrock bot did the job, and nowhere else. A release never says that a job works on Bedrock. For a job an admin made, a try in the Workshop on a Bedrock bot that ends well counts too; that last part is the design track's reading.

## D10: making a job

### D10-1. What it has to have (2027-01-01)
Said when the user gave the topic. Which of the two options is chosen comes after they have played them.
- **The goal, in the user's words:** "an admin makes a job in the Workshop, from the idea to a bot that runs it, without a manual. A friend then sees a job like every other one."
- **"It needs:"**
  - "Start empty, from a copy, or from one of our jobs."
  - "The basics: name, one sentence, picture, whether it has a spot."
  - "Settings: add one of the ten controls, with its name, default, limits and a short help text, and change the order."
  - "Quick actions: a button's name, icon, what it runs, and when it can't be pressed."
  - "Background tasks: which ones may run beside it, and how I make one of my own."
  - "Commands, chat replies and the script, with everything today's editor can do. The job's settings are offered while I type."
  - "A live preview beside it: exactly what a friend sees when setting the job up and on the bot's page."
  - ""Try it" on one of my bots, with its log, before others get it."
  - "Before I save a change: which bots use the job, and what happens to a setting I removed."
  - "Whether it works on Bedrock is found out by the app (D8-9)."
- **The limits:** "Only Admins and the Owner make jobs, as today. Only the fixed controls, no layout of their own (D3-4)."
- **The order:** "I play D10 before you write the plan for the real interface."

### D10-2 to D10-5. The user played it, and took option A and every recommendation (2027-01-01)
In the user's words: "D10: option A, and your recommendation on questions 2 to 4. Delete B."
- **D10-2. Option A, "List":** the job's parts in a list, each opening in a window, and the live preview beside it.
- **D10-3. A saved change reaches the bots that have the job at once.** The window before it says which ones and what changes for them, and "Go back to the last version" undoes it.
- **D10-4. A new job is for "Only you"** until its maker shares it with everybody.
- **D10-5. Members make no jobs any more,** lists of steps included. What they've made stays with their bots. An Admin can open it and make a job of it with a copy.
- **The design track's reading, not asked:** nobody changes a Member's old list any more, not even an Admin; a copy is the way. An Admin or the Owner can delete it once no bot has it.
