# D4: the bot's page

- **Status:** draft, 2026-12-27. Nothing here is decided. The options are being built as prototypes; the user tries all of them with one task before any question is asked (T-3).
- **Date:** 2026-12-27
- **Builds on:** [D1](D1-structure.md) (the bots' column, the row over the content), [D2](D2-look-and-motion.md) (look 2, motion 2, sheets for choosing, nothing moves by itself under the pointer), [D3](D3-modes.md) (the job's card, its tasks, quick actions), [D9](D9-presets.md) (what a preset reads), [D6](D6-setup.md) (who plays as a bot, Stop during a game), the build track's [ui-contract.md](../ui-contract.md) ("A bot's live facts") and its spikes [S5](../spikes/S5.md) (the sidebar's values) and [S3](../spikes/S3.md) (the live view).
- **Prototype:** to come, inside the decided structure and look.

## The problem
The bot's page is the one screen a person opens to look after one bot. Three questions bring them there:

1. **Is it all right?** Online, healthy, fed, doing its job, earning.
2. **What does it have?** Its money and stars, and what it carries.
3. **What do I want from it now?** Stop it, change its job, sell or pay out, say something, move an item, play as it.

Today's page answers them with eight cards in two columns: the job, quick actions, the status, the inventory, the live view, the chat and the timeline, under a head with the name and the buttons. At 1100×720 about half of it is in sight; at 800×600 the head and one and a half cards. The inventory, the thing the user asked to make richer, starts below the fold in both. The live view, which doesn't exist yet, has a card the size of the chat.

The build track has decided what the page can know (the contract), and that changes what the page must be able to say:

- **Health, hunger and the inventory are live,** a change within a second, and each can be **not known** for a while. A slot that isn't known keeps what it last showed and fades after ten seconds; it's never shown as empty. While the bot has a chest open, its armor and offhand aren't known. A page has to make "not known" look like a normal state, since a bot that sells opens a chest every few seconds.
- **Where the bot stands is for Manage only:** coordinates tell where a base is.
- **A preset's values come as the server writes them** (`270,30M`), only the ones a preset asks for, and only when they change. A value that can't be read for certain shows the server's own text. A label that isn't found shows nothing.
- **The live view has a stream of its own** and costs more than everything else on the page. D7 designs it. D4 only says where it sits and what stands there while it's off.

## What is fixed
- The page sits beside the bots' column, under the row with "Back" (D1, D2-9).
- Look 2 and motion 2; the moments "an item arrives", "an item moves between slots" and "hearts change" are the ones chosen in D2.
- The job's card, "Change job", the tasks and the quick actions are D3's. D4 places them; it doesn't change them.
- "Play as this bot" needs Manage, Stop works under Control and says whose game it ends (D6-3, D6-27).
- Text from a Minecraft server (an item's name and lore, a sidebar's line) is shown as plain text.
- Hearts, drumsticks and items are the app's own drawings in the friends' file, and Mojang's only in the user's own file (T-5). Pixels stay sharp.
- Bedrock is on hold: the page leaves room for an account's edition and depends on nothing of it (T-1).

## Who does what
| | View | Control | Manage |
|---|---|---|---|
| Health, hunger, inventory, the preset's values, chat, timeline | sees | sees | sees |
| Start, stop, restart, the job, quick actions, saying something | - | does | does |
| Where the bot stands | - | - | sees |
| Moving an item in the inventory (new, below) | - | proposed | does |
| Playing as it, taking it back | - | - | does |

## What every option shares
These are the same in all three options, so that the options differ in layout alone.

### Health and hunger
Ten hearts and ten drumsticks, as the game draws them, with the number beside them ("18 of 20"). The row is drawn against the most health the bot can have now. A server can raise that above ten hearts: the row then still has ten, each worth more, and the number says it ("31 of 40"). While they aren't known the row shows empty outlines and "not known", never a zero.

### The preset's values
The values the bot's preset reads from the server's sidebar. HugoSMP's sidebar has nine: balance, gems, stars, kills, deaths, clan, ping, the Keyall countdown and play time. **Which of them the page shows is the user's to say;** in the prototype each has a switch in the tuning panel, so every mix can be tried. Shown as the server writes them. Two of them change every second (ping, the countdown); the prototype's do too.

A value the bot can't read shows the server's own text in a quieter style. A label that isn't found shows a dash, with "HugoSMP's sidebar has no line 'Stars' now" behind it. A bot without a preset has one quiet line instead of the block, as today.

### The inventory
The game's own arrangement: four armor slots and the offhand, three rows of nine, the hotbar under them with the slot in the bot's hand marked. A slot shows the item, its count, and a bar for how worn it is.

- **Pointing at an item, or reaching it with the keys,** shows its name, its enchantments, its lore and its uses left. Pressing it pins that.
- **Not known:** the slot keeps its item and fades after ten seconds. A slot never known shows a quiet placeholder. While a chest is open, the armor and the offhand say "not known while a chest is open".
- **Moving an item (the user's wish):** drag it to another slot, or with the keys: Enter on the item, the arrows to the slot, Enter again. The move is sent to the bot; the item lands when the server says so, and springs back with a line if it didn't ("AfkBot1 was busy with its job. Nothing moved."). **Proposed rules,** each a question later: it works while the bot is online; under Control; only inside the inventory (nothing is thrown away or dropped); and a job that uses the inventory at that moment wins.
- **A count can be wrong for a moment** after the bot dropped something; the page says nothing about that, as the game doesn't either.

### Where it stands
For Manage: the coordinates, the dimension and the direction it looks, in one line, with "Copy". For everyone else the line isn't there.

### The live view's place
A frame with "Live view, designed later (D7)" and a switch to turn it on. Off is the state the page opens in: the view costs the bot's machine and the person's connection the most of all, and most visits don't need it.

### What a bot that was never online shows
Nothing made up: no balance, no hearts, an empty inventory with placeholders, and one line: "Nothing yet. Its health and what it carries show once it's online for the first time."

### The head
The head, the bot's state, the edition, the server and its preset, "Play as this bot", Stop. On a small window it stays in sight while the page scrolls, as one line.

## The options

### Option A: the board (today's page, put in order)
Everything on one page that scrolls, in two columns of cards, as today. What changes is the order and the sizes: the status and the inventory come first on the left, the job and its actions first on the right, the chat and the timeline below, and the live view is a narrow card that grows when it's turned on.

- **For it:** nothing is hidden; a glance at 1100×720 shows the bot's state, its values, its inventory and its job at once; it's what the user has been using since D1; the least to build.
- **Against it:** at 800×600 it's still a long page, and something always starts below the fold; the chat is short and shares its column; dragging an item in a grid that's one card among eight is cramped; every new thing (the live view, more values) makes the page longer.

### Option B: the game's screen
The page is laid out like the game itself. The live view is the stage and fills most of the page. On it, where the game has them: hearts and hunger over the hotbar at the bottom, the hotbar with the held slot marked, the preset's values at the right edge as the sidebar has them, the chat at the bottom left. "Inventory" opens the full inventory over the stage, as pressing E does. afkfleet's own things, which the game doesn't have, sit in a strip above the stage: the job, its next step, the quick actions. While the live view is off, the stage is a still, quiet ground with the same things on it.

- **For it:** nobody who plays Minecraft has to learn it; the hotbar, the hearts and the values are always in sight, in the places the eye knows; the live view and "Play as this bot" belong to the same picture; it's the option that makes the app feel new.
- **Against it:** the stage is mostly empty while the live view is off, which is the usual state; text over a moving picture needs a ground of its own to stay readable; the job, the timeline and the chat's history have no natural place and get the leftovers; at 800×600 the stage is small; it's the most to build, and it leans on D7.

### Option C: one glance, then rooms
A band under the head that never scrolls away: hearts, hunger, the preset's values, the hotbar, and the job in one line. Below it the page has four rooms, one in sight at a time: **Job** (the job's card, tasks, quick actions, the timeline), **Inventory** (the whole grid, large, with the pointed-at item's details beside it), **Chat** (the whole height) and **View** (the live view, large). The room's name carries a mark when something new happened in it.

- **For it:** the three questions are answered without scrolling, at 800×600 too; each thing gets the whole window when it's needed, so the inventory is large enough to drag in and the chat long enough to read; the live view costs nothing until its room is opened; a new thing later is a new room, not a longer page.
- **Against it:** the chat and the inventory can't be seen together; a second row of navigation under the head, in an app that already has the column; what happens in a room that's closed is only a mark; the band takes a fixed part of a small window.

## Side by side
| | A: the board | B: the game's screen | C: glance and rooms |
|---|---|---|---|
| Is it all right? at 800×600 | head and status in sight | on the stage | in the band |
| The inventory at 800×600 | below the fold | hotbar in sight, the rest behind "Inventory" | one click, then whole |
| Room to drag an item | small | medium, over the stage | large |
| Chat | short card | bottom left, short; history behind a button | whole height |
| Live view off (the usual) | a narrow card | an empty stage | nothing shown |
| Live view on | grows in its column | the whole page | its room |
| New to a Minecraft player | little | nothing | little |
| To build | least | most | medium |

## Recommendation
**C,** with B's hotbar in the band. The page's first duty is the three questions, and C is the only option that answers all of them in the small window without scrolling. It also gives the two things the user asked for by name, a richer inventory and moving items in it, the room they need. B is the most attractive and the one most likely to disappoint: for most visits its centre would be empty.

This is a recommendation before any prototype and any review. D1's and D6's first recommendations both lost to the reviews; this one may too.

## Open questions for the user
Asked one at a time, after the options were tried.

1. **Which option.**
2. **Which of the sidebar's nine values the page shows,** and which of them a bot's card and its row in the overview show (D1 left that to D4).
3. **Moving items:** under Control or only under Manage; whether a running job is paused for it, wins over it, or the move waits; whether throwing an item away is ever possible from the app.
4. **Health and hunger on the overview's cards:** yes or no. The contract allows it for every bot at once.
5. **The edition:** "Java" on every bot today says nothing, since every bot is Java. Show it only once a fleet has both, or always.
6. **The live view:** off when the page opens (proposed), or on.
7. **Where the bot stands:** always in sight for Manage, or behind a click, since a screen can be shared or filmed.

## What the build track would have to deliver
To be written into [needs.md](needs.md) once an option is chosen. Already clear:
- **Moving an item** is a new action with its right, its limit class and its audit entry, and a rule for who wins against a job.
- **More than two values from a sidebar** means a preset names a list of lines to read, each with a label and a kind, where D9 has two fixed ones.
- **Whether a bot was ever online,** so that the page can tell "nothing yet" from "last known".

## How this will be tested
After the decision: acceptance criteria, and one task a friend must manage without help.

**The task the user tries every option with:** "BerryBot is selling. Is it healthy? How much money does it have? Put its bread into the hand it doesn't use. And what did the server last tell it?"
