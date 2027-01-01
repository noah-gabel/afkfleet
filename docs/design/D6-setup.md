# D6: setup and launchers

- **Status:** decided on 2026-12-26: option E with the new first screens, and 24 open points (D6-1 to D6-25 in [decisions.md](decisions.md)); on 2026-12-27, after a review of the decided way, six more (D6-26 to D6-31), which the prototype shows since the fifth round. The options and the recommendations below are left as they were written, as the record; where a decision went another way, the decision counts.
- **Date:** 2026-12-25
- **Builds on:** [D1](D1-structure.md) (the column, "Add a bot", Connection reachable before signing in), [D2](D2-look-and-motion.md) (sheets for choosing, inline for confirming), [D3](D3-modes.md) (a job in a few steps), [D9](D9-presets.md) (D9-3: "Where do your bots play?" only says where the first bot will play), and the build track's spikes [S4](../spikes/S4.md) (the launchers) and [S1](../spikes/S1.md) (the takeover).
- **Prototype:** the chosen way, clickable, inside the decided structure and look, on the design track's local branch. Until 2026-12-26 it held all five options below; a build of that state is kept beside it, outside git. Since 2027-01-01 all topics are one app there, with what was chosen alone.

## The problem
Two things are asked of a person once, and neither has a design.

**1. Getting from the installer to a bot that runs.** Today a friend gets an address and a code from the admin and then meets, in this order: a server form, a registration form, a QR code, recovery codes, a login, and an empty Home. From there nothing leads on. The guide needs ten numbered steps to say: go to Accounts, link a Microsoft account, open the bot, find its settings, type a server, pick a mode, press Start. And three things nobody tells them:
- a bot plays on a Minecraft account, and while it's online nobody else can play on that account;
- the fleet's server keeps a sign-in for that account, so it matters whose server it is;
- for a Member, an admin has to approve the account before the bot can start. So the first run has a wait in its middle, of minutes or of a day.

**2. Their own Minecraft.** Two new features need the Minecraft on the person's PC:
- **"Play as this bot"** (the takeover): their own game joins an address on their own PC, and the app leads it to the bot. Five launchers can be started straight into that address; with the others the person joins a saved server entry by hand. The game must be the bots' version. And for four launchers the app must know *which instance* to start, without ever opening a launcher's folder, where the sign-in tokens lie (S4).
- **The game's own pictures** (items, hearts, the live view) come from the game's jar on the PC. How it's found is decided (Plan.md P18.9): asked once, the known paths, "Download from Mojang", or a chosen file, always checked by its hash.

What isn't decided:
- **When each thing is asked:** all at the start, as a list to work through, or only when it's first needed.
- **How the first run survives the wait** for an admin's approval.
- **What a new friend is told before linking** an account, and in which words.
- **How the app learns the instance** to start (S4's open question).
- **What happens after the click** on "Play as this bot" until the game has arrived, and when it never does.
- **What an admin sends** a new friend, and how much of it the friend has to type.

## What is fixed
Not options, in every version below:
- **Connecting, a password, 2FA and the recovery codes can't be skipped or reordered.** They can be worded and paced better.
- **"Never enter a code someone sent you"** stays where a Microsoft code is shown.
- **A Member's account waits for approval** (ADR-0018). The Owner's doesn't.
- **The launchers' ladder** (S4, and the brief's "only installed ones are offered, direct start first"):
  1. a direct start: Prism, NoRisk, Modrinth, MultiMC, Lunar;
  2. an instance that holds the address itself: ATLauncher;
  3. a saved server entry named "AfkFleet", added once by hand, for the official launcher and everything else.
- **No file in a launcher's folder is opened,** but the one jar (P18.9's decision). A scheme in the registry never proves a launcher is there; "not found" never means "not installed".
- **The address is the same every time** (`127.0.0.1:25599` in the examples), and only on the person's own PC.
- **No launcher reports back.** The app learns that it worked only when a game reaches its port, and learns the game's version from what the game says first.
- **Anyone with Control may take over a shared bot** (the user's decision for P18.8). Changed on 2026-12-26 by D6-3: playing as a bot needs Manage.
- **Bedrock is on hold** (T-1): "Add a bot" leaves room for an account's edition and asks nothing about it.

## Who does what

| Who | What they do here |
|---|---|
| **A new friend** | Installs, connects, makes a sign-in with 2FA, adds a first bot, waits for the approval, says where it plays and what it does, starts it. Has never heard of an agent, a preset or a device code |
| **A normal user** | Later: sets up their Minecraft once to play as a bot, or to see the game's pictures; changes the launcher; does the PC's part again on a new PC, and none of the rest |
| **An admin** | Makes the invite and sends it; approves the friend's account; wants no questions back. Sets up their own Minecraft like everyone |
| **A script author** | Nothing of their own here |

## What every option shares

### The door
The three steps nobody can skip, on one quiet page each, with the same frame:
1. **Connect.** One field. The friend pastes what the admin sent, and the app picks the address and the code out of it (see "The invitation"). The page shows whose server it is in large letters, and one sentence: "Only connect to a fleet run by someone you know. It will keep a sign-in for your bot's Minecraft account." A server with its own certificate keeps today's way, behind "My admin sent a certificate file".
2. **Your sign-in.** A name and a password, the invite already filled in.
3. **2FA.** The QR code, the six boxes, then the recovery codes with "Copy" and a tick "I've saved them".

### The invitation
Today the admin copies a bare code and writes the rest by hand. Proposed: when an invite is made, its screen has **"Copy the invitation"**, a short text to send, in the admin's own chat. Only then: the server keeps a code's hash and shows the code once.

> You're invited to my afkfleet. 1. Install it: (the release page). Windows warns once: "More info", then "Run anyway". 2. Start it and paste this whole message. Server: `https://fleet.example.com` · Code: `afk_iv_…` (works once, until 31 Dec)

The app's Connect field takes the whole message. Nothing new reaches the server: the app only reads the two values out of the text, and the friend sees both before anything is sent.

### "Add a bot"
One sheet that takes a bot from nothing to running, used for the first bot and every later one. Six steps for a Member, five for the Owner, who waits for nobody:
1. **Before the code:** four plain sentences.
   - "A bot plays on a Minecraft account. While it's online, nobody else can play on that account. If you log in yourself, the bot steps aside and waits until you tell it to go on." (That's how it works today: a bot never fights its person for the account.)
   - "You sign in on Microsoft's own page. afkfleet never sees your password."
   - "This fleet's server keeps the sign-in, so the bot can come back by itself. You can take it away here at any time, and at Microsoft."
   - For a Member: "An admin approves the account before the bot can start."
2. **The code:** as today, with "Never enter a code someone sent you". The sheet closes at once and leaves nothing behind (D2-7).
3. **Waiting for approval,** for a Member: the bot is in the column from now on, marked "Waiting for an admin". The sheet can be closed. Nothing else is asked until it's approved.
4. **Where it plays:** a server with a shipped preset as a card ("HugoSMP: everything is set up for it"), or "Another server" with a field for its address.
5. **What it does:** D3's jobs, AFK first.
6. **Start.**

### "This PC"
One place under Profile holds what belongs to the PC and not to the account: the launcher, the instance, the game's pictures. It's kept on the PC, and a new PC starts empty.

### Your Minecraft
One sheet, whenever it's asked:
1. **Which Minecraft:** the launchers the app found, the ones that start straight into a bot first, each with one line of what it will be like ("One click" or "You start the game and pick 'AfkFleet' in the server list"). One found launcher is already chosen. Last: "Mine isn't listed".
2. **What that launcher needs,** only if it needs something:
   - an instance (Prism, Modrinth, MultiMC, ATLauncher) or a profile (NoRisk): see "How the app learns the instance" below;
   - Lunar: "Choose 26.4.1 in Lunar once";
   - the saved entry: "Add a server in Minecraft: name `AfkFleet`, address `127.0.0.1:25599`", with a copy button for each and a picture of the game's own dialog, drawn by us.
3. **"Test it":** the app starts the game, or asks the person to, and shows "Waiting for your Minecraft…" with what to expect ("The game takes a minute to start"). The test needs no bot. It ends in one of:
   - "It works. Minecraft 26.4.1 reached afkfleet." The game shows one line, "afkfleet: this works. You can close Minecraft or leave it open.", and is sent back to its menu.
   - "Your Minecraft is 1.21.4. The bots play on 26.4.1." with what to change in that launcher.
   - "Nothing arrived in 3 minutes." with what the launcher may be showing, "Try again", and the way by hand.
   - "Another program uses this PC's port 25599." with what that means.

### How the app learns the instance
S4 left this open for the user. Three ways, which the prototype shows side by side for Prism:
- **A shortcut:** the person makes a desktop shortcut in the launcher ("Create shortcut", which Prism, Modrinth and MultiMC have) and drops it on the sheet, or picks it. The app takes the instance's ID out of it and never runs it. Exact, and survives a renamed instance. It asks the person to leave the app and do something in another program.
- **A typed name:** the folder's name of the instance (Prism, MultiMC), the instance's name (ATLauncher), the profile's name (NoRisk). Nothing to learn in the launcher, and a typo only shows in the test. Modrinth can't: its link needs the ID.
- **A list to pick from** would mean reading the launchers' own files, which lie beside the sign-in tokens, and for Modrinth in the same file. **Not offered,** by the build track's rule and the user's.

### After the click, every time
"Play as this bot" on a bot's page: the button becomes progress in place (D2's moment): "Starting Prism…", then "Waiting for your Minecraft…", then the takeover's own screen (D7). Where "Your Minecraft" was opened by this button, there is no separate test: the game that arrives is the takeover, so it starts once. With a saved entry: "Start Minecraft and pick 'AfkFleet' in the server list", with a button that opens the launcher where the app can. The bot goes on with its job until the game has really arrived. "Cancel" is always there; after 3 minutes it ends by itself and says what to try.

## The options
They differ in **when** a person is asked what, and how much stands between the installer and the app itself.

### Option A: one guide, from welcome to a running bot
After the door, a guide goes on: your first bot (the four sentences, the code), where it plays, what it does, your Minecraft, the game's pictures, ready. One step a page, a rail of the steps at the side, "Later" on what can wait. The app itself opens when the guide ends or is left; a card on the overview leads back in ("Go on with the setup: 3 steps left").

- **The wait for approval:** the guide pauses at "Waiting for an admin" and says that it goes on here once that's done. The friend can close the app.
- **Your Minecraft** is a step, with "Later".
- **A second bot** uses the "Add a bot" sheet, which the guide's pages are made of.

**Good:**
- Nothing to discover: the admin can say "install it and follow it".
- The first bot runs at the guide's end, and the friend has seen every feature once.
- One order for everyone, so one thing to test with friends.

**Bad:**
- **Long:** 16 pages for a Member before the app itself is seen, counted in the prototype (the draft had guessed eleven).
- **It asks about the launcher before the person knows why,** and most friends may never play as a bot.
- The wait splits it in two, and its second half begins on another day, with a guide the friend has forgotten.
- The friend finishes without knowing where anything lives: the guide did it for them.

### Option B: the door, then a short list in the app
After the door the app itself opens, with a list on the overview: **"Getting started"**.
1. Add a bot
2. Say where it plays
3. Give it a job and start it
4. *If you like:* play as your bot in your own Minecraft
5. *If you like:* show the game's own pictures

Each line opens the real screen or sheet for it, the same one as ever after. A done line is ticked. The list goes when the first three are done, or when it's put away; "Getting started" under Profile brings it back.

- **The wait for approval:** line 1 says "Waiting for an admin to approve AfkBot1" and the rest are quiet until then. When the friend comes back, the list is where they left it.
- **Your Minecraft** is line 4: seen by everyone, pressed by who wants it.

**Good:**
- **The friend learns the real places** while setting up: the second bot is the same clicks as the first.
- The wait has a place: one line that says what's missing and who acts next.
- Short: three pages of door, then the app.
- Each screen exists once, so there's one thing to build and polish.

**Bad:**
- A list can be put away or ignored, and then the app is empty with nothing leading on.
- More to read at once than a guide's single question.
- The two optional lines either nag, or vanish with the list and are never found again.

### Option C: asked when it's first needed
After the door the app opens, and there is no setup at all. The empty overview has one action, **"Add your first bot"**, and its sheet goes through to a running bot. Everything about the PC waits for its moment:
- the first press on **"Play as this bot"** opens "Your Minecraft" in place, and the game that then arrives is the takeover;
- the first time an inventory is shown, one quiet line offers "Show the game's own pictures".

"This PC" under Profile shows both afterwards.

- **The wait for approval:** the bot in the column says "Waiting for an admin". When it's approved, its page shows one thing: "Say where it plays". Nothing else marks that the first run isn't over.
- **Your Minecraft** isn't mentioned until the button is pressed.

**Good:**
- **The shortest:** nothing is asked without its reason in front of the person.
- Who never plays as a bot never sees a launcher.
- Nothing to build but the screens themselves.

**Bad:**
- **The first takeover is the slowest,** and it comes when the person wants to act: their bot is stuck, they press "Play as this bot", and get a setup with a test before anything happens.
- Nothing tells a new friend that playing as the bot is possible, or that real pictures exist.
- The empty app has to carry the whole first run with one button and one line.

### Option D: when it's needed, with one card (added after the reviews)
Both reviews ranked C first and missed the same thing in it: a place that says what comes next, and that playing as the bot exists. The architecture review proposed this mix, and showed that the wait can come last.

- **"Add a bot" is one sitting:** the sentences, the code, where it plays, what it does, Start. For someone whose account needs approval the sheet ends with "AfkBot1 starts by itself once an admin has approved it. You can close afkfleet."
- **One small card on the overview shows only the next thing,** never a list:
  1. "Add your first bot";
  2. "Waiting for an admin. AfkBot1 starts by itself.", with who to ask and, after a day, a nudge to ask them; if it was refused, that it was, and by whom (the server has no reason to pass on);
  3. once a bot is online, the two offers, one at a time: "Play as AfkBot1 in your own Minecraft", then "Show the game's own pictures", each with "Set it up" and "No thanks".
- **The first "Play as this bot" still opens "Your Minecraft" in place** if it was never set up, as in C.
- **Nothing to put away and nothing stored for the card:** each state is read from what exists. "No thanks" is kept in "This PC".

**Good:** C's shortness, B's place for the wait and for what nobody finds, and no line that goes when it becomes useful.
**Bad:** nobody sees the whole plan at once, which the friend liked in B. A card that changes its content may be read as an advert once it offers things.

### Option E: a guide for the door and this PC, then a card (the user's own, 2026-12-25)
Asked for by the user after trying A to D: "I like the basic idea of the guide", in another order.

- **The guide holds what's done once per person and PC,** and no bot:
  1. the door: the invitation, the sign-in, 2FA, the recovery codes, the next six digits;
  2. how your account is handled: the sentences that stood before every linking, read once here;
  3. this PC's connections: your own Minecraft (the launcher, with "Test it"), then how items look (the game's own pictures). Each can be left for later.
- **A welcome leads out of the guide into the app:** one short animation into the main window, before anything is asked there.
- **In the main window a card gets the person started with their bots,** as D's card does: add your first bot, who it waits for, and once it's online, playing as it. The card's two offers fall away where the guide already set those things up.
- **"Add a bot" no longer opens with the page about the account's data,** the first time or any later time. What depends on the one bot goes to the step it belongs to, as one line: what happens if you join that server yourself stands at "Where does it play?", and who approves at Start. The sentences can be read again under Accounts.
- **More motion in the guide,** in the style of the motion that was decided (D2-1): the steps, a connection being made, the test arriving. Calm, interruptible, and still with "Reduce motion".

**Good:** everything that's about the person and their PC is done in one go, with nothing in the way of the first bot afterwards. "Play as this bot" is one click from the first day. The guide is short again: no bot, no wait, no Microsoft in it.
**Bad:** the launcher is asked before there's a bot to play as, which the first draft held against A ("the launcher is asked before the user cares"). The first bot comes later than in every other option. Somebody who links a second account months later reads nothing about what the server can do with it, unless they look under Accounts.

**The first screens, as a choice of their own (the user, 2026-12-25):** the page where an invitation is pasted and the one for somebody who has a sign-in already are "too messy", without "any kind of personality that hooks you". A second version of these screens is built, switched on beside any of the options, so that the guide with its card and the new first screens can each be judged alone.

## Side by side
As the draft had it, before anything was built. With the wait last, the rows about pages and the wait changed for all options: the second round's table under "What building the prototypes showed" replaces them, and has option D.

| | A: one guide | B: the door and a list | C: when it's needed |
|---|---|---|---|
| Pages before the app itself (a Member, counted) | 16, or 6 if left at the wait | 4 | 4 |
| The first bot is added in | the guide | the "Add a bot" sheet, from the list | the "Add a bot" sheet, from the empty overview |
| The wait for approval | the guide pauses | a line of the list | a mark on the bot |
| The launcher is asked | in the guide, with "Later" | when line 4 is pressed | at the first "Play as this bot" |
| The first "Play as this bot" | one click, if the step wasn't put off | one click, if line 4 was done | setup first, then it goes on |
| A friend learns where things live | no | yes | yes |
| What can go wrong | too long, forgotten half-way | the list is put away | features nobody finds |
| To build | most (the guide's frame and every page in it) | middle (the list) | least |

## What building the prototypes showed
Found while the three were built (2026-12-25), before any review.

**The task** "Your friend invited you. Get a bot online on HugoSMP, and then play as it yourself once.", counted in the prototype on the shortest way each option leads. A page is one the person has to do something on; four fields are filled in besides (the invitation, a name, a password, six digits).

| | As | Pages | Clicks | Pages before the app itself |
|---|---|---|---|---|
| **A** | Member | 17 | 19 | 16 (6 if left at the wait) |
| **A** | Owner | 16 | 18 | 15 |
| **B** | Member | 16 | 18 | 4 |
| **B** | Owner | 15 | 17 | 4 |
| **C** | Member | 15 | 17 | 4 |
| **C** | Owner | 14 | 16 | 4 |

- **The options are two clicks apart.** What differs is when things are asked, not how much. A's extra pages are "It works", the pictures and "Ready"; B's is the list.
- **In A the game starts twice** (the test, then the takeover), in B and C once.
- **The guide's pages are the app's own sheets drawn as pages,** so A doesn't need every screen twice, which the draft had counted against it.

**Against the draft:**
- **"Copy the invitation" can't work later:** the server keeps only the code's hash. It exists only right after an invite is made, unless the server kept open invites readable.
- **A wrong and an expired code look the same, and late:** the server has one answer for used, taken back, expired and mistyped, and gives it when the sign-in is made, not at Connect. Asking at Connect would tell strangers whether a code is good.
- **"Whose server it is" is only an address.** The app knows `fleet.example.com`, not who runs it. A name in the invitation would be a claim nobody checks.
- **B's two optional lines go just when they become useful:** the list goes when the first three lines are done, which is when there's a bot to play as.
- **Lines 2 and 3 of B's list are one sheet,** so line 3 is almost never pressed.
- **"Opens on the only bot" (D1-2) hides B's list and A's card** from a friend who comes back after the wait. In the prototype the app opens on the overview as long as one of them is there.
- **Nothing is for someone who has a sign-in already,** on a new PC: the door assumes an invitation.
- **Lunar's version can't be told or seen before the test:** one sentence, "Choose 26.4.1 in Lunar once", which the person has to remember.
- **"Where does it play?" knows only HugoSMP's card:** a preset somebody in the fleet shared isn't offered there.

**What the prototype pretends** beside the table further down: Microsoft's sign-in always succeeds (declined, expired and "this account has no Minecraft" have no screen); the jar never fails its hash check; closing the game hands the bot back; a launcher that's already starting can be cancelled.

**Not measured in this round:** the contrast of D6's screens. The check was stopped when the PC ran out of memory. It ran in the second round, below.

### The second round, after the reviews
Built on 2026-12-25, after both reviews: option D, and in all four options what the reviews showed to be wrong or missing, so that what's tried is true.

**The task, counted again.** In brackets: before the changes. A field that's typed into is no click.

| | As | Pages | Clicks | Fields |
|---|---|---|---|---|
| **A** | Member | 18 (17) | 19 (19) | 6 (4) |
| **A** | Admin | 18 | 19 | 6 |
| **A** | Owner | 16 (16) | 17 (18) | 4 |
| **B** | Member | 15 (16) | 16 (18) | 6 (4) |
| **B** | Admin | 15 | 16 | 6 |
| **B** | Owner | 13 (15) | 14 (17) | 4 |
| **C** | Member | 15 (15) | 16 (17) | 6 (4) |
| **C** | Admin | 15 | 16 | 6 |
| **C** | Owner | 13 (14) | 14 (16) | 4 |
| **D** | Member | 15 | 16 | 6 |
| **D** | Admin | 15 | 16 | 6 |
| **D** | Owner | 13 | 14 | 4 |

- **B, C and D now cost the same.** They differ only in what stands on the overview, and when it goes. The numbers no longer speak for one of the three.
- **The two more fields** are the password typed twice and the next six digits. The Owner has four: address, name, password, six digits.

**What moving the wait to the end did:**
- **A** gained most and is still the longest. The guide no longer stops in its middle: after Start one page, "It starts", says that AfkBot1 waits for an admin or shows it online, and the guide goes on either way. That also puts the online bot before the launcher's question. The rail now has twelve steps, which looks like a lot of work before the first bot.
- **B** lost its waiting line at the top. Lines 1 to 3 are done in one sheet, so somebody who doesn't stop halfway never presses line 2 or 3: they only show what the sheet will ask. The two "If you like" lines keep their buttons while the wait lasts.
- **C** became the shortest to explain: one sheet, then the bot's own page says that it waits and for whom. It still has nothing for a person who comes back a day later, and nothing that says playing as the bot exists. That is exactly D's card.

**What else it showed:**
- **A refusal has no reason.** The server passes on that an account was refused, at best, and nothing an admin said. Option D's text above said "why if the admin said"; the card says who refused.
- **A changed job leaves a waiting bot's start alone.** The first version took the start back when the sheet was closed without a choice, and nobody would have noticed.
- **Two sentences of the coder's brief can't both be true:** "the port is open only while afkfleet waits for your game", and the game showing afkfleet's own line when "AfkFleet" is clicked without the app. A closed port answers nothing, and the game says "Connection refused" in its own words. It's an open question below.
- **The six sentences before linking don't fit 800×600:** the last one is under the edge. Each has a lead in bold so the page can be skimmed.
- **A fault in every topic was found on the way:** a sheet's scrolling part cut its focus ring by 4 px. It's fixed for all.

**Built as a proposal where the words were open** (the user's to change):
- The last button says "Start AfkBot1" also when an admin still has to approve; the sentence over it says when it really begins.
- Who approves is named: a Member reads "sam or alex", an Admin "sam", the Owner nothing.
- A refused bot stays, marked "Refused by an admin", until its owner removes it or adds it again.
- D's card ends with "That's all", which names where both offers live from now on, and is gone at the next visit. After a day it offers "Copy a reminder", a sentence to send to the admin.
- "I don't have my phone, I have a recovery code" stands on the six digits' page and only says that it isn't built.
- Sentence 4 is true per role: a Member's bot can be used by the owner and the admins, an Admin's by the owner, the Owner's by nobody else.
- Taking the access away at Microsoft is written as a way ("open Privacy, then App access"), without an address.
- "Take it back" asks first, in place, because it ends somebody's game at once. Only the account's owner has it.
- D9-14 shows only the first word of each command ("/sell", "/pay"), so no receiver and no amount.

**Checked:**
- The task can be done in all four options, as a Member, an Admin and the Owner, in the friends' file and the user's own, at 800×600 and 1100×720, dark and light, by mouse and by keys alone: 48 runs in each file, none failed.
- Every button on D6's screens does something, and every stop of the Tab key shows its focus whole.
- The contrast of D6's 67 screens with the user's values, dark and light, both sizes, both files: 26,536 things, **nothing below its limit.** The least: a text 4.79 (limit 4.5), a field's line 3.32 and a switch 3.13 (limit 3).
- On 7 controls the focus outline touches, at some place, a neighbour it doesn't stand out from; the rest of it does. Among them "Show items as they look in Minecraft" and "Use another".
- What the door takes and refuses: 31 cases, written first and red on the old parser (20 failed, among them two servers, two codes, plain http and an address with a user part).

### The third round: option E and the new first screens
Built on 2026-12-26, as the user asked after trying A to D.

**What E became:**
- **The rail has four stages:** Joining, Your account, This PC, Ready. The pages inside a stage are counted ("2 of 5"), not named: twelve names were what read as homework in A. On another PC "Your account" isn't there, since it was read.
- **"Your account" is one page, "How your account is handled",** which fits 800×600 without scrolling. For that it's shorter than the text it had.
- **"Later" stands beside each of the two connections,** and "Finish later" at the rail's foot once the door is done. What was put off is under "This PC", and the start card offers it, one thing at a time, once a bot is online.
- **"Ready" is a page before the welcome:** the one place that says what's set and what was put off. Its button is "Open afkfleet", so the welcome follows something the person did.
- **The welcome** takes 1.53 s at speed 1: the guide's card grows into the window and dissolves, "Welcome, robin" stands large and goes to its place, then the column, the title, the start card and what's under it are set down in that order. A press or any key ends it within 60 ms and presses nothing. With "Reduce motion" the finished screen fades in.
- **The connection at "Test it"** is drawn: afkfleet's line reaches out, your Minecraft's comes to meet it, a tick where they meet (about 0.7 s each part). When nothing arrives, the lines go back.

**"Add a bot" begins at Microsoft's code,** in all five options. Where each fact of the old page went:

| The fact | Where it is now |
|---|---|
| Which account to use, what the server keeps, who can use the bot, how it's taken away | The page read once: in A and E in the guide; in B, C and D before the very first bot and never again. Always under Accounts |
| Microsoft's page names another app | At Microsoft's code, one line |
| Whether the browser is signed in with the right account | At Microsoft's code, as before |
| What happens if one joins the bot's server oneself | At "Where does it play?" |
| Who approves | At Start, as before |

**The new first screens** (a switch beside the option): the mark, large and moving a little; one line, "You go to bed. Your bots keep playing Minecraft."; two cards of the same size, "I have an invitation" and "I have a sign-in already". A paste is answered with "You're invited": the field goes and the server's name comes in large. The certificate file is one quiet link until a server needs one.

**The task, counted** in E with the new first screens: a Member or an Admin 20 pages, 20 clicks, 6 fields; the Owner 17, 18, 4.
- **E isn't shorter than A** (18 pages, 19 clicks): it has the same things in another order. B, C and D are shorter (15 and 16) because nobody is asked about the launcher before "Play as this bot".
- **The new first screens cost a friend two pages and a click more** (the two ways in, and what was found), or one page for whoever presses Ctrl+V on the first page.
- **Every later bot is a page and a click shorter** in A to D.

**Checked on 2026-12-26, after the user chose E with the new first screens** (D6-1), each run alone:
- **The task in E with the new first screens, in the user's own file:** 12 runs (Member, Admin, Owner; mouse and keys; both sizes), nothing failed. The counts are the friends' file's.
- **Every button and every stop of the Tab key:** E's 13 screens, and the 56 that the new first screens and every option share: 69 screens, no dead button, every focus shown whole. The first run stopped at the welcome: this check stops the page's clock, so the welcome never ended and covered the start card. The script's wait now passes on the stopped clock too; the screen is unchanged.
- **The contrast of the 25 new and changed screens,** in both files, both themes and both sizes: 5,800 things, nothing below its limit (the least text 5.34; a field's line 3.32). It noted one thing without failing: on E's page "How your account is handled" the part that scrolls takes the focus, and its outline touches a neighbour at one place.
- **D1's, D3's and D9's own checks** (`check-d2.mjs`): all 18 hold, in the friends' file and in the user's own. In the first of three runs, three of them failed (`offer`, `in-place`, `rolling`: the made-up data didn't move for some seconds); alone and in the two later runs they held. The cause isn't proven; that run took half as long again as the others, on a PC with little memory free.

**Not checked,** by the user's word: the task in A to D and in E with the first screens as they were, on the last commit; the buttons of the 23 screens only A, B, C or D have.

**What the prototype pretends** in this round, beside the table further down: Microsoft's page signs in by itself, and its ends come from "Make it happen", as does an admin's word; every six digits are right but `000000` and the ones just used; the addresses are made up, the releases page's among them; nothing is connected to, downloaded, started or read on the PC.

### The fourth round: the prototype as it was decided
Built on 2026-12-26 and 27, after D6-1 to D6-25. **The prototype shows one way now:** option E with the new first screens, and every answer in it. Options A to D, the first screens as they were, the page for the next six digits, the "Ready" page and the dropped shortcut are gone from it; an old link to one of them opens D6 as it is.

**The task, counted again:**

| As | Pages | Clicks | Fields | By keys alone | Before |
|---|---|---|---|---|---|
| Member, Admin | 18 | 19 | 5 | 50 × Tab | 20, 20, 6 |
| Owner | 16 | 17 | 4 | 46 × Tab | 17, 18, 4 |
| Owner, the very first time (new) | 17 | 19 | 4 | 50 × Tab | - |

The pages that went are the next six digits (D6-6) and "Ready" (D6-8).

**What building it showed:**
- **CurseForge is a choice of its own** in "Which Minecraft do you use?" (D6-17), with the saved entry, as the official launcher has it.
- **The list of instances** (D6-18): "Mine isn't in the list" is its last card. Under the list one quiet line says where the names come from: "afkfleet read the names of the folders in Prism's instances folder. It opened no file, so one you renamed may still have its first name here." **A folder's name says nothing certain about the Minecraft version in it,** so the list can't warn about a wrong one; that shows in the test. An empty list can't say why it's empty, so its sentence names both reasons.
- **The typed name asks for the instance's folder,** with how to find it in the launcher, since the list shows folder names too.
- **"You have 10 of 10 accounts" stands before the first page of "Add a bot"** (D6-23), so "too many bots" is no end after Microsoft's sign-in any more. If an admin raises the limit while the note is open, it says so and its button becomes "Add a bot".
- **Raising a limit** is one line in a Member's row on the admin's people screen: "10 of 10 accounts", "Raise the limit", a number from 11 to 100 and an inline yes. A raised limit can go back to 10. D5 draws that screen properly.
- **"Start when approved"** (D6-20): when the approval comes while that page is open, the button becomes "Start AfkBot1", and the line under it changes in its place, so nothing moves (D2-8).
- **"No recovery codes saved"** (D6-22) is the card's first thing, before the first bot. "Later" puts it behind the other things; it comes back when nothing else is due, and at the next visit. Profile's 2FA row says it too. New codes come in a sheet. **Not shown:** whether making new codes asks for the password again; the build track has to say how that works today.
- **The notice after a new Minecraft version** (D6-25) has a line and a button only for what applies: whoever never fetched the pictures reads nothing about them.
- **The Owner's first time,** when their sign-in was just made on the host, is shown: their 2FA and their recovery codes come first, then the same guide.
- **Two faults found by looking at the pictures:** ticking the recovery codes moved them at the large size (fixed), and on "How your account is handled" the part that scrolled took the focus (fixed: nothing there scrolls now).

**The helper's eighteen small decisions** where the answers left something open are among these; none changes a D6-n.

**Checked on 2026-12-27,** on the last commit, each run alone:
- **The task,** as a Member, an Admin, the Owner and the Owner at their very first time, by mouse and by keys alone at both sizes, in the friends' file and in the user's own: 32 runs, nothing failed.
- **The pictures:** every way walked without a failure, 409 pictures. The ones looked at show what was decided.
- **Every button and every stop of the Tab key:** the helper's run of all 83 screens of D6, in the three looks at both sizes, one small commit before the last (which only draws an axe as an axe): no dead button, every focus shown whole. Run again on the last commit for the guide's 7 screens and the 18 of "Your Minecraft": the same.
- **The contrast** of the same 83 screens, in both files, both themes and both sizes, by the helper: nothing below its limit. On the admin's people screen the focus outline of two older buttons touches a neighbour at one place; neither is D6's.
- **What the door takes and refuses:** 31 cases hold.
- **D1's, D3's and D9's own checks** (`check-d2.mjs`): all 18 hold. Their pictures, by the helper: D1's and D3's ways walked without a failure. In D9's one click ran out of time while the PC went to sleep in the middle of the run; the same ways walked twice afterwards without a failure. The sleep is the likely cause, not a proven one.

**Not checked:** the contrast in the two looks that weren't chosen; `measure-d2.mjs`'s measurements of time and motion, since the motion didn't change.

### The fifth round: the six answers and the review's fixes
Built on 2026-12-27, after D6-26 to D6-31 and the two reviews of the decided way. **No step of the task changed:** the counts are the fourth round's (Member and Admin 18 pages, 19 clicks, 5 fields, 50 × Tab; Owner 16, 17, 4, 46; the Owner's very first time 17, 19, 4, 50), in both files, by mouse and by keys, at both sizes.

**What building it showed:**
- **"Make new codes" behind the password** (D6-26) is one sheet for the card and for Profile's 2FA row: one field, "That isn't your password." for a wrong one, and only then the codes.
- **Stop while somebody plays** (D6-27) asks inline on the bot's page and on its card: "This ends sam's game.", "Stop it", "Cancel". Whoever plays themselves reads "This ends your game." The log's line names both: "kim stopped BerryBot, which ended sam's game". The prototype has no Restart.
- **The account's page with three more facts** (D6-5, D6-29) fits both window sizes without scrolling only because other sentences got shorter: the title is "How your account is handled", "At Microsoft. afkfleet never sees your password.", and one sentence for what the server keeps: "fleet.example.com keeps the sign-in from the moment of linking, and deletes it if an admin refuses the account. With it the server brings the bot back: it can sign in to Minecraft as that account, not read your mail or change your password." D6-5's sentence, D6-29's and the warning about codes are word for word.
- **The tries left today** (D6-31): "2 more tries today." at the code, "This is your last try today." for the last, and with none left the sheet fetches no code: "No more tries today. Tomorrow you can add another.", with the reason under it ("Every code from Microsoft is a try, used or not. There are 20 a day."). After the last try's failure nothing offers a new code.
- **A certificate file is compared as a set, both ways.** A file with one more says so, marks which one the invitation doesn't name, and "Connect" stays off. Fingerprints in small letters count as the same.
- **A sign-in at a fleet with its own certificate** has its own way now: "This server's certificate isn't trusted", "Choose the certificate file" or "Paste it as text", then the file's fingerprints with "Compare them with what your admin sent you." and "They're the same". Here nothing but the person's own comparison makes afkfleet trust the file; `needs.md` says so.
- **In the small window nothing a person has to do lies below the edge,** on any page of "Your Minecraft" for the nine made-up PCs, in the guide and as a sheet. What can still lie below it is only for reading. It took more than moving two things: what's done in the launcher stands before the choice that lights "Next", the saved entry's two values are a line each, and set up again after a new version the page leaves out what's known. The guide's card may be 45 rem high (was 42), since at the large size the account's page scrolled by a line.
- **"The fleet is full"** is a state of its own: "AfkBot1 waits for a free place in the fleet. Ask sam or alex.", and for the Owner "Stop another bot, or add a machine." The bot starts by itself once there's room.
- **Each setup of 2FA has a picture and key of its own,** so after "This took too long." the old entry in the phone's app is told apart from the new one, and a quiet line says to delete it.
- **"Choose the instance and test it" can't be one wording:** the notice after a new version names what the launcher needs ("Choose the profile and test it" for NoRisk, "Choose 26.5 in Lunar and test it", "See how to start 26.5, and test it" for the saved entry).
- **The invitation's parser** refuses a text over 8,000 characters (an invitation has about 900) without reading it.

**Changed by the design track after the helper's report:**
- **Plain http is for this PC's address, never its name.** The brief had asked for `127.0.0.1` and `localhost`; the app's own client takes `127.x.x.x` and `[::1]` and refuses `localhost`, since a name can be made to lead elsewhere (fleet-client's `url.rs`). The door follows the client now.
- **"Copy the invitation" stands before the text** in the admin's sheet: a fleet with its own certificate makes the text long, and the button lay below the small window's edge.
- **The contrast check measured a hidden place:** a field half under its page's title was measured where it couldn't be seen. It measures the part in sight now. That was the reason for the helper's red run on the door's screens.

**Left open, none of them D6's to decide:**
- **The bot's status card** (D4): in the small window a sale's "+1,24M" passes over the stars' number for a moment, which the contrast check catches now and then. A friend's new bot can show a made-up balance before it was ever online.
- **"Play as this bot" on a bot that waits for a free place** (D7): the button is offered. Whether a bot no machine runs can be played as is the build track's to say.

**The helper's nineteen small decisions** are in its report; the ones that show are above.

**Checked on 2026-12-27,** on the last commit of the app's pages, each run alone:
- **The task,** as a Member, an Admin, the Owner and the Owner at their very first time, by mouse and by keys alone at both sizes, in the friends' file and in the user's own: 32 runs, nothing failed.
- **The pictures:** every way walked without a failure, 473 pictures in 82 ways. The ones looked at, in the small window, show what was decided: the account's page whole, the password before new codes and a wrong one, "This ends sam's game." and the log's line, the tries left and none left, the sign-in at a fleet with its own certificate, "This took too long.", the full fleet, ATLauncher's address above the list, the saved entry after a new version, Accounts, and the admin's invitation with a certificate.
- **Every button and every stop of the Tab key:** the helper's runs of all 104 screens of D6 in the three looks at both sizes, on its last commits: no dead button, every focus shown whole, after one cut-off focus at the certificate's text field was fixed. Run again for the admin's 5 screens after the invitation's button moved: the same.
- **The contrast** in the decided look, both themes and both sizes: nothing below its limit on any of the 104 screens. The guide, the card, the bot, "Your Minecraft", the pictures and the admin by the helper; the door's 25 screens and playing's 8 again by the design track, after the helper's runs of those two had ended red. The door's red was the check's own fault (above). Playing's was the status card's amount over the stars' number (above, D4's): it showed in one of the helper's three runs and not in this one, so it can come again.
- **What the door takes and refuses:** 50 cases hold, the new ones red first.
- **D1's, D3's and D9's own checks** (`check-d2.mjs`): all hold.

**Not checked:** the contrast in the two looks that weren't chosen; `measure-d2.mjs`'s measurements of time and motion; D1's, D3's and D9's pictures, since nothing of theirs changed.

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-25, from 185 screenshots without the game's textures. What they showed to be false in this document is left standing above, as the record, and named here.

**A person who can't code, as a new friend** (in the order C, A, B):
- **Ranking: C, B close behind, A last.** C "feels like an app and not like a form", and after Start the bot is online in front of them. B shows the whole plan and what can be left out. A "feels like homework, and the wait sits right in the middle of it"; after "Start" it asks about the launcher and doesn't say that the bot is online.
- **They got everything done in all three, and would have asked their friend at the same three places each time:**
  - **Microsoft's page: which account?** Their browser is signed in with their main account. The page says "the account the bot plays on" in small grey text, and nothing about the wrong one, or how to undo it.
  - **"Which instance?"** "One click" stands on the button before it, and then it isn't one. What an instance is, and what to do without one at 26.4.1, isn't said. "Fifty-fifty that I ask you here."
  - **A new PC:** the first page only takes an invitation. They'd paste the old message, be refused, and think their bot is gone.
- **Four kinds of code in ten minutes** (the invite's, six digits, recovery codes, Microsoft's), and then "Never enter a code someone sent you", right after pasting the code their friend sent.
- **Which account must the launcher be signed in with,** the main or the second? Nothing says. And the first page said the bot steps aside if they log in themselves, "so there are two ways to play as it, and I don't know which one I'm doing".
- **With the saved entry they'd do it wrong a week later:** "AfkFleet" is in the server list, so they'd start the game and click it, without the app. Nobody says that "Play as this bot" comes first every time.
- **The wait:** nobody says who the admin is, or to write to them, and nothing tells them when it's done. In B the two "If you like" lines lose their buttons exactly while they wait, "the moment I had time for them".
- **2FA:** "Scan this with your phone" with the normal camera; that an app has to be installed first isn't said. Where to put the recovery codes isn't either.
- **The job:** their friend said "farm", so they nearly took "Click-farm"; AFK stands around, and nothing leads from there to farming.
- **What they still didn't know about their account:** what the server can do with it beyond playing; where "here" is in "take it away here"; who else can see or use the bot; whether HugoSMP allows it.
- **Small:** "The game's pictures" sounded like screenshots; "afkfleet never opens a launcher's folder" and, five pages later, "From Prism's folder"; "Try again" as the big button after a wrong version, which must fail again; the page that says "Add a server in Minecraft" (the best page of all) has no button to open the game, and the next one already runs a clock.
- **Only in A, and wanted everywhere:** "It goes on when you close afkfleet, or turn this PC off."

**Architecture and security:**
- **Ranking: C with one small card on the overview, then B, then C as drawn, then A.** "A mix beats all three."
- **The recommendation's first reason falls. The wait doesn't have to be in the middle.** The server already lets a person say where a bot plays, pick its job and press Start while the account waits for approval; the bot then starts by itself when an admin approves (ADR-0019, S50; checked in the code). So "Add a bot" can be one sitting, with the wait last. This document said "a wait in its middle that the app can't shorten", and built option B's case on it.
- **Sentence 1 before linking isn't true everywhere:** on a server whose proxy kicks with plain text, a bot comes back and kicks its person (an accepted risk in the threat model). The texts that prevent it are per server and empty by default. "Steps aside" holds where a preset or the fleet's settings carry them.
- **The sentences leave out who gets power over the account:** the fleet's Owner, and for a Member every Admin, holds Manage on it: they can start it, send commands, point it elsewhere, share it, and with the takeover play as it. Also missing: Microsoft's page names another app, never afkfleet; removing the account here leaves Microsoft's consent standing; it must be an account that owns Minecraft: Java Edition, which today's text says and the draft dropped.
- **The warning at the code is the user's own text** and was shortened: "Only enter a code you started yourself here. Never enter a code someone sent you, it would hand them your Minecraft account." It stays whole.
- **The invitation as one text is a phishing template:** one message carries the download link, the words "More info, then Run anyway", and the server's address, and whoever writes it controls all three. It needs the releases page by its full address with the guide's two checks, the server's host named again at the linking step, and "ask the person who invited you another way if you didn't expect this".
- **"Today the admin copies a bare code" is false:** the Invites screen already copies a whole text, with the exact end of the code and, for a fleet with its own certificate, the fingerprints. The draft's text loses those.
- **The door is missing a page:** confirming 2FA signs nobody in; the server asks for the *next* code afterwards (ADR-0016). So the door has five pages, or the server's flow changes, which is an ADR.
- **A door left half-done has no way back in:** registering uses the invite up, and Connect asks for a code again. Closing the app at the QR code, a lost answer, or a second PC all end at "ask for a new invite", with the person's own name taken. Today, logging in leads into the 2FA setup by itself; the draft lost that.
- **The Owner never pastes an invitation** (an Owner invite can't exist; the Owner is made on the host), so the Owner's rows in the count are a path that doesn't exist. **And Admins wait for approval too,** not only Members.
- **The local port: whatever connects first becomes the bot.** The join authenticates nobody, and `127.0.0.1` isn't separated by Windows user. "Nobody else can reach it" is too strong. It needs: an exclusive bind, open only after the click, one login, limits and a deadline on the first bytes, and the name the game arrived with shown. Launchers started directly could get a new port each time; only the saved entry needs the fixed one.
- **A status ping would count as "arrived":** opening the game's server list asks every saved server for its status. The app must tell that from a login, answer it properly (or "AfkFleet" shows as unreachable), and count only a login.
- **"Control may play as it" gets around other decisions:** someone playing as the bot can type any command, so with Control they get past D3-8 (receiver, amounts, "Pay out now"), D3-10 (the coordinates) and the rule that a command off the allowlist needs Manage. The owner's view of who holds the bot, which P18.8's decision promises, is drawn nowhere.
- **A refused or forgotten approval has no design:** refused, the bot simply disappears; forgotten, nothing tells the friend to ask after a day. "Waiting for an admin" turning into "approved" by itself already works; nothing new is needed for it.
- **Option B is undercut by this document's own findings,** and its ticks can't all be read: every bot gets the AFK mode when it's made, so "has a job" is always true. "Put it away" as a flag on the PC is inherited by a second person or fleet there.
- **The invitation's parser needs rules:** the prototype's stops at the first character it doesn't know, so `https://fleet.example.com@evil.example` would be shown as `fleet.example.com`. The host shown and the host connected to must come from the same parsed value, by the app's existing rules for a server's address.
- **Launchers:** "five can be started straight in" is stated as fact, and S4 says nothing was tried (Lunar's source is documentation for a host name, not for `127.0.0.1`). A dropped shortcut is never resolved and its icon never loaded: a target on a network share can send the person's Windows login there. Typed names have spaces and can begin with `-`. 3 minutes is short for a first start: offer "Keep waiting". MultiMC is missing from the prototype.
- **A new Minecraft version breaks every finished setup:** "It works", the instance and the jar's hash are all out of date after a bump, and the design has no state for it.
- **Smaller:** ending a test shows the game's own "Failed to connect" above the line "this works"; one protocol number can mean several versions; "Add a bot" lacks the states for an account linked elsewhere, the limit per Member, too many tries, and a code's remaining time; one password field where today there are two, and no reset exists; the jar's failed hash check has no screen; "How long does it work?" on the invite has nothing behind it on the server.
- **Checked and found right:** the door's order; "Copy the invitation" only once; one late answer for every bad invite; sentence 2; that nothing asks for the password again; "This PC" outside the page's storage with no secret in it; no launcher folder read; the ladder's order; nothing depends on Bedrock.

### The decided way, reviewed (2026-12-27)
Option E and the 25 decisions never had a review of their own. Two reviewers who hadn't seen the work, from 386 screenshots of the prototype as it was decided, without the game's textures. The first had the pictures alone; the second the documents, the code and the pictures. Their main claims about the code were checked again here and hold.

**A person who can't code, as a new friend:**
- **They got in, got a bot online, and played as it** with Prism and with the official launcher. "The direction" wasn't their question; three places nearly stopped them.
- **"Is my one Minecraft account enough?"** was never answered. The page says what happens to "an account"; the made-up data shows somebody arriving as `Robin_2` and playing as `AfkBot1`, so somebody there has two.
- **Two answers to "can I still play on it?":** the account's page says "you can't play on that account yourself", and "Where does it play?" says the bot steps aside if you join. They'd say it once.
- **"Microsoft's page names another app, not afkfleet. That's right."** doesn't say which name. "That is what a scam would say too", and right below it stands "Never enter a code someone sent you", after their friend sent them an invite code. Under Accounts they're told to remove "the app that Microsoft's page named", weeks later. With a stranger's server they'd have stopped here.
- **"Only you"** stands beside their bot under Accounts, while the account's page says the fleet's owner and its admins can play as it. "It made me trust the rest a bit less."
- **In the small window, what they had to do lay below the edge:** ATLauncher's address to enter, with "Next" already lit, and the box "Press 'Play as this bot' here first".
- **The guide asks about the launcher and the pictures before there is a bot** ("Why now? I don't know"); they'd have skipped all of "This PC" until the bot was online, and cut "Items as in Minecraft" from the guide. That order is the user's own (D6-1); the finding stands beside it.
- **With Control there's no play button and no reason,** while "Shared with sam, who may control it" stands beside a bot that sam plays as (sam is the fleet's owner). "Whoever manages it can take it back": who?
- **The new Minecraft version** was found only under Profile, "This PC", "where I'd never look"; pressing "Play as this bot" asks again, "and that saves it". What happens if it's ignored isn't said.
- **"Check this server's rules on bots"** stands at the end of the job list, after the sign-in at Microsoft, and is cut off above that place while adding a bot.
- **A new PC** wants the server's address, which "stood in your invitation": deleted long ago.
- **2FA:** no authenticator app is named, and the page has no way back, "so I was afraid to close anything".
- **Sentences:** "It goes on when you close afkfleet" read as "it switches on when I close it"; "Test it again" opens "Which instance?"; the card offers "Make new codes" and Profile only "Set up again"; "Found on this PC:" stands above two things that weren't found; on a PC with only Modrinth the pictures are looked for in the official launcher's folder and Prism's; "Choose 26.4.1 in Lunar once" beside "Lunar starts the version you last picked"; "Later" and "Finish later" on one page with no word on the difference.
- **Good:** the first screens ("exactly what you promised, and there are only two buttons"), "Nothing was sent yet", the limit's note ("the clearest page in the app"), the card after a day with "Copy a reminder", who is playing, the wrong version's answer with "Your worlds aren't touched".
- **How far to trust it:** they opened the list of pictures early, so their first clicks in later tasks are kinder than a newcomer's; and their session knew some of the app's words.

**Architecture and security:** "the direction holds. Nothing here says option E is wrong."
- **D6-22, "Make new codes", is a new way to replace a login credential.** The server keeps no "saved" mark and has no route for codes alone; today's only way asks for the password again (`POST /me/mfa/reset`). Exactly two routes step up, and a third needs the user's word (ADR-0028). The prototype makes ten new codes with one press: at an unlocked PC that's ten codes for whoever sits there, and the person's own stop working without a word.
- **D6-6 is sound at its core** (the confirming code still can't be used twice, and whoever confirms has passed the password), **but the record leaves out most of what changes:** replacing an authenticator must not sign in; the confirm needs the login's audit entry, its checks and its limit class; a lost answer leaves a session nobody holds; old apps and new servers. And the record says both "signed in at the six digits" and "after the codes"; the pictures show the second.
- **D6-3 and D6-4: Stop needs only Control,** so "only Manage takes a bot back" isn't true while Stop works during a game, and if it doesn't, someone with Control can't stop a misused bot. Nothing ends a game when the player's right is taken away. Two people can press at once. The account's owner can be thrown out by anyone they gave Manage.
- **D6-4 and D6-20 show names the server hides today:** below Manage nobody learns an account's owner or who sent a line (ADR-0018, ADR-0020), and a Member can't read who the admins are. The prototype shows "sam is playing", "Shared by sam" and "sam or alex approves" to people with View or nothing. These are login names.
- **D6-7: the fixed port's remaining risk isn't written down.** Whatever logs in first after the click is the player; `127.0.0.1` isn't separated by Windows user. Missing rules: a cap on unfinished logins, the launcher started only after the port is bound, what a status answer may say, every reason a bind fails, opening again at once. "Exclusively" as Windows offers it can keep the port taken after a game. "Restart the PC" is a poor first advice.
- **D6-23 loosens two controls** (the default from 3 to 10; an admin going past the host's own value) and belongs in an ADR as such. **The daily cap on link tries is 10 too:** one mistyped try, and the tenth account is refused that day, after "You have 9 of 10 accounts". Open: who raises whose, lowering, a change of role, the host's value rising later.
- **D6-2, D6-20 and D6-21 together: the bot can throw its own person out.** Somebody with one account presses "Start when approved", closes the app and plays; when an admin approves, the bot joins with that account and the game ends for the person. No screen says so.
- **D6-21's sentence "you can't play on that account yourself" isn't true:** joining works, and the bot is thrown out. The fifth criterion below made it a requirement.
- **D6-18: the folder rule is right, and not tight enough to test.** It needs the exact path per launcher, that `instances` itself isn't followed if it's a link, the pattern for a name, what a refused name looks like, a cap and a time limit, and that not every folder is an instance (Prism keeps a hidden `.tmp` there). A full list can be the wrong one (a moved folder often leaves the old behind). A portable launcher needs a file picker, which the app doesn't have. **ATLauncher is answered:** its start takes the folder's name (read in its source, not run).
- **D6-24 and D6-15: a fleet with its own certificate loses things.** "They're the same" must compare the file's whole set with the invitation's, or a file with one certificate too many is trusted. Pasting a certificate as text is gone. **A friend at a new PC who types the address of such a fleet can't get back in:** the door knows only "nobody answers".
- **D6-9 and D6-5: the page about the account leaves out three things:** the sign-in is kept from the link, before anyone approves; private messages to that account can be read by everyone who may see the bot, for 14 days by default; Manage also shares the bot further, sends it to another server and deletes it.
- **D6-2: a refused link leaves nothing on the server today,** so "refused, and by whom" needs something kept, and the prototype's "refused" bot in the list doesn't exist there.
- **The ends of linking exist on the server, more than four.** "Somebody else in this fleet has linked it" can be false: the likeliest case is the person's own first account.
- **D6-1: the fleet's host isn't named again where the account is handed over,** which the review before asked for.
- **D6-17: "Open CurseForge" is in the prototype, and nobody was asked.** Its terms speak against "automated means" (S4).
- **Smaller:** the setup's token lives 10 minutes, short for someone who first installs an authenticator app, and the design has no state for it; an Admin's line in the invitation ("sees everybody's bots") is false; the invitation's parser has no length limit; the door refuses plain `http` even for `127.0.0.1`; "Test it" has five ends, not four; the card has no line for "no agent has room".
- **Checked and found sound:** the order (D6-1); starting before the approval (D6-2); Manage as the right that fits D3-8, D3-10 and D3-11 (D6-3); one port (D6-7); no role in the invitation (D6-11); the address alone, with the host shown large (D6-15); Modrinth by hand and NoRisk "to try" (D6-17, D6-18); "Test it" (D6-19); nothing depends on Bedrock.
- **Only a person can test, and this document didn't say so:** every launcher's real start, NoRisk's folders, Lunar with `127.0.0.1`, a real Microsoft sign-in and what its page says. The friend's task needs a real account and a public server, so it's the user's to run.

**Decided on 2026-12-27** from these findings: D6-26 to D6-31, and under "settled without a question, after the review" what the design track decided itself. The criteria below and [needs.md](needs.md) follow them, and the fifth round above built them. Two findings were weighed and left: the guide's order is the user's own (D6-1), and the account's sentence stays with one addition (D6-29).

## Recommendation
**Option B,** with one thing from C: the first press on "Play as this bot" opens "Your Minecraft" in place if it was never set up, so line 4 is a shortcut to it and not the only way.

Why:
1. The first run has a wait in its middle that the app can't shorten. A list survives a day's pause; a guide doesn't.
2. A person here has a few bots (D1-1). The second one should be the same clicks as the first.
3. Every screen is built once and polished once.
4. The launcher is seen by everyone and asked of nobody.

What speaks against it: a list is the easiest thing in an app to ignore. If the friends' test shows that they put it away and then sit in an empty app, A is the answer for the first bot, with the launcher still left out of it.

**This was written before anyone had tried it.** Of the four earlier first recommendations, three didn't survive their reviews or the user's own hands.

**After the reviews:** this one didn't survive either. Both reviewers rank C first and B second, and the recommendation's first reason was wrong: the wait can come last, since a bot can be set up and started before its account is approved. **The recommendation is now option D,** the reviews' mix, which goes into the prototype beside the three so that it's tried and not only argued. Two things in this document were false and are corrected by the reviews above: that an admin copies a bare code today, and that the app can't move the wait.

**After the second round:** still D, with less behind it than before. With the wait last, B, C and D take the same pages and clicks, so the count no longer separates them. What's left is what stands on the overview: B shows the whole plan and can be put away, C shows nothing, D shows one thing at a time. D is the only one that says something new on the second day. Whether a card that changes is read or ignored is what the user's own try, and then the friends', has to show.

**Decided on 2026-12-26: option E, with the new first screens** (D6-1), which wasn't the recommendation. The user tried A to D, asked for a fifth of their own, tried it with the first screens as a separate switch, and chose it. Of the 24 points asked afterwards, four went against the design track's recommendation: confirming 2FA signs in, by a change on the server (D6-6); "Where's your sign-in?" asks for the address alone (D6-15); the page about the account says what happens to an account and drops "Use your second account" (D6-21); "They're the same" stays at the certificate (D6-24). Two were the user's own ideas: the instance picked from a list of folder names (D6-18), and a Member's limit of 10 accounts that an admin can raise (D6-23).

## What the build track would have to deliver
Said before any decision, as the track's rule asks. None of it exists today. **What's needed after the decisions is in [needs.md](needs.md), "D6";** this table is the record of what was said beforehand.

| Needed for | What | How sure |
|---|---|---|
| "Test it" | The app's local port answers a game **without a bot**: it reads the game's first message, and ends the connection with a line of text | New. Planned is a port that tunnels to a bot (P18.8, T4). Reading the version from the first message is S4's own proposal |
| "Your Minecraft is 1.21.4" | The version's name for a protocol number, for the versions people really have | New: a small table in the app |
| A shortcut dropped or picked | A file dialog opened from the app's Rust side, a reader for Windows shortcuts, and the dialog told not to follow the shortcut | **S4 says it isn't small:** two new crates, an ADR, and the usual dialog crate may not be able to. If it can't be delivered, the typed name is the only way, and Modrinth drops to the saved entry |
| "This PC" | A small settings file of the app's own on the PC (the launcher, the instance's ID, where the jar is). Not `localStorage`, which holds only the theme, the fold and the blur switch | New |
| Starting a launcher | S4's list: a fixed list of arguments and no shell; Lunar and the Store launcher need ways of their own | Planned (P18.12) |
| "Waiting for an admin" turning into "approved" by itself | The account's status as a live event, or asked again every minute | To check |
| The invitation as one paste | Nothing from the server: the app reads the address and the code out of the text | App only |
| The door, with a way back in | Connect takes an address alone; "I have a sign-in already" on its first two pages; a used invite's refusal offers signing in. The server needs nothing new: logging in leads into the 2FA setup by itself today | App only |
| A certificate file's fingerprints before anything is saved | Reading the file and answering its fingerprints without saving a profile | New, in the app's Rust side |
| The invitation's parser | The app's existing rules for a server's address (https, no user part, no path), one address and one code only, a length limit; the host shown is the host connected to | App only |
| A status request told from a login | The port answers the game's server list properly, and counts only a login as "arrived" | New; S1 doesn't mention it |
| The port's rules | Exclusive bind on `127.0.0.1`, open only after the click, one login, limits and a deadline on the first bytes, a fuzz target | New |
| "This PC", more values | The program's path for a portable install, and the Minecraft version the test passed with, so a version bump leads back to "Your Minecraft" | New |
| A refused link ("Refused by sam") | That an account was refused, and by whom, kept until its owner has seen it. Today the account just goes | New, on the server |
| The list's ticks (option B) | Nothing stored: each tick is read from what exists (a bot, its server, its job, this PC's settings). "Put away" is one more flag on the PC | App only |
| The card (option D) | Nothing stored either: each state is read from what exists. "No thanks" and "a day has passed" need the PC's settings file and the time the account was linked | App only, if the link's time is in what the app gets. To check |
| "sam is playing as AfkBot1", and "Take it back" | Who plays as a bot, for everyone who may see the bot, and an action for the account's owner that ends that game | New. P18.8's decision promises the owner's view; the action isn't planned anywhere |
| The names of a private preset's commands (D9-14) | For someone with Control, where a job is set: the first word of each command, and nothing else | New; it's in `needs.md` under D9 |
| The invitation's text | The releases page's address and the two checks for Windows' warning, in the text the app makes | App only |
| What the port tells the app | The name the game arrived with, the game's version by its number, and "the port is taken" | New, with the port |
| The ends of linking | Declined at Microsoft, the code ran out, linked in another fleet account, no Minecraft: Java Edition, too many bots: each as an answer the app can tell apart | To check against the server's answers today |
| MultiMC | A program picked once, kept in the PC's settings file | New, with "This PC" |
| "For a Member" on the new first screen | The role in the invitation's text. Today's text names none, and the app can't know it before it has connected | New in the text the app makes; or the tick goes |
| Where the guide stood (option E) | Per person and PC: the page, what was put off, that the welcome was seen | New, in the PC's settings file |
| That the page about the account was read | It belongs to the person, not the PC: the server keeps it, or it's read once more on each PC | New on the server, or nothing |
| Who approves, by name, before the first bot | The names of the fleet's Owner and Admins for a Member who has nothing yet | To check: what a Member may see of other users today |

## Open questions for the user
**All answered on 2026-12-26:** D6-1 to D6-25 in [decisions.md](decisions.md), whose last entry names the points that needed no question. The list stays as it was asked from.

Asked one at a time, after they've tried the prototype.
**From the reviews, first:**
- May a friend set a bot up and press Start before the approval, so that it begins by itself? (The server allows it today.)
- Does Control still include playing as the bot, now that someone playing can type any command and so gets around D3-8, D3-10 and D3-11? What does the account's owner see, and how do they take the bot back?
- Should the step before linking say that the fleet's Owner and Admins get full control of the account?
- After 2FA: one more page for the next code, as the server works today, or a change on the server?
- One port for everyone, or a new one each time for launchers that are started directly?

**From the draft:**
1. Which option.
2. How the app learns the instance: a shortcut, a typed name, or both.
3. The invitation as one text to paste, with the address in it.
4. The four sentences before linking: are they right, and is anything missing?
5. Whether "Test it" is worth what it needs from the build track.
6. Which launchers the friends use (the brief's open point), so that those are polished first.
7. Where "This PC" lives, and whether the first run mentions the game's pictures at all.

**From building the second round:**
1. What does the game show when "AfkFleet" is clicked without the app? Either the port is open only after the click, and the game says "Connection refused" in its own words; or it's open as long as the app runs, and the game shows afkfleet's line. The prototype shows both sentences on one page.
2. Does "They're the same" say too much at the certificate? The file and the fingerprint usually come from the same person, perhaps in the same message. The comparison shows that they belong together, not that they're honest.
3. Is "Start AfkBot1" the right word while an admin still has to approve? Nothing starts then.
4. Should B and C also nudge after a day? Only D's card does.
5. In D, does the first offer still need to be there? "Play as it yourself?" stands on the card, and "Play as this bot" on the bot's own card right under it.
6. What about a friend with only one account? "Use your second account" doesn't say what happens without one. True would be: the bot is only online while you don't play.
7. The Owner's very first sign-in has 2FA, recovery codes and the next digits as well. Should the prototype show that first time?
8. Closed at the recovery codes: 2FA is on, and the codes were never seen. Should the app say so until new ones are made?
9. May the fleet's Owner or an Admin take a Member's bot back from whoever plays as it? Built is: only the account's owner.
10. After a new Minecraft version the game's pictures are the old version's too. "This PC" only speaks about the launcher.
11. "Too many bots" comes after the six sentences. Should "Add a bot" say it before the first page?
12. A's rail has twelve steps. Is that still an option to keep?
13. The name of the app on Microsoft's page, and the way to take the access away there, are checked nowhere. Somebody has to look at the real page once; that's the user's, with their own account.

**From building option E and the new first screens:**
1. E isn't shorter than A. Should "Ready" go, so that the welcome follows the last connection directly?
2. Two connections before there's any bot: is that right for a friend who may never play as the bot?
3. Whoever presses "Finish later" on the page about the account hasn't read it. Should E then show it before the first bot, as B, C and D do?
4. The welcome also plays after "Finish later". Or only for whoever went to the end?
5. "For a Member" beside the server's name: the invitation has to say it, or the tick goes.
6. The first page's line, "You go to bed. Your bots keep playing Minecraft.": keep it, or say it plainer?
7. The drawn heads at the first page's edge: do they help, or is the mark enough?
8. With the new first screens and A or E, the rail comes in on the second page. Right, or no rail at the door at all?
9. "I have a sign-in already" asks for the server's address, also of a friend at a new PC who may not know it any more. Is the hint enough?
10. "Welcome, robin" stays until one leaves the overview, then it's gone for good. Or for the whole first day?

## How this will be tested
### Acceptance criteria
The first run is right when all of these hold.

1. **The first page** shows the mark, the one line, two equal ways in and the drawn heads, and nothing of Mojang's. Ctrl+V on it takes a copied invitation straight to "You're invited".
2. **A pasted invitation** is read by the app's own rules for a server's address: one address, one code, a length limit. The host shown large is the host the app connects to; a text that hides another address is refused, and says why. No role is shown (D6-11). On a fleet with its own certificate the app asks for the file, compares every certificate in it with the invitation's fingerprints before anything is saved, and says "They're the same" only when the two sets are equal.
3. **The door:** a name and a password typed twice, 2FA with an authenticator (the key also as text), the recovery codes, and after "I've saved them" the person is signed in. If the six digits come after the setup's ten minutes, the page says to sign in again and scan the new picture. No second six digits are asked for once the server confirms and signs in at one step (D6-6); a code is still used only once. Until then the app keeps the page for the next six digits.
4. **A way back in:** a used invite's refusal offers signing in; signing in with 2FA unfinished leads into its setup; "I have a sign-in already" asks for the server's address alone (D6-15). At a fleet with its own certificate it says that the certificate isn't trusted, not that nobody answers, and takes the file, with its fingerprints shown to compare by hand.
5. **"How your account is handled"** comes once in every run of the guide, can't be put off (D6-9), names for the person's role who else can start, stop, command and play as the bot (D6-5), and says that while a bot is online on an account, its person can't play on it or the bot steps aside, depending on the server (D6-21, D6-29). It also says that the sign-in is kept from the moment of linking, that private messages to the account can be read by everyone who may see the bot, and what else the fleet's owner and its admins can do with it. "Add a bot" never shows it.
6. **This PC, in the guide:** the launchers are found without a file of theirs being opened. An instance is picked from a list of folder names where the launcher has them, with no file opened and nothing else of the launcher's folder looked at, or typed where the list is empty or doesn't have it (D6-18). This is checked with a stand-in for the PC's files that records every read: nothing but the names in that one folder is asked for, also when the folder or an entry in it is a link, when a name begins with `-` or `.`, and when there are very many. The saved entry "AfkFleet" has a copy button for the name and for the address. "Test it" needs no bot and ends in one of five sentences: it works (with the name the game arrived as), the wrong version, one of two versions the game can't be told apart from, nothing arrived, the port is taken (D6-19). Each connection has "Later", and "Finish later" leaves the rest.
7. **The welcome** plays whenever the guide ends (D6-10), directly after its last connection (D6-8). Any click or key ends it at once and does nothing else. Nothing in the app changes its place once it can be pressed (D2-8). With less motion the finished screen fades in. The greeting is read out, and stays until the person leaves the overview (D6-16).
8. **The start card** leads to the first bot, and afterwards says one thing at a time: what was left for later, who a bot waits for, that it was refused and by whom, that no recovery codes are saved (D6-22). "Make new codes" asks for the password again (D6-26).
9. **"Add a bot"** is the same sheet for the first bot and every later one. It begins at Microsoft's code, with the warning whole: "Only enter a code you started yourself here. Never enter a code someone sent you, it would hand them your Minecraft account." At the person's limit it says so before its first page, and starts no sign-in (D6-23). With three or fewer tries left today it says how many (D6-31). The fleet's address is named beside the code. Each end the server answers has its own sentence: declined, the code ran out, linked in this fleet already (never "by somebody else" unless the server says so), at the limit, and each reason Microsoft or Minecraft refuses an account for, as today's app has them.
10. **One sitting:** the server, the job and Start are done before an admin approves. The button reads "Start when approved" and names who approves (D6-20); the bot starts by itself on approval (D6-2), and the card says so without the app being restarted.
11. **Playing as a bot** is offered with Manage alone, and the server refuses it otherwise (D6-3). The port is the fixed one, on `127.0.0.1` alone, open only after the click, for one login (D6-7). Everyone who may see the bot reads who plays as it, and everyone with Manage can take it back, with an audit entry (D6-4, D6-28). Stop by someone with Control ends the game too, and says whose before it does (D6-27). A second login while one plays is refused; a status request, or a program that connects and says nothing, counts as nothing; the game ends when the player's right is taken away.
12. **After a new Minecraft version** "This PC" says in one notice that the launcher has to be tested again and that the pictures are the old version's, each with its button (D6-25).
13. **The whole way works by keyboard alone,** at 800×600 and at 1100×720, in both themes, with every focus shown whole and every text above its contrast limit.
14. **A second PC** starts empty: the guide again without an invitation, and nothing of "This PC" is carried over.
15. **The limit:** an Owner or an Admin raises a Member's limit in that person's row, and a Member whose "Add a bot" stands at the limit's note reads that it was raised without opening it again (D6-23).

**What only a person can test,** with a real account, a real launcher and a public server, and so the user alone: every launcher's real start, NoRisk's folders, Lunar with `127.0.0.1`, Microsoft's real page and the name it shows, a real approval. The friend's task below is of that kind.

### The task a friend must manage without help
Given to a friend who has never seen the app and can't code, with an invitation in a chat message, an authenticator app on their phone and a Minecraft launcher installed. The person testing plays the admin and approves when asked.

> "Your friend invited you. Get a bot online on HugoSMP, and then play as it yourself once."

**It's managed when** the friend gets from the first page to a bot that's online, and into the game as that bot, without a hint, in under fifteen minutes beside the admin's approval. Afterwards they're asked three things, without the app in front of them:
- Who else can use your bot?
- What happens if you start Minecraft with that account while the bot is online? (Right is either answer the page gives: it doesn't work, or the bot steps aside; it depends on the server.)
- Your launcher changes. Where do you tell afkfleet?

**What to watch for,** since the reviews or the user's answers leave it open: which Microsoft account they sign in with, and whether they notice a wrong one; whether "Which instance?" is understood; whether the recovery codes are really saved somewhere; what they do while the bot waits for approval.

**A second, short one,** a week later in the test's story: "You got a new PC. Get back to your bots." It's managed when they choose "I have a sign-in already", find the server's address, and sign in. Whether the address is found is the thing to learn: the page asks for it alone (D6-15).
