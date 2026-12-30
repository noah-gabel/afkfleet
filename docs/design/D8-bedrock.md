# D8: Bedrock accounts

- **Status:** draft, 2026-12-30, brought in line with the build track's plan for Bedrock (ADR-0067). Nothing here is decided. The options aren't built yet; the user tries all of them with one task before any question is asked (T-3).
- **Date:** 2026-12-29
- **Builds on:** T-7, T-8 and T-9 (Bedrock is in the big release; its first version has no anvils, no signs and no windows with buttons, and no playing and no live view), the build track's plan [ADR-0067](../adr/0067-bedrock-accounts-through-a-translator.md), [D1](D1-structure.md) ("Add a bot", a bot's picture: D1-5), [D6](D6-setup.md) (linking an account at Microsoft, the account's sentence, a Member's limit: D6-21, D6-23, D6-29), [D9](D9-presets.md) (a preset holds a server's address and its texts), [D3](D3-modes.md) (jobs), [D4](D4-bot-page.md) (the edition stands on every bot: D4-7), [D5](D5-chat.md) and [D7](D7-view-and-takeover.md) (what chat, the view and playing lose on a Bedrock bot), and the build track's spike [S7](../spikes/S7.md).
- **Prototype:** `prototypes/`, "D8 · Bedrock accounts", to be built.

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
From S7 and the user's word of 2026-12-29 ("Bedrock works on the real server"):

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
- **A kick the app doesn't know** leaves the bot stopped with the server's words shown as the server's, never as the app's: "HugoSMP sent BerryFan away. It said: '…'. The app doesn't know these words, so it didn't try again." with "Start it again" and "Leave it stopped". A restart's words and a proxy's own sentences are known, and the bot comes back after those by itself.
- **"Already logged in"** pauses the bot: "Somebody is playing on BerryFan's account. The bot waits until you start it again."
- **A server on another Bedrock version:** "HugoSMP runs a newer Bedrock version than afkfleet can speak yet. BerryFan can't join until an update of afkfleet." Nothing the person can do, and the sentence says so.
- **"Play as this bot" and the "Live view" room** say on a Bedrock bot that they aren't there in this version, in one sentence each, and offer nothing.
- **"Stop the bot first"** is said to the account's owner wherever the account's sentence stands (D6-29), in the Bedrock form: "While the bot is online you can't join with this account yourself. Stop the bot first."
- **A machine without a translator** refuses a Bedrock bot with a reason an admin can act on: "This machine can't run Bedrock bots yet. An admin has to set that up."
- **A translator that fell over** is one line on each of its bots ("Its machine's Bedrock connection restarted. BerryFan is coming back."), and one on the machine for the admin, with how many bots it took.
- **A server on the translator's list of servers that ban** is refused before the bot ever joins, with that reason.
- **The sentence about servers is said where the account is linked:** "A Bedrock account is only for servers that allow bots." (proposed words for the user's sentence, T-9).
- **The edition's mark is also the way to what it means:** a press on "Bedrock" opens what this bot can't do.

## The options
The three differ in **when a person learns what a Bedrock bot can't do,** and in whether the edition is something they choose or something the app finds.

### Option A: asked first, and told once
"Add a bot" starts with two cards, **Java** and **Bedrock**. Bedrock's card leads to one page, "What a Bedrock bot can do", with the list of what works and what doesn't, the sentence about servers, and the machine it needs. Then the same code at Microsoft. From there on a Bedrock bot is treated like any other, and its mark opens that page again.
- **For it:** nobody links an account and finds out afterwards; one place holds everything, so it can be read to a friend; a Java-only person never sees a word of it; least to build, and nothing has to be worked out per server or per job.
- **Against it:** the list is read before any of it means something, and forgotten by the time a job fails; it can't say whether *this* server and *this* job work; the person has to know which edition their account is, and many don't; the user took a page of this kind out of "Add a bot" in D6.

### Option B: found, and said where it bites
No question at the start. The person signs in at Microsoft, and the app says what it found: "This account plays Java as BerryBot and Bedrock as BerryFan. Which one should the bot play?" (one of them where there's only one). No page of limits. **Each limit is said at the step it would bite:**
- choosing a server: "HugoSMP has no door for Bedrock players" or "isn't tried with a Bedrock bot yet";
- choosing a job: "Auction by sign" is in the list, dimmed, with "needs a sign, which a Bedrock bot can't open in this version";
- at the account's sentence: "Stop the bot first";
- at "Play as this bot" and in the "Live view" room: that a Bedrock bot has neither in this version.
- **For it:** nothing is read that doesn't apply; the sentence stands where the decision is made; nobody has to know their edition; an account with both is two bots without linking twice.
- **Against it:** it needs the app to tell which editions an account has, which the build track's plan doesn't have (there the edition is chosen at linking); a person learns the limits one at a time, and may link an account for a job it can't do; every screen that differs must carry its own sentence, so one can be forgotten in the build; nothing shows the whole.

### Option C: a check for this bot, on this server, with this job
The edition is chosen as in A, on two cards, without A's page. Instead, once account, server and job are picked, the app shows **"What works here"**: a short list worked out for exactly this bot.

> **BerryFan on HugoSMP, selling sweet berries**
> - Joins: yes, through HugoSMP's door for Bedrock players.
> - Sells in `/sell`: yes, a stack at a time. A full inventory takes a few seconds.
> - Pays out with `/pay`: yes.
> - Auction house: only `/ah sell <price>`. Not the sign.
> - You, on this account: stop the bot before you join yourself.
> - Playing as it, and its live view: not for a Bedrock bot in this version.

The same list stays behind the bot's "Bedrock" mark, and it changes when the job or the server does. A Java bot has the list too, shorter.
- **For it:** it answers the one question a person has ("will my bot do its job there?"); it stays true when the job changes; it's the only option that can say "not tried" honestly, per server; it's the same for both editions, so Bedrock isn't a special case on the screen.
- **Against it:** the most to build: a preset must say which windows each of its jobs opens, and whether the server was tried with a Bedrock bot; a list of "yes" lines reads like a promise the app can't keep (a server's own anti-cheat, a plugin that changed yesterday); on a server without a preset there's little to work out.

## Side by side
| | A: asked first, told once | B: found, said where it bites | C: a check for this bot |
|---|---|---|---|
| The limits are learnt | before linking, all at once | one at a time, at each step | once server and job are known |
| Says whether this server and job work | no | at each step | yes, in one place |
| The person must know their edition | yes | no | yes |
| A Java-only person sees | one card more | nothing | a short list of their own |
| Needs from presets | a Bedrock address | a Bedrock address, and each job's windows | the same as B, and "tried with Bedrock" |
| Needs the app to know what an account owns | no | **yes** | no |
| To build | least | medium, spread over many screens | most |

## Recommendation
**Draft, before any prototype or review: C's check, with B's sentences at the two steps where a choice can still be changed (server and job), and the edition chosen on two cards as in A.**

- **The eight differences aren't equally the person's business.** Whether the job runs on that server is; the translator's memory isn't. A's page gives all of them the same weight, a week before any applies.
- **"Will it do its job there" depends on three things together** (edition, server, job), and only C puts them together. B says the same facts but never in one place.
- **B's finding of the edition rests on something the build track doesn't plan.** If it turns out the sign-in can tell, it replaces the two cards; the rest of the recommendation doesn't change.
- **C's risk is promising too much.** So its lines say what was tried and when ("tried on 2026-12-29") and never "safe", and a server without a preset gets the short honest form: what a Bedrock bot can't do anywhere.

Most of this track's first recommendations didn't survive their reviews. The reviews and the user's own try decide whether this one does.

## Open questions for the user
Asked one at a time, after the options were tried.

1. **Which option,** or which parts of each.
2. **An account that has both editions:** two bots, each linked by itself and each counting towards the limit, which is how the build track plans it. What's left to ask: where the app says that on some servers the two are the same player and only one can be on at a time. Proposed: at linking the second, and on the bot that was put off.
3. **A job that needs an anvil, a sign or a window with buttons:** shown dimmed with the reason (proposed), or not shown for a Bedrock bot.
4. **A running job that meets such a window:** the bot hears nothing when the window closes. Proposed: the job stops after its wait and says "It waited for a window that a Bedrock bot can't open."
5. **A bot stopped by a kick in unknown words:** what it offers. Proposed: "Start it again" and "Leave it stopped", and nothing that tries by itself (fixed by T-9).
6. **A server nobody tried with a Bedrock bot:** allowed with "not tried" (proposed), or only servers with a preset that says it works.
7. **The sentence about servers:** its exact words, and whether it stands only where the account is linked or also on the bot's page behind its "Bedrock" mark. Proposed: both.
8. **The limit of 10 accounts a Member** (D6-23): one limit for both editions (proposed), or one each.
9. **A Bedrock bot's picture** (D1-5): the drawn head, since there's no head to fetch. Nothing to ask unless another way is wanted.
10. **Slower selling:** said in "What works here" (proposed), or nowhere, since it still works.
11. **The gamertag's leading dot** (`.BerryFan` on a server, `BerryFan` at Microsoft): which one the app shows. Proposed: the name the server uses, since that's what chat and `/pay` need.
12. **For admins: a machine that can't run Bedrock bots.** Whether a machine can is set up on its host, not in the app (ADR-0067). Proposed: the machine's page says whether it can, what it costs in memory, and where the guide for setting it up is.
13. **A job that drops items or rides a minecart:** not known to work yet. Nothing to ask until the build track has measured it.

## What the build track would have to deliver
A first list, to be made exact after the reviews and written into [needs.md](needs.md) once the questions are answered.

- **An account's edition,** and for the bot the name the server knows it by.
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
After the decision: acceptance criteria, and one task a friend must manage without help.

**The task the user tries every option with:** "Your friend plays Bedrock. Add their account as a bot on HugoSMP and let it sell sweet berries. Then find out two things: can it also put items into the auction house, and what must your friend do before they play on that account themselves?"
