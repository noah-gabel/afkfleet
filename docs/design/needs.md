# What the approved screens need

For the build track: the data and the actions each approved screen needs, how fresh the data must be, and what the screen shows while it's missing. Only approved topics are here. The decisions behind each line are in [decisions.md](decisions.md).

**"Exists" was first read from the code on 2026-12-23,** and checked against [`docs/ui-contract.md`](../ui-contract.md) on 2026-12-24, when it was on `main`. Where the two disagree, the contract is right, and this file gets corrected.

**Rules for every screen:**
- A value that isn't there yet shows as a quiet placeholder of the value's own size, never as 0 and never as an error.
- A value the app has but can't refresh (live updates are down) stays on the screen, and one mark at the top of the column says that what's shown is the last known state. No screen pretends to be live.
- A person only ever gets data of bots they may view. Nothing here widens a right; where a new right is needed, it says so.

## D1: the column, the overview and where things live
Approved in the broad overview on 2026-12-23 (D1-2 to D1-10).

### The bots' column and the overview ("All bots")

| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| Each bot the person may view: name, edition, state, since when | The bots list and its live updates. **All of the server's states,** also paused (someone plays on the account; a takeover causes it too) and failed (banned, wrong version, crash loop) | Yes | Live: a change shows within about a second | First load: rows of the right size without text. Updates down: the last known state, with the one mark on top |
| Whether a bot is the person's own or shared with them | One yes-or-no per bot: "is this account mine". Not the owner's name, which only some may see (S11) | To check | With the list | All bots in one group |
| "Needs you" on a bot: its sign-in ended, it failed, it's paused, its agent is offline | The account's status and the bot's state, with the reason in a form the app can word itself | Mostly: the status and states exist; an agent's name isn't told to Members (S54), so the reason must not need it | Live | No mark |
| A bot's head | **New (D1-5):** the face of the bot's skin, 8×8 with its hat layer, as a small piece of data on the bot. The agent fetches the skin; the app fetches nothing | No | Read when the bot joins, and at most once a day. A changed skin may take a day to show | A drawn head made from the name. Also the permanent picture of a bot that has no skin to fetch |
| A bot's job in one or two words, and its status line | From D3 | No | The word: on change. The line: every 5 s is enough | The mode's name, as today |
| "Online 2 of 3" | Counted in the app from the list | Yes | Live | Not shown until the list is there |
| "1 bot needs you" | Counted in the app from the marks above | Yes | Live | Not shown |
| A bot's balance and other preset values, and "Together" | **New (D1-4):** each bot on a server with a preset reads its values by itself. Per bot: each value, and when it was read. Shown to everyone who may see the bot (D9-3) | No | After each sale or payout, and otherwise once a minute | A dash. A value older than 5 minutes shows its age. "Together" adds only values it has, and says so when a bot is left out |
| Health and hunger on a card (D4-6 keeps them there) | The live facts' `vitals` part for every bot on the overview at once | **Contract** (ui-contract, "A bot's live facts": `vitals` for up to 256 bots at once, a change within a second; the agent's, the server's and the app's sides still to come) | Every 5 to 10 s is enough on a card | The card without them |
| Start and Stop on a card | The start and stop actions | Yes | - | Disabled, with why (no Control) |
| "Sign in again" on a card | The link-again flow | Yes | - | - |
| Quick actions on a card | From D3 and D9 | No | - | Not shown |
| Counts at the column's foot: accounts to sign in again, links waiting for approval | The person's accounts with their status; for admins, the waiting links | Yes | Live, or on opening the app and every minute | No count |
| "Add a bot" | The link flow | Yes | - | - |
| The fold, remembered | Nothing from the server. One flag on the PC (D1-9, which amends S92) | No | - | The window's width decides |

### Servers

| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| The presets | Which presets exist and what each brings comes from the fleet's server, never from the app. There is **no switch** (D9-3, which replaces D1-3): nothing is kept per person | No | On opening | The servers of the person's own bots alone |
| The servers the person's own bots play on | From the person's bots. A bot shared with View only doesn't tell its server (S54) and isn't listed | Yes | With the bots list | - |
| A server's icon, MOTD, ping and version | **New (D1-7):** an agent asks the server, as a client's server list does. The answer is a stranger's content: the MOTD is cleaned like chat and bounded, the icon bounded in size and format | No | Asked when the screen opens, and at most once a minute for one server | The name and address alone, with "not asked yet"; with no agent online, "no agent is online to ask" |
| The version check | The version the bots run, against the server's answer | The bots' version: to check | With the status | No check shown |
| For admins: the fleet's saved servers and their settings | Today's server settings, unchanged, with today's rights (S75) | Yes | On opening | - |

### Admin

| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| People: users and their roles, invites, links waiting for approval | Today's | Yes | On opening, and after each action | - |
| Agents | Today's | Yes | Live, or every 10 s | - |
| The audit log as a timeline, an entry opening to its details | Today's entries | Yes | On opening, more on scrolling | - |
| Its sentences naming a bot ("sam started Miner_2") | **New:** the log holds IDs. A bot's name may only be shown to someone who may view that bot | No | With the entries | "a bot", without a name |
| Its filters by person and by kind | **New:** today only one target can be filtered (ADR-0020, S48 notes that filtering by person needs a migration) | No | - | The filter isn't offered |

### Workshop, Profile, Connection
Nothing new from D1. What lives in the Workshop is D3's. Connection must stay reachable before signing in.

### Not needed, by decision
- A stored "last bot": the app opens on the overview, or on the bot when there is exactly one (D1-2).
- A feed of events across bots for normal users: later (D1-8).
- A servers list for everyone, or servers an admin publishes (D1-6).
- Anything fetched by the app itself from outside (D1-5, D1-7).

## D3: jobs, background tasks and quick actions
Decided on 2026-12-23 (D3-1 to D3-9): option A, on top of what spike S6 showed ([S6](S6-jobs-and-tasks.md)) and what the two reviews found ([D3](D3-modes.md), "What the reviews found"). Almost all of it is new; "exists" is said where something does.

### What a script declares (fleet-core's `script` module, fleet-script)
A job, a background task and a quick action are scripts, and each declares what the app may show for it, beside the commands and reply patterns it declares today. The app shows exactly that and nothing else (D3-4).

| Declared | What it is | Rules |
|---|---|---|
| Its name and one line | Plain text | Cleaned and bounded like any text; never markup |
| Its picture | One item ID, or "the item of setting X" (Sell shows what it sells) | An item of the bots' version |
| Its settings | A list of controls from the fixed set below, each with a key, a label, its limits and its default | No other kind exists. No layout, no code, no markup |
| The background tasks it can run beside | Keys of tasks (Pay out, Eat, Stars to spawners, …) | A task not named isn't shown for this job, not even greyed out |
| Its quick actions | Keys of actions (Sell now, Pay out now, …) | The same |
| What it gives away | Per task, action and setting: whether it moves money or items off the bot | Decided by the server from the declaration (a receiver, a price, a drop); a preset or a script can't lower it |
| Its status sentences | A closed list of sentences with typed blanks ("Farming {item} · {rate} per hour · last sale {ago}") | A script picks one and fills the blanks; it never writes a sentence. A reason for a failed turn comes from such a list too |
| Its counters | Keys with a kind (a count, an amount) | Kept by the server, see below |

**The fixed set of controls** (D3-4), each a strict type in fleet-core that the server checks at every change and the agent again before a run:

| Control | Value | Notes |
|---|---|---|
| Switch | on or off | |
| Number | a whole number within declared limits, with a unit as text | |
| Amount | money, within declared limits | A cap per payout stays even where "everything" is sent |
| Item | one item, or several, of the bots' version | Checked against the version's item table, again after a version bump. An ID alone can't tell a plain item from a named or enchanted one: the declaration says which it means |
| Time of day | hour and minute, with a time zone's name | The shared picker (D3-3) |
| Duration | within declared limits | A smallest value per use ("at least a minute") |
| Choice | one of a closed list of plain-text options | |
| Player name | 3 to 16 letters, digits and `_` | A type of its own: not today's `Word`, which allows `*`, `@a` and commas |
| Item with a price | an item and an amount | For the auction (D3-10). Giving something away: Manage on a shared bot |
| Spot | a world and coordinates with room around them (1 block by default), **or** a block ("the block it's looking at") | D3-10. Filled with the bot's position when the job is set up, from the build track's live facts. Coordinates are decimals and compared with the room, never exactly. Sent only to people with Manage; everyone else gets "on its spot" or "not on its spot" |

- **How a value reaches the game:** the runtime puts it into the declared message below the script (`/pay {receiver} {amount}`); the script says "pay" and never builds the text. So one compiled program still serves every bot with that job.
- **This amends guard 4 of ADR-0037** (D3-8): a receiver is a setting set by someone with Manage, never a value read from chat.

### When something runs: the runtime's business, not the script's
| Trigger | Needs |
|---|---|
| "When the inventory is full" (D3-2, Sell's default) | The runtime watches the inventory and starts the task's turn; the script doesn't poll. A smallest gap between two sales, so "many times a minute" never uses up the bot's chat rate (one message every 3 s, burst 3, shared with people's chat and the other tasks) |
| "Every X minutes" | As S6: the job's own time, standing still in a pause |
| "From an amount" | The balance, read by the bot itself (D1-4) |
| A schedule: every day, every X days, chosen weekdays, at a time, in a zone (D3-3) | **Kept by the server,** see below. Summer time: a time that doesn't exist that day runs at the next possible moment; a time that comes twice runs once. "Every X days" counts from the day it was set |
| **"Off its spot"** (D3-10) | The runtime, not the script, compares the bot's world and position with the job's spot at every join, world change and respawn, and while it runs. Off it, the job and its tasks that act in the world pause; back on it, the job waits the declared time (10 s by default) and goes on by itself. A new state of a job, reported to the app. The bot never walks back |
| A person's click (a quick action) | A message to the agent, sent only to an agent that knows it; its answer is "runs next", "waits for …" or "already waiting" |

### The engine and the runtime
- **S6's list:** a new API level; a turn's start, pause and resume as hooks; a task's "finished" and "failed"; timers that stand still in a pause; the arbiter in the script runner, with one instance per job, task and action.
- **One lease or two** (the body; the chat line): S6 said to build two at once if a balance refreshes by itself or a job mines. Spike S5 has since answered yes ([S5](../spikes/S5.md)): the values on a server's sidebar are plain text and can be read without a command, so the balance that's *shown* needs no lease. An exact amount (a payout) still asks by command, inside its own turn. What's left of the case for two leases is a job that mines; that's the build's to weigh.
- **A change restarts only what changed** (D3-7): a bot's setup is compared part by part; an untouched job or task keeps its instance, its state and its place in time; a turn that's running finishes first.
- **A share of time for the job,** kept by the arbiter, in place of a count of tasks: tasks and clicks together never take more than it.
- **A cut turn** (a kick, a death) runs again a bounded number of times, then pauses with a reason. A person's click is never run again by itself.
- **A command that wasn't sent** (queue full, rate limited) ends the turn at once with a reason, not at its time limit.
- **A job put back after a pause** without inventing a screen: today's scripts with `on_menu_open` must not see one that isn't there.
- **A bound per bot** on the size of its setup on the wire: several scripts per bot break today's 48 KiB per bot; each program is sent once.
- **An agent below the needed level:** a job or task that needs it isn't offered for a bot there, and says why; it must not take the whole bot offline.

### The fleet's server
| What | Needs |
|---|---|
| A bot's setup | Stored per bot: its job, which tasks are on, and **the settings of every job and task it ever had** (D3-4: kept when switching away). A version, so two people editing get a conflict and not a lost change. A size bound |
| Each task's record | **Stored per task of a bot** (D3-6): when it last ran, how that ended (finished, failed with which reason, cut), when it's next due. A payout due while the bot was offline pays once when it's back, then goes on by its schedule. This narrows D1-8: one record per task, not a history |
| Counters | "Sold today", "earned today", the rate per hour, the last sale: kept by the server, so a stop, a job change or an agent's restart doesn't reset them. "Today" is the day in the time zone of the person looking |
| The timeline's hours | One sum per bot, job and hour (sold, earned), the current hour's updating. Stored, or kept only since sign-in as the timeline is today: the first is new storage, the second loses the day at a restart of the app |
| Rights (D3-8, D3-11) | On a shared bot: **Manage** to change a receiver, a price, an amount or a schedule, and for "Pay out now"; **Control** for everything else: to start and stop, to pause and resume, to change the job and its other settings (the items, when it sells, its spot), and for "Sell now". The server judges a setting by what it belongs to (D3-15): a schedule or an amount of something that gives money or items away (a payout, an auction's listing) is Manage's; the same kind of control on something that gives nothing away is Control's. Control may switch a payout on and off (D3-14) and sees the bot's balance (D3-13). Checked by the server at every change and every press, from what the declaration gives away. On a person's own bot nothing changes: they hold Manage |
| Routes | Read a bot's setup with what its job declares; change the job; change one part's settings; switch a task on or off; press a quick action. Each with its limit class (quick actions get their own), its audit entry that names what changed, its rows in the authorization matrix and its tests |
| Presets | The parts that run (commands, menu titles, patterns, scripts) belong to the server's build, not to the app. A version stored with each bot's setup, and an audit entry when it moves. (D9) |
| "What it sent and read" (D3-12) | Per bot: each command a job, task or action sent, and each server line it reacted to, with its time. **Grouped by the server or the app into "/sell sent 214 times this hour",** openable to the single times. A command is its name only ("/pay") for anyone without the right to edit; someone with Manage also gets a payout's receiver and amount. Never a script's text or its own log lines |
| A job's error (D3-12) | An **error ID** on every fault of a job, carried by the script's full log too. A normal user gets a sentence from a fixed list ("Selling stopped because of a fault in the job. Tell an admin.") and can copy the time and the ID; an admin finds the log by the ID |
| Who sees what of a payout | The receiver and the amount: Manage only, in the settings, in "What it sent and read" and in the app's own words. Everyone who may view the bot: that a payout exists, and when it's next due. **The server's own lines in the chat are read whole by everyone with View (D5-11).** |
| Not asked yet | "Set up like another bot": one server action with a right on each side, or left out of the first build |

### Events to the app
| What the screen shows | Needs | How fresh | While it's missing |
|---|---|---|---|
| "Farming sweet berries · 1,2M per hour · last sale 6 s ago" | The job's status sentence with its values | The sentence on change; the rate once a minute; "last sale" counted in the app from one time | The job's name alone |
| "Paying out… farming is paused" | Who has the bot, since when, whether the job is paused, what waits (S6's activity event) | On every change, and at every join | The status line as it was |
| A turn's end: finished, failed with a reason, cut | S6's turn-ended event, with a reason from the declared list | At once | Nothing; the task's record says it at the next read |
| "Next payout: Friday 25 Dec, 18:00 (Berlin), in 2 days" | The task's next due time from the server; worded in the app | On change of the schedule and after each payout | "Next payout: not known yet" |
| A job that should be selling and isn't ("no sale for 5 minutes") | A rule in the declaration (how long without a sale is wrong), judged by the server or the agent, shown as a problem on the bot | Within a minute | No warning |
| A quick action's button turning into progress and result | The press's answer, then the turn's end | At once | The button, disabled, with "no answer yet" |

### In the app alone
- **The time picker:** two wheels, hour and minute, 24 hours; scroll, drag, arrow keys and typing. Used wherever a time of day is set.
- **The time zone:** a searchable list of zone names, the same list the server and the agent know (jiff's bundled zones). The default is the PC's own zone as the app's window reports it, or Europe/Berlin; nothing is looked up from a location or an address.
- **The item window:** the version's items by ID with a readable name; pictures from the person's own Minecraft (the build track's spike S3), our drawn ones as the fallback.
- **A job's picture:** the declared item in an inventory slot.
- **Chat lines of one kind in a row** (a line per sale) are grouped into one that counts. Which lines are of one kind comes with D5's chat classes.
- **States to draw:** a setup that's incomplete ("Say who gets the money, then it begins"); a thing the server's preset lacks; an agent too old for a job.

## D2: the look and the motion
Decided on 2026-12-23 and 24 (D2-1 to D2-10, D3-9, T-5, D1-11). The look needs almost nothing from the engine or the server; it needs a good deal in the app, and it changes the app's checks. What the architecture review found is summed up in [D2](D2-look-and-motion.md), "What the reviews found".

### From the server and the agent
| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| Hearts, hunger and items as the game's own pictures (T-5, D3-5) | **A reader of its own for the client jar's flat pictures:** the item textures and the interface's sprites for hearts and food. The live view's reader (spike S3) reads block models for a 3D view, which isn't this. Which picture belongs to which item; a block that has no flat picture is shown by its block's face; tinted items and animated strips need their rule | No | Read once per version of the game, kept on the PC | Our drawn pictures |
| An item with no picture at all (a chest, a head, a banner have none even in the jar; a real bot can hold any item) | One neutral tile with the item's name, beside the drawn set | No | - | - |
| Where the jar comes from | As the build track decided for the live view (Plan.md P18.9): asked once, one known file, checked by its hash. The look asks nothing new | In work | - | Our drawn pictures |
| How pictures reach the window | Small pictures as `data:` addresses pass the app's policy as it is (`img-src 'self' data:`). One sheet of the pictures in use, sent once, not a call per slot | No | - | - |
| "Blur behind windows" (D2-2) | Nothing from the server. One more value kept on the PC (S92, already amended by D1-9) | No | - | Blur on |

### In the app
- **The tokens:** one look, folded into the app's two themes: the user's values (D2-1) as `:root` and `.dark`, with the window's own background colour changed to match (`window_theme.rs` and its test). The corner scale grows a step (cards and sheets are rounder than controls) and pills exist for small labels: the theme guard's list and the radius test change with them, under an ADR that amends U91, U92, U100 and U101.
- **A Sheet and a Menu of the app's own** (D2-7): focus kept inside, the page behind inert, Escape, focus back to what opened it, stacking, scrolling at 800×600; a mode for sheets that show a secret, which close at once and leave nothing on the page. The usual library's components add styles the app's policy blocks.
- **A motion module:** a spring that keeps a motion's speed when it's turned around; position, scale and opacity only; the six moments of motion 2, the fold and a rolling number on it. With it:
  - **an "off" for tests** (everything at its end at once) and **a "nothing moves" signal** that the contrast sweep and the screenshots wait for: today's checks only finish what the browser itself animates, and would catch a frame in between;
  - "reduce motion" read from the PC and followed when it changes;
  - a leaving copy of something removed carries no IDs and is cleaned up when its parent goes;
  - the fold sets the final layout at once and moves the content from its old place, so the page is laid out once and never flips its columns on the way.
- **What may move by itself** (D2-8): a list keeps its order while the pointer or the focus is on it and offers the new one; a number that changes by itself is replaced in place; one "Pause updates" for chat and timeline.
- **An inventory slot and an item's picture** as components, used by the inventory, the item window and a job's picture; a count over a picture with a rim in the card's colour, so it's readable over any texture.
- **Density by the window's width** (D2-4): compact under about 960 px, and for the admin's tables anywhere. No stored value.
- **The time picker's wheels** (D3-3) on the same motion module.
- **Back** (D1-11): unchanged.

### The app's checks
- **The contrast sweep** gets a row for every new screen and state, and measures what the prototype's check measured: text over a picture and over a progress fill, placeholders, a really focused control.
- **Every screenshot baseline is made anew** (280 today), each read before it's accepted, so the look changes in one pull request.
- **Tests that say something is gone** meet the leaving copy for a few frames: they use the motion's "off".
- **The unit tests' stand-ins** learn what the motion asks of the browser (frames, the size observer, the reduced-motion query).

## D9: server presets
Decided on 2026-12-24 and 25 (D9-1 to D9-14). Almost all of it is new; "exists" is said where something does. What the architecture review found is summed up in [D9](D9-presets.md), "What the reviews found"; the order to build in is the user's: the shipped presets, then an admin's corrections, then people's own presets, with one form of file from the start.

### A preset, as a type (fleet-core) and as a file
One form for a shipped preset, a person's own and a copy (D9-1). It holds values only: no code, no markup, nothing of a person.

| Part | What it is | Rules |
|---|---|---|
| The server | Its public name, its address or addresses, the game version it runs | Matches a bot to its shipped preset by address (D9-2). A public name and address are allowed in git for a public server alone (ADR-0060, T6) |
| A value read from the sidebar | A label, and how the number behind it is read (the decimal sign, suffixes like `M`) | The label must match the start of exactly one line. The reader is spike S5's: it joins a line's visible text first and publishes once a frame. A value that can't be read is shown short, plain and marked as the server's words. How a number is read changes only with a release in a shipped preset (D9-12) |
| A command | A bare name for one of a closed set of uses (sell, balance, pay, …) | No player, no amount, no other word in a person's own preset or a suggestion; further fixed words only in a shipped one. Judged by what its use does (D3-15), never by putting it on the chat's allowlist |
| A menu | Its title and the name of the button to press | Compared exactly; when they don't fit, the job holds and never clicks something else |
| A reply | A sentence with typed blanks (`{count}`, `{amount}`, `{player}`) | Read only as the reply to what was just sent, never at any other time. A payout needs two: the balance's answer and the server's word that it paid, and may know several sentences for each (D9-7). A blank can't be free text today, so a sentence that names the item needs a blank of its own kind |
| Chat classes | From D5: the kinds of line, their rules and their looks (below, "D5: the chat") | They're looks alone (D5-7). Which line is a payout's reply is a declared pattern of the payout itself |
| Texts that mean "someone else logged in" | A list | Shipped presets only (D9-12). The fleet's own per-server texts count beside them; nothing can take one away |
| The note on the server's rules | Plain text | Shown where a job is set on a bot (D9-3) |

- **Never a field for:** an account's name, a receiver, an amount, a coordinate. They stay in the bot's own settings (rule 6).
- **A check on the repository's presets** holds what a test can hold: the closed form, no digits outside a reply's blanks, a public domain as the address. That no word is a person's name is on the reviewer's checklist.
- **Every value is checked by the fleet's server** when it's saved and by the agent before a run, as a job's settings are (D3-4).

### The fleet's server
| What | Needs |
|---|---|
| Shipped presets | Part of the server's build, never taken from an app. A version each |
| An admin's corrections (rule 1, rule 7) | Stored as **what differs,** each with the shipped value it differed from, so a release merges exactly: a value nobody corrected comes by itself, a corrected one asks an admin to pick. Only a title, a button's name, a label or a reply. An audit entry with who, when and **the old and new text,** which the log doesn't hold for a server's settings today. "Back to the shipped value" |
| One revision per server | The shipped values with their corrections are one revision. A bot takes it at a turn's start, so a job never compares an old menu with a new title, and a correction needs no restart |
| A person's own presets | Stored per person, with versions. A version is kept for as long as a bot uses it (D9-10, D9-11). Shared or private. Deleting one (D9-10) |
| A bot's setup | "Its server's shipped preset", or a picked preset with its version; which command suggestions it took (D9-8). Picking is a change of the setup with its own audit entry |
| Suggestions | A payout's reply (D9-7): the server's line with the receiver and the amount as blanks, who suggested it, to the admins or the preset's owner; one press adds it, another turns it down for good. A command (D9-8): an admin's, per shipped preset, which the admin can take back; one press by a person takes it for every bot they manage on that preset. Both bounded in number and size, each step an audit entry |
| Rights | **Everyone:** make, change, share and delete their own presets. **Manage on a bot:** pick a preset for it; accept a new version or a suggested command; look through it for the maker; read a private preset's values; say whether a payout arrived. **View:** a shipped or shared preset's name and values, a private one's name (D9-4, D9-9). **Control:** where a job is set, the names of the commands it will type, also from a private preset (D9-14). **Admin:** corrections and command suggestions for a shipped preset. A viewer learning where a bot plays is new (S54 is lifted for a bot on a preset's server, D9-4; its ADR is amended when it's built) |
| Routes | Presets and their versions; corrections; a person's presets; picking; the two kinds of suggestion; the two looks. Each with its limit class, its audit entry where it changes something, its rows in the authorization matrix and its tests. A private preset's values are a 404 for who may not read them; the names of the commands a job types come with that job's setup, for Control and above (D9-14), not with the preset |
| Not stored | Anything per person about which presets they see (D9-3); what a look showed (D9-5) |

### The agent and the engine
- **The sidebar's reader** (spike S5), with the repairs the spike needed for packets azalea drops.
- **A look at the sidebar** (D9-5): on demand, the bot's whole sidebar once, for one person with Manage on it. It doesn't pause the job. This is the one case where a line nobody asked about leaves the agent.
- **A look at a menu** (D9-5, D9-6): the agent types the bare command, waits for a running payout to end first, holds the job for that moment (S6's turn), reads the screen that opens, closes it at once and never clicks. Reading an open screen **exists** (`GET /api/v1/bots/{id}/screen`, with View, never audited); typing a command for it, the higher right, the limit of its own and the audit entry are new. "No menu opened" after a bounded wait is an answer of its own.
- **"Doesn't fit" is a held state,** like "off its spot" (D3-10): the job waits and goes on by itself at the next revision that fits. Its reason comes from a fixed list and names which value didn't fit and what the bot saw in its place. What it saw is the server's text: cleaned, bounded, shown as plain text, and only to who may correct that preset.
- **A payout's third end** (rule 8): "sent, and the answer wasn't understood". It's never tried again by itself; the next payout waits for a person with Manage, and asks for the balance first. The server's lines that followed are kept with that payout for the suggestion.
- **A sale proves itself by the items leaving the inventory;** its reply only fills the counters.
- **A command a person accepted** (D9-8) reaches the agent as part of that bot's setup, not of the server's revision.

### What the screens show
| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| A bot's preset line: its name, "the shipped one" or whose it is, a hint that there's a newer version | The bot's setup, and the newest version of that preset | No | On change | No line |
| A preset's screen: its values in groups, each correction with who and when | The preset at the revision in use; the corrections' audit facts. A private one's values only with Manage on a bot that uses it | No | On opening, and when a correction is made | The name alone |
| Where a job is set: "It will type /sell and /pay on this account", and the note on the server's rules | The names of the commands that job types with the preset the bot uses, for everyone who may set the job (Control and above), **also when the preset is private** (D9-14). Nothing else of a private preset travels with it | No | On opening the job's setup | The job can't be set until it's known what it types |
| "What changed" between two versions, value by value | Both versions | No | On opening | - |
| "The sell menu has another name now", who can put it right, "Put it right" or "Copy what to tell them" | The held state with its reason; who may correct that preset (the admins, or its owner by name where the person may see it) | No | Live, with the bot's state | The job's last status line |
| What the bot saw in its place, "Use that" | The seen text, for who may correct | No | With the held state | The field, to type into |
| A payout nobody knows the end of: "It arrived", "Leave it stopped" | The payout's third end; with Manage, its receiver, amount and the server's line | No | At once | - |
| A suggested reply or command, with its one press | The suggestions | No | On opening Servers, and as a count where a person's bots are concerned | - |
| The maker's sidebar sheet | The look at the sidebar: every line as text with its colours | No | Once, on opening the sheet | "No bot is online to look through. Type it." |
| The maker's menu sheet | The look at a menu: title, rows, each slot's item and name | Partly (the screen read) | Once, on "Open menu" | The command typed, then "No menu opened" |
| Which bots use a preset, before a delete | The person's own picks, by name | No | On opening | - |
| The audit log's lines for corrections, suggestions, looks and picks | The entries above | No | As the log | - |

### In the app alone
- **The game's sidebar and a chest's grid,** drawn as in the game: the letters and the chest from the person's own Minecraft (the reader D2 asks for, with `font/ascii` and `gui/container/generic_54` beside the items), and our drawn ones as the fallback. A sidebar line's colours come from the server: only as colours on plain text.
- **Pointing:** a click on a line or a button fills the field, and the field shows what it reads at once. Each also works by keyboard and can be typed.
- **Copying what to tell an admin** uses the app's clipboard helper, which exists.
- **Sheets for choosing, inline for confirming** (D2-7), in look 2 and motion 2.

## D6: the first run
Decided on 2026-12-26 (D6-1 to D6-25): option E, a guide for the door and this PC, then a card, with the new first screens. What the reviews found is in [D6](D6-setup.md), "What the reviews found". **Three answers change something that was decided or built before,** and come first.

### What changes on the fleet's server
| What | Needs | Today |
|---|---|---|
| **Playing as a bot needs Manage** (D6-3) | The takeover is an action under Manage. With Control the server refuses it | **It changes Plan.md's P18.8,** whose note of 2026-12-23 puts it under Control. Not built yet |
| **Confirming 2FA signs the person in** (D6-6) | Confirming and signing in are one step with one code. The confirming code's step is still recorded as used, so it can't sign in a second time | **It changes a rule of ADR-0016,** by which the server asks for the next code after the setup. It needs an ADR. Until it's built the app keeps the page |
| **A Member's limit is 10 accounts, and an admin can raise it per person** (D6-23) | The default 10. A limit per person, which the fleet's Owner or an Admin sets above the fleet's default, with an audit entry, a limit class and its rows in the authorization matrix. A raised limit can go back down to the fleet's default, not below it. The app gets the person's own limit and count, and learns that the limit changed while "Add a bot" is open (a live event, or asked again) | One value for the whole fleet, `max_per_member`, 3 by default, 1 to 100, set by the host. Nothing per person |
| Who plays as a bot, and "Take it back" (D6-4) | For everyone who may see the bot: who plays as it, live. For everyone with Manage: an action that ends that game and lets the bot go on, audited | P18.8's decision promises the account's owner the view; the action is planned nowhere |
| A refused link (D6-2, the card) | That an account was refused, and by whom, kept until its owner has seen it | The account just goes, and no reason exists |
| Who approves, by name | The names of the fleet's Owner and Admins, for a Member or an Admin who has nothing yet | **New, and a control loosened** (D6-28): a Member who asks about another user gets 404 today |
| Recovery codes never saved (D6-22) | Whether the person confirmed the codes as saved, and a way to make new ones | **New** (D6-26): the server keeps no such mark and has no route for codes alone; today's only way is replacing the authenticator, with the password. The new route steps up, which changes ADR-0028's rule |
| The ends of linking | Declined at Microsoft, the code ran out, linked in another fleet account, no Minecraft: Java Edition, at the limit: each as an answer the app can tell apart | Exist: `declined`, `expired`, `taken`, `over_quota`, `refused` with one of nine reasons, `failed`, `linked`. New: for `taken`, whether the account is the person's own |
| "Approved" by itself | The account's status as a live event, or asked again every minute | Exists: approving tells the live socket about the bot |
| Start before approval (D6-2) | Nothing new: the server lets a bot be set up and started while its account waits, and starts it on approval | Exists (ADR-0019, S50) |
| A way back in | Nothing new: logging in with 2FA unfinished leads into its setup | Exists |
| Not needed, by decision | A role in the invitation or an answer about a code before it's used (D6-11); who has read the page about the account (D6-9: it comes in every run of the guide) | - |

### The local port (the app's Rust side)
One fixed port for every launcher (D6-7), as P18.8 plans.
- **Its rules:** bound on `127.0.0.1` alone and exclusively; open only after the click and closed again afterwards; one login; limits and a deadline on the first bytes; a fuzz target.
- **A game without a bot** (D6-19, "Test it"): the port reads the game's first message and ends the connection with one line of text. New: planned is a port that tunnels to a bot.
- **What it tells the app:** the name the game arrived with; the game's version, by its protocol number, with a small table of the versions people really have; "the port is taken".
- **A status request isn't a login:** the game's server list asks every saved server for its status. The port answers that properly, and counts only a login as "arrived".
- **Closed without the click:** the game then says in its own words that it couldn't connect. The app shows no line of its own for it.

### This PC (the app's Rust side)
| What | Needs |
|---|---|
| A settings file of the app's own on the PC | The launcher; the instance; a program's path for a portable install; the Minecraft version the test passed with; the version the pictures came from; per person: where the guide stood, what was put off, that the welcome was seen. Not `localStorage`, and no secret in it. A new PC starts empty |
| Finding the launchers | Without opening a file in their folders (P18.12) |
| **The list of instances** (D6-18) | The names of the folders inside a launcher's `instances` folder: Prism, MultiMC, ATLauncher. **It widens P18.12's rule:** no file there is opened, and nothing else of the launcher's folder is looked at; the sign-in tokens lie beside `instances`, not in it (S4). A folder that is a link isn't followed. A name is untrusted text, checked against a strict pattern before it's handed to the launcher. **What the list can't know:** why it's empty (the screen names both reasons, a moved folder and a portable install), which Minecraft version an instance has (a wrong one shows in the test), and a name the person gave the instance later. ATLauncher's start takes the folder's name (read in its source at S4's version, not run) |
| NoRisk | **To try** (the user's word): S4 found its profiles in one file, which this rule doesn't open. If they also lie as folders whose names its start accepts, the same list; otherwise the typed name |
| The typed name | For an empty list: a moved instances folder, a portable install |
| CurseForge (D6-17) | Found like the others. S4 found no way to start one of its profiles straight into a server, so the saved entry, as with the official launcher. The app opens CurseForge's program on the person's click, and nothing more (D6-30: the user accepts the reading that a click isn't the "automated means" its terms forbid) |
| Modrinth | The saved entry for now. **Noted to fix later:** a way to learn its instance's ID, which S4 found only in a shortcut or in the file that holds its sign-in |
| Starting a launcher | S4's list: fixed arguments and no shell; Lunar and the Store launcher have ways of their own (P18.12) |
| A certificate file's fingerprints | Reading the file and answering its fingerprints before a profile is saved |
| Not built in the first build | A dropped or picked shortcut, with its two crates and its ADR |

### What the screens show
| What the screen shows | Needs | Exists | While it's missing |
|---|---|---|---|
| "You're invited", the server's name large | The address and the code read out of the pasted text by the app's own rules for a server's address (https, no user part, no path), one of each, a length limit; the host shown is the host connected to | App only | "There's no server address in it" |
| The door: sign-in, 2FA, recovery codes | The routes of today; D6-6's change removes the last page | Exists | - |
| "How your account is handled", by role | The person's role | Exists | The Member's text |
| "Your Minecraft": the launchers, the instance, the saved entry, "Test it" and its four ends | This PC's settings, the list of instances, the port | No | "Mine isn't listed", and the way by hand |
| The welcome and the greeting | The person's name; that the guide ended on this PC | App only | - |
| The start card | What exists: a bot, its server, its job, the account's status, this PC's settings, the recovery codes' state | Partly | No card |
| "Add a bot": "You have 10 of 10 accounts", before its first page | The person's limit and count (D6-23) | No | The server's refusal after linking, as today |
| "Start when approved", and who approves | The account's status; the approvers' names | Partly | "Start when approved", without names |
| "sam is playing as AfkBot1", "Take it back" | Who plays, live; the action (D6-4) | No | - |
| "This PC" after a new version: test again, new pictures | The bots' version beside the two versions this PC keeps (D6-25) | No | - |

### In the app alone
- **The invitation's text** an admin copies names the releases page by its full address and the two checks for Windows' warning. It names no role (D6-11).
- **The first page's drawn heads** are the app's own drawings (D6-13).
- **The welcome and the guide's small motions** run on the decided motion (D2-1) and stand still with less motion; any click or key ends the welcome.
- **The page about the account** is in the guide and under Accounts, never in "Add a bot" (D6-1, D6-9).

### What the review of the decided way added (2026-12-27)
From the architecture review of option E and D6-1 to D6-25, and the answers to it (D6-26 to D6-31). Each item names the decision it belongs to.

**Controls that are loosened,** each for the build track to record as such, with its ADR and the threat model's row:
- **Names** (D6-28): everyone who may see a bot reads who plays as it and who shared it; everyone in the fleet reads who the Owner and the Admins are. It changes ADR-0018's and ADR-0020's rule on an owner's name. Who sent a command stays as it is.
- **The limit** (D6-23): the default from 3 to 10, and the Owner or an Admin going past the host's own value for one person, up to 100.
- **The daily link tries** (D6-31): `link_flows_per_user_per_day` from 10 to 20 by default.
- **A third step-up route** (D6-26) tightens rather than loosens, and still changes ADR-0028's "exactly two".

**The fleet's server**
- **New recovery codes** (D6-26): a route of its own behind the password, with a limit class and an audit entry; whether other sessions end; the "saved" mark as a time on the user's row, set by a call of its own and cleared when new codes are made.
- **The confirm that signs in** (D6-6): only at the first setup, never when an authenticator is replaced; the login's audit entry beside the setup's, in one transaction; the login's own checks (disabled, a changed password, the attempt counter) and its limit class, so wrong codes count toward the lockout; a lost answer mustn't leave a session nobody holds; an old app at a new server and the other way round. The app keeps the session only after "I've saved them", and ends the one it drops. The test that the confirming code can't log in afterwards stays and passes.
- **Playing and taking back** (D6-3, D6-4, D6-27): a limit class, the matrix's rows, 401/403/404/409/429, and audit entries for the start, the end and the taking back, each naming whose game it was. The right is judged while the game runs: it ends when the grant is lowered or taken, the user is disabled, the session ends, the account is removed, or the server or the agent restarts. Two presses at once: the first wins, the second reads who has it. Stop and Restart work under Control during a game, and their audit entry names the player.
- **The limit per person** (D6-23): who sets whose (an Admin a Member's, the Owner everyone's, as with managing users); the larger of the person's value and the fleet's default counts; lowering leaves the accounts someone has and allows no new one; what becomes of it when a Member turns Admin and back. The app gets the tries left today beside the limit and the count (D6-31).
- **A refused link** (D6-2): something has to stay for "refused, and by whom": the Minecraft name, when, and who. Never the sign-in. It counts toward no limit, stops no new try, and goes once it's been seen or after a set time. Today refusing deletes the account, its sign-in, its grants and its bot in one step.
- **The setup's ten minutes:** an answer the app can tell apart from wrong digits, for "This took too long".
- **A bot no agent has room for,** or whose agent is too old: the card needs a line for each state the bot can wait in.

**The local port** (D6-7, D6-19)
- **The risk, for the threat model:** the join authenticates nobody, so whatever logs in first after the click is the player, with all that Manage can do; `127.0.0.1` isn't separated by Windows user. The name shown afterwards is the game's own claim: it detects, it doesn't prevent.
- **Rules beside the ones above:** a cap on connections that haven't finished logging in; a second login while one plays is refused; the launcher is started only after the port is bound; a status answer names no bot, no fleet and no user; every reason a bind fails has an answer, not only "taken".
- **"Exclusively" is a goal, not a flag:** no second program can take the port on `127.0.0.1` while afkfleet listens, and closing and opening again at once works. Windows' own option for exclusive use can keep the port taken after a game, and the socket crate in use has no safe call for it. The build track picks the way and tests both.
- **The text for a taken port** says "try again in a minute" first; the likeliest holder is afkfleet itself.

**This PC**
- **The folder rule, tightly** (D6-18): the exact folder per launcher, known for MultiMC and portable installs only from the program the person picks; neither `instances` itself nor an entry in it is followed if it's a link; a name passes only with letters, digits, spaces and a short list of signs, a length limit, and no leading `-` or `.`; a refused name is left out and counted aloud ("2 have names afkfleet can't pass on"); a cap on how many are read and a time limit; a folder isn't always an instance (Prism keeps a hidden `.tmp` there). "Mine isn't in the list" stands beside a full list too: a moved folder often leaves the old one behind.
- **A file picker** for a portable launcher's program, which the app doesn't have today. The picked program is one the app will start, so it comes with an ADR.
- **"Per person" means per fleet and person:** two fleets can each have a `robin`.
- **Certificates** (D6-24): a file's fingerprints compared as a whole set; a certificate pasted as text, as today; "this certificate isn't trusted" as an answer of its own at the door, with "Choose the certificate file" for a sign-in at a new PC.
- **Each new command** needs its line in the app's capability and its build file, which widens a control and is listed as such.

**The agent:** ending a game from the server's side at once, with the bot's job going on after it. P18.8 has the pause and the hand-back only for when the player leaves.

**In the app alone:** the invitation's parser gets a length limit and its rule for "one address" written down (the address after "Server:" counts); the door takes plain `http` for this PC's address alone (`127.x.x.x` and `[::1]`, never the name `localhost`), which is the rule of the app's own client (fleet-client's `url.rs`), so nothing has to change there; an Admin's line in the invitation says what an Admin can do, not "sees everybody's bots".

### What building the answers added (2026-12-27)
From the prototype after D6-26 to D6-31 and the review's fixes. Short, since most of what it shows is listed above.
- **Trust by a person's own comparison.** At a sign-in on a new PC at a fleet with its own certificate, and wherever an invitation names no fingerprint, the person compares the file's fingerprints with what their admin sent and presses "They're the same". Nothing else makes afkfleet trust that file. The build track records it with its ADR: what's pinned afterwards (that file's set alone), and that the page shows the fingerprints whole, in capitals, and takes small letters as the same.
- **Which certificate isn't named:** when a file holds one more than the invitation names, the page marks that one. The comparison of the sets (above) has to give back which, not only "they differ".
- **A bot that waits for a free place:** a state of its own on the card and the bot's page ("The fleet is full"), with whom to ask; it ends by itself, with an event, once a machine has room. **To check:** whether a bot that no machine runs can be played as ("Play as this bot" is offered there today; D7).
- **The tries left today** (D6-31): the app needs the number before a code is fetched, since with none left it fetches none. Every code counts, used or not; the page says so.
- **The setup's ten minutes:** the prototype shows a new picture and a new key at the next attempt. That's what the server does today: every enrollment makes a new secret (`app/mfa.rs`, `enroll`). Nothing to build.
- **Stop by the player themselves** reads "This ends your game.": the app has to know that the one who plays is the person at this PC.
- **Profile, on the first day:** when the password was chosen ("Chosen today") and how many sessions the person has. Both exist today (`password_changed_at` in `GET /me`, and `GET /me/sessions`). Nothing to build.
- **The invitation's parser** takes at most 8,000 characters and reads nothing of a longer text.

## D4: the bot's page
Decided on 2026-12-28 (D4-1 to D4-13): option C, a band that never scrolls away and four rooms under it (Job, Inventory, Chat, Live view). What the reviews found is in [D4](D4-bot-page.md), "What the reviews found". **Three things come first, since a part of the page waits for each:**

- **Moving an item needs S6's arbiter,** which isn't built. Without it a person's move stops a farm that holds a button, and nothing starts it again. Until it exists the inventory is shown and can't be moved (D4-5).
- **A move built from number-key swaps is reasoned, not run.** It needs a test on Paper with a disconnect after each click before anybody promises that nothing can be dropped.
- **The "Live view" room needs the live view's whole chain** (reader, socket, renderer: P18.9) and its right (D4-10). Until then the room says that it comes later.

### What the contract already gives
| What | Needs | Today |
|---|---|---|
| Health and hunger, in the band and on every card (D4-6) | `vitals` for the open bot and for every bot of the overview at once. The row is drawn against the most health the bot can have now; where none is named, 20 | **Contract** (`vitals`, one watch for up to 256 bots) |
| The inventory, in the band's hotbar and the room's grid | `inventory` for the open bot: 41 slots, the held slot, and each item's kind, count, name, lore, enchantments, a potion's kind and uses left. A slot that isn't known keeps what it showed and fades after ten seconds; it's never shown empty | **Contract** (`inventory`, `slots[].item`). The item's texts are a server's: cleaned, bounded, plain text |
| "It has a menu open" | That exactly the armor and the offhand aren't known | **Contract,** as a reading of the five slots. Better: who has the inventory now as a state of its own (below) |
| Where it stands, behind a click (D4-9) | `place` for the open bot, for Manage, asked for only when the person presses "Show where it stands". Every place on the page follows the same rule, the job's card included | **Contract** (`place`, `Permission::ViewBotPlace`). The app needn't watch it before the press |
| What's forgotten | That the bot left its world or its agent went away, so the page stops showing what it had | **Contract** (`forgotten[]`) |

### The preset's values (new)
| What | Needs | Today |
|---|---|---|
| Which line shows where (D4-3, D4-4) | A preset's line carries its label, its kind from a closed list (amount, count, countdown, duration, text) and its places: the page, the card. At most about 12 lines a preset. Nothing of it is stored per person or on the PC | **New.** Waits for the sidebar's reader (P18.11) and for presets (P18.13) |
| HugoSMP's shipped preset | The page: balance, stars, ping, play time. The card: balance alone | **New** |
| The values as a part of the live facts | For each value: read, the server's own text (it couldn't be read for certain), missing (the sidebar has no such line now) or not known, and when it was read. A text of at most a fixed length; the app shows 24 characters and the rest behind a "?" | **New.** Not in the contract yet |
| How often | A shortest interval per value and place: the ping changes about once a second and is on the page alone. A countdown travels as its end time. No value that changes every second is on a card | **New** |
| What's never a value | A line that reads as coordinates. A name the app would show in its own voice | **New** (the review) |
| A private preset's values (D4-12) | The values a preset reads and their labels go to everyone who may see the bot, also where its owner hasn't shared it. Its commands, titles, button names and replies stay for Manage (D9-9, D9-14) | **New, and D9-9 widened:** a private preset's label reaches View. The build track records it |
| The server's name | Left out for View on a bot whose server has no preset | The server's rule today (S54); the first prototype showed it |

### Moving an item (new, D4-5)
| Part | Needs |
|---|---|
| The fleet's server | A route to move an item, with a permission of its own under Control: the two slots, and what the person saw in each. It's accepted at once, and its end comes as an event. One waiting move per bot and a small limit per person. An audit entry with the slots and the item's kind, never its name or lore. The right is judged again when a waiting move starts. Tests, a limit class and the authorization matrix's rows as for every route |
| The agent | A move is a turn of the arbiter: it waits for the job's safe point, the job stands still, what it held is pressed again, and it gives up with an end if the job never gets there. Number-key swaps only, so two slots change places and nothing merges. It refuses: a slot that isn't known, a slot whose item isn't the kind the person saw, the slot the job uses while it uses it, any move while somebody plays as the bot. Nothing is ever thrown away. The ends "moved", "refused" with a reason, and "not clear". A new level in the agent's hello, so an older agent is never sent a move |
| A job that sells | It checks its item right before the command, so an item moved into its slot isn't sold at another's price |
| Who has the inventory now | A state the app can read: nobody, the job, a menu, a person playing; and which slot the job uses. The prototype pretends it |
| The app's Rust side | A command to move an item and its end as an event, both naming the bot and never an item's texts |
| The page | Asks before armor or the offhand's item comes off. The item stays drawn in its slot until the server says it's there |

### The edition (new, D4-7 and T-7)
| What | Needs | Today |
|---|---|---|
| "Java" or "Bedrock" on every bot, its page and its card | A bot's and an account's edition, for everyone who may see the bot | **Contract** since 2026-12-31 (`edition`). More under "D8: Bedrock accounts" |

### The live view's room (D4-8, D4-10)
| What | Needs | Today |
|---|---|---|
| Who may open it | Manage on the bot, the same right as for where it stands | **New:** no right is named for the view yet. Below Manage the room says who can give it |
| When it runs | It starts when the room is opened and stops when it's left; changing bots in the room starts the next bot's view. One view a person from this page | P18.9. What the room holds, and what it says when a view is refused: "D7: the live view, and playing as a bot", below |

### What the screens show
- **A bot that isn't online** (D4-11): "It isn't online. Its health and what it carries show once it's back." Nothing it had is shown, so the server stores no last snapshot. **Needed:** whether a bot was ever online, so "Not started yet" and "Stopped" can be told apart.
- **A bot that isn't doing its job:** that it's online and paused, and why (not on its spot, a fault), known as soon as the job knows. The band says it in the warning colour.
- **A machine too old for live facts:** the agent's level, so the page can say that an admin has to update it, and still show "Sold today" and "Earned today", which the server counts.
- **Without a connection to the fleet:** everything is the last known and looks it; nothing that changes something can be pressed.
- **What a person may not do says who can change it,** by name (D6-28).

### In the app alone
- The band, the four rooms, a room's mark (something new of a kind not seen before), and the open room kept from one bot to the next while the app runs.
- The place hidden until asked for and again when the page is left; "Copy" puts it into the clipboard on a press.
- The keys: one Tab stop for the grid, arrows over the 41 slots, Space pins, Enter lifts.

## D5: the chat
Decided from 2026-12-30 to 2027-01-01 (D5-1 to D5-18): one stream under a row of chips, a chip for each kind of line. What the two rounds of reviews found is in [D5](D5-chat.md). **Three things come first:**

- **A kind never acts** (D5-7). No job, script or payout asks what kind a line is. The guard for a payout's reply is therefore the build track's own: a declared whole line inside the payout's own window. This replaces D9-7's "a line the server's chat formats class as the server's own", and is the design track's reading, not asked.
- **"What is this line" is one function in fleet-core,** which scripts and the chat both use: a player's because the server says so, a player's by its form, or of unknown writer. The first round's guard broke because two places answered differently.
- **Nothing ever says that the server wrote a line.** What's known is that a whole line fits a form the server's preset declares (D5-17).

### A kind, a rule and a look (new)
| What | Needs | Notes |
|---|---|---|
| A kind of line | An id, a name, a colour from a closed palette of twelve, an icon from a closed list of sixteen, and a look: stands out, normal, quiet or put away. A meaning from a closed list (payment, sale, the server's answer, private message, players' chat, warning, none) | The chip shows 16 characters of the name. Names are cleaned as received text is. Private messages and players' chat are known on every server, with or without a preset |
| A preset's rules | Whole-line forms with typed blanks, and loose starts ("begins with `[Vote]`"), each giving a kind. A blank for a player's name is compared and shown, and never handed on | The review's caps: 32 rules and 12 kinds a server, 128 characters for a whole-line form, 64 for a loose start |
| Filled or outlined (D5-17) | For each line: whether a whole-line form of the preset sorted it and no player wrote it | Worked out where the kind is. A line sorted by its start is outlined, a server's message too |
| A player's line | Today's chat formats are the rules for it, without anybody typing them again. They're changed by an admin alone, under Servers, "How a player's line looks", which first shows which stored lines would change (D5-7) | **Exists:** the chat formats. **New:** the look at what would change |
| Three layers of look (D5-3, D5-13) | The preset's, the fleet's over it (an admin's), a person's own over that, kept with their account for each server. A person's own look of a kind covers the fleet's whole, until "Back to the fleet's look" | **New,** stored on the server and bounded |
| What a person sorts themself | Lines no player wrote and the preset has no whole-line form for, by how they begin. A player's line, a payment that fits whole and a warning are never sorted anew | **New** |
| What can't be set (D5-8) | A warning is never quiet or put away. A private message is never put away | Refused where a look is saved, not only in the app |

### The fleet's server
- **The kind in each chat line and in the live event,** worked out when the line is read, with the rules' version in every page, and an event when rules or looks change.
- **Routes:** a server's kinds with all three layers; a person's own look and sorting; the fleet's, for admins; deleting either; "Back to the fleet's look". Each with its limit class, its rows in the authorization matrix and its tests, and an audit entry for what changes the fleet's. Whether that entry holds a pattern's text still needs settling (D9-1's rule 7 against today's rule that formats never enter it).
- **A chip that looks further back** (D5-4, D5-10): a look-back that reads a bounded number of lines a call and says how far it got.
- **Everyone who sees a bot reads every line whole,** payments and private messages included (D5-11, D5-12). Nothing is held back by right. The share sheet says so before a bot is shared.
- **A private preset's kinds** show their names and colours to everyone who sees the bot; its rules stay for Manage (D5-15). As with D4-12, this widens D9-9.
- **A person's limit is changed in a sheet for the person** (D5-16), with their role and their accounts. The routes are D6-23's.

### The agent, fleet-mc and the Bedrock translator
- **A bot's forms for a player's line** are the union of the fleet's, the shipped preset's and a person's own. A preset never takes one away.
- **No kind goes to the agent.** A payout's reply stays a declared pattern in its window.
- **`{sender}` takes Bedrock names** (the prefix a server gives them) and nicknames, and a player's form fits at any place in its window. This changes what scripts may read: a change to ADR-0037 with its tests and the threat model's rows.
- **The Bedrock translator's plugin** hands on whether a text came as chat or as system text, so that a plain player's line is known as one. Until it does, a Bedrock bot's chips are outlined wherever a player could have written the line, which D5-17's sentence covers.

### What the screens show
- **A payment line leads to the Job room** (D5-9): the line's meaning is enough; it needn't name the payout.
- **"To the bot"** is private messages and the lines that name the bot. The name compared is the account's, until the name a server shows is known (D8-5).
- **A server without a preset** has two kinds. Every other line has no chip and is under "All" alone.
- **While the rules aren't loaded,** lines stand without a chip, never with a wrong one.
- **At 800×600** the chat shows at least ten lines, with the band as one row (the balance and the stars).

### In the app alone
- The chosen chip and the open folds, kept while the app is open (D5-14).
- The sentence about filled chips until it's closed once; which chips fit the row and which are under "More"; the folds and their counts.
- One line's number for each bot, for "new since you looked", kept on the PC.

## D7: the live view, and playing as a bot
Decided on 2027-01-01 (D7-1, D7-2, and the list the design track settled by its own recommendation): the room has two pictures, what the bot sees and a map, and playing as a bot is a state of its page. The stream's form is the build track's [ADR-0076](../adr/0076-the-live-views-form.md), the textures [ADR-0077](../adr/0077-the-live-views-textures.md). What the reviews found is in [D7](D7-view-and-takeover.md). **Three things come first:**

- **Watching and playing need Manage** (D4-10, D6-3), judged again while a view is open or a game runs.
- **None of it exists for a Bedrock bot in the first version** (T-9). The room and the button's place each say so in one sentence.
- **The map's rule (D7-2) is part of drawing it,** and wants a test with a made-up world that has a closed cave with ores beside the bot's own.

### The two pictures (D7-1, D7-2)
| What | Needs | Today |
|---|---|---|
| What the bot sees, large at first | The view's stream, with the bot's own entity and where it looks. The camera stays in the bot's head; the person looks around from there | The form: ADR-0076 (the bot's own entity is always sent, and its head turns apart from its body). The reader, the way to the app and the renderer: P18.9 |
| The map, small at first | The same stream, read from above. In each place the highest block with open sky over it; where the bot stands under a roof or underground, also the space that air joins to the bot, inside the roof's outline. Nothing else that was sent. The bot as an arrow, players, mobs that hurt, animals and armour stands as dots, the job's spot as a frame | **New,** in the app: the rule. The job's spot under the same right as the bot's place |
| Which one is large | The person's choice, kept on the PC, for every bot | App only |
| A PC that can't draw in 3D | Found out once by the app. The map then has the whole room and one line says why. A slow PC gets fewer pictures a second and a smaller reach | App only |
| The textures | From the person's own Minecraft; without them plain colours and one line with the way to "This PC" | ADR-0077 (the crate); the desktop's part to come |
| Who's near, in words | From the stream's entities: what each is, how far, and on which side of where the bot looks. "BerryBot sees nobody within 32 blocks" is the reach | App only |
| Names | At most twelve in a picture, players first, each cut at 32 characters, in a look of their own. Every reader cleans a name itself (ADR-0076, F9) | ADR-0076 |
| Players the game hides by invisibility | Left out where the stream is made, so that no app can show them | **New,** in the reader |

### The view's states
Each needs a reason the app can tell from the others.

| State | Needs |
|---|---|
| Starting, live, behind | The first whole picture; a sign of life (ADR-0076 tells the bot's place at least every 5 s, so "Live" goes when nothing came for longer); that the viewer is behind (F1) |
| The bot isn't online; it's changing worlds | The bot's state; the form's own message for another world |
| Somebody plays as it | The view is refused for everybody then, its owner included, with who plays and since when |
| Its machine can't send another view | A refusal of its own. No waiting line, and no count of who watches |
| The person's view is open on another PC | One view a person, known to the server, with "Use it here instead" |
| Its machine is too old | The agent's level |
| The right was lowered while watching | The stream ends, and the room says who can give the right. Nothing about the place |
| Paused after a minute while its window can't be seen; "Are you still watching?" after 60 minutes, ended 30 seconds later (D7-3) | App only: whether the window is minimised or hidden, never whether it has the focus. The view's place on the machine is given back. Until then an untouched view holds its place for up to an hour, which the machine's limit on views has to bear |

### Playing as a bot
| What | Needs |
|---|---|
| Who plays, and since when | For everyone who sees the bot (D6-28) |
| "Give it back", "Take it back", Stop, Restart | "Take it back" and Restart need Manage while somebody plays; Stop needs Control and says whose game it ends (D6-4, D6-27 and D7's list). Each has its audit entry, limit class and rows in the matrix (already in D6's part) |
| A game begins at the job's safe point | "Waiting for the sale to finish…", with an upper limit, so a stuck sale never holds a game for ever. A payout is never cut |
| The game's end, as an event with its reason | Left; given back; taken back or stopped, and by whom; the connection stalled; the bot was kicked, with the server's text and what the bot does next as `transition()` decides it (joins again, waits for somebody, refused); the right was lowered or taken; the person was disabled; the fleet's server or the agent restarted; the app closed |
| The hand-back's result, one answer with the end | Where the bot is against its job's spot: on it, so many blocks away (height counts), in another world, or the job has no spot; whether the job's item is where the job needs it; and whether the job goes on. Nothing about the place for somebody who lost Manage meanwhile |
| "Use where it stands now" | Takes the place at the press and makes it the job's spot; the old spot is kept for 2 minutes for "Undo". Not offered after a death or in another world. The spot is Control's to change (D3-11) |
| A payout that falls due during a game | Held until the game's end; then paid if the bot is in its world, and held while it's in another: "A payout is waiting" |
| What changed while somebody else played | The balance and the items at a game's start and end, for Manage |
| The chat of a time somebody played | Each line knows that it was sent or read during a game. Below Manage that time is one line with who played, from when to when |
| What's locked meanwhile | Quick actions, moving items and chat from the app are refused while somebody plays, each with that reason |
| "Your Minecraft joined as …", "That wasn't me" | The name the game gave at its login, and an action that ends that game |
| A death | The agent respawns the bot once the person has left the game at the death screen |
| The fleet's server is away | The agent gives the bot back by a rule of its own and keeps the result until the server is back |
| A bot that waits for a free place; no Minecraft: Java Edition on this PC | The reason, told at the button |

### In the app alone
- Which picture is large; "Fill the window"; the notice about a game, which keeps one height while a game is on its way, is played and is ended by somebody else.
- A button that changed under the finger takes no press for 0.7 seconds, so a press meant for "Give it back" never starts a new game.
- Asking before the app's window closes while the person plays. Task Manager or a crash asks nothing.

## D8: Bedrock accounts
Decided from 2026-12-30 to 2027-01-01 (D8-1 to D8-10): option C, "What works here". The build track's plan is [ADR-0067](../adr/0067-bedrock-accounts-through-a-translator.md); this is what the screens need from it. The options and what building them showed are in [D8](D8-bedrock.md). **Two things come first, for later** (D8-9, the user's words):

- **"What a job needs (anvil, sign, a window with buttons) is found in the script itself where possible, otherwise \"not known\"."** Nobody declares it by hand.
- **"A preset in the repository says only whether Bedrock players can join. When it was last tried stays in the own fleet's data."**

### What "What works here" is made of (D8-7 to D8-9)
| Line | Needs | Today |
|---|---|---|
| Whether the bot can join | From the preset: whether Bedrock players can join, with the address they join at where it differs. From the translator: its list of servers that ban, which refuses before any join. From the join itself: that the server runs a newer Bedrock version than afkfleet speaks | **New** in a preset. The list and the version: ADR-0067 |
| "Tried" or "not tried" | The fleet's own record: when a Bedrock bot of this fleet last joined this server. Never a fact of the preset | **New,** in the fleet's data |
| A job: works, doesn't, or "not known" | Read from the job's script where that can be told: whether it opens an anvil, a sign or a window that isn't a chest. "Doesn't" names the window. Whatever can't be told is "not known". So is a job that opens none of them and that nobody has tried with a Bedrock bot (D8-10): "works" is said only of what was tried | **New.** The script's check would have to report the windows. Who writes down that a job was tried is open |
| What does the same | For a job that doesn't work, another job of the same preset that gets there without that window | **New,** and optional: without it the line says only why |
| A full inventory sells slower | Nothing: one fixed sentence | |
| Whether the sell menu keeps its items (D8-4) | A live fact with three states, "not known yet" until the first sale or the plugin's answer | **New** |
| The owner on this account; playing and the live view | Nothing: fixed sentences (T-9) | |

### Linking
| What | Needs | Today |
|---|---|---|
| The edition is chosen on two cards | Choosing the edition when an account is linked | **Contract** ("An account's edition") |
| The early version, for admins alone (D8-8) | Whether this person may link a Bedrock account at all. A Member's "Add a bot" then has no Bedrock card | **Contract** (`may_link_bedrock`) |
| Linking's ends for Bedrock | Each told apart: the account has no Xbox profile; it has no Bedrock player; it's banned; Xbox Live refused it; and today's ends | **Contract** (`reason`) |
| The second edition of one Microsoft account (D8-1) | That two of a person's accounts are the same Microsoft account, told to their owner alone, so linking can say its one sentence | **New.** Today's app says the sentence to everybody who chooses Bedrock, since it can't tell |
| The warning before the second bot starts | That the other bot of the same Microsoft account is online on the same server. The app works it out from the line above and the bots it has | App only, once the line above is there. Until then nothing warns: a start can put the other bot off |
| The limit (D6-23) | One limit for both editions; each account counts | D6's part |

### A Bedrock bot, in the same screens as a Java bot
| What | Needs | Today |
|---|---|---|
| "Java" or "Bedrock" beside every bot's name (D4-7) | The account's edition | **Contract** (`edition`), with a fallback for a value the app doesn't know |
| The name | Up to 32 characters, with spaces and a `#` | **Contract** |
| The head (D8-3) | None is fetched for a Bedrock account; the app draws one | App only |
| Why it doesn't start, or stopped | Each told apart: no machine with a translator (the contract's `unplaced` with `no_translator`); the server is on the translator's list; a newer Bedrock version; an address that isn't allowed; a kick in words afkfleet doesn't know, with those words; "already logged in"; its machine's translator restarted | The first: **Contract.** The rest: ADR-0067's parts F and G |
| What to do while no machine has a translator | An agent that runs Bedrock bots. Until then the advice would never help, and following it takes the agent's Java bots off their servers once. So today's app says at a Bedrock bot, at linking and at approving that no bot can play on a Bedrock account yet, and that it comes with a later version (`BEDROCK_NOT_YET`) | **Part G1** takes that sentence away in every place, with the promises for an approved account that Java's texts make ("Bots can use it from then on."), and brings this at `no_translator`, for an Admin or the Owner alone: "A Bedrock bot needs an agent online with the translator beside it. Turn the translator on, or check that it runs. The runbook says how, under “The translator to Bedrock Edition”." The runbook's two sections say "yet" too |
| A kick's words | Cleaned and bounded as every text from a server. The app shows 140 characters and the rest on a press, always as the server's, never in the app's own look. After such a kick the bot never starts again by itself | ADR-0067, part F |
| A job's end "it waited for a window a Bedrock bot can't open" | That end told apart from any other wait that ran out, if the engine can | **New** |

### For admins
- **A machine's page** says whether it can run Bedrock bots, what that costs in memory, and where the guide for setting it up is (D8-8): the agent's hello, the translator's state (running, restarting, how many bots it carries), and a link into the runbook.
- **A Member is never shown a machine's name.**

### Still waiting for the build track's answers
- Whether the sign-in can tell that an account doesn't own Bedrock Edition. Until then the app never says that an account owns it.
- Whether the name a server shows for the bot can be read (D8-5).
- Whether dropping items and riding minecarts work on a Bedrock bot.
- **Answered since (D8-11):** that a job was tried with a Bedrock bot is the fleet's own record, as for a server: per job and edition, set when a bot of the fleet has done it. A release never says it.

## D10: making a job
Decided on 2027-01-01 (D10-1 to D10-5): option A, a list of the job's parts with the live preview beside it ([D10](D10-making-a-job.md)). What a job declares is D3's ("What a script declares", "The ten controls"); this is what making one adds to it. "Today" is today's modes ([ADR-0036](../adr/0036-scripted-modes.md)).

### A job as the server keeps it
| What | Needs | Today |
|---|---|---|
| What friends see of it | Stored with the job and sent to everybody who may pick it: name, one sentence, a picture (an item's ID, checked against the version's table), the settings in their order, the quick actions, the keys of the background tasks that may run beside it, its sentences and its counters | The name. **The rest is new** |
| A setting | Its key, label, help text, kind, limits, default, whether something must be picked, "only while another setting is …", and whether only the owner (and Manage) changes it. A bound on how many (say 20) and on every text | **New** |
| A quick action | Its key, words (24 characters), one of thirteen pictures by name, what it runs (the script's part, one message, a background task), the reasons it's off, whether it gives something away | **New** |
| A background task of the fleet's own | The same type as a job, with when it wants its turn: every so often, at a time, when the inventory is full, or only when asked. Its turn has an end and a longest time | **New** (D3: "a job, a background task and a quick action are scripts") |
| Who may pick it | "Only you" or everybody | `visibility` |
| Who changes it | Whoever made it while they're an Admin, and the Owner. Anybody else who may see it in the Workshop reads, tries and copies it | As today (`editable`, `deletable`) |
| A Member makes none (D10-5) | The server refuses a Member's new one and a change of an old one. What Members made stays with their bots and can still be picked by who made it; Admins and the Owner read and copy it, and delete it once no bot has it | **Changes.** Today a Member makes, changes and deletes private lists of steps, and Admins change them too |
| Two at once | The version that was read goes with the save; another one is refused, told apart from a name that's taken | `version`, 409 `mode_changed` |
| The last version | One version back, kept with the job, so "Go back to the last version" works after a restart | **New** |
| A draft | Kept so that nothing is lost when the app closes. On the PC is enough; it holds no secret. It never reaches a bot or another person | **New,** in the app alone |
| Which bots have it | For the Workshop's rows, the page and the window before a save: how many, and the names of those the person may view. For all others only that there are some | The refusal alone (409 `mode_in_use`, `mode_in_use_by_others`) |

### Before a save
- **What becomes of each bot's values:** the server works it out with the same code that applies it, and the app shows it: a setting that's gone (the value stays kept, so going back brings it back), a new one with its default, a value that doesn't fit the new limits and what it becomes, and a needed setting without a value, where the bot's job waits and says so. Asked as "what would this save do", it changes nothing.
- **A change is refused while a bot has the job that the person may not change,** as today, naming no bot. The app then offers a copy.
- **What's checked at a save** is the server's word, always: every declared part against its rules; the script compiled and not run; each `settings.`, message, chat line, sign, sentence and counter that the script names exists; the bound on how long a part can take. Each problem comes with the part or with the line and the column.
- **What gives something away is found by the server** (D3-15): a message with a player, an amount or a price out of the settings, and a payout run by a button, are always Manage's. The maker's own switch can only add to that.
- **An audit entry** names the job, what kind of part changed, and how many bots have it. Never the script's text.

### What the script gets
| New in the script API | What it does |
|---|---|
| `settings.<key>` | What the bot's person set, as a value of the setting's kind, read only. A player's name and an amount never come into the script as text it could send: they're filled into the declared message by the engine (D3) |
| `status.show(key, values)` | Shows one of the job's declared sentences. Each gap has a kind (number, money, item, a time counting down), and the app draws it |
| `count.add(key, more)` | Adds to one of the declared numbers of today, which the server keeps (D3, "Counters") |
| `fn on_press(key)` | Somebody pressed a quick action that runs the script's part |
| `fn on_pause()`, `fn on_resume()` | A background task takes over, and is done |
| `fn on_run()`, `task.done()`, `task.fail(why)` | A background task's turn, and its two ends |

All of it is a new API level: a job that uses it isn't offered to a bot on an older machine, with that reason. The editor's description of the API (`script_api.rs`, `just gen`) has them, so completion, explanations and "Look it up" come by themselves.

### "Try it"
| What | Needs |
|---|---|
| A try on one's own bot | A message to the agent with the unsaved job and its settings, for one bot the person owns. The bot's own job gets a pause as from a background task, and goes on when the try ends, at any end: stopped, a mistake, the app closed, the connection lost, a longest time (say 30 minutes). One try per bot and person |
| Nothing is kept of it | The unsaved job isn't stored as the bot's. After a kick or a restart of the agent the bot has its own job |
| What it may do | Exactly what it may once it's saved: the same limits, the same declared messages, the same rights. It really types, clicks and pays. The app says so before it starts |
| The log | Today's live log of a script (sent, read, clicked, waiting, refused, a mistake with its line), to the one who tries it |
| For others on the bot's page | That somebody tries a job there, and that its own goes on afterwards |
| An audit entry | Who tried a job on which bot, and when |

### Found out by the app and the server
- **What a job needs on Bedrock** (D8-9): the check at a save reports which windows the script opens, as far as its text tells: a sign, an anvil, another window that isn't a chest, or "can't be told". Never declared by hand.
- **A mistake in a running job** has an error ID (D3-12). For whoever may read the script, the ID leads to the job's version, the part and the line. If the job was changed since, the page says that the line is from the version before.

### In the app alone
- The preview: drawn by the same parts that draw the job for a friend, never by a copy of them.
- The key of a setting, made from its name. Once the script uses it, it stays.
- Steps turned into a script: the app writes it from the steps, and the server checks it like every other. There's no way back.
- "From one of our jobs" opens what ours declare and the script behind them. So our six jobs are written with the same API as everybody's, without a door of their own. Whatever a preset fills in (commands, titles, replies, D9) stays the preset's in the copy.

## What today's app had
[from-todays-app.md](from-todays-app.md) lists where each part of today's app is. Nearly all of it uses what the server has already. What's new:

| What the screen shows | Needs | Today |
|---|---|---|
| "Starts once its machine answers", and why a bot isn't placed | The reasons told apart, each in a form the app can word. A Member gets whom to ask and no machine's name | Most exist (`unplaced`, `LastDisconnect`, the bot's state). To check, one by one, against the list "Why it isn't online" in the prototype (`src/today/hitch.ts`) |
| One state "Stopped" for "Paused" and "Failed" | Nothing: Start does what "Resume" and "Reset" do today | App only |
| "It said lately:" at a server's kick messages | The last kick texts of the fleet's bots on that server, for Admins, cleaned and bounded like every text from a server | The last disconnect of each single bot |
| "Who may use whose bots" | Every right given in the fleet, by bot and by person, with who gave it, when, and whether it counts now. Admins see those of Members, the Owner all | The list per account, and for one person at a change of role (`HeldGrantResponse`) |
| A person's window: joined when and with whose invite, 2FA set up or not, what they did | Who invited them, kept with the person. The audit log's filter by person (D1) | The invite keeps who made it and who used it. The filter is new |
| An audit entry's window: before and after | What the entry's details hold. An address only for Admins, as today | The entry and its details |
| Six digits not set up yet | Whether a person has finished their setup, for Admins | To check |
| "Like Windows" | The theme Windows has, and its change | Exists |
| "Was that you?" and the few recovery codes | The two facts on the person's own account | Exists |
| The gap in a bot's timeline | When the live updates were away | App only |
