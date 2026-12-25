# D6: setup and launchers

- **Status:** draft for review. Nothing here is decided except what [decisions.md](decisions.md) lists.
- **Date:** 2026-12-25
- **Builds on:** [D1](D1-structure.md) (the column, "Add a bot", Connection reachable before signing in), [D2](D2-look-and-motion.md) (sheets for choosing, inline for confirming), [D3](D3-modes.md) (a job in a few steps), [D9](D9-presets.md) (D9-3: "Where do your bots play?" only says where the first bot will play), and the build track's spikes [S4](../spikes/S4.md) (the launchers) and [S1](../spikes/S1.md) (the takeover).
- **Prototype:** the options below, clickable, inside the decided structure and look, on the design track's local branch.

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
- **Anyone with Control may take over a shared bot** (the user's decision for P18.8).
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

## Side by side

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

**Not measured:** the contrast of D6's screens. The check was stopped when the PC ran out of memory, and waits for the user's go.

## Recommendation
**Option B,** with one thing from C: the first press on "Play as this bot" opens "Your Minecraft" in place if it was never set up, so line 4 is a shortcut to it and not the only way.

Why:
1. The first run has a wait in its middle that the app can't shorten. A list survives a day's pause; a guide doesn't.
2. A person here has a few bots (D1-1). The second one should be the same clicks as the first.
3. Every screen is built once and polished once.
4. The launcher is seen by everyone and asked of nobody.

What speaks against it: a list is the easiest thing in an app to ignore. If the friends' test shows that they put it away and then sit in an empty app, A is the answer for the first bot, with the launcher still left out of it.

**This was written before anyone had tried it.** Of the four earlier first recommendations, three didn't survive their reviews or the user's own hands.

## What the build track would have to deliver
Said before any decision, as the track's rule asks. None of it exists today.

| Needed for | What | How sure |
|---|---|---|
| "Test it" | The app's local port answers a game **without a bot**: it reads the game's first message, and ends the connection with a line of text | New. Planned is a port that tunnels to a bot (P18.8, T4). Reading the version from the first message is S4's own proposal |
| "Your Minecraft is 1.21.4" | The version's name for a protocol number, for the versions people really have | New: a small table in the app |
| A shortcut dropped or picked | A file dialog opened from the app's Rust side, a reader for Windows shortcuts, and the dialog told not to follow the shortcut | **S4 says it isn't small:** two new crates, an ADR, and the usual dialog crate may not be able to. If it can't be delivered, the typed name is the only way, and Modrinth drops to the saved entry |
| "This PC" | A small settings file of the app's own on the PC (the launcher, the instance's ID, where the jar is). Not `localStorage`, which holds only the theme, the fold and the blur switch | New |
| Starting a launcher | S4's list: a fixed list of arguments and no shell; Lunar and the Store launcher need ways of their own | Planned (P18.12) |
| "Waiting for an admin" turning into "approved" by itself | The account's status as a live event, or asked again every minute | To check |
| The invitation as one paste | Nothing from the server: the app reads the address and the code out of the text | App only |
| The list's ticks (option B) | Nothing stored: each tick is read from what exists (a bot, its server, its job, this PC's settings). "Put away" is one more flag on the PC | App only |

## Open questions for the user
Asked one at a time, after they've tried the prototype.
1. Which option.
2. How the app learns the instance: a shortcut, a typed name, or both.
3. The invitation as one text to paste, with the address in it.
4. The four sentences before linking: are they right, and is anything missing?
5. Whether "Test it" is worth what it needs from the build track.
6. Which launchers the friends use (the brief's open point), so that those are polished first.
7. Where "This PC" lives, and whether the first run mentions the game's pictures at all.

## How this will be tested
Written once an option is approved.
