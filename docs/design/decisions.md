# The design track's decisions

Every decision here is the user's, asked one question at a time. Each entry has the date, what was chosen, the reason, and what it binds. Newest last within a topic.

## For the whole track

### T-1. Bedrock is on hold (2026-12-23)
- **Chosen:** "Leave room for an account's edition, but design nothing that depends on it."
- **What it binds:** an account may carry an edition mark, and nothing more. No screen, step, text or choice is about Bedrock; topic D8 (the screens for Bedrock accounts) rests; reviews no longer check "Java and Bedrock alike". In D1-5, the clause about Bedrock accounts' skins rests with it: a bot without a fetchable skin gets a drawn head, whatever the reason.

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
