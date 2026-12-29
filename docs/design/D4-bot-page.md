# D4: the bot's page

- **Status:** decided, 2026-12-28: option C, with D4-1 to D4-13 in [decisions.md](decisions.md). The user tried all three options with one task before any question was asked (T-3). The prototype still shows the three options with their switches; it takes the decided values when the topics are joined into one.
- **Date:** 2026-12-28
- **Builds on:** [D1](D1-structure.md) (the bots' column, the row over the content), [D2](D2-look-and-motion.md) (look 2, motion 2, sheets for choosing, nothing moves by itself under the pointer), [D3](D3-modes.md) (the job's card, its tasks, quick actions), [D9](D9-presets.md) (what a preset reads), [D6](D6-setup.md) (who plays as a bot, Stop during a game), the build track's [ui-contract.md](../ui-contract.md) ("A bot's live facts") and its spikes [S5](../spikes/S5.md) (the sidebar's values) and [S3](../spikes/S3.md) (the live view).
- **Prototype:** `prototypes/`, "D4 · The bot's page", options A, B and C inside the decided structure and look.

## The problem
The bot's page is the one screen a person opens to look after one bot. Three questions bring them there:

1. **Is it all right?** Online, healthy, fed, doing its job, earning.
2. **What does it have?** Its money and stars, and what it carries.
3. **What do I want from it now?** Stop it, change its job, sell or pay out, say something, move an item, play as it.

Today's page answers them with eight cards in two columns: the job, quick actions, the status, the inventory, the live view, the chat and the timeline, under a head with the name and the buttons. At 1100×720 about half of it is in sight; at 800×600 the head and one and a half cards. The inventory, the thing the user asked to make richer, starts below the fold in both. The live view, which doesn't exist yet, has a card the size of the chat.

The build track has decided what the page can know (the contract), and that changes what the page must be able to say:

- **Health, hunger and the inventory are live,** a change within a second, and each can be **not known** for a while. A slot that isn't known keeps what it last showed and fades after ten seconds; it's never shown as empty. While the bot has a menu open (a chest, a sale's menu, an anvil), its armor and offhand aren't known. A page has to make "not known" look like a normal state, since a bot that sells opens a menu every few seconds.
- **Where the bot stands is for Manage only:** coordinates tell where a base is.
- **A preset's values come as the server writes them** (`270,30M`), only the ones a preset asks for, and only when they change. A value that can't be read for certain shows the server's own text. A label that isn't found shows a dash, and says why behind it.
- **The live view has a stream of its own** and costs more than everything else on the page. D7 designs it. D4 only says where it sits and what stands there while it's off.

## What is fixed
- The page sits beside the bots' column, under the row with "Back" (D1, D2-9).
- Look 2 and motion 2; the moments "an item arrives", "an item moves between slots" and "hearts change" are the ones chosen in D2.
- The job's card, "Change job", the tasks and the quick actions are D3's. D4 places them; it doesn't change them.
- "Play as this bot" needs Manage, Stop works under Control and says whose game it ends (D6-3, D6-27).
- Text from a Minecraft server (an item's name and lore, a sidebar's line) is shown as plain text.
- Hearts, drumsticks and items are the app's own drawings in the friends' file, and Mojang's only in the user's own file (T-5). Pixels stay sharp.
- Bedrock was on hold while this was drafted (T-1) and isn't any more (T-7): the page shows a bot's edition (D4-7). What a Bedrock bot's page can't show is D8's.

## Who does what
| | View | Control | Manage |
|---|---|---|---|
| Health, hunger, inventory, chat, timeline | sees | sees | sees |
| The values of a shipped or shared preset (D9-4) | sees | sees | sees |
| The values of a preset its owner hasn't shared, with their labels (D4-12) | sees | sees | sees |
| The server's name, on a bot whose server has no preset | - | sees | sees |
| Start, stop, restart, choosing a job, "Sell now", "Check balance", saying something from the allowed list | - | does | does |
| "Pay out now", the receiver, a price, an amount, the schedule of what gives something away, a command off the list (D3-8, D3-11, D3-15) | - | - | does |
| Where the bot stands | - | - | sees |
| The live view (D4-10) | - | - | sees |
| Moving an item in the inventory (D4-5) | - | does | does |
| Playing as it, taking it back; who is playing (D6-28) | - | - | does |

## What every option shares
These are the same in all three options, so that the options differ in layout alone.

### Health and hunger
Ten hearts and ten drumsticks, as the game draws them, with the number beside them ("18 of 20"). The row is drawn against the most health the bot can have now. A server can raise that above ten hearts: the row then still has ten, each worth more, and the number says it ("31 of 40"). Where the server names no most, it's 20; where the health is above the most, the row is drawn against the health. While they aren't known the row shows empty outlines and "not known", never a zero.

### The preset's values
The values the bot's preset reads from the server's sidebar. HugoSMP's sidebar has nine: balance, gems, stars, kills, deaths, clan, ping, the Keyall countdown and play time. **Which of them the page shows was the user's to say:** balance, stars, ping and play time on the page, the balance alone on a card (D4-3, D4-4). In the prototype each has a switch in the tuning panel, so every mix could be tried. Shown as the server writes them. Two of them change every second (ping, the countdown); the prototype's do too.

A value the bot can't read shows the server's own text in a quieter style. A label that isn't found shows a dash, with "HugoSMP's sidebar has no line 'Stars' now" behind it. A bot without a preset has one quiet line instead of the block, as today.

### The inventory
The game's own arrangement: four armor slots and the offhand, three rows of nine, the hotbar under them with the slot in the bot's hand marked. A slot shows the item, its count, and a bar for how worn it is.

- **Pointing at an item, or reaching it with the keys,** shows its name, its enchantments, its lore and its uses left. Pressing it pins that.
- **Not known:** the slot keeps its item and fades after ten seconds. A slot never known shows a quiet placeholder. While a menu is open, the armor and the offhand keep what they showed and fade like any slot; only then a line says that they aren't known while it has a menu open. The count of used slots stays: the 36 are known.
- **Moving an item (the user's wish):** drag it to another slot, or with the keys: Enter on the item, the arrows to the slot, Enter again. **Two slots change places, and nothing is ever laid onto a stack** (the reviews, below). The item stays drawn in its own slot, with a mark on it and one on its goal, until the server says it's there; while the move waits for the job, the mark is an hourglass. A move ends in one of three ways, each with a line: it's there; it isn't ("The server put it back."); or nobody knows ("It isn't clear whether the bread moved. The inventory shows what AfkBot1 has now."). **The rules, decided as D4-5:** it works while the bot is online and nobody plays as it; under Control; only inside the inventory (nothing is thrown away or dropped); the move waits for the job, and the job stands still for it; the slot the job uses can't be moved; a slot that isn't known can't be moved from or onto; and the page asks before something the bot wears comes off or something leaves its offhand.
- **A count can be wrong** after the bot dropped something, until the server says the slot again; for a bot that stands still that can be hours. The page says nothing about that, as the game doesn't either.

### Where it stands
For Manage: the coordinates, the dimension and the direction it looks, in one line, with "Copy". For everyone else the line isn't there. Decided as D4-9: the line is behind a click, in every place on the page.

### The live view's place
A frame with "Live view, designed later (D7)" and a switch to turn it on. Off is the state the page opens in. Decided as D4-8 and D4-10: in option C the view starts when its room is opened, and a shared bot's view needs Manage. S3 measured the view as cheap for the bot's machine (under 1 ms a second, about 5 KB a second), so the reason isn't its cost there: an agent sends only a few bots' views at once, a person has three connections, a slow PC has to draw it, and most visits don't need it.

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

## What building the prototypes showed
All three options are built in `prototypes/` as "D4 · The bot's page", on made-up live facts that follow the contract. The task below can be done in each, in both windows and both themes, by mouse and by the keys alone.

### The task, counted
The same numbers in the friends' file and in the user's own (`node scripts/task-d4.mjs`).

| Option | Window | Clicks | Drags | Scrolled | By keys: Tab | By keys: other keys |
|---|---|---|---|---|---|---|
| A, the board | 800×600 | 0 | 1 | 600 px | 20 | 11 |
| A, the board | 1100×720 | 0 | 1 | 720 px | 20 | 11 |
| B, the game's screen | both | 2 | 1 | 0 px | 16 | 13 |
| C, glance and rooms | both | 2 | 1 | 0 px | 9 | 13 |

A needs no click and a whole window's height of scrolling; B and C need two clicks and none. By the keys C is the shortest by far.

### What the small window showed
- **A:** health, money and the job stand there at once, and the inventory's first rows. The hotbar and the bread's row are below the edge, and the chat is a second screen further down: the page is 1447 px long in a window that shows 560. Texts wrap a lot in the half-width columns.
- **B:** everything stands without scrolling, all nine values included. While the view is off, the stage's middle is a dark, empty field, as the draft feared; in the light theme it's the one dark part of the page. **With a notice over the page** (the machine is too old, no connection) the stage slid down in the first build, and the hotbar and the buttons Chat and Inventory were half below the edge; since the second round the stage gets lower instead, and they stay in sight. The job's card, its tasks and "Change job" are one press away behind the job's line, which now has an arrow and looks pressable.
- **C:** the band is 141 px high, and 162 with all nine values. That leaves a room 248 or 227 px of the window's 600. The inventory just fits, with an item's details beside it; the chat shows six lines; the job's room shows a third of itself and scrolls. While the inventory's room is open the hotbar is there twice, in the band and in the grid.
- **In all three** the job's line was cut off after "25,0M per hour" or sooner in the first build. Since the second round it takes a second line where it needs one.

### What the draft left open, and how it was built
Each of these is the prototype's answer, not a decision.
- **One inventory grid, the same in all three:** armor and offhand in a row over the bag, the offhand set apart, with a shield in it while it's empty. Never known is a dashed slot with a dot. Known a while ago fades only the picture; the count stays readable.
- **By the keys:** the grid is one Tab stop and the arrows go over all 41 slots. The draft had "pressing pins" and "Enter lifts" on the same slot. Built: a click and Space pin, Enter lifts where one may move. A pinned item has "Move it", then a press on a slot: a way without dragging, for a touchpad.
- **A move** is answered after 0.7 s. One that waits for the job gives up after 25 s, so a move always ends. The app itself refuses only a slot that isn't known, the slot the job uses, and a slot that's empty by now; what may lie where is the server's to say (bread on its head comes back with "The server put it back."). A slot that changes during a drag changes where it is, and nothing moves under the pointer (D2-8).
- **"The job is paused for it"** can't mean a sale that's running: that can't be cut in half. Built: the move waits for the sale's end.
- **A quick drag was lost at first,** and the item then hung on the pointer. Three checks went red on it and pass since the fix; a real app needs the same check.
- **Option B:** the timeline, the chat's history and the job's card open over the stage, one at a time. Under the stage they made the page scroll. The stage's words have a darker ground than the game's (72 % black): at the game's 55 % the quieter words were below 4.5:1 over a bright view.
- **Option C:** a room's mark means something new of a kind not seen before (a line that isn't another sale, a new kind of item). With everything counted, every mark was always on. The open room stays open from one bot to the next.
- **A value the sidebar doesn't have** is a dash with a small "?" that says why; a value that can't be read shows the server's own text (S5).
- **A bot that was never online** shows no balance, no hearts and no items, and the line "Nothing yet. Its health and what it carries show once it's online for the first time.", on its page and its card, in every topic. This mends the fault D6 left.
- **The overview's rows got no values:** the column's rows have room for about nine letters. The switches change the cards.

### What the prototype pretends
Beyond the list under "What the build track would have to deliver":
- **A move's answer:** which slot went to which, whether it's there, was put back or isn't clear, and why.
- **Who has the inventory now** (the job, a menu, somebody playing), as a state the app can see, and **which slot the job uses.** Only the job itself knows that, and it can change from one moment to the next.
- **A move that waits and then leaves,** as two states. A real bot would have to report both.
- **An unclear end always comes with a complete inventory,** and in the made-up world the move did happen. In a real one either may be otherwise.
- **That a bot isn't on its spot,** known at once, and why.
- **"A menu is open"** as a reason. The contract tells only that the five worn slots aren't known; the page says "while it has a menu open" when exactly these five are unknown.
- **What a stopped bot last carried:** by the contract the server keeps nothing once a bot has left its world. That position of the switch needs something new on the server.
- **"sam can give it to you"** assumes that the app may tell a friend who owns the bot, and that the owner is the one to ask.
- **Not pretended, though the first helper's report listed them:** an item's name, lore, enchantments and uses left, and which way the bot looks, are in the contract (`slots[].item`, `place.yaw`). The item's texts are a server's: untrusted, cleaned and bounded before they reach the page, shown as plain text.
- **While the connection to the fleet is lost** the made-up world stands still, so everything is right again at once. In a real app everything has changed meanwhile.

### Checked on 2026-12-28
On the merged build of the second round, one at a time: `pnpm typecheck`, `pnpm single` ("Nothing of Mojang's in it", 518 pieces of 69 textures compared), `pnpm mine`, `npx biome ci prototypes` (275 files), `check-d4.mjs` (74 checks, "Nothing failed."; 24 before the reviews), `task-d4.mjs` in both files ("Nothing failed.", the counts above unchanged), `check-d2.mjs` ("All of it holds."), `task-d6.mjs` ("Nothing failed.": the first run still works on the changed bot page) and `shots-d4.mjs` (282 pictures, of which the design track looked at 15 in the small window). The contrast of all 25 screens of option C and of the overview's two was measured in both themes and both window sizes (30,968 things, nothing below its limit).

**Red before green:** the new checks ran against the build before the mend with the new made-up data and failed there (57 of them), among them: a swap that merged, a move from a slot that isn't known, a move of the job's slot, a worn slot emptied without a question, a move with no unclear end, and an item that left its slot while it waited. Where the old build only lacked a switch or a menu entry, a check failed for that alone, which proves less.

**What the helper's own runs covered, and on which commit:** every button of all 80 D4 screens was pressed on the commit before the last ("Every button does something, and every stop shows its focus whole."); the last commit changes only how a line looks that is the last known. Its contrast run found that look at 4.11 of 4.5 in the light theme on three screens of each option; the last commit mends it, and the three were measured again.

One shared check is laxer by one case since the first round: the button check no longer presses a tab that's already chosen, as it already leaves out a chosen radio button and a pressed button.

## What the reviews found
Two reviewers who hadn't seen the work looked at the first build on 2026-12-27: one as a Minecraft player who can't code, from the pictures alone, and one for architecture and security, against the contract, the code and the decisions. Their main claims were checked against the sources before they were taken over.

### The player
- **Would take B, with C's inventory in it; A least.** B needed no learning: health over the hotbar, money at the right edge, chat at the bottom left, as in the game. Three of the task's questions were answered before any click. C is "the tidy one and a close second". A is the easiest first screen and then one long page.
- **B's weak points:** while the view is off most of the page is "a dark green nothing, and it looks broken"; what the bot earned today is behind a line nothing marks as a button; an item's text covers its neighbours, where C has it beside the inventory.
- **The one thing they open the app for was nearly missed:** a bot that stands in the lobby and sells nothing still showed a green "Online" and full hearts, with a grey "Paused, not on its spot".
- **The page contradicted itself where it didn't know something:** free slots counted while the slots weren't known; "No connection" beside a green "Online" and "last sale 1 s ago"; "Drag an item to move it" under an inventory that isn't known; a place hidden behind a button and printed on the job's card below.
- **Grey meant two things:** an item that arrives and a slot that isn't known.
- **After the task the bread was out of sight** in B and C: their hotbar has no slot for the other hand, where the game shows one beside it.
- **Sentences read wrong:** "Press one to keep what it says" as "keeps the item"; "Nothing comes from BerryBot" as "it sends you no money"; "Playing as it needs Manage." as unfinished; a bot that was never online as "Stopped for 12 min". On a shared bot nothing says whom to ask.
- **What they were afraid of when moving the bread:** that the bot now eats it, since its job holds right-click, and that they get in the way of a sale.

### Architecture and security
All three options share these, so none of them decides the option.

1. **A drag as the game does it can drop the item.** Between its clicks the stack hangs on the bot's cursor. If the bot is kicked or stopped then, or the farm fills the emptied slot, the server throws it on the ground. **What would hold:** a move built from number-key swaps only, which never use the cursor. Such a move swaps two slots and never merges two stacks. It's reasoned from the rules and from azalea's source, not run: it needs a test on Paper with a disconnect after each click.
2. **A person's move stops a farm that holds a button, and nothing starts it again.** To click, the bot opens its own inventory, which lets go of every key and button, and for its own inventory nothing is pressed again (`docs/scripting.md` on main). BerryBot would stand still until its next reconnect while the page says "Farming". **What would hold:** a move is a turn of S6's arbiter, like a quick action: it waits for the job's safe point, the job stands still for well under a second, and what it held is pressed again. Then question 3's three choices become one rule: **the move waits for the job, and the job stands still for the move.** The arbiter isn't built yet.
3. **Ways to lose items or money the draft didn't name:** an item moved into the slot a lister sells from is sold at the other item's price; an item moved into the inventory of a job that sells everything goes at the next sale; bread, a potion or a pearl moved into the hand of a bot that holds right-click is used up; armor or a totem taken off lets the bot die and lose what it carries. **What would hold:** the job checks its item right before it sells; the slot the job uses is refused while it uses it; the page asks before a worn slot is emptied.
4. **A free list of sidebar lines goes past two decided rules.** With a list each value needs its label, and a private preset's labels are for Manage alone (D9-9). And a sidebar line can hold coordinates or a name, which would reach View past the rule for where a bot stands. **What would hold:** each line has a kind from a closed list (amount, count, countdown, duration, text), a line that reads as coordinates is never a value, at most about 12 lines a preset, and the choice of which line shows where belongs into the preset: nothing is stored per person or on the PC (D9-3, D1-9).
5. **The live view shows where the bot stands, and no right is named for it.** The view draws the base itself. The first build offered its switch to somebody with View and hid the coordinates in the same frame.
6. **A move has more ends than "landed" and "Nothing moved":** a click can end unclear, and then "Nothing moved." is false and invites a repeat. A third end is needed, and a move that may wait is accepted at once and reports its end as an event.
7. **The picture a person drags from can be old.** The request should carry what the person saw in both slots, so the agent refuses when the kind differs. A slot that isn't known can't be moved from or onto.
8. **What may lie where isn't the app's to say:** elytra go on the chest, a pumpkin on the head, a server can make anything wearable. The server decides.
9. **The server's words in the app's voice:** B's stage showed chat lines in the same boxes as the app's own words; an item's given name stood in the app's own bold sentence; a sidebar text of any length would push a band or a card apart.
10. **Two of the nine values change every second.** On an overview of 50 bots that's 50 to 100 frames a second for one viewer. A reader needs a shortest interval per value and place, a countdown travels as its end time, and the ping never goes on a card. Health on every card is cheap: one watch covers 256 bots.
11. **A stopped bot has no "last known":** the server keeps the facts only while the bot is in its world. Either it stores a last snapshot when a bot leaves (new, with bounds), or the page says that it isn't online.
12. **"Copy" takes the place out of the app's memory** into a clipboard that has a history and can sync. And "behind a click" only works if it hides every place on the page.
13. **The server's name reaches View** on a bot whose server has no preset, where S54 keeps it for Control and up.
14. **B promises what S3 can't do yet:** no light (caves are bright), signs and chests as plain boxes, 5×5 chunks, a cap on watched bots per agent.

**Which option the architecture reviewer would choose: C,** since it opens the costly and delicate parts (the view, moving items) by a deliberate step, keeps the server's chat in one room with one style, and depends on nothing unbuilt except what all three share. A is a sound second and the cheapest. B depends on D7's whole chain and on a right nobody has decided.

### What was changed after the reviews
A second round of the prototype mended what both found, so that the user tries an honest version. The three layouts stayed what they were.

- **Honest about what it doesn't know:** no count of free slots from slots that aren't known; "a menu", not "a chest", and nothing on the page changes for the first ten seconds of one; without a connection all three look alike (a hollow dot, "Was online", everything faded, "Stood at …", and nothing can be pressed that would change something); the place is forgotten with the rest; a balance that wasn't read isn't quoted in the payout's line; a stopped bot says "It isn't online. Its health and what it carries show once it's back." and shows nothing else, with a switch to compare that with what it last carried.
- **A bot that isn't doing its job** says so in the warning colour, in A's status, B's strip and C's band: "Paused, not on its spot. It isn't selling."
- **A move as it could be built:** two slots swap, nothing merges; it waits for the job and stays drawn in its slot; it can end unclear; the job's slot and a slot that isn't known are refused; the page asks before a worn slot is emptied ("Take off its iron helmet? BerryBot dies sooner without it."); nothing moves while somebody plays as the bot; sentences name an item's kind, never the name a server gave it.
- **The server's words:** on B's stage the server's lines are blue and the players' white, as in the chat. A value's text longer than 24 characters is cut, with the rest behind its "?".
- **Rights:** the live view on a shared bot has a switch, "Needs Manage" (proposed) or "For everyone who sees the bot"; "behind a button" hides the place on the job's card too; what a person may not do says who can change it ("You can see Miner_2, but not control it. sam can change that.").
- **Each option's own faults:** in B the stage gets lower under a notice, the job's line isn't cut and looks pressable, "Earned today" is on the strip, and the other hand stands beside the hotbar once it holds something; in C the other hand is beside the band's hotbar; in A the chat opens at its newest line.
- **Words:** "Click an item to keep its description open."; "inventory", not "bag"; a bot that was never online is "Not started yet".

### What the second round left open
Small points the build showed. Each has a proposed answer, which decisions.md lists under "D4: settled without a question"; it counts once the user has seen it.

- **A quick move looks like a refusal for a moment:** on letting go the item goes back to its slot and travels once the bot has moved it. Proposed: keep it. The slot shows what the bot has, and the mark and the line say that it's on its way.
- **"It isn't clear whether the bread moved"** stands under a grid that shows where the bread is. Proposed: once the slots are known again, the line says where it is now.
- **A stopped bot leaves A's left column nearly empty,** one card with one sentence. It only matters if A is chosen.
- **The overview says nothing about a lost connection;** its cards only say "Was online". Proposed: the notice stands over every page.
- **A job's sheet that is open when the connection drops** stays usable. Proposed: it stays open and its buttons are off, with the notice's reason.
- **Behind a value's "?"** the server's long text comes as a note at the window's foot; in B at 800 it lies over the hotbar until it's closed. Proposed: it opens at the value.
- **The three quick actions also stand on a bot whose job is AFK,** with the sentence that they work only while it's online. Which quick actions a job has is D3's to say.
- **While a job is paused its slot is free,** so the tool can be taken out of it. Proposed: the question that a worn slot gets, for the job's slot too.

## Recommendation
**Before the reviews it was C,** with B's hotbar in the band: C is the only option that answers the page's three questions in the small window without scrolling, and it gives the inventory and moving items in it the room they need.

**After them it was still C, and less sure.** The two reviewers disagreed, for reasons that are both sound:
- **The player wanted B,** since it's the game's own screen and needs no learning. Its faults for them were the empty stage while the view is off, the hidden earnings, and an item's text that covers its neighbours.
- **The architecture reviewer wanted C,** since B's centre depends on the live view: on D7's whole chain, on a right nobody had decided, and on a view that S3 says has no light yet and that an agent sends for only a few bots at once.

One combination answered both and isn't built: C as the page, and B's stage as C's "Live view" room. The user chose C and left that room to D7 (D4-1, D4-2).

## What the user decided
The user played A, B and C with the task on 2026-12-28 and answered one question at a time. Each answer, with what wasn't chosen and why, is in [decisions.md](decisions.md).

| | Decided | |
|---|---|---|
| The option | C: one glance, then rooms | D4-1 |
| What the "Live view" room holds | Decided in D7 | D4-2 |
| HugoSMP's values on the page | Balance, stars, ping, play time | D4-3 |
| HugoSMP's values on a card | Balance alone | D4-4 |
| Moving items | Under Control, by the second round's rules; it ships once the arbiter exists and the swap move has passed its test | D4-5 |
| Health and hunger on a card | Yes, both | D4-6 |
| The edition | "Java" or "Bedrock" on every bot, always; Bedrock is no longer on hold | D4-7, T-7 |
| When the live view starts | When its room is opened; it stops when the room is left | D4-8 |
| Where the bot stands | Behind a click, with "Copy", for Manage | D4-9 |
| The live view of a shared bot | Needs Manage | D4-10 |
| A stopped bot | "It isn't online", and nothing it had | D4-11 |
| A private preset's values | Numbers and labels, for everyone who sees the bot; it widens D9-9 | D4-12 |
| The hotbar while the Inventory room is open | In the band and in the room, both | D4-13 |

**Where the user chose against the recommendation:** the values (the design track had proposed gems and the Keyall countdown, and neither ping nor play time), the card's values (balance and stars), "Copy" at the place (none), and a private preset's values (nothing of them). What the design track settled itself is listed in decisions.md under "D4: settled without a question".

## What the build track would have to deliver
Written into [needs.md](needs.md), "D4: the bot's page", after the decisions; this is the list as it stood before them. **Told to the user before any decision, since two of these aren't built and one isn't tried:**

- **Moving an item needs S6's arbiter,** which isn't built: without it a move stops a farm that holds a button. Until then moving could only be offered on a bot whose job holds nothing.
- **A move from number-key swaps is reasoned, not run.** It needs a test on Paper with a disconnect after each click before anybody promises that nothing can be dropped.
- **Option B needs the live view's whole chain** (reader, socket, renderer: P18.9) and its right before its page makes sense.

The rest, by part:

- **The server:** a route to move an item, with a permission of its own, the two slots and what the person saw in them, accepted at once, its end as an event; one waiting move per bot and a small limit per person; an audit entry with the slots and the item's kind, never its name or lore; the right judged again when a waiting move starts. A preset's list of lines: label, kind, place (page, card), at most about 12. The server's name left out for View on a bot without a preset. The live view's right, once decided. Whether a bot was ever online; and only if the user wants it, a stored last snapshot.
- **The agent:** a move as a turn of the arbiter (the safe point, held input pressed again, an end if the job never gets there); number-key swaps only; the refusals above; the ends "moved", "refused", "not clear"; "who has the inventory now" as a state (the job, a menu, a person playing), so the app needn't guess; a job that sells from a slot checks the item right before the command; a shortest interval per value, a countdown as its end time, coordinates never as a value; a new level in the agent's hello, so an old agent is never sent a move.
- **The app's Rust side:** a command to move an item and its end as an event, both naming the bot and never an item's texts; the values as a part of the live facts, with "read", "the server's own text", "missing" and "not known" told apart, and when each was read.
- **Not in the contract yet:** every value on the page. They wait for the sidebar's reader (P18.11) and for presets (P18.13).

## How this will be tested
### Acceptance criteria
The bot's page is right when all of these hold.

1. **One glance at 800×600:** without scrolling or a click, the page shows whether the bot is online and doing its job, its health and hunger, the preset's values for the page, its hotbar and its job's line. They stay in sight whichever room is open.
2. **A bot that isn't doing its job is seen at once:** online and not on its spot, or with a fault, says so in the warning colour in the band, with what it means ("It isn't selling.").
3. **Nothing is made up:** a value, a slot or the health that isn't known looks not known and is never shown as zero or empty. A slot keeps what it showed and fades after ten seconds. No count is taken from slots that aren't known. A menu that the bot opens changes nothing on the page for ten seconds.
4. **The values are the preset's:** HugoSMP's page shows balance, stars, ping and play time, and a card the balance alone, as the server writes them. A value that can't be read shows the server's own text, marked as such; a line that's missing shows a dash and says why. No setting of a person or a PC changes which values show.
5. **An item says what it is:** pointing at it or reaching it by the keys shows its kind, count, enchantments, lore and uses left; a press keeps that open. Every text of a server is plain text, and the app's own sentences never carry a name a server gave.
6. **A move never loses an item:** two slots change places and nothing merges; the item stays drawn in its slot until the server says it's there; the move waits for the job and the job goes on afterwards; it ends as there, put back or not clear, each with a line, and always ends. A test on a Paper server with a disconnect after each click shows that nothing is dropped.
7. **What can't be moved says why, before or at the try:** a slot that isn't known, the slot the job uses, any item while somebody plays as the bot, while the bot isn't online, and for someone without Control, with who can give the right.
8. **The page asks before armor or the offhand's item comes off,** with the safe answer first, and Escape means the same.
9. **By the keys alone:** the whole task below can be done without a mouse, the grid is one Tab stop, and every stop shows its focus whole.
10. **Where it stands** is shown to nobody below Manage and to Manage only after a press, in every place on the page; it's hidden again when the page is left. The live view follows the same right, and below Manage its room says who can give it.
11. **The live view** runs only while its room is open, and a page never starts one by itself in another room.
12. **A bot that isn't online** shows that sentence and nothing it had; one that was never online says "Not started yet" and shows no balance, no hearts and no items.
13. **Without a connection to the fleet** everything is marked as the last known, the bot "Was online", and nothing that would change something can be pressed.
14. **A private preset's** values and their labels are shown to everyone who sees the bot; its commands, titles, button names and replies reach nobody below Manage, but for the commands' names where a job is set (D9-14).
15. **The edition** stands on every bot, on its page and its card.
16. **Both themes, both window sizes:** every text and control of the page holds its contrast limit at 800×600 and 1100×720, light and dark, and with "Reduce motion" nothing travels.

### The task a friend must manage without help
Given to a friend who has never seen the app and can't code, signed in as a normal user with one bot that's online and selling:

> "Your bot is selling. Is it healthy? How much money does it have? Put its bread into the hand it doesn't use. And what did the server last tell it?"

Passed when they answer the three questions rightly and the bread is in the offhand, without help and without a wrong answer about whether the bread moved. **Until the arbiter exists the third part is left out,** and the friend is asked instead what the bot holds in its hand.

The same task is the one the user tried every option with.
