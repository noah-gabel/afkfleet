# D9: server presets

- **Status:** draft for review. Nothing here is decided except what [decisions.md](decisions.md) lists.
- **Date:** 2026-12-24
- **Builds on:** [D1](D1-structure.md) (D1-3, D1-4, D1-6: a preset is each person's own switch; a bot reads its preset's values by itself; a Member sees the presets and their own bots' servers), [D3](D3-modes.md) (a job declares what the app shows; what gives something away needs Manage) and ADR-0060, T6 (a preset may name a public server, and nothing of a person).
- **Prototype:** the options below, clickable, inside the decided structure and look, on the design track's local branch.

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

## Recommendation
**Option C, with A's file as what it starts from,** and the Workshop for what no values can describe.

Why:
1. Servers change without warning, and the person who notices is the fleet's admin. C is the only option where that person can do something.
2. Most servers will never have a preset in the repository. C gives every fleet a way to make its own server work without writing code.
3. It keeps presets free of code, which keeps them reviewable and keeps "Sell" meaning one thing.
4. The fleet's server settings exist already and are an admin's; a server's details belong beside them.

What speaks against it: the two truths, and the size. If the first build must be small, A is C without the form: start with A's file and the fleet's copy as read-only, and add the editing after. The reviews should say whether that cut is clean.

**This is a recommendation before anyone has tried it.** Of the three earlier first recommendations, two didn't survive their reviews or the user's own hands.

## Open questions for the user
Asked one at a time, after the reviews and after they've tried the prototype.
1. Which option, or which mix.
2. Where a person's switched-on presets are kept: on the fleet's server (they follow the person to another PC) or on the PC.
3. What a person is shown before they switch a preset on: the note on the server's rules alone, or also what it types and reads on their account, and must they confirm it.
4. What a preset's update does to running bots: at once, at their next start, or when an admin says so.
5. May a Member see a server's details (the command, the menu's title), or only that a preset exists and what it brings? (S75 keeps servers' settings to admins today.)
6. Which servers get a preset first, beside HugoSMP.

## How this will be tested
Written once an option is approved.
