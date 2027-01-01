# D9: server presets

- **Status:** decided on 2026-12-24 and 25: presets are values in three steps (shipped; an admin's corrections to what bots read; people's own presets), made by pointing (see "What was decided"). The options, the reviews and the first recommendation stay below as the record of how it got there.
- **Date:** 2026-12-25
- **Builds on:** [D1](D1-structure.md) (D1-4, D1-6: a bot reads its preset's values by itself; a Member sees the presets and their own bots' servers. D1-3, each person's own switch, was the draft's starting point and is replaced), [D3](D3-modes.md) (a job declares what the app shows; what gives something away needs Manage) and ADR-0060, T6 (a preset may name a public server, and nothing of a person).
- **Prototype:** first the three options below, then the decided version as one thing, clickable, inside the decided structure and look, on the design track's local branch (`prototypes/`). Since 2027-01-01 all topics are one app there, with what was chosen alone.

## The problem
A job like Sell is the same idea on every server and different in every detail: the command that opens the menu, the menu's title, the button's name, the line the server prints afterwards, where the balance stands on the screen. Today those details are typed into a script by an admin. A friend must never type one.

A **preset** carries a public server's details, so that on that server everything just works. The user has decided that presets for public servers ship in the public repository, HugoSMP's first, and that everyone can use them.

What isn't decided:
- **What a preset is made of:** values only, or code as well.
- **Who can change one,** and how fast, when the server renames a menu on a Saturday evening.
- **What happens on a server without a preset,** which is most servers.
- **What a person sees of it:** what it brings, that it's theirs to switch, what it reads on their account, and the server's own rules on automation.
- **What happens to running bots** when a preset changes.
- **Where a person's switch is kept.**

## What a preset holds
From the brief, the decisions so far and the build track's spikes:

| Part | For | An example, with made-up texts |
|---|---|---|
| The server's public name and address, and the game version it runs | Matching a bot to its preset; the version check | "Example Survival", `play.example.com`, 26.4.1 |
| The values it reads from the screen (spike S5) | Balance, stars and the like on a bot's page | the sidebar line labelled "Money", read as an amount with a decimal comma and a suffix |
| The server's parts of each job, task and quick action | Sell, Pay out, Auction, Check balance | the command `/sell`; a menu titled "Sell Items"; a button named "Sell"; the reply "You sold {count} for {amount}" |
| Chat classes (D5) | Which lines are a sale, a payment, the server talking | a line starting "[Shop]" is a sale |
| Texts that mean "someone else logged in" | Pausing a bot instead of reconnecting into a person's login | the kick message of the server's proxy |
| A note on the server's rules | The person's own decision | "Check this server's rules on bots before you use this." |

**Never in a preset** (ADR-0060): an account's name, a receiver, coordinates, anything of a person.

## Who does what

| Who | What they do with a preset |
|---|---|
| **A new friend** | Answers "Where do your bots play?" once, and from then on sees that server's jobs, values and actions |
| **A normal user** | Switches a preset on or off for themselves; wants to know what it does on their account before they do; wants a plain reason when a job stops because the server changed |
| **An admin** | Keeps the fleet's bots working on the fleet's servers: knows which preset version is in use, sees when one doesn't fit any more, and can do something about it |
| **A script author** | Makes a job work on a server that has no preset, or does something no preset's job does |
| **Someone who plays elsewhere** | Wants a preset for their server, and would write one if it's a form and not a program |

## What every option shares
- **Presets are in the repository,** one folder a server, reviewed like any change, under ADR-0060's rules. A test holds that none names a person, a receiver or a coordinate.
- **What runs comes from the fleet's server, never from the app.** The app ships the words and pictures; the commands, titles and patterns reach a bot from the server it belongs to. The server never takes them from an app.
- **A bot is matched to a preset by the address it plays on.** Nobody picks a preset for a bot.
- **A bot reads its preset's values whoever has the preset on** (D1-4); the switch decides only what a person sees (D1-3). The switch never changes what a person may do to a bot.
- **A preset can't lower a right:** whether something gives money or items away is decided from what the job does (D3-15), not from what a preset says about it.
- **A preset has a version.** Each bot's setup records the one it runs with; a change of it is an audit entry.
- **When the server doesn't match the preset** (a renamed menu, a missing button), the job stops with a plain sentence ("The sell menu isn't the one this preset knows.") and never clicks something else instead.
- **Every preset shows the note on the server's rules** where it's switched on, and what it will do on the person's account in plain words: which commands it types, which lines it reads.

## The options
They differ in what a preset is made of and in who holds the truth about a server.

### Option A: values only, from the repository
A preset is a file of values. Every job is ours, written once for all servers, and takes its server's details from the file.

- **Changing one** is a change to the repository and comes to a fleet with afkfleet's next release.
- **A server without a preset** gets the jobs that need no details (AFK, Click-farm, Mine, Place). Sell, Pay out and the rest aren't offered there, with one line of why.
- **A server that works differently** than our Sell job expects (no menu at all, or two confirmations) can't be described, until the job learns that way.
- **An admin** sees which preset version the fleet runs and can't change a value.

**Good:**
- The safest: a preset holds no code, and nothing in a fleet differs from what was reviewed.
- One truth: everyone on a server has the same details, and a fix reaches everyone.
- The least to build.

**Bad:**
- **A renamed menu stops every selling bot until a release.** The admin can only wait.
- Most servers have no preset, and nothing an admin does changes that short of a pull request.
- Every server must fit our jobs' ways of working.

### Option B: a bundle with its own jobs
A preset brings its values and its own scripts: HugoSMP's Sell is written for HugoSMP.

- **Changing one** is a change to the repository, as in A.
- **A server that works differently** is no problem: its preset's job does what that server needs.
- **A server without a preset** gets our generic jobs, as in A, and what an admin writes in the Workshop.
- **A person** sees a preset's jobs like any others (each declares its settings, D3-4).

**Good:**
- Any server can be served well, however odd its menus.
- A preset's author needs nobody else: one folder does it all.

**Bad:**
- **A preset is a program.** Reviewing one means reading code that will run on other people's accounts; a preset from a stranger is a risk a values file isn't.
- Each server's Sell is its own code, so a fix or an improvement of ours reaches none of them.
- The same job behaves a little differently on each server, and the app can't promise what "Sell" does.
- A renamed menu still waits for a release.

### Option C: the fleet's own copy, started from the preset
A preset in the repository is the starting point. A fleet takes it in as **that server's details in the fleet's own settings,** where an admin can change a value, and where a server without a preset can be given its details by hand.

- **Our jobs are ours,** as in A: values in, no code.
- **Changing one:** an admin changes a value in the app, and the fleet's bots have it at once. The screen marks what differs from the preset ("Yours: Sell Items 2. The preset says: Sell Items."), with one step back to the preset's.
- **A preset's update** arrives with a release and is offered, value by value where the fleet changed something, never applied over an admin's change without asking.
- **A server without a preset** has the same form, empty: an admin fills in the command, the menu's title and the button's name, tries it on a bot ("Open the sell menu now": the app shows what the bot sees and whether it fits), and the fleet's friends get Sell there. What they filled in can be saved as a file, ready to propose as a preset.
- **A server that works differently** needs the job to know that way, as in A; an admin's own script in the Workshop covers the rest.

**Good:**
- **The admin can act:** a renamed menu is fixed in a minute, for the whole fleet, without waiting for anyone.
- "Another server" isn't a dead end: any fleet can make its own server work, with a form.
- It's where the fleet's server settings already live: the texts that mean "someone else logged in" and the chat formats are per server and an admin's today.
- New presets come from people who needed one: the form's output is the file.

**Bad:**
- **Two truths.** A fleet's copy can drift from the preset; a bad value an admin typed breaks every bot there, and the public fix doesn't reach a fleet that changed that value.
- An update has to be merged by a person, value by value.
- An admin's value is a command the fleet's bots will type. It must be held to the same rules as a preset's (no receiver, a command's name on the allowlist's terms), and every change is an audit entry.
- The most to build: the form, the trying, the differences, the updates.

## Side by side

| | A: values, from the repository | B: a bundle with jobs | C: the fleet's copy |
|---|---|---|---|
| A preset holds | values | values and code | values |
| The truth about a server is | the repository | the repository | the fleet's settings, started from the repository |
| A renamed menu | waits for a release | waits for a release | an admin fixes it at once |
| A server without a preset | generic jobs only | generic jobs, and Workshop scripts | an admin fills a form |
| A server that works differently | not until our job learns it | its own job | not until our job learns it, or a Workshop script |
| Reviewing a preset | reading values | reading code | reading values |
| A fix of ours reaches | everyone | nobody's own jobs | everyone who didn't change that value |
| What can go wrong | everyone waits | a preset's code misbehaves | a fleet's own value is wrong |
| To build | least | middle | most |

## What building the prototypes showed
Found while the three were built (2026-12-24), before any review.

**What an admin has to do,** counted in the prototype from the Servers screen:

| | Selling again after the server renamed its menu | Sell on a server without a preset |
|---|---|---|
| **A** | Wait for a new afkfleet, install it, then 1 click (restart the bots) | Not possible until a preset ships |
| **B** | The same, or write a job | Not possible but by writing a job |
| **C** | 4 clicks: Fix it, Use that, Save, confirm for the bots | 17 steps: 11 for the form (4 of them typing), 6 to give a bot its job |

**Against option C as first written:**
- **"Try it" can't check everything Sell needs.** Opening the menu shows the command, the title, the button and the sidebar. The server's answer to a sale, a payment or an auction can't be seen without really selling or paying. So "tried and fits" never covers all of Sell.
- **A wrong answer pattern is found only after a real sale:** the items are sold, the job stops, and each new try sells again. Ways out: take the answer from the bot's first real sale, or let an admin sell one item on purpose.
- **C has two clocks:** what an admin saves reaches running bots at once; a preset's new version, as drafted, at their next start. Side by side they need explaining, and should be decided together.
- **C's save acts on other people's bots.** An admin's change decides what a friend's bot types, and starts its stopped job again. The confirmation names the bots; nobody asks their owners. That's how the server's settings work today, but here it's a command.

**In every option:**
- **After a new version, a bot that stopped over the rename stays stopped** until somebody restarts it, if a version is taken "at the next start". A bot that has stopped should take the new version by itself.
- **"A Member sees no value of a server" and "what it types, by name" pull against each other.** As built: the list shows no value; a preset's own screen shows the commands' names and nothing else; a Member never sees a title, a button or a server's line.
- **An update in C is quieter than feared:** a value the fleet never changed comes by itself; only changed ones ask; a value the fleet had already fixed to what the new version says asks nothing.

**Option B can't show its reason here:** its advantage is a server that works differently, and the one preset's Sell does what ours does. It looks almost like A. "Write a job in the Workshop" is a dead end for most admins.

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-24, from 191 screenshots without the game's textures.

**A person who can't code, once as a friend and once as the fleet's admin** (in the order C, A, B):
- **Ranking: C, A, B, as both.** In C the admin repairs a renamed menu in four clicks ("BerryBot sees 'Sell Items 2'. Use that."), and the friends' bots sell again the same evening without the friends pressing anything: "like repairing, not programming". A is honest and a dead end: the friend is told "Tell an admin", and the admin can only wait, with no date. B is A's wait plus a way out into a page of code. "If the server never changed anything, I'd be just as happy with A."
- **"Off" isn't off.** With the preset off a bot still sells, and switching it off only hides selling and payouts: "if I switch it off because I'm scared, my bot goes on selling and paying, and now I can't see it."
- **The friend isn't told who changed what** on their account after an admin's fix.
- **The warning doesn't say what happened:** "isn't the one this preset knows" was read twice; they never learned the menu simply has a new name.
- **A value that can't be tried doesn't say what a mistake costs** (one sale, then the job stops; nothing is lost).
- **An update in C asks the admin to choose between texts they can't judge,** and applies the choice at once where everything else asks twice.
- **The curly brackets** of a reply's pattern were the one thing in C that felt like programming; pasting the server's sentence and letting the app make the blanks would do.
- **Filling in a server by hand** makes a "preset" that is "on for you", though nothing was switched on.

**Architecture and security:**
- **Ranking as drafted: A, C, B.** C as drafted lets an Admin decide what the Owner's and other Admins' bots type, which today's rights refuse (an Admin holds Manage on Members' bots, not on those). **With its findings answered, C's idea is right, built in this order:**
  1. **A, built for overrides:** values from the build, one revision for all of a server's values, a job that holds when the server doesn't fit and goes on by itself, and a fleet's "don't use this preset here".
  2. **An admin's corrections to what a bot *reads*:** a menu's title, a button's name, a sidebar's label, a reply, the login texts, for every bot at once. That covers the renamed menu, the main case against A, and changes no command.
  3. **The form for a server without a preset, commands included.** A new command harms nobody by itself: a job there starts only when someone sets it on a bot and sees what it types. *Changing* a command reaches only the bots the editor holds Manage on; the others' holders are asked.
  **B not at all:** its one advantage is what the Workshop is for; its author writes the declaration that says whether a job gives something away; and a stranger's code can't be tested by a reviewer against that server.
- **What a value is, as a type, is missing.** A command is a name in a closed set of slots (sell, balance, pay, …), with words only in a repository preset; a job's command is judged by what its slot does, never by putting it on the chat's allowlist (a listed command passes with any arguments). A reply is today's declared pattern, read only as a reply, never at any time.
- **Reply patterns:** a capture can't be free text, so "You sold {count} {item} for {amount}" can't be written; and a payout needs two patterns nobody listed (the balance's answer and the server's word that it paid).
- **A payment whose answer isn't understood must never be tried again by itself:** it's an end of its own, and the next turn asks for the balance first. A sale proves itself by the items leaving the inventory; the answer only fills the counters.
- **One revision, taken at a turn's start:** otherwise a job compares an old menu with a new title. That makes one clock for an admin's save and a preset's new version. "Doesn't fit" is a held state, like "not on its spot", not a stop; nobody has to restart anything.
- **The merge is exact only if the fleet stores what differs,** never a copy, with the preset's value it differed from. Lists (the login texts) merge an entry at a time.
- **A preset meets today's settings** (login texts, chat formats, which any Admin edits) without the draft saying how; chat formats are missing from what a preset holds, and they are what keeps a player's line from being read as the server's.
- **The switch looks like consent and isn't:** the note on the rules and "what it does on your account" belong where a job is set on a bot, not at a switch that changes only the screen.
- **Rights the draft passes over:** someone with View learns which server a bot plays on from the preset's line (S54 keeps that from them); in C a Member is shown servers the fleet set up for others (S75); the confirmation "for 2 bots" can't count bots the admin may not see; "Try it" types an unsaved command (Manage on that bot, a limit, an audit entry) and shows the whole sidebar (spike S5's rule is that a line nobody asked about never leaves the agent).
- **The sidebar's values:** a label must match a whole line's start exactly once; a value that can't be read is shown short, plain and marked as the server's words; a payout "from an amount" may be *triggered* by the shown value and takes its amount from the command's answer.
- **"A test holds that none names a person" promises too much:** a test can hold a closed form, no digits outside a pattern's blanks, a public domain as address. It can't know that a word is a name; a reviewer's checklist carries that. Proposing a preset says in public that one runs bots there.
- **The audit log** holds counts, never a text, for a server's settings today; "who made my bot type that" needs the old and new value, for these values alone.
- **Checked and found right:** values reach a bot from the fleet's server, never from an app; a bot reads its values whoever has the switch on, and the switch changes no right; stopping instead of clicking something else; a command's name isn't something S75 kept from Members.

## Recommendation
**Option C, with A's file as what it starts from,** and the Workshop for what no values can describe.

Why:
1. Servers change without warning, and the person who notices is the fleet's admin. C is the only option where that person can do something.
2. Most servers will never have a preset in the repository. C gives every fleet a way to make its own server work without writing code.
3. It keeps presets free of code, which keeps them reviewable and keeps "Sell" meaning one thing.
4. The fleet's server settings exist already and are an admin's; a server's details belong beside them.

What speaks against it: the two truths, and the size. If the first build must be small, A is C without the form: start with A's file and the fleet's copy as read-only, and add the editing after. The reviews should say whether that cut is clean.

**After the reviews:** both rank C first as an idea; the architecture review ranks it behind A as drafted, and gives the order that makes it sound: A built for overrides, then an admin's corrections to what a bot reads, then the form with commands. B is out for both. The recommendation is that order.

**This was written before anyone had tried it.** Of the three earlier first recommendations, two didn't survive their reviews or the user's own hands.

## What was decided
On 2026-12-24 and 25. The user took the order both reviews proposed and added people's own presets to it, with nine rules of their own. Each entry is in [decisions.md](decisions.md) with its reason and what it binds.

| | Decision |
|---|---|
| D9-1 | **Presets are values, in three steps:** the shipped presets; an admin's corrections to what bots read in them (titles, button names, labels, replies), never a command; people's own presets and copies, where everything can be changed. Nine rules, among them: a preset applies only where someone with Manage picked it; a shared preset's change waits until each bot's holder accepts it; a copy doesn't update by itself; no code and nothing of a person; every correction is in the audit log with "Back to the shipped value"; a payout whose reply isn't recognised is never sent again by itself; a held job says why in plain words and who can fix it. One form of file for all three |
| D9-2 | A shipped preset applies by itself to every bot on its server; a person's own, a copy or a shared one is picked, by someone with Manage on the bot |
| D9-3 | **No switch at all.** A preset shows for everyone who may see the bot. This replaces D1-3. What a job types on an account, and the note on the server's rules, stand where a job is set on a bot |
| D9-4 | Someone with View sees a bot's preset: its name, its values, its lines in the timeline. This lifts S54 for a bot on a preset's server |
| D9-5 | **A preset is made by pointing:** choose a bot you manage; a field opens the bot's sidebar, drawn as in the game, and a click on a line fills it in; a typed command and "Open menu" show the menu as the game's grid, and a click on a button fills in the title and its name. Every field can be typed by hand. Nothing is stored, it's limited and audited, and the bot never clicks |
| D9-6 | "Open menu" types any bare command name and says so first, with what that can mean |
| D9-7 | "It arrived" also suggests the server's reply to whoever can add it, with one click. Only a line the server wrote counts, never a player's chat |
| D9-8 | A renamed command: an admin suggests the new one; a bot uses it once someone with Manage on it accepts, with one click for all their bots |
| D9-9 | Of a private preset, View and Control see the name alone; what it holds needs Manage on the bot. This narrows D9-4. One exception: D9-14 |
| D9-10 | A person can delete their own preset: the bots that use it are shown first and go back to the shipped preset, or their job holds; other people's bots keep the version they accepted |
| D9-11 | "Keep the old one" may stay for good, with a small hint that there's a newer one |
| D9-12 | How a number is read, and the texts for someone else's login, change only with a release |
| D9-13 | No fleet-wide "off" for a preset in the first build |
| D9-14 | Where a job is set, Control sees the names of the commands a private preset types, and nothing else of it |

So the outcome is option A's file, option C's repair for what a bot reads, and something none of the three options had: a preset of one's own, which touches only the bots its maker manages. Option B isn't built.

**What the build track has to deliver for it** is in [needs.md](needs.md), under D9. Five of the decisions change earlier ones: D9-3 replaces D1-3; D9-4 lifts S54 (ADR-0019) for a bot on a preset's server, and D9-9 narrows that again; D9-5 amends spike S5's rule that a sidebar line nobody asked about never leaves the agent; rule 7 puts a corrected value's old and new text into the audit log; rule 8 makes "sent, and the answer wasn't understood" an end of its own for a payout.

## What building the decided version showed
Found while it was built (2026-12-24 and 25), and what became of each.

- **"It only looks" isn't the whole truth of "Open menu":** the bot types a command. Decided: D9-6.
- **A payout's unknown reply came back at every payout.** Decided: D9-7.
- **Nobody could put a renamed command right for everyone.** Decided: D9-8.
- **"Only you see it" wasn't true.** Decided: D9-9.
- **D9-9 met D9-3:** someone with Control could set a job on a bot with a private preset and wasn't told what it would type. Decided: D9-14.
- **"Add it" replaced the answer the preset knew,** a suggestion couldn't be turned down, and a suggested command couldn't be taken back. Each is put right as an addition of the design track's (D9-7, D9-8).
- **No way to delete, and "Keep the old one" without an end.** Decided: D9-10, D9-11.
- **Pointing can't tell a wrong line from the right one.** Someone can pick the line with their stars as their balance. The one safeguard is that the app shows at once what it reads from the picked line ("Money: 120,50M").
- **"Nothing stored" and "audited" meet in one place:** a look leaves a line saying who looked, through which bot, and with which command. What was seen isn't in it.
- **The menu in the sheet is a picture of one moment:** the bot closes the menu at once, so its job pauses only briefly however long the person looks.
- **Checked by the design track on 2026-12-25:** "Copy what to tell them", which one automatic check had listed as dead, was pressed by mouse and by the Enter key, in both places it stands and in both files, and the clipboard then held exactly the text the app shows.

## Carried on
- **As built, not asked:**
  - An admin's correction reaches every bot at its next turn, without a restart; a job that held over it goes on by itself.
  - A fresh copy starts from the shipped preset with the admin's corrections, and a later correction is offered to a copy like a change of its original (rule 5 speaks only of "the original changes").
  - A payout nobody knows about stays a question until a person answers it, even after the preset has learned the reply: only a person can know whether that one arrived.
  - At most 6 menus and 40 looks at a sidebar in 10 minutes for one person. The rules say "limited" without a number; these are placeholders for the build.
  - With View alone, what acts on a bot is hidden, not greyed out, as D3 does with what a job can't use.
- **Found while building, not asked:** the admin who suggests a command has to accept it too, on one of their own bots (two places for one person); an accepted command is forgotten when the bot changes its preset and comes back; once a release brings the suggested command, every bot types it, also those whose holder never accepted.
- **Not asked:** which servers get a preset first beside HugoSMP; who reviews a proposed preset, and that proposing one says in public that someone runs bots there; whether a person may propose their own preset for shipping from inside the app.
- **The readings and additions the design track made** to D9-6, D9-7, D9-8, D9-9, D9-10 and D9-12 are marked as such in [decisions.md](decisions.md): the receiver and the amount as blanks in a suggested reply; a private preset's command names still showing in "What it sent and read"; what a bot keeps when a shared preset's owner deletes it; the fleet's own login texts counting beside a preset's; several answers to a payout, turning a suggestion down and taking one back.
- **D5:** the chat classes a preset holds, and with them what makes a line "the server's own" for D9-7.
- **D4:** which of a preset's values the bot's page shows, and where the preset's line stands on it.
- **D6:** the first run's "Where do your bots play?", which since D9-3 only says where the first bot will play.

## How this will be tested
### Acceptance criteria
Presets are right when all of these hold.

1. **It just works:** a new friend's bot on a server with a shipped preset shows its balance and offers Sell and Pay out without anyone picking, switching or typing anything about the server.
2. **Nobody is asked to switch a preset on,** and nothing about presets is stored per person. Where a job is set on a bot, the screen says in plain words what it will type on the account and shows the note on the server's rules.
3. **A held job says why and who:** when the server renames its sell menu, the job holds, clicks nothing else, and says that the menu has another name and who can put it right. A normal user can copy what to tell them with one press; an admin gets from the sentence to the value in one press.
4. **An admin's correction** takes the value the bot saw, reaches every bot on that server at its next turn without a restart, is in the audit log with who, when, and the old and new text, and "Back to the shipped value" undoes it. An admin can't change a command, how a number is read or a login text there, and the server refuses each, not only the screen.
5. **A release meets a correction:** a value nobody corrected comes by itself; one that was corrected asks an admin to pick, once.
6. **A preset of one's own** can be made from scratch or as a copy, by anyone, and can be put only on bots its maker holds Manage on. The server checks every value, and refuses a command that carries a player or an amount.
7. **Pointing:** with a bot online, a person fills in the balance's line and a menu's title and button without typing either; the app shows what it reads from the picked line at once. Looking at the sidebar doesn't pause the job. "Open menu" says before the press that the bot types the command and what that can mean, waits for a running payout, never clicks, and says so if no menu opened. Without a bot online every field can be typed.
8. **A look is bounded:** it needs Manage on that bot, is refused beyond its limit with a reason, leaves an audit line without what was seen, and nothing of the sidebar or the menu is kept afterwards.
9. **Sharing:** a shared preset can be picked by others for bots they manage. When its owner changes it, their bots keep the version they accepted and show what changed; "Keep the old one" asks no second time and leaves a small hint. A copy is offered its original's changes value by value, and takes none by itself.
10. **A payout's unknown reply** is never followed by a second payout. Someone with Manage says whether it arrived; "It arrived" suggests the server's line, with the receiver and the amount as blanks, to whoever can add it, who adds it with one click. A line in a player's chat form is never suggested and never counts as a reply.
11. **A renamed command:** an admin's suggestion changes no bot by itself. A person accepts it for all bots they manage with one press; a bot whose holder hasn't accepted keeps the shipped command, and says so if its job holds over it.
12. **Who sees what:** someone with View sees a shipped or shared preset's name and values, and of a private one its name alone. Where a job is set on a bot that uses a private preset, someone with Control sees the names of the commands that job will type ("/sell"), and nothing else of the preset: no title, button name, label or reply. Someone with View alone doesn't see those names there. Without Manage nobody is sent a private preset's other values, a receiver or an amount, and the server refuses each, not only the screen.
13. **Deleting:** the bots that use the preset are named before the delete; afterwards they use the shipped preset or their job holds with a reason, and other people's bots keep the version they accepted.
14. **Nothing of a person is in a preset:** no receiver, amount, coordinate or account name can be saved into one, shipped or own, and the repository's presets pass a check for it.

### The task a friend must manage without help
Given to a friend who has never seen the app and can't code, signed in as a normal user with one bot that's online on a server afkfleet has no preset for:

> "Your bot plays on a server afkfleet doesn't know yet. Make it show how much money it has, and make it sell what it farms with the server's sell menu."

**It's managed when** the friend makes a preset by pointing (the balance's line in the sidebar, then the sell menu's button), puts it on the bot and starts Sell, without a hint and without typing anything but the preset's name and the command, in under five minutes. Afterwards they're asked two things, from the screen alone: what the bot typed on their account while they looked, and who else can see this preset. What they hesitate at and the words they stumble over are written down, whatever the outcome.

**A second, short one,** for the friend who will never make a preset, on a bot whose job holds because the server renamed its menu: "Your bot has stopped selling. Find out why, and do what you can about it." It's managed when they can say that the menu has a new name, that they can't fix it themselves, and have copied what to tell the admin.

