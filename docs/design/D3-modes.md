# D3: what a bot does (the modes rethink)

- **Status:** draft for review. Nothing here is decided except what [decisions.md](decisions.md) lists.
- **Date:** 2026-12-23
- **Builds on:** [D1](D1-structure.md) (the structure, option E) and [spike S6](S6-jobs-and-tasks.md) (a job, its tasks and quick actions on one bot).
- **Prototype:** the options below, clickable, inside D1's structure, on the design track's local branch (`prototypes/`).

## The problem
Today a bot has a **mode**: a list of steps, or a script. An admin writes it in the mode editor; a person picks it from a list on the bot's page. That is powerful, and it's the wrong thing to hand a friend.

- **A friend can't make a bot do anything new.** "Sell my sweet berries every five minutes" exists only if an admin wrote a script for it, with the server's menu title and button names typed into it.
- **A mode has no settings.** Two bots that sell different items need two scripts, or an admin who edits one.
- **One script does everything.** The example that farms and sells arbitrates by hand: it lets go of the mouse before it opens the sell menu and farms again when the menu closes. Adding "pay out every half hour" means rewriting it.
- **A running mode says little.** The bot's page shows whether its script runs and its log. It doesn't say "sold 18,432 today" or "paused: the server didn't answer".
- **There is nothing for "do this once, now":** sell now, check the balance.

**The tension** (the brief's words): the system underneath must stay powerful, and a normal user must never feel it. A design where everything combines with everything can't be polished; a design with no structure can't grow.

## What S6 showed
The spike ran the real script engine against a simulated bot and server, with an arbiter between them ([S6](S6-jobs-and-tasks.md)).

- **A job, its background tasks and quick actions can each be a script of its own,** and the runtime gives the bot to one at a time. In two simulated hours of farming, selling, paying out and eating, nothing overlapped and the farm lost 1.6 % of its time, as much as the hand-written script.
- **A job's author needs to know nothing about it.** Without any new hook, the runtime puts back what the job held after a pause. Today's farm script works as a job unchanged.
- **The awkward cases have rules:** a task waits for a safe point; a hanging one is ended with a reason a person can read; a kick or a death cuts a turn and it runs again; a second click on a quick action waits, a third is refused; a person playing parks everything.
- **What it costs:** a new API level, three hooks, two calls, an arbiter of 600 to 800 lines in the runtime, and two events to the app.

So the engine can carry any of the options below. They differ in what a person sees.

## Who does what

| Who | What they want |
|---|---|
| **A new friend** | "Make my bot do what yours does." They don't know what a mode, a job or a preset is |
| **A normal user** | Say what a bot does without typing a command or a menu title; see that it works and what it earned; change it without losing what they set; do something once, now |
| **An admin** | Decide what the fleet's bots may do on a server; fix it once when the server changes a menu |
| **A script author** | Write something new and hand it to friends as a thing with a name and a few settings, never as code |

## What every option shares
- **Underneath, everything is a script.** A normal user never sees one, its log or its errors' line numbers. What stopped is said in plain words; the script's own log is for whoever may edit it.
- **The preset supplies the server's parts** (the sell command, menu titles, button names), so nobody types them. On a server without a preset, what needs those parts isn't offered, and says why.
- **One owner of the bot at a time** (S6), and the screen says who: "Paying out… farming is paused".
- **Settings belong to the bot and are never lost by switching.** Each bot remembers what was set for everything it ever did. A second bot can take a first one's whole setup: "Set up like BerryBot".
- **Guided where it matters:** "Stand the bot on its spot, then press Use current position"; items are picked in an item window, not typed.
- **What runs shows:** one status line in plain words, two or three counters for today, and the last problem with what to do about it.
- **Scripts and the step editor stay,** in the Workshop, for those who may write them. What they make appears to everyone else as a thing with a name.

## The options

### Option A: jobs, background tasks and quick actions (the brief's candidate)
Three kinds of things, each designed by hand.

- **A job:** one per bot, picked from a small catalogue with a picture and a line each: AFK, Sell, Auction, Click-farm, Mine, Place. Each job has its own setup in a few guided steps and its own running view.
- **Background tasks:** switches under the job: Pay out, Eat, Stars to spawners. Each has one or two settings.
- **Quick actions:** buttons: Sell now, Pay out now, Check balance, Sell the held item at auction.

*"Make this bot sell sweet berries":* Change job → Sell → step 1 "Stand the bot on its spot" → step 2 "Pick the items" → sweet berries → step 3 "How often" → Start.

**Good:**
- Each job can be polished as its own little product, with its own pictures and words.
- The fewest combinations: one job, a handful of switches.
- Easy to explain what a bot is doing: it has one job.

**Bad:**
- **Three kinds of things to learn,** and the line between them is ours, not the user's: Sell is a job, Sell now is an action, Pay out is a task. "Is selling a job or a task?" has no obvious answer: in a berry farm the bot farms all the time and sells now and then.
- **Real setups are two jobs at once.** A bot that farms by right-clicking and sells what it gets needs Click-farm and Sell. So Sell grows a "while waiting, hold right-click" setting, and the jobs turn into small combinations after all.
- Every new job is a design and a build of ours. A friend's unusual farm waits for it.

### Option B: templates with settings
One kind of thing. A template is a script that declares its settings, and the app draws the form.

- **A template** has a name, a line of description, and a list of settings with types: items, a position, a duration, a player's name, an amount, a switch. Presets bring templates for their server; script authors add their own in the Workshop.
- **A bot runs one template** with its settings filled in. The running view is the same for all: the status line and the counters the template declares.
- Background tasks and quick actions are templates of their own kinds, with the same forms.

*"Make this bot sell sweet berries":* Choose template → "Sell items (HugoSMP)" → a form: Items, Every … minutes, While waiting (nothing / hold right-click), Pay out to … → Save.

**Good:**
- It grows without us: a script author publishes a template, and friends get a form.
- One screen to polish, and it's the same everywhere.
- Custom scripts need this anyway, in every option: a script handed to friends needs a name and settings.

**Bad:**
- **A form is not a guide.** Ten fields with labels a script's author chose. "Stand the bot on its spot" becomes a field called Position.
- The quality of what a friend sees depends on whoever wrote the template.
- Nothing can be made special: a mining job and a selling job look alike.
- It still has the three kinds (template, task, action), only less visibly.

### Option C: the routine (one list of what the bot does)
One kind of thing, shown as a sentence. A bot has a short list, "What this bot does", and each line reads like a sentence with blanks.

- **The first line is what it does all the time:** "Stand still", "Hold right-click on what's in front", "Mine what's in front", "Place blocks".
- **Every other line is something it also does,** with *what* and *when*:
  - "Sell **sweet berries** every **5 minutes**"
  - "Pay out to **AfkMain** every **2 days**" (or "when it has more than **10M**")
  - "Eat when hungry"
  - "Turn stars into spawners when it has **64**"
- **Every line has "Do it now".** So there are no separate quick actions: Sell now is the Sell line's button. A line can also be set to "only when I press it".
- **Add** opens the catalogue of lines the bot's server offers (from the preset, and from the Workshop). The blanks are filled in place: the item window opens from the word "items", the position from "its spot".
- **While it runs,** each line shows its own state: "next in 4:12", "sold 18,432 today", "waiting: the bot is selling", or its last problem.

*"Make this bot sell sweet berries":* Add → "Sell … every …" → click the blank → sweet berries → done. The line appears and counts down.

**Good:**
- **One thing to learn,** and it matches how people say it: "it farms, and every five minutes it sells".
- It is what the engine does (S6): one thing all the time, others taking turns. Nothing has to be bent to fit.
- Quick actions cost nothing and can't be out of step with the tasks: they are the same line.
- Each line shows its own counter and its own problem, so "what's wrong" points at the line.
- A new line is small to design: a sentence, its blanks, its counter.

**Bad:**
- **The most combinations.** Five lines on one bot can starve the first one (S6: "nothing protects the job from its tasks"). It needs limits: a smallest interval, and at most a handful of lines.
- **No line gets a screen of its own.** A job that deserves one (an auction lister with its price list) has to fit a sentence and a sheet behind it.
- The first line is special (exactly one, always there), and that has to be obvious without a word for it.
- A sentence with blanks has to work in every language the app may get later.

## Side by side

| | A: jobs, tasks, actions | B: templates | C: the routine |
|---|---|---|---|
| Kinds of things a user learns | 3 | 1, plus 2 quieter ones | 1 |
| Setting up | guided steps per job | a form | blanks in a sentence |
| "Sell sweet berries" from the bot's page, counted in the prototype | 6 clicks | 6 | 5 |
| The same and "pay out every two days" | 10 clicks | 9 | 14 |
| Farming and selling together | a setting inside Sell | a setting inside the template | two lines |
| Quick actions | their own buttons | their own templates | each line's "Do it now" |
| What a running bot shows | the job's own view | the same view for all | each line's own state |
| A script author's work reaches friends as | a "custom job" with a generic screen | a template | a line |
| Things we design by hand | 6 jobs, 3 tasks, 4 actions | 1 form, a few field types | about 10 lines, 1 list |
| Risk | the taxonomy confuses | bland, uneven quality | too many lines on one bot |

## What building the prototypes showed
Found while the three were built (2026-12-23), before any review. All three carry the task "make this bot sell sweet berries, and pay out every two days" to its end, from the same start.

**Option A**
- The payout stands on another card than the job, so the task is done in two places.
- "Sell now" on a bot whose job isn't Sell has to ask for the items first.
- Its page is the longest: at 800×600 the quick actions are below the fold.
- A job from the Workshop falls back to one plain step; every job of ours needs its own picture and steps.

**Option B**
- A declared form can't hide a field that doesn't apply: "Pay out above" and "Pay out every" always stand together, with hints like "Only with 'By time'".
- A form accepted "By time" without a receiver and never paid. A template needs a way to say that one field is needed because of another.
- "Farm and sell" with its own payout overlaps with the background template "Pay out"; the quick-action templates repeat settings the main one has.
- The authors' terse labels ("Pos") reach the friend, and template names don't fit the column.

**Option C**
- **For one thing it's the shortest, for two the longest:** 5 clicks to sell, 14 to sell and pay out by time. Four of the 14 are "Done".
- **Quick actions aren't free for everything:** "Check balance" and "sell the held item" have no line to hang on.
- **The first line hides the farm.** It stays "Stand still", and nothing says the bot could harvest too. In the same two days A and C paid out about 46M and B 121M, because B's "Farm and sell" also holds right-click.
- A bot has no short name for what it does ("Farms +3" was made up for the column).
- At 800×600 the sentences wrap, and three lines fill the window.

**In every option**
- **A and C apply every change at once; only B waits for "Start".** The first build sent a bot's money three seconds after the receiver was picked, before "when" was chosen. Whatever is chosen needs a rule: nothing that gives something away runs before it's complete, and a changed payout waits before its first turn.
- A payout has to say what caused it ("2 days were over", "it had more than 10M", "the button was pressed"), or one is taken for the other.
- A preset switched off under things that already run needs a rule. The prototype's: what runs goes on and can be paused or removed, but not changed.

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-23.

**A friend who can't code** (from 149 screenshots with the clicks that led to each, not from clicking; in the order C, A, B; with the user's task):
- **Ranking: C, A, B.** C against A "about 60 to 40"; B clearly last.
  - **C:** "it reads like a sentence I'd say to you", and everything about one thing is on one line: what, when, how much so far, "Do it now", on and off. Worst: filling the blanks takes the most clicks, each with a small window and its own "Done".
  - **A:** the best first five minutes ("Change job" with little pictures and three steps). Worst: one job only, so farming hides inside "Sell", and "Sell now" is far from it.
  - **B:** the quickest form. But they gave up on "sell now", would have asked how to pause the payout, and afterwards the card doesn't say what it sells or to whom it pays. It felt the most technical ("Template", "Pos", notes about fields that don't count).
- **With five things on one bot:** the same order, C further ahead.
- **What they'd change in C:** ask for all the blanks of a new line in one window with one "Done"; "Above an amount", not "By balance"; say in large words that the top is what it does all the time and the lines are what it does in between; say more when something fails ("It couldn't pay out. Your money is still there. It tries again in 5 minutes."), with the warning on the bot's head and on the overview.
- **In all three:** a failed payout isn't flagged on the bot; "Sign in again" was the loudest thing on the test bot's page; the fake bot that stands still sold thousands, so farming seemed pointless.

**Architecture and security:**
- **Ranking: C if a line is saved as a whole, then A, then B.** "One line is one script, one set of values, one right, one state and one audit entry." With every blank live, as drawn, C would be behind A.
- **A mix beats all three:** C's list and one state and one "Do it now" per line; from A, adding or changing a line in a short guided sheet that ends with one button; from B, the declaration underneath as the only form settings have, ours included. First build: only our own lines.
- **An option nobody drew:** ready-made whole setups ("Berry farm: farms, sells, pays out") that fill the list in one step, for the friend who has no second bot to copy.
- **Three things that block a build plan,** whatever the option:
  1. **"Every two days" has nowhere to live.** A schedule lives in the running script's memory and is gone at every stop, mode change and agent restart; a script's longest timer is a day. It needs a stored "last done, next due" per task, which touches D1-8 (nothing in the first build depends on a stored history).
  2. **"Applies at once" restarts everything.** A changed mode ends the run today. Each filled blank would restart the farm and every task, and write an audit entry.
  3. **Who may give something away isn't covered by today's rule.** On a person's own bot nothing is new (they hold Manage and can type `/pay`). On a bot shared with Control, a receiver or a price is now a value somebody sets, and today's check never looks at a value. Items leave a bot too ("Drop", an auction at a price of 1), without any command the allowlist could see.
- **More that the design has to answer:**
  - "Set up like" could write one person's receiver into another person's bot; it must be one server action with a right on each side.
  - A receiver somebody types amends the user's guard 4 (ADR-0037: a name is always fixed in the declared message), and needs a strict type for a player's name.
  - "A normal user never sees its log" takes away the log of a person's own bot (guard 5, ADR-0037), and nothing shows what a line from the Workshop types or reads before it's switched on.
  - In A, "Pay out now" saved its receiver into the repeating payout. In B one bot can have two payouts.
  - "One lease first" contradicts D1-4: a balance that refreshes by itself, and jobs that mine, are S6's own conditions for two leases. If the balance can be read from the server's HUD (spike S5), no command is needed for it.
  - "So it can find its way back" promises what a script can't do: it can check that the bot is on its spot and stop with a reason.
  - A cut turn runs again without a limit; a refused send keeps the bot until the task's limit; six lines a minute can use the whole minute (a share of time for the main job is better than a count of lines); a preset's update could change what running bots do with no audit entry; a bot's setup of several scripts breaks today's size bound per bot.
  - Today's step modes: nothing of them is lost only if every existing mode stays, offered as a first line without settings.
- **Checked and found right:** S6's core (no two scripts have the bot at once, in nine cases and four variants); the click counts; nothing in the prototypes pays before a receiver and a time are chosen, apart from A's case above; on their own bot no option lets a Member cause what they can't cause today.

## What each needs beyond S6
For all three:
- **Settings a script can read:** typed values a person filled in (items, a position, a duration, a name, an amount). A mode has none today.
- **What a script reports:** a status from a fixed list of plain sentences, and counters.
- **The item window:** the game's items by ID with a readable name, and a picture (the live view's textures, or a drawn fallback).
- **"Use current position":** the bot's position, from the build track's live facts.
- **Per bot, the settings of everything it ever ran,** and "set up like another bot".
- **Who may run what:** an action that gives money away is a different right than one that doesn't (the open question from D1).

Only B and C: a declaration of a template's or a line's settings, so the app can draw them. Only C: limits that keep the first line alive (a smallest interval, a largest number of lines).

## Recommendation
**Option C, the routine,** with two things taken from the others:
- from **B**, the declaration of settings, because scripts from the Workshop need it anyway to become lines;
- from **A**, a sheet of its own behind a line that needs more than a sentence (an auction's price list).

Why:
1. It asks a friend to learn one thing, and that thing reads like what they'd say.
2. It is the engine's own shape, so the screen never has to explain a difference the user can't see (job or task?).
3. Quick actions, counters and problems each get a place for free: on their line.
4. It answers the task "make this bot sell sweet berries" in the fewest steps.

What speaks against it: the combinations. The limits have to be chosen with care, and the list has to stay short enough to polish. And it's the option furthest from the brief's candidate, so it's the one the friends' test has to prove.

**This was written before the prototypes existed,** and building them already weakened it: reason 4 holds only for selling alone, and reason 3 only for what has a line (see "What building the prototypes showed"). It stands here as it was, for the reviews to judge. D1's first recommendation didn't survive its reviews.

## Open questions for the user
Asked one at a time, after the reviews.
1. Which option, or which mix.
2. Which things make the first set (jobs, tasks and actions, or lines).
3. Do today's step modes stay as a simple editor in the Workshop, or is "stand still and move a little" enough for normal users, with steps only for script authors?
4. What a running bot shows: which counters, and how a problem is worded.
5. Who may use something that gives money away: Control or Manage.
6. May one bot copy another's whole setup, also another person's shared bot?
7. One lease or two (S6): may a balance check run while the bot keeps farming?
8. What a Member with their own step modes keeps (they may write private ones today).

## How this will be tested
Written once an option is approved. The task is the user's (T-3): **"make this bot sell sweet berries, and pay out every two days".** The user plays all three options with it before any question is asked.
