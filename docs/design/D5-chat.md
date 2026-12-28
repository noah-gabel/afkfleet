# D5: chat, its classes and their styles

- **Status:** draft, 2026-12-28. Nothing here is decided. The options are being built as prototypes; the user tries all of them with one task before any question is asked (T-3).
- **Date:** 2026-12-28
- **Builds on:** [D1](D1-structure.md) ("Servers" is two screens by role; Admin), [D2](D2-look-and-motion.md) (look 2, motion 2, "Pause updates", the moment "a line is added"), [D3](D3-modes.md) (lines of one kind in a row are grouped; "What it sent and read"), [D9](D9-presets.md) (a preset holds the chat classes; shipped, corrected by an admin, or a person's own), [D4](D4-bot-page.md) (the chat is a room of the bot's page), the build track's spikes [S2](../spikes/S2.md) and [S7](../spikes/S7.md) (what a Bedrock bot's chat looks like).
- **Prototype:** `prototypes/`, "D5 · Chat", options A, B and C inside the decided structure and look.

## The problem
On a busy server most of a bot's chat isn't for the bot: adverts, votes, other people's sales, auctions, players talking to each other. Between them are the few lines a person opens the chat for:

1. **What did the server tell my bot?** The reply to what it just did: a sale, a payout, a refused command, a restart that's coming.
2. **Did anyone speak to it?** A private message, its name in somebody's line.
3. **What's the rest,** and can it be quiet?

Today every line looks the same, but for an italic "Server". And whoever sets a server up has a fourth question:

4. **How do I tell the app which line is which,** without learning a pattern language, and without a player being able to make their line look like the server's?

**What exists today:**
- **Five kinds of line** come from the game: chat, emote, whisper, announcement and system text. Only the first four carry a sender the game checks. Everything a plugin writes is system text, and on many servers that includes players' chat ("[Clan] Name : hello").
- **Chat formats:** an admin gives a server up to 8 short templates with `{sender}` and `{any}`. A system line that fits one gets a sender, shown with a mark: "Read by a chat format. Minecraft doesn't check this name." The settings screen has "Try a line".
- **A line** is plain text of at most 1024 characters, cleaned of colour codes and invisible characters. 50 lines a page, 14 days and 50,000 lines a bot by default.
- **Sending** needs Control; a command off the allowed list needs Manage.

## What is fixed
- **The brief (section 5):** rules match a line by pattern, by sender, and optionally by "within N seconds after my command". A rule gives the line a class ("Server reply", "Payment", "Auction"). A class gets a style from a fixed palette: colour, highlight, icon, badge. This replaces today's chat-format fields, with a live "Try a line". Lines are still rendered as text; styles come from tokens; **a rule never triggers an action.**
- **Classes live in a preset** (D9): a shipped preset brings them, an admin corrects them for the fleet, and a person's own preset has its own (D9-1).
- **Classes say which lines are the server's own** (D9-7): only such a line can be suggested or matched as a payout's reply. A line in a player's chat form never counts.
- **The admins' saved servers, with their chat settings,** stay under Admin's rights (D1-6).
- **Lines of one kind in a row** are grouped into one that counts (D3). Chat and timeline share one "Pause updates" (D2).
- **The chat is a room of the bot's page** (D4-1). At 800×600 that room is about 250 px high.
- **Java and Bedrock alike** (T-7). On a Bedrock bot a player's line and a whisper reach the bot as system lines without a sender (S2, S7).

## The hard point: who really wrote a line
A class is more than a colour. "This is the server's own line" decides what may count as a payout's reply (D9-7), and it's what a person trusts when a line says "You received 5M". So a line a player typed must never get a class that says "the server".

- **On a Java bot,** the game's own chat kinds carry a checked sender: such a line is a player's, whatever it says.
- **System text is only its shape.** A plugin's clan chat, and every player's line on a Bedrock bot, arrive as system text. Nothing but the line's form tells them from the server's own.

**What the draft proposes,** the same in every option:

1. **A rule matches from the line's start,** never "anywhere in the line". A player controls their name and their message, not what the server puts before them.
2. **Players' forms are checked first.** Today's chat formats become the rules that say "this is how a player's line looks here". A line that fits one is a player's and can't get a class of the server's.
3. **A class has an origin from a closed list:** the server's own, a player's, the bot's own. The origin is set with the class, never read from its name.
4. **"After my command"** narrows a rule to the seconds after the bot sent something. It's for replies, where a wrong match costs most.
5. **"Try a line" says so** when a line that gets a class of the server's would also fit a player's form, or when a server has no player's form at all: "A player could write this line."

This is reasoned, not checked. The architecture review is asked to break it, on a Bedrock bot above all.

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
- **Built in, not a rule:** a private message to the bot, and a line that names the bot. Both are marked on every server, since no rule can be trusted to be there.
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
**Draft, before any prototype or review:** C's folding and its classes with a meaning, with B's pointing as the way to make a rule, and A's form kept behind "Edit the rule" for whoever wants the exact text.

- **The problem is noise, and only C removes it without a press.** A and B dress the lines; C decides which lines a person has to read.
- **A closed set of meanings needn't close the names.** A server's own class ("Auction") can sit on a meaning the app knows (announcement, money, the server's reply), take its behaviour from that, and its colour and badge from the palette. Then the brief's free styles stay, and the app still knows what to fold.
- **Pointing is how D9-5 already makes a preset,** and it was the option the user chose there.

The reviews and the user's own try decide whether that holds. The earlier topics' first recommendations lost to the reviews twice.

## Open questions for the user
Asked one at a time, after the options were tried.

1. **Which option,** or which parts of each.
2. **Classes:** a closed set the app knows, free ones an admin names, or free names on a closed set of meanings.
3. **What folds by itself,** and whether a person can say "never fold this" for themself.
4. **Who may make a rule:** admins and a preset's maker alone, or anyone by pointing, as a suggestion the admins accept.
5. **A person's own filters** (the chip they last chose, what they unfolded): kept on this PC, or fresh at every start.
6. **The palette:** how many colours, and whether a class may highlight a whole line.
7. **Today's chat formats:** they become the rules for "a player's line" by themselves, so no admin has to type them again.
8. **Where the rules are edited:** in the preset's own screen (D9), in the chat, or both.
9. **The admin's people screen** (D6-23, "Raise the limit"), which D6 left for this topic: one line in a person's row, as built there, or a sheet.

## What the build track would have to deliver
A first list, to be made exact after the reviews and written into [needs.md](needs.md) once the questions are answered.

- **A rule and a class as types** in fleet-core, pure, beside today's `ChatFormats`: a pattern that matches from the line's start, an origin from a closed list, "within N seconds after the bot's line", and the class with its style from a closed palette. Bounds on how many rules and classes a preset has, and on a pattern's length.
- **A line's class is worked out on the server,** when a page of chat is read and when a line arrives, never stored with the line: a rule that changes then changes old lines too, and a private preset's rules never reach the app (D9-9).
- **"After my command"** needs the bot's own sent lines beside the incoming ones, which the server has.
- **The class and its origin in the chat line** the app gets, and in the live event.
- **"Try a line"** for rules, as the preview route for chat formats is today, with "a player could write this line".
- **On a Bedrock bot** every line is system text: the rules must work without the game's chat kinds.
- **Suggestions,** if the user wants pointing for everyone: a line's proposed rule sent to the admins, bounded, with an audit entry.

## How this will be tested
After the decision: acceptance criteria, and one task a friend must manage without help.

**The task the user tries every option with:** "BerryBot's chat on HugoSMP is full of the server's adverts. Did its last payout arrive? Did a player say something to it? Then make the vote adverts look like what they are, so they stop getting in the way."
