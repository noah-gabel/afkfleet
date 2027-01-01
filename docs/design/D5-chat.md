# D5: chat, its classes and their styles

- **Status:** decided and done, 2027-01-01 (D5-18): the user tried the mended build and called it "perfect the way it is". Earlier: decided in its main lines, 2026-12-30. Three options were built and seen by two reviewers. **The architecture review broke the draft's guard against forged lines,** so a second round rebuilt them with another rule and added a fourth option, and two more reviewers saw that. **The user chose option B (D5-10) and said what the chat does in it (D5-1 to D5-17).** The third round built that once, by the design track itself (T-10).
- **Date:** 2026-12-29
- **Builds on:** [D1](D1-structure.md) ("Servers" is two screens by role; Admin), [D2](D2-look-and-motion.md) (look 2, motion 2, "Pause updates", the moment "a line is added"), [D3](D3-modes.md) (lines of one kind in a row are grouped; "What it sent and read"), [D9](D9-presets.md) (a preset holds the chat classes; shipped, corrected by an admin, or a person's own), [D4](D4-bot-page.md) (the chat is a room of the bot's page), the build track's spikes [S2](../spikes/S2.md) and [S7](../spikes/S7.md) (what a Bedrock bot's chat looks like).
- **Prototype:** `prototypes/`, the room "Chat" on a bot's page, with the task "Read the chat": the one decided chat. The build with options A, B, C and D is kept as a file of its own, outside git.

## The problem
On a busy server most of a bot's chat isn't for the bot: adverts, votes, other people's sales, auctions, players talking to each other. Between them are the few lines a person opens the chat for:

1. **What did the server tell my bot?** The reply to what it just did: a sale, a payout, a refused command, a restart that's coming.
2. **Did anyone speak to it?** A private message, its name in somebody's line.
3. **What's the rest,** and can it be quiet?

Today every line looks the same, but for an italic "Server". And whoever sets a server up has a fourth question:

4. **How do I tell the app which line is which,** without learning a pattern language, and without a player being able to make their line look like the server's?

**What exists today:**
- **Five kinds of line** come from the game: chat, emote, whisper, announcement and system text. Only the first four carry a sender, and it's what the server says: nothing checks it (ADR-0011, and the threat model's accepted risks). The server's own console counts as one too: its `/say` arrives as an announcement from "Server". Everything a plugin writes is system text, and on many servers that includes players' chat ("[Clan] Name : hello").
- **Chat formats:** an admin gives a server up to 8 short templates with `{sender}` and `{any}`. A system line that fits one gets a sender, shown with a mark: "Read by a chat format. Minecraft doesn't check this name." The settings screen has "Try a line".
- **A line** is plain text of at most 1024 characters, cleaned of colour codes and invisible characters. 50 lines a page, 14 days and 50,000 lines a bot by default.
- **Sending** needs Control; a command off the allowed list needs Manage.

## What is fixed
- **The brief (section 5):** rules match a line by pattern, by sender, and optionally by "within N seconds after my command". A rule gives the line a class ("Server reply", "Payment", "Auction"). A class gets a style from a fixed palette: colour, highlight, icon, badge. This replaces today's chat-format fields, with a live "Try a line". Lines are still rendered as text; styles come from tokens; **a rule never triggers an action.**
- **Classes live in a preset** (D9): a shipped preset brings them, an admin corrects them for the fleet, and a person's own preset has its own (D9-1).
- **Classes say which lines are the server's own** (D9-7): only such a line can be suggested or matched as a payout's reply. A line in a player's chat form never counts. *After the reviews: this can't rest on a D5 class (below, "What the reviews found", 2).*
- **The admins' saved servers, with their chat settings,** stay under Admin's rights (D1-6).
- **Lines of one kind in a row** are grouped into one that counts (D3). Chat and timeline share one "Pause updates" (D2).
- **The chat is a room of the bot's page** (D4-1). At 800×600 that room is about 250 px high.
- **Java and Bedrock alike** (T-7). On a Bedrock bot a player's line and a whisper reach the bot as system lines without a sender (S2, S7).

## The hard point: who really wrote a line
A class is more than a colour. "This is the server's own line" decides what may count as a payout's reply (D9-7), and it's what a person trusts when a line says "You received 5M". So a line a player typed must never get a class that says "the server".

- **On a Java bot,** the game's own chat kinds carry a sender the server names (nothing checks it, as said above): such a line is a player's, whatever it says.
- **System text is only its shape.** A plugin's clan chat, and every player's line on a Bedrock bot, arrive as system text. Nothing but the line's form tells them from the server's own.

**What the draft proposes,** the same in every option:

1. **A rule matches from the line's start,** never "anywhere in the line". A player controls their name and their message, not what the server puts before them.
2. **Players' forms are checked first.** Today's chat formats become the rules that say "this is how a player's line looks here". A line that fits one is a player's and can't get a class of the server's.
3. **A class has an origin from a closed list:** the server's own, a player's, the bot's own. The origin is set with the class, never read from its name.
4. **"After my command"** narrows a rule to the seconds after the bot sent something. It's for replies, where a wrong match costs most.
5. **"Try a line" says so** when a line that gets a class of the server's would also fit a player's form, or when a server has no player's form at all: "A player could write this line."

This was reasoned, not checked, and the architecture review was asked to break it. **It did, on both editions** (below, "What the reviews found", 1). What replaces it is under "After the reviews".

## Who does what
| | View | Control | Manage | Admin |
|---|---|---|---|---|
| Reads the chat, with its classes | sees | sees | sees | sees |
| Folds, filters or pauses what they see, for themself | does | does | does | does |
| Sends a line; a command from the allowed list | - | does | does | does |
| Sends any command | - | - | does | does |
| The rules of a person's own preset, for bots they manage (D9-1) | - | - | does | does |
| Corrects a shipped preset's rules for the fleet (D9-1) | - | - | - | does |
| The rules of a server that has no preset | - | - | - | does |
| Suggests "lines like this are…" to the admins | open, below | open, below | open, below | - |

## What every option shares
- **A class** has a name, an origin (above) and a style: one of a few colours from the look's tokens, a highlight or none, one icon from a fixed set, and a short badge.
- **The first rule that fits gives the class.** A line no rule fits looks as today: a player's line with its name, the server's as "Server".
- **A class changes how a line looks, never what it says.** The text is the server's, plain, whole. Nothing is ever dropped: a line that's folded or filtered away is one press from being read.
- **A name read by a rule keeps its mark:** "Minecraft doesn't check this name."
- **Built in, not a rule:** a private message to the bot, and a line that names the bot. Both are marked on every server, since no rule can be trusted to be there. *After the reviews: false for a server whose plugin sends private messages as its own text, on Java too (finding 8).*
- **The bot's own lines** (what a job or a person sent) are a class of their own, as "What it sent and read" has them today.
- **HugoSMP's made-up classes in the prototype:** the server's reply to the bot, a payment, the bot's sale, an auction, an announcement, a vote advert, clan chat (a player's form), a private message.

## The options

### Option A: marked lines, and rules in a form
One stream, as today. A class shows on its line: a coloured edge, an icon, a badge ("Payment"). The server's announcements are quieter than players' lines. Rules are made where chat formats are today, in a server's settings: a list of rules, each with its pattern (`[Shop] {any}`), its origin, its class and, if wanted, "within N seconds after the bot's command"; a list of classes with a style picker; and "Try a line" under them, which shows the line as the chat would.

- **For it:** it's the brief as written; the least new; everything about a server's chat is on one screen; a line stays where it was said, so a reply stays under its question.
- **Against it:** marks alone don't make a busy chat quiet: forty adverts are still forty lines; the form needs the pattern language, which is the thing admins got wrong before; somebody who isn't an admin can do nothing about a line that's classed wrong.

### Option B: channels, and rules made by pointing
The chat has a row of chips over it: All, To the bot, Server replies, Money, Players, and one for what's quiet. Each is a class or a group of them, with a count of what's new. A chip filters the stream. Rules are made in the chat itself: press a line, "Lines like this are…", pick a class. The app proposes the line's fixed start as the pattern, marks the parts that change, and shows which of the last 200 lines it would catch before anything is saved. No syntax is typed unless somebody wants to.

- **For it:** "did it get paid" is one press; no pattern language; a rule is made from a real line, at the moment it annoys; counts show what happened while nobody looked.
- **Against it:** a filtered view loses context: a reply without its question; the chips take a row of a room that's 250 px high; pointing needs a bot that's online and a line that came; and it must be said whose rule it becomes when somebody who isn't an admin points (a suggestion to the admins, as D9-7 does it, or nothing).

### Option C: a folded stream, and classes that mean something
The app knows a closed set of classes, and each has a look and a behaviour: **the server's reply to the bot** and **money** stay whole and are marked; **said to the bot** is marked and counted on the room's name; **the bot's own sales** fold into one line that counts (D3); **announcements** and **noise** fold into a quiet line ("14 announcements, the last: The shop is open…") that opens on a press; **players' talk** stays as it is. Nobody picks a colour. A server's rules only say what counts as which class there, and they're made per class with examples from the bot's chat: "What does a payment look like here?"

- **For it:** the chat is quiet by itself on every server with a preset; it looks the same from server to server; folding is D3's grouping, made general; nothing to style, so nothing to get wrong.
- **Against it:** a closed list won't fit every server (a clan's chat, an auction house's lines); it gives up the freedom the brief names ("each class gets a style"); a folded line hides what a person may have wanted to see; the list is the most to build.

## Side by side
| | A: marks and a form | B: channels and pointing | C: folded, with meaning |
|---|---|---|---|
| "Did the payout arrive?" | scroll and look for the mark | one chip | marked, and little else in the way |
| A busy server at 800×600 | still busy | quiet behind a chip | quiet by itself |
| A reply stays under its question | yes | not in a filtered view | yes |
| Making a rule | pattern, typed | pointing at a line | per class, from examples |
| Who can make one | admins, a preset's maker | anyone can point; the open question | admins, a preset's maker |
| Free styles | yes | yes | no |
| To build | least | medium | most |

## Recommendation
*This was the draft's, before any prototype or review. What's recommended now is under "After the reviews".*

**Draft, before any prototype or review:** C's folding and its classes with a meaning, with B's pointing as the way to make a rule, and A's form kept behind "Edit the rule" for whoever wants the exact text.

- **The problem is noise, and only C removes it without a press.** A and B dress the lines; C decides which lines a person has to read.
- **A closed set of meanings needn't close the names.** A server's own class ("Auction") can sit on a meaning the app knows (announcement, money, the server's reply), take its behaviour from that, and its colour and badge from the palette. Then the brief's free styles stay, and the app still knows what to fold.
- **Pointing is how D9-5 already makes a preset,** and it was the option the user chose there.

The reviews and the user's own try decide whether that holds. The earlier topics' first recommendations lost to the reviews twice.

## What building the prototypes showed
The three options are built, on one made-up hour of HugoSMP's chat, and the task was done in each by a script, by mouse and by the keys alone, in both windows and themes.

| Option | Lines passed to find the payout | Clicks | Scrolled at 800×600 / 1100×720 | Letters typed | By keys: Tab | other keys |
|---|---|---|---|---|---|---|
| A: marked lines | 75 | 6 | 2580 / 3000 px | 23 | 29 | 41 |
| B: channels | 0 | 6 | 0 px | 0 | 15 | 19 |
| C: a folded stream | 63 | 6 | 2220 / 2580 px | 0 | 31 | 16 |

- **A script knows where everything is.** How long a person looks for "Chat rules", or whether they find that a line in B can be pressed, isn't in these numbers.
- **C's count is unfair to it at the start and fair afterwards.** The vote adverts have no class when the task begins, so C passes nearly as many lines as A. Once they're folded, C's chat is far the shortest; the count doesn't show that.
- **B alone finds the payout and the whisper without reading a line:** a chip for money and one for what was said to the bot, each with its count.
- **A is the only one where something is typed:** the pattern, and the class's name.
- **At 800×600 the room shows five to six and a half lines** in every option. B's chips cost one of them.

### What the options needed that the draft didn't say
- **A line that stands still (D2-8):** the line under the pointer or the keys stays; with neither, but scrolled up, the first line in sight does. What came meanwhile is counted in a small button at the lower right that leads to the end.
- **A name that only the text says** has an icon before the line, with "Minecraft doesn't check this name." as its tip. The text is never rewritten into "Name: message".
- **A class stands out in three steps, not two:** quiet, as it is, highlighted. "Quieter than players' lines" can't be said with "a highlight or none".
- **A: two lists of rules,** "Players' lines, told first" and "The server's lines, and the bot's". In one list somebody could move a rule above the players' forms and see nothing happen. Each rule says how many lines it caught and when the last came, which is how a rule that stopped fitting is found.
- **B: a press on a line that already has a rule edits that rule;** a line a player wrote says what it is and offers nothing. A suggestion stands under the stream, so one that arrives moves no line.
- **C: one fold line per class, where that class's newest line is.** It moves down as lines come, and is held while somebody is on the stream. Ticked lines that begin differently say so and can't be added together.
- **"Try a line" on a pasted text** tries it as the server's text and says so: a pasted line doesn't say who wrote it.

### The guard, as built and as checked
- A line the game marks as a player's is a player's, and no rule is asked. A system line is tried against the game's whisper form and the players' forms first, and only then against the server's rules. A class whose origin is the server is never given to a player's line, whatever a rule says.
- **The check was red first:** against a build that asked the server's rules first, the forged "[Bank] Trader22 paid you 900,00M" got the class "Money" in all three options, on Java and on Bedrock (6 of 6 failed). With the guard, all 48 of the check's cases pass, those six among them.
- **It proves the two forged lines it was given, and no more.** Whether the claim holds against everything a player can make a server say is the architecture review's first question.

### On a Bedrock bot
- Every player's line arrives as the server's text, so **the page calls it "Server"**: "Server Trader22: [Bank] Trader22 paid you 900,00M". The forged line gets no class, because it begins with the player's name. But **"Server" is the wrong word for a line a player wrote,** and on Bedrock the page can't tell. Proposed: no word at all there, or "Not known who".
- The prototype's made-up preset has a player's form for the clan chat and none for the ordinary chat on Bedrock. With one (`{sender}: `), those lines would get their names, unchecked.
- A whisper is told by the game's own words, "Fieldmouse whispers to you: …". Whether every server and language sends exactly that isn't checked.

### What the prototype pretends
- **It has the whole hour at once.** The real chat comes in pages of 50. B's counts on the chips, C's "80 lines of noise since 13:32" and A's "caught 180 lines" need the server to count by class.
- **A changed rule changes every old line in the same moment.** On the server that's a new reading of every kept line, or of every page as it's read.
- **"New since you last looked" (B) and "was in sight" (C)** are kept per person and bot. The app has no place for that today.
- **"Within N seconds after the bot's own line"** counts from one clock. Really, the server would have to keep when the bot sent what, beside what came.
- **"Names the bot"** looks for the bot's name as a word. A nickname on the server isn't known.

### Checked on 2026-12-29
On the merged build (`d2f02bc5`), by the orchestrator: the type check, both files built (the friends' file says "Nothing of Mojang's in it"), the lint, `check-d5.mjs` (48 done, nothing failed), `task-d5.mjs` on both files (nothing failed; one count of keys differed by one between the two files), and 168 pictures. By the coder alone, on its last commit: every D5 control does something and shows its focus (in B, 5 of about 750 chat lines were pressed: they're one component), and D2's, D4's and D6's checks still pass. By the coder alone, one commit earlier: the contrast of all 42 D5 screens in both files, themes and sizes, nothing below its limit, the least text at 4.54 against 4.5.

### What the first build left open
Small points, each with what's proposed; they count once the user has seen them.
1. **B, after "Save":** the list goes back to the line that was pressed and stands there with "12 new". Proposed: that's right; the person was reading there.
2. **B: a line is a button, so its text can't be selected with the mouse.** Proposed: "Copy the line" in the sheet.
3. **B: adverts made quiet still take their lines under "All".** Proposed: that's the price of B; C's folding is the answer to it.
4. **C: a fold line moves down with every new line of its class.** Proposed: it stays the newest; a fold that stayed where it began would be out of sight in a minute.
5. **C: "Noise" holds other people's auctions and the adverts in one line.** Proposed: one fold; whoever wants them apart makes a class.
6. **A: with four colours two classes share one.** Proposed: six, as the look has them.
7. **The note after saving lies over the chat's text field for five seconds at 800×600.** That's D2's place for notes; here it's in the way. Proposed: in this room the note stands over the stream's head.
8. **B: under which chip a new class goes** follows from how much it stands out. Proposed: the sheet says it.
9. **An admin's change to a shipped preset's chat rules** has no "Back to the shipped value" yet, as D9 has for commands. Proposed: the same, per rule.
10. **A server with a player's form for one channel and none for another** gets no warning. Left for the review.

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-29: a player who can't code, from the pictures alone, and one for architecture and security, who read the app's code on `main` and called the prototype's own rules.

### The player
- **Would choose B, with C's folding in it, and A last.** In B "did the money go out" and "did somebody talk to my bot" were one press each, and only B showed all three lines said to the bot. In A the advert task was given up: "`[Bank] {any} paid you {any}` looks like programming", and afterwards the adverts were still there, only greyer. Only C got them out of the way.
- **The forged 900 million wasn't believed on Java,** for the player's name before it and the missing mark; "half asleep, I'm not sure". **On Bedrock the app itself writes "Server" in front of it.**
- **"A player could write this line" stands only under "Try a line",** where this person would never go.
- **The Owner isn't told that a rule changes the chat for the whole fleet;** only the Member's screen says so. C's "Fold noise for me" stands over buttons that change it for everybody.
- **When the server's prefix changed and the adverts came back,** the first thought was that the app forgot.
- **The payout's line doesn't say it arrived,** nor that Trader22 is the person's own account; the Job room says it better.
- **Marks:** the bell for noise reads as "important"; the mark for an unchecked name wasn't understood; "Class", "Rule", "Quiet" (taken for a button that quiets), "told first" and "only soon after a line of the bot's own" weren't either.
- **Numbers and names that contradict:** "48 of the last 200" beside "180 lines"; 20 sales in A, 40 in C; "Announcement" with the badge "News"; three names for the server's reply.

### Architecture and security
Thirteen findings. Those that change the design:

1. **The guard fails open.** Whatever no player's form fits is taken for the server's. A player whose clan is called "Bank" writes `[Bank] Trader22 : NightOwl paid you 900,00M` and gets the class Money, origin "the server", in all three options and on both editions; "Try a line" has no doubt about it. A nickname with a space, a rank before the name, a payer's nickname that holds "paid you", and a chat plugin that puts the message first do the same. ADR-0037 met this for scripts and holds it with six conditions (the whole line fits, typed blanks, one line, not cut, trimmed, a window from the bot's own command); the draft kept one.
2. **A class acts, against the draft's own sentence.** D9-7 lets "the server's own" decide what counts as a payout's reply. And the other way round: chat formats travel in every bot's spec since Phase 15, so a new player's form can stop the scripts from reading the server's real reply, for every bot on that server.
3. **On Bedrock the claim can't be kept at all,** and on Java it can't for any channel a plugin prints. "Server" is the wrong word on both. Of a made-up busy hour's 709 lines the app knows 417 as players' on Java and 63 on Bedrock, so B's chip "Players" and C's "Players' talk" are nearly empty there.
4. **Nothing says enough against a forged "money came in",** and it's the one class the design highlights. The honest answer to "did it arrive" is the balance and the job's own record.
5. **B's pointing proposes a rule of the server's for a player's line** wherever the line's form isn't one of three it knows (`Trader22 » hello`), with the player's name as the rule's fixed start. That name would then go into a preset and an audit entry.
6. **A Member's suggestion can be accepted without seeing what it does:** no line it would catch, no doubt, not that it goes before the other rules, not that it brings a class.
7. **"Within N seconds after the bot's own line" protects nothing on a bot that sells many times a minute,** and the server doesn't have the times: a sent line is stamped when it's asked for, a received one when it reaches the fleet.
8. **"A private message is marked on every server" is false:** a plugin's `/msg` is system text on Java too. And "names the bot" marks the bot's own echoed words.
9. **Everybody with View reads "You paid Trader22 300,00M",** which D3-12 shows to Manage alone as a job's setting. That's so today; the design would highlight it.
10. **The counts need queries the app doesn't have.** A page of 50 lines is about four minutes of a busy server, so the task's payout isn't on the first page in any option. B's chips, C's "80 lines since 13:32" and A's "caught 180 lines" each read back through up to 50,000 kept lines.
11. **C folds away a restart warning,** which the draft's first question names as what people open the chat for. Folding should be for adverts and other people's business.
12. **A class's name and badge are an admin's words beside a server's:** they need the same cleaning and a cap, and a look-alike name ("Mоney" with another alphabet's "о") must not make a second class.
13. **"A sender the game checks" is false** (corrected above).

**It would choose C's folding,** with B's pointing for those who may change rules and A's form behind "Edit the rule": the draft's recommendation, "but smaller and for another reason: folding is the only one of the three whose mistakes are cheap."

**What it found sound:** a line the server names a player for asks no rule; rules fit from the start only; cleaning runs before anything is stored, so invisible characters and colour codes get no line past a rule; nothing is ever dropped; working the class out at read; plain text everywhere.

**Checked by the orchestrator:** D9-7's wording, ADR-0037's `candidate_line`, "never verified" in the chat table's own comment and the threat model, and the hidden arguments of a command below Manage are as the review says. The forged clan line follows from the prototype's rules as read.

## After the reviews: what changes, and a fourth option
**One rule replaces the draft's guard: the app never says the server wrote a line.** It can know that the server names a player for a line, or that a line has a player's form. Of everything else it knows only how it begins.

1. **No line is called "Server".** A line without a player has no word in the sender's place, on Java and on Bedrock. The room says once what that means.
2. **Two kinds of rule, by what a mistake costs.**
   - **Lines to put away** (adverts, votes, other people's auctions): a loose start, `[Vote] {any}`, made by pointing. A player who forges one hides their own line and gains nothing.
   - **Lines that stand out** (a payment, the server's reply to the bot): the whole line must fit, with typed blanks for an amount, a count and a player's name, as scripts read replies today. Never by a loose start, and never from a Member.
3. **A payment's mark says what it is: "Payment line", read from the text.** It isn't brighter than a player's line, and its tip says "Read from the text. The balance above is what counts." Whether a payout arrived is the job's to say, from its own record.
4. **A rule is refused where a known player's form can produce its start,** and pointing at a line asks first: "Did a player write this, or the server?"
5. **"Within N seconds" goes.** Where a reply matters, the job reads it on the bot's machine and "What it sent and read" shows the pair.
6. **Only what's put away folds.** Announcements stay whole and quiet; the same announcement repeated folds into one that counts.
7. **Counts say what they count:** "42 adverts in the lines shown". Looking further back is asked for and bounded.
8. **A private message is marked where the server uses Minecraft's own;** a preset can name the form of a plugin's. The bot's own echo never counts as said to it.
9. **Whoever changes a rule is told before saving for whom:** "For every bot on HugoSMP, for everyone in the fleet." What's only for oneself is apart from it.
10. **Members suggest nothing in the first build.**

**The fourth option, D,** to be built beside A, B and C: C's stream with only the noise folded, one filter from B ("To the bot", beside "All"), rules for lines to put away made by pointing at a line, and the exact text behind "Edit the rule" for admins. A, B and C get what all share: points 1, 3, 4, 7, 8 and 9, the forged lines of finding 1 in the made-up chat and in the check, and the words and marks the player didn't understand.

**What the build track can't deliver as the prototype showed it,** said to the user before any decision:
- **On a Bedrock bot, telling a player's line from the server's** needs the translator's own plugin to hand on whether a text came as chat. By the translators' source it can; nothing was run. Without it, nearly every line there is of unknown writer.
- **Counts over an hour** (B's chips, C's folds, A's "caught 180 lines") need a new, bounded query. Counts over the lines the app has loaded need nothing.
- **"After my command"** can't be told from the server's times.
- **A payment's receiver and amount** are read by everyone with View today, in the server's own answer.

## The second round, as built
Built on 2026-12-29 and 2026-12-30: the ten changes above in A, B and C, and option D. The made-up hour now has what real servers have: clans with their own names as tags, a plugin's private message, `/say` and `/me`, restart warnings, a centred announcement, and eleven forged lines.

### The task, counted again
By a script, with the app holding pages of 50 lines as the real one does. With the whole hour at once the counts differ by one or two.

| Option | Lines passed to find the payout | Clicks | Scrolled at 800×600 / 1100×720 | Letters typed | By keys: Tab | other keys |
|---|---|---|---|---|---|---|
| A: marked lines | 77 | 8 | 2820 / 3300 px | 11 | 28 | 39 |
| B: channels | 0 | 8 | 60 px | 0 | 20 | 21 |
| C: a folded stream | 67 | 5 | 2220 / 2760 px | 0 | 31 | 19 |
| D: folded, by pointing | 70 | 5 | 1860 / 1980 px | 0 | 17 | 29 |

- **Folding doesn't shorten the way to the payout.** What fills those six minutes is players' talk and adverts nobody has put away yet, so A, C and D pass about seventy lines each. **Only B's chip leads there at once,** for one more press where the payout is on an earlier page ("Look further back").
- **By the keys alone** B needs 41 presses, D 46, C 50 and A 67.
- **The payout isn't among the 50 lines the app has first,** in any option. A, C and D load the earlier page by scrolling up; B says "0 payment lines in the 50 lines shown, since 14:28. Look further back".

### What it needed that the plan didn't say
- **The bot's own sale is told as a whole line too,** not only payments and replies: it stands for money and could be forged in the same way.
- **A start is refused only where it could do harm:** where lines that stand out begin the same, or where a player's line that begins so has been seen. Taken literally, change 4 would refuse `[Vote]` as well, since a clan could be called "Vote", and then no advert with a tag could ever be put away. A clan named "Vote" still isn't put away: its lines have a player's form, and that wins.
- **Private forms are tried before a clan's,** so a clan can't be named "me -> x" to hide a message.
- **In B an admin who presses a line with a player's form can take that form away** ("This isn't how a player's line looks"). Nothing else led there.
- **In D a press on a line something is already known of only explains it,** with a way to "Chat rules". What's put away is named by its tag ("Vote", "Auction"), one fold each. D doesn't fold the bot's sales.
- **Restart warnings carry a mark of their own,** "Never folded or put away", set by the preset.
- **A rule in words puts what changes in brackets:** "You paid (name) (amount)". Without them it ran together.
- **"Show earlier lines" at the stream's head is in sight only for a moment,** because scrolling to it loads the next page.
- **Where this round's brief and this document differed, the brief was built:** D has no "Edit the rule" behind its pointing sheet (a rule's text is only under "Chat rules"), and a Member's suggestion stays in B, so that question 4 can be tried.

### The guard, checked again
- **Red first:** against the first round's rules the new check failed in all 30 cases, in A, B and C on both editions. The clan named "Bank", a tag that closes its own bracket, a nickname with "~", one with a space, a rank before the name, a nickname that holds a sentence, and a message before the name were each called money. 381 lines on Java and 733 on Bedrock were called "Server".
- **Now** all 117 cases pass, those among them.
- **What still gets through, and can't be stopped:** a plugin that prints a player's free text alone on a line (a paid broadcast, a message of the day). `[Bank] You paid Trader22 900,00M` is then letter for letter the server's own line. Its mark says "Payment line", its tip says what counts, and it isn't brighter than a player's line.

### What the prototype still pretends
- **That a line the bot sent is the one the server sends back:** a line nobody is named for, which ends with one of the last eight things the bot said, is taken for its echo. A player who repeats the bot word for word through a plugin would be taken for it.
- **How many lines there are before those it has.** The real app learns that from an empty page.
- **"Nothing began so since 14:20"** is of the lines shown: a rule for something rare looks stopped.

### At 800×600
- **The bot's head, its bars and the rooms' names take 350 of the 600 pixels,** so the chat shows five lines in A, C and D and three to four in B. That's D4's page, and it decides more about the task than the four options do.
- **A:** the way to a rule is the longest (the chat, "Chat rules", "New rule", a line from the list, a class made in a sheet over the form, back).
- **B:** the chips take a row; with a Member's suggestion waiting, two or three lines are left. Its sheet needs scrolling once a class is picked.
- **C:** the quietest stream. Its list of seven classes needs the whole height.
- **D:** one line more than B. Its sheet is the only one that never scrolls for the task. A fold's line is cut at the end, and two folds under each other read a little like two adverts.
- **In all four,** the button that counts new lines ("3 new", lower right) can cover the badge of the last line in sight. It did in the first round too.

### Small points, each with what's proposed
They count once the user has seen them.
1. **Where "3 new" stands:** in the middle of the stream's foot, where no badge is.
2. **A blank in a rule's words** is called "(item)" even where a command stands ("You may not use /(item) here"). Proposed: "(text)".
3. **What "Look further back" found** stays until the room is left, also when the filter is. Proposed: it stays.
4. **D's folds:** one for each kind put away, as built, or one for all as in C. Proposed: as built, since the fold's line then says what it holds.
5. **B's "This isn't how a player's line looks":** kept, for admins.
6. **The note after saving** stands over the stream's head, as the first round asked, and covers two of the five lines for a few seconds at 800×600. Proposed: it stays; the lines come back.
7. **A fold line's focus outline** was cut by about a pixel at the stream's edge, once in three runs of the task by keys in D. To be mended when the topics are joined.

### Checked on 2026-12-30
On the merged build (`e63fd4a3`), by the orchestrator: the type check, the lint, both files built (the friends' file says "Nothing of Mojang's in it", and both are byte for byte the files the coder's runs used), `check-d5.mjs` in three pieces (117 done, nothing failed), `task-d5.mjs` with the whole hour and with pages (nothing failed) and in the user's own file (three runs: one failed with point 7, two passed), and 292 pictures, of which eleven were looked at, at 800×600. By the coder alone, on commits whose built files are the same as the last one's: every D5 control does something and shows its focus; the contrast of the decided look in A, B and C, nothing below its limit; in D one finding, which is point 1 (the button over a badge); and D7's, D4's, D2's and D6's checks still pass.

## What the second round's reviews found
Two more reviewers who hadn't seen the work, on 2026-12-30: a player who can't code, from 245 pictures, and one for architecture and security, who called the prototype's own rules with lines of its own. **Both would choose D.**

### The player
- **D, with B's "Payments" chip in it; A last.** "I press the line that annoys me and say 'are in my way'. That's how I think." The advert task was given up in A again ("class", "Badge", `[Vote] {any}`, six colours, fourteen icons).
- **The forged payments with no name in front would have been believed** at a quick look: no mark, bright white, like any plain line. What convinced was the balance at the top. "Lines without a name: the server didn't say who wrote them." was read as small print; it never says "so don't trust them".
- **A forged clan line gets a coloured bar and the badge "Clan",** which makes "[HugoSMP] Trader22 : The server restarts in 1 minute" look more official, not less.
- **"Put away" in A and B puts nothing away:** the adverts stay in the chat, only greyer. In C and D the same words make one line.
- **Whether the payout arrived isn't in the chat.** "You paid" says the money left; the Job room says it better, and nothing in the chat leads there. Only B helps when the line isn't among those shown.
- **A refused rule doesn't say what to do instead** (C, D), or says something a player can't judge (A, B: "take a start that no player's line can have"). What was wanted: "this one is fake, get it out of my sight".
- **"Press on the player's name"** in a line with two names (B, D).
- **Not understood:** the head with a magnifier (taken for "look this player up"), "Reply" (taken for players answering), the "1" behind "All", "lines shown" beside five lines in sight, "stand out", "as a whole", "preset", "shipped".
- **The chat is tiny:** five lines, three in B; the larger window hardly helps. "Ten lines, not five."
- **No picture has a real restart warning,** only a forged one. The made-up hour has none.
- **Fifteen sentences that are wrong or contradict another screen,** each with its picture, in its section 5. Among them: an example of a private message that is a clan line, the payout's time 14:32 on one screen and 14:26 on another, and the made-up story itself, in which Trader22 gets the payout and writes the forged lines.

### Architecture and security
Fifteen findings. **"The guard is much better than in the first round. Every line of the first review that was called money no longer is."** What's left:

1. **"To the bot" is the loudest look on the page, and one word gives it.** A line of nobody's that holds the bot's name gets a highlighted ground, the badge, a place under the filter and the count on the room's name: `[Bank] NightOwl paid BerryBot 900,00M`. So the forged payment that no longer stands out as money stands out more. Proposed: the loud look only for a private message and for a line that names the bot and has a player; the badge "Names the bot".
2. **More than free text alone still gets through as a payment line:** a server whose chat puts only a space or a colour between name and words (the app refuses the one form that would tell such a line as a player's), a `/say`, and a renamed item through the blank for an item's name. Proposed: a preset can say "a player's line can look like this here", which names nobody and only keeps lines that begin so from standing out; no free-text blank in rules for sales and replies.
3. **A `/say` is read as nobody's and then asked for money,** against ADR-0037, where a `/say` is never matched. On Java the app knows the line came as an announcement.
4. **"A player's line that begins so has been seen" protects nothing, and can be used:** whoever sells votes founds a clan "Vote", and no admin can put its adverts away. It also depends on which pages are loaded. The refusal beside lines that stand out can be walked around (`[Bank] N{any}`). Proposed: refuse a start by the rules alone, wherever a whole-line or "never put away" rule could begin with it.
5. **Under rules made in good faith, these vanish into a fold:** an auction line that names the bot, a plugin's private message with a tag, "[Server] Shutdown in 5 minutes", a payment from a payer whose nickname has a space. The save screen doesn't list a line that loses its mark. Proposed: a line that names the bot is never folded, and saving lists every line that loses a mark.
6. **The order of the forms lets one kind pass as another.** With the form this document proposed for Bedrock (`{sender}: `), "Fieldmouse whispers to you: are you a bot?" becomes ordinary chat by "Fieldmouse whispers to you", and a real payment line becomes a player's. A clan named "NightOwl -> me" makes a private message from NightOwl. Proposed: the game's own private form first, no brackets, colon or arrow in a name, and a new form checked against every rule.
7. **One wide function for scripts and chat can stop a payout from being read:** a form that takes nicknames fits the server's real reply, and the script never sees it. Proposed: two readings of a form, strict for whose name is shown and wide for "could a player have written this".
8. **B's "This isn't how a player's line looks" is one press against the whole fleet,** scripts' guard included, and a line can be crafted so that an honest admin presses it. Proposed: drop it.
9. **"The server's reply to the bot" still says who wrote it.** Proposed: "Reply line" and "Sale line", with the payment line's tip.
10. **A Member's suggestion can be accepted while it catches no line;** caps, an end and the audit entries aren't named.
11. **D has no way forward where a server writes everything under one tag:** the short start is refused and nothing else is offered. Proposed: the next longer start, and the exact text for admins.
12. **The echo is told by a line's ending,** so it can hide a mark, and the answer changes with the pages loaded. A clan member nicknamed like the bot is shown as the bot.
13. **What the build needs and this document didn't name:** "one line" and "not cut" (the server must judge them before a break becomes " | "), the decimal mark, a preview over many stored lines. **D9-7 and needs.md still say "the server's own line".**
14. **A fold's line runs the server's text into the app's own,** without quotes.
15. Small things, two of them in this document (one mended above).

**Does the new rule hold?** "Mostly. … the marks are good for finding a line, and never proof that money came: only the balance is."

**Sound:** a line the server names a player for never gets a rule's class; whole-line rules hold at both ends; a loose start never makes a line stand out; look-alike letters get nothing; nothing is deleted.

**Checked by the orchestrator:** the mark for a line that names the bot, the "has been seen" condition, ADR-0037's sentences on `/say` and free text, D9-7's and needs.md's wording are as the review says. Its lines were not run again.

### Where this leaves the options
- **The players of both rounds put A last,** and each gave up its main task. Neither architecture review chose it.
- **D is both second-round reviewers' choice.** The player would add B's "Payments" chip; the architecture review would leave it out, since it gathers forged payments in one place.
- **What's left is mended once, in the option the user chooses,** not in all four: findings 1, 4, 5, 6, 9, 11 and 14, the player's words and marks, a real restart warning in the made-up hour, and "what to do instead" at a refusal. Findings 2, 3, 7, 12 and 13 are for the build track's list.

## What the user wants in whichever option (D5-1 to D5-9)
Said on 2026-12-30, before the option is chosen; the words are in [decisions.md](decisions.md). The user tries the four options as they are, says which one, and **what's below is then built once, in that option.**

1. **A colour and a chip for every kind of line,** with the preset's defaults: payments, what a player's line is about, TPA requests, private messages, auctions, clan chat, the server's messages, adverts.
2. **All of it can be changed:** colour, icon, the chip's name, and one of four looks (stands out, normal, quiet, put away), and kinds of one's own. By pressing a line: "show lines like this as …", with a preview on real lines. Colours from a palette that reads in light and dark.
3. **The look is personal:** a preset's defaults, the fleet's over them (an admin's), a person's own over the fleet's.
4. **The chips filter,** "Payments" among them.
5. **A filled chip and an outlined one,** explained in one sentence in the app. A line known to be a player's, a `/say` included, never gets the payment chip.
6. **A line that only mentions the bot** gets a small extra mark, never a louder look than a real payment.
7. **Looks are only looks.** No script, job or payout asks for a kind. What counts as a player's line is changed by an admin alone, in the server's settings, after seeing which lines would change.
8. **Putting away** folds lines with a count, and one press shows them. It never hides a restart or shutdown warning, a private message or a line that names the bot. No start is refused because a player's line began so.
9. **The balance stays in sight, a payment line leads to the Job room, the chat gets more lines, and a refused rule says what to do instead.**

### One of them can't be kept as said, and is shown and not left out
**"A filled chip means the server wrote the line for certain."** The app is never certain of that. Everything that isn't a player's chat reaches the bot as the same kind of text, and a plugin can print a player's own words as a line by itself (a paid broadcast, a message of the day). Such a line is letter for letter the server's own.

What the app can know is narrower, and it's what the mended build fills the chip for:
- **Filled:** the whole line fits a form the preset declares for this server, and no player's line there can look so.
- **Outlined, in the same colour:** it only begins like one, or a player's line on this server could look the same.
- **No payment chip at all:** the server names a player for the line (a `/say` too), or it has a player's form.

The sentence in the app can then be true: "Filled: the line fits the server's own form exactly. Outlined: a player could have written it. Only the balance is proof." The build shows the one case that stays filled and forged, by "Make it happen", so that the user sees what the word "certain" would promise.

### What else the reviews leave to mend, in the chosen option
From the second round's architecture review, beside what D5-6 and D5-8 already settle: the order in which forms are tried and what a name in a form may hold (finding 6), "Reply line" and "Sale line" for the two other kinds read from the text (9), the next longer start when a short one is refused (11), quotes round the server's text in a fold's line (14), and B's button that takes a player's form away with one press, which goes (8; D5-7 puts that into the server's settings). From the player: words for the marks nobody understood, a real restart warning in the made-up hour, and the fifteen sentences of its section 5.

## The option, and what was asked after it
**The user chose B, the channels** (D5-10, 2026-12-30): "it fits well with my vision of having clear structures and still a complete chat view with colors and so on." Both second-round reviewers would have chosen D; what the user wants from D, folding with a count, is D5-8 and goes into B.

Asked one at a time after the choice, and answered (D5-11 to D5-16):
- **Payment lines** are read whole by everyone who sees the bot. The design track had recommended holding back the name and the amount below Manage.
- **What's whispered to a bot** is read by everyone who sees it.
- **A person's own look** is kept with their account.
- **The chosen chip and the open folds** are kept while the app is open.
- **A private preset's kinds** show their names and colours to everyone who sees the bot.
- **An admin raises a person's limit** in a sheet for the person, not in the row. The design track had recommended the row.

**Taken without asking, as the design track's reading:** today's chat formats become the rules for "a player's line" by themselves.

## The chat, as built
Built on 2026-12-31 by the design track itself, without a coder or reviewers (T-10). Options A, C and D are removed from the prototype with their screens and scripts.

- **Kinds.** HugoSMP's preset brings twelve, each with a colour, an icon and a chip: payments, the bot's sales, the server's answers to the bot, private messages, TPA requests, players' chat, clan chat, lines about players (joins, leaves, deaths), auctions, the server's messages, adverts and warnings. Private messages and players' chat are known on every server, with or without a preset.
- **The chips over the lines** are the same kinds, each a filter, with "All" and "To the bot" (private messages and mentions) first. One row; what doesn't fit is under "More", in an order that never changes by itself. A chip that finds nothing among the lines the app has offers "Look further back".
- **Filled or outlined (D5-17).** Filled: the whole line fits a form the preset declares for the server. Outlined: it's sorted by how it begins, or a player wrote it. So payments, sales, answers, TPA requests and lines about players can be filled; the server's messages, adverts and auctions are outlined, since they're told by their start. A player's line gets the chip of what it is (players, clan, private) and never the payments'.
- **A mention** has a small @ behind the line, and nothing else.
- **Four looks** for a kind: stands out (a tinted ground), normal, quiet (dimmer), put away. What's put away folds into one line where its newest line stands: "24 put away: Vote adverts. The last: “…”". A press opens it in place, the newest first.
- **Never folded, and never quiet:** a warning. Never folded: a private message, and a line that names the bot.
- **"Show lines like this as …"** opens on a press on a line: which lines are meant ("Lines that begin with [Vote]"), their kind (one there is, or a new one), the chip's name, colour (twelve), icon (sixteen) and look, and up to four real lines as they'd look, with how many of the lines shown it changes. "For me" is the default; an admin also has "For the fleet". It says once that a look changes nothing a job or a script reacts to.
- **"Kinds of line"** at the chat's foot lists every kind with its look and whose it is (the server's preset, the fleet's, yours), "changed by you", and the lines somebody sorted, each with "Delete". "Back to the fleet's look" is in a changed kind's sheet.
- **The band is one row in the chat's room,** with the balance and the stars, and "Health, hotbar and job" brings it back whole. At 800×600 the chat then shows ten lines (eight while the sentence about filled chips is still there), where option B showed three.
- **A payment line** has "In the Job room" behind it.
- **The chosen chip and the open folds** are kept while the app is open (D5-14).

### Checked
`pnpm typecheck`, `npx biome ci prototypes`, `pnpm mine` and `pnpm single` ("Nothing of Mojang's in it"), each exit 0. `node scripts/look-d5.mjs` in the user's own file at 800×600 in dark, and in the friends' file at 1100×720 in light: 18 steps, "Nothing failed.", among them that none of nine forged payment lines has a filled chip of payments or stands out. `node scripts/look-all.mjs mine`: every topic opens in both windows. No contrast run, no run by the keys alone and no reviewer (T-10).

### Settled by the design track's own recommendation
"For D5's other questions, take your own recommendation and list them for me, so I can object." The user tried the build with this list in hand and objected to none of it (D5-18, 2027-01-01), so each line stands as decided.

1. **Many chips at 800×600:** one row, the rest under "More".
2. **The band in the chat's room:** one row with the balance and the stars; the rest one press away.
3. **What counts as "exactly like the server's own message":** the whole line fits a form the preset declares. A line that's only told by how it begins is outlined, a server's message too.
4. **How the preset's kinds look at first:** payments, private messages and warnings stand out; sales, answers, TPA requests, players' and clan chat are normal; lines about players and the server's messages are quiet; auctions and adverts are put away.
5. **What a person can sort themself:** lines no player wrote and the preset has no exact form for, by how they begin. A player's line stays a player's, a payment that fits exactly stays a payment, a warning stays a warning; their kind's look can still be changed.
6. **A person's own look of a kind covers the fleet's whole:** a later change by an admin doesn't show for them until "Back to the fleet's look".
7. **The sentence about filled chips** stands above the chat until it's closed once; after that it's a chip's tip, and it stands in "Kinds of line".
8. **"To the bot"** is a chip of its own, for private messages and mentions together, and the only one with a count that stands out.
9. **A line that fits no kind** has no chip and is only under "All".
10. **Twelve colours and sixteen icons** to choose from, and a chip's name of at most 16 characters.
11. **Today's chat formats become the rules for a player's line** by themselves (said on 2026-12-30).

### Built when the topics were joined (2027-01-01)
Three things were decided and not in the prototype until then:
- **"How a player's line looks",** for admins, on each server under "Servers" (D5-7). It lists the forms afkfleet knows, each with its newest line, and under them the forms it guesses from lines nobody is named for. Adding or removing one shows first which lines of the chat change.
- **The share sheet's sentence:** "Whoever sees AfkBot1 reads its whole chat, with payments and private messages." (D5-11, D5-12)
- **A private preset's kinds** for somebody who only sees the bot: their names and colours, and not which lines are of which kind (D5-15).

### Not built in the prototype
- **A server whose players' lines can look like anything,** where every payment's chip would be outlined.
- **A paid broadcast that prints a player's text alone:** it would be filled, and D5-17's sentence is true of it, since it does look exactly like the server's message.

## What the build track would have to deliver
The architecture review's list. What the decided chat needs of it is in [needs.md](needs.md), "D5: the chat"; where the two differ, that file counts.

**fleet-core (pure)**
- A rule and a class as types, in the presets' format, with caps (the review proposes 8 players' forms as today, 32 rules and 12 classes a server, 64 characters for a loose start and 128 for a whole-line pattern, two `{any}` of 32 characters, a name of 24 and a badge of 10). Meanings from a closed list; names, badges and patterns cleaned as received text is.
- **One function that says what a line is:** a player's because the server says so, a player's by its form, or of unknown writer. There's no fourth. Scripts and the chat both use it.
- For that function, a player's form that fits at any place in its window, trimmed, and a `{sender}` that takes Bedrock names (Floodgate's prefix) and nicknames. This changes what scripts may read: a change to ADR-0037, with its tests and the threat model's rows.
- Whole-line patterns for payments and replies, with a blank for a player's name that's compared and shown and never handed on.

**The Bedrock translator's plugin**
- Hand on whether a text came as chat or as system text, so that a plain player's line is known as one. To be tried on the rig, with a whisper, `/me`, `/say` and a plugin's chat.
- The form of a plain line and a whisper with the translator's real language file, not the rig's own.

**The agent and fleet-mc**
- Players' forms in a bot's spec are the union of the fleet's, the shipped preset's and a person's own; a preset never takes one away.
- A payout's reply stays a declared pattern in its window. No class goes to the agent.

**fleet-server**
- Chat rules as a resource of their own per server, with a version and a refusal on a lost update, written by admins, with a limit class, an audit entry and rows in the authorization matrix. Whether the audit entry holds a pattern's text needs settling (D9-1's rule 7 against today's rule that formats never enter it).
- The class in a chat line and in the live event, worked out at read, the rules' version with each page, and an event when the rules change.
- "Try a line" for unsaved rules, on a stored line or a pasted text, with the class, the rule and the doubt.
- If a filter is chosen: a look-back that reads a bounded number of lines a call and says how far it got.
- What View may read of payments and whispers, once the user has answered; if less than today, held back by the server.

**The app**
- One line's number per bot for "new since you looked", kept on the PC.

## How this will be tested
**Acceptance criteria**
1. Every line of a kind carries that kind's chip, in its colour, with its name; the same kinds stand as chips over the lines, with "All" first.
2. A chip over the lines shows only its kind's lines, "Payments" among them; where it finds none it says so and offers to look further back, and says how far it looked.
3. A chip on a line is filled only where the whole line fits a form the server's preset declares, and outlined otherwise. No line a player wrote, a `/say` included, has the chip of payments, sales or the server's answers.
4. One sentence in the app says what filled and outlined mean, in the user's words (D5-17), and nothing in the app says that the server wrote a line.
5. A line that only mentions the bot has a small mark and no ground, weight or edge that a payment line lacks.
6. A person can change a kind's chip name, colour, icon and look, and make a kind of their own, by pressing a line; they see real lines as they'd look, and how many, before saving. The colours read in light and in dark.
7. What a person changes is theirs alone and follows their account to another PC. An admin can save the same for the fleet; it shows for everyone who hasn't changed that kind themself.
8. Changing a look changes nothing in the Job room, in "What it sent and read", or in what a script is given.
9. What's put away is one line with its count where its newest line stands; one press shows exactly that many lines in place, another folds them.
10. A restart or shutdown warning, a private message and a line that names the bot are never in a fold, whatever anybody set.
11. The balance is in sight in the chat's room, and a payment line leads to the Job room.
12. At 800×600 the chat shows at least ten lines.
13. The chosen chip and the open folds are the same after a visit to another room or bot, and gone after the app was closed.
14. While the pointer or the keys are on a line, no line moves.

**The task a friend must manage without help:** "BerryBot's chat is full of adverts. Find out whether its last payout arrived, and whether a player wrote to it. Then put the vote adverts away, and give TPA requests a colour of your own."
