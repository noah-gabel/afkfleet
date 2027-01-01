# The design prototypes

Clickable prototypes for the design track. They exist to choose between ways of building the app, by clicking through them. **Nothing here ships:** no part of the app imports this folder, all data is fake and in memory, and nothing is requested from any network.

It holds seven topics:

- **D1, structure and navigation:** five ways to structure the app, as [docs/design/D1-structure.md](../docs/design/D1-structure.md) describes them. Option E was chosen.
- **D3, what a bot does:** three ways to say what a bot does and to set it up, as [docs/design/D3-modes.md](../docs/design/D3-modes.md) describes them, inside D1's option E. Option A was chosen; B and C stay as they were.
- **D4, a bot's page:** three ways to lay it out, as [docs/design/D4-bot-page.md](../docs/design/D4-bot-page.md) describes them, inside D1's option E, D3's option A, D6 and D9. Option C was chosen; A and B stay to compare.
- **D5, the chat:** four ways to tell what matters in a busy server's chat, and to say what a line is, as [docs/design/D5-chat.md](../docs/design/D5-chat.md) describes them, in the chat's room of D4's option C. Nothing is chosen yet.
- **D6, the first run:** how a new friend gets from the installer to a running bot, and sets up their own Minecraft for “Play as this bot”, inside D1's option E, D3's option A and D9. It's one version, built as the user decided it (D6-1 to D6-25). The five options they chose from are described in [docs/design/D6-setup.md](../docs/design/D6-setup.md) and aren't built here any more.
- **D7, the live view and playing:** three ways to see a bot in its world, and two ways to show that somebody plays as it, as [docs/design/D7-view-and-takeover.md](../docs/design/D7-view-and-takeover.md) describes them, in the live view's room of D4's option C. Nothing is chosen yet.
- **D9, server presets:** what a bot knows about a server, as [docs/design/D9-presets.md](../docs/design/D9-presets.md) describes it, inside D1's option E and D3's option A. It's one version, built as the user decided it (D9-1 to D9-14). **A link without a topic opens it.**

Over all of them lies **D2, how it looks and moves**, as [docs/design/D2-look-and-motion.md](../docs/design/D2-look-and-motion.md) describes it: three looks for every screen, and three styles of motion, each chosen by itself in the bar.

It opens as the user decided D2: look 2, motion 2 and their own values, in the dark. The other looks and styles stay to compare. What goes wrong with those values, and what could be done about it, is in the tuning panel under **Problems and alternatives** (below).

## Run it
It's a pnpm project of its own, outside the root workspace. In this folder:

```
pnpm install
pnpm dev
```

Then open `http://localhost:5190`.

| Command | What it does |
|---|---|
| `pnpm dev` | Serves it on port 5190 |
| `pnpm typecheck` | Checks the types |
| `pnpm build` | Builds it into `target/dist/` |
| `pnpm single` | Builds it, then writes the one HTML file |
| `pnpm mine` | The same for the user alone, with Mojang's textures (below) |
| `node scripts/shots-d2.mjs` | D2's screenshots, the problems beside their alternatives, and the motions frame by frame, into `target/shots/d2/` |
| `node scripts/check-d2.mjs` | Checks what D2's decisions say has to hold (below) |
| `node scripts/measure-d2.mjs` | Measures the motions, into `target/shots/d2/measured.md` (below) |
| `node scripts/contrast.mjs` | Measures the contrast on every screen, into `target/shots/d2/contrast.md` (below) |
| `node scripts/measure-blur.mjs` | Measures what the blur costs on this PC, into `target/shots/d2/blur.md` (below) |
| `node scripts/shots.mjs` | D1's screenshots, into `target/shots/d1/` |
| `node scripts/shots-d3.mjs` | D3's screenshots, into `target/shots/d3/` |
| `node scripts/shots-d4.mjs` | D4's screenshots, into `target/shots/d4/`; words take only the ways with one of them in their title, such as `"in b"`. With the user's own file there, the task is walked in it too (`…-mine-…`) |
| `node scripts/task-d4.mjs` | Does D4's task in each option, by mouse and by the keys alone, in both windows, and counts its presses, drags, scrolling and Tab stops, into `target/shots/d4/task.md`; `mine` does it in the user's own file, with the themes the other way round, and `a`, `b` or `c` that option alone. About three minutes |
| `node scripts/check-d4.mjs` | Checks that a move always ends, landed, back where it was or said to be unclear, whatever happens meanwhile, what each right may do, that nothing is made up, counted or called empty because it stopped being known, and that what matters is in sight at 800×600. Names take only those checks, and `--file=…` another build, such as the one before a change. About five minutes |
| `node scripts/look-d5.mjs` | The short check of the decided chat (T-10): opens every screen of it once, presses the main buttons, and takes a picture of each into `target/shots/d5-look/`. `mine` in the user's own file, `light` and `1100` for the other theme and window. About a minute |
| `node scripts/look-d7.mjs` | The short check of the decided live view and of playing (D7-1): the two pictures, the swap, the task once, with pictures in `target/shots/d7-look/`. About a minute |
| `node scripts/look-d8.mjs` | The short check of D8 inside the decided screens: the task once, and what can happen to a Bedrock bot, with pictures in `target/shots/d8-look/`. About two minutes |
| `node scripts/look-all.mjs` | Opens every topic once in both windows and fails on an error on the page; pictures in `target/shots/look-all/`. `mine` in the user's own file |
| `node scripts/shots-d6.mjs` | D6's screenshots, into `target/shots/d6/`; words take only the ways with one of them in their title, such as `door`, and leave the other pictures. With the user's own file there, the ways to the game's pictures are walked in it too (`…-mine-…`) |
| `node scripts/shots-d7.mjs` | D7's screenshots, into `target/shots/d7/`; words take only the ways with one of them in their title, such as `"in b"` or `bedrock`, which are a Bedrock bot in this version and as built. With the user's own file there, a few ways are walked in it too (`…-mine-…`) |
| `node scripts/task-d7.mjs` | Does D7's task in each option and both ways of playing, by mouse and by the keys alone, in both windows, and counts its presses, drags, scrolling and Tab stops, and whether the words under the picture name Fieldmouse at once and the picture has it without the camera being moved, into `target/shots/d7/task.md`; `mine` does it in the user's own file, with the themes the other way round, and `a`, `b` or `c` that option alone |
| `node scripts/check-d7.mjs` | Checks in every option, on Java and on Bedrock, that nothing is drawn before the view's room is opened or after it's left, and nothing below Manage; that the picture is really there, by its pixels; that every state without one says why and what helps; that nothing of a bot can be changed while somebody plays as it; that each way a game ends says so in its own words, and a bot left away from its spot never goes on by itself; that nobody's name covers another's; and that nothing that arrives moves what's under the pointer. The second half is in `check-d7-said.mjs`: who's near in words; that whoever loses the right sees and reads nothing of where the bot is; that each kind of kick says what comes next, and the job's line the same; a job without a spot; a hole under it; names nobody would expect; a lost picture; and who reads what while sam plays. All of these look at a Bedrock bot as built; `not-yet` (in `check-d7-bedrock.mjs`) at one in the first version, which offers no picture and no way to play, by mouse or by keys. Names take only those, and `a`, `b`, `c`, `java` or `bedrock` only there |
| `node scripts/task-d6.mjs` | Does D6's task as a Member, an Admin, the Owner and the Owner at their very first time, by mouse and by keyboard alone, in both windows, counts its pages and clicks, and checks that every stop on the way shows its focus, into `target/shots/d6/task.md`; `mine` does it in the user's own file, with the themes the other way round, and `member`, `admin`, `owner` or `first-time` that one alone. About ten minutes |
| `node scripts/measure-d6.mjs` | Measures the welcome, the connection and what else D6 adds to the motion: when each part begins and stands at speed 1. Then it ends the welcome by a press and by keys. Into `target/shots/d6/measured.md` |
| `node scripts/check-invitation.mjs` | Checks what the door reads out of a pasted text, and what it refuses |
| `node scripts/shots-d9.mjs` | D9's screenshots, into `target/shots/d9/`; words take only the ways with one of them in their title, such as `maker` |
| `node scripts/check-schedule.mjs` | Checks the schedule's rules on the days the clocks change, on PCs in four time zones |

The scripts open the one file, so run `pnpm single` first; `check-schedule.mjs` and `check-invitation.mjs` need no build. They use the installed Edge and borrow Playwright from `apps/desktop`, so the repository's root needs `pnpm install` once. Each screenshot script writes an `index.md` that says what each picture shows.

D3's shows the task everyone tries, “make this bot sell sweet berries, and pay out every two days”, step by step up to the first payout, and counts its clicks. It fails if a payout comes too early or gives another reason. D9's walks every way through the presets, the preset maker first, and fails where something isn't as it should be. For option A of D3 there's also everything under “Trying the jobs” below. Both show once more what the user's own file draws differently, where that's built: those pictures are named `…-mine-…` and are never passed on. `node scripts/shots-d3.mjs a` takes option A's alone.

## The one file
`pnpm single` writes `target/afkfleet-prototype.html`, with all topics in it. It holds the script, the styles and the fonts, opens with a double click, and needs no server and no network. A Content-Security-Policy inside it refuses every request. The script fails if anything in the file still points outside it, and if anything of a Mojang texture is in it (`scripts/no-mojang.mjs`): it's the file for friends.

## The user's own file
`pnpm mine` writes `target/afkfleet-prototype-mine.html`: the same app, with Minecraft's own textures for items, hearts and hunger, and with the game's letters and its chest for the server's sidebar and menu in the preset maker. **It's for the user alone and is never passed on;** its bar says so too.

- `scripts/mojang.mjs` fetches the client of the pinned Minecraft version from Mojang, checks its size and SHA-1 against Mojang's manifest, and takes only the textures `src/shared/pictures/names.json` names. Everything stays in `target/mojang/`; the script refuses to write where git doesn't ignore it. It needs the network once.
- Git holds the textures' names, never a picture.
- A texture is always enlarged by a whole number of the screen's pixels, so its own pixels stay square and sharp at every size, look and Windows scaling.
- An item without a texture in that list, and everything in the friends' file, shows the drawn icon. The sidebar is a dark panel in the app's own type there, and the menu a grid of the app's own slots.
- The letters (`font/ascii`) and the chest's screen (`gui/container/generic_54`) are whole sheets of 128 and 256 pixels: `mojang.mjs` lets only these two be larger than 16.

## The bar on top
The dark bar isn't part of the app. Its choices stay in the URL's hash, so a link or a reload keeps them:

| Parameter | Values | What it chooses |
|---|---|---|
| `topic` | `d1`, `d3`, `d4`, `d5`, `d6`, `d7`, `d8`, `d9` | The topic: Structure, What a bot does, The bot's page, Chat, First run, Live view and playing, Bedrock accounts, or Presets. Without it, D9 |
| `o` | D1: `a` to `e`; D5: `a` to `d`; D3, D4 and D7: `a`, `b`, `c` | The option. In D3: Jobs, Templates, Routine. In D4: The board, The game's screen, One glance, then rooms. In D5: Marked lines, Channels, Folded stream, then folded and by pointing. In D7: Through its eyes, From outside, A map and a window. D6 and D9 have none |
| `look` | `1`, `2`, `3` | The look: Graphite, Soft depth, Quiet. Without it, 2 |
| `m` | `1`, `2`, `3` | The style of motion: Travel, Settle, Dissolve. Without it, 2 |
| `lab` | `open` | The motion lab is open instead of the app (below) |
| `who` | `new`, `user`, `admin` | Who is looking: a new friend, a normal user, an admin who also writes scripts. Without it, the user; in D6, the new friend. In D5 it's **Your right**: `admin` is the Owner, `user` a Member, and without it, the Owner |
| `role` | `member`, `admin`, `owner` | D6: what the new friend is (**As**). A Member's bot waits for an admin and an Admin's for the Owner; the Owner's waits for nobody, and nobody invited them. Without it, Member |
| `pc` | `prism`, `official`, `modrinth`, `curseforge`, `lunar`, `norisk`, `atlauncher`, `multimc`, `nothing` | D6: what afkfleet “finds” on the PC (**This PC has**). Nothing is looked for on yours. Without it, Prism and the official launcher |
| `w` | `800`, `1100`, `fill` | The app window: 800×600, 1100×720, or the rest of the page |
| `t` | `light`, `dark` | The theme. Without it, dark |
| `p` | `on`, `off` | D3: whether the person has the HugoSMP preset switched on. The app's Servers screen has the same switch there. D9 has none: a preset applies by itself |
| `right` | `control`, `manage`; D4, D6, D7 and D9 also `view` | D3, D4, D6 and D9: what the person may do with `Miner_2`, which `sam` shares with them: the admin, and in D4, D6 and D9 the user too. Without it, Control. In D7 it's what they may do with BerryBot, and without it, Manage: they're the Owner |
| `chat` | such as `busy:very,edition:bedrock` | D5: what the tuning panel's “Chat” changed (above); without it, everything is as proposed |
| `playing` | `page`, `screen` | D7: how it's shown that the person plays (**Playing**): on the bot's page, or on a screen of its own. Without it, on the page |
| `view` | such as `edition:bedrock,pc:slowly` | D7: what the tuning panel's “View” changed (below); without it, everything is as proposed |
| `page` | such as `values:balance.ping,view:on` | D4: what the tuning panel's “The bot's page” changed (below); without it, everything is as proposed |
| `room` | `job`, `inventory`, `chat`, `view` | D4, option C, D5 and D7: the room that's open. Without it, the job's; in D5, the chat's; in D7, the live view's |
| `time` | `fast`, `real` | D3 to D9: how fast the fake world's clock goes (below). Without it, fast; in D5 and D7, real |
| `tune` | such as `speed:1.5,radius:4` | What the tuning panel changed (below); without it, everything is as designed |
| `alt` | such as `tight,fix` | Which alternatives of the tuning panel are on: `tight`, `inventory`, `fix`, `labels` |
| `panel` | `open` | The tuning panel is open |
| `names` | `on` | The names are on (below) |
| `only` | as `o` | One option, with the choices of topic and option hidden: for a friend who shouldn't see the others |

How dense the app is nobody chooses: a window narrower than 960 px is compact, and the admin's tables are in any window.

For example `#topic=d9&who=admin&w=1100&t=dark`, or `#topic=d3&only=a&who=new&w=1100&t=light`.

**Start over**, or another person, makes new data. Switching the option differs between the topics:

- **D1 keeps it:** its options share one fake world, so the same bots can be compared in all five.
- **D3, D4, D5 and D7 start over,** as Start over does. So all its options are played from exactly the same start: the same balances, inventories, counters and clock. Nothing set up in one option is there when you come back to it.

## The looks and the motion
**Look** in the bar changes every screen of all topics at once, without losing your place:

| Look | What it is |
|---|---|
| **1 · Graphite** | Today's app, tidied: flat, hairlines, square sheets, dense |
| **2 · Soft depth** | Cards and a floating column with soft shadows, more room, blur behind sheets |
| **3 · Quiet** | Almost no boxes: room and type divide the page; colour only where it means something |

They share the user's own values: the accent's hue (262), the cool background, 8 px corners and the spring. They differ in their surfaces, depth, type and room. The user chose **2**.

**Motion** beside it changes what a change looks like, in every look:

| Style | Its idea |
|---|---|
| **1 · Travel** | Everything comes from somewhere and goes somewhere, and one sees it on its way |
| **2 · Settle** | Things are set down where they belong, from a little above, with a little depth |
| **3 · Dissolve** | Things change where they are: one fades as the other comes, and almost nothing travels |

The user chose **2** here too.

Every motion can be turned around in the middle: click again, and it goes back from where it is, with the speed it has. Nothing has to be waited for. With reduced motion, in the panel or in Windows, nothing travels or grows any more, things fade.

What may move, and when (D2-7, D2-8):

- **Nothing moves by itself under the pointer.** While you're on the overview or on the bots' column, by pointer or keyboard, a bot that begins to need you keeps its place. It gets a mark on its head, and a line offers the new order. It comes first when you press that line, or once you've left.
- **A number that changes by itself** is simply the new one. It rolls only after something you did.
- **Pause updates** on a bot's page holds the chat and the timeline still, and in the audit log the list. What comes meanwhile is counted, and all of it is there when you switch it off.
- **A sheet with a secret**, such as Microsoft's code, leaves nothing behind: it's gone in the moment it's closed, without a fade or a copy.

**Back**, over every screen but the first, leads one screen back, as in the app today. **Alt+Left** and the mouse's side button do the same. Under an open sheet nothing goes back.

**Motion lab** in the bar opens a page with the three styles side by side, at the look that's on: a sheet, an item that arrives, one that moves between slots (also by dragging it), hearts and hunger, “Pay out now” in its button, and a line in a list. Each row plays one or all three, there and back, in a loop, or five times slower. Below them stands the inventory's slot, in the grid and alone.

## Trying the bot's page
Choose **D4 · The bot's page** in the bar, or open the file with `#topic=d4`. It opens BerryBot's page, as its owner.

**The task: “BerryBot is selling. Is it healthy? How much money does it have? Put its bread into the hand it doesn't use. And what did the server last tell it?”** Do it in **A**, in **B** and in **C**; each starts from the same moment, and so does **Start over**. The bread is in the inventory, and the hand it doesn't use is the slot with the shield.

An item is moved in three ways:

- **Drag it** to another slot.
- **By the keys:** the Tab key stops at the grid once, and the arrows go from slot to slot. **Enter** lifts the item, the arrows carry it, **Enter** puts it down, and **Escape** leaves it where it was.
- **Press it,** then **Move it**, then press the slot it should go to.

Two slots change places, also where both hold the same: nothing is ever laid onto a stack. The item stays drawn in its own slot, with a mark on it and one on its goal, until it's really there. While the job uses the inventory the move waits, with an hourglass. Before something the bot wears comes off, or something leaves its offhand, the page asks. The slot its job uses can't be moved (BerryBot's first), nor can one that isn't known.

Everything about an item stands beside it when you point at it or reach it by the keys. A press keeps that open.

### What to look at on the way
- **The switches** are in the tuning panel under **The bot's page**: which of the nine values show, on the page and on the overview's cards, who may move items and what happens while the job uses the inventory, where the bot stands, what a stopped bot shows, who gets the live view of a shared bot, the live view and its ground, the edition, and health on the cards. They change the page at once.
- **In B** everything without a place on the stage opens over it, one at a time: the inventory, the chat with its history, the job (press the job's line over the stage) and the timeline. Escape, × and a press beside it close it.
- **In C** the rooms are one stop for the Tab key, and the left and right arrows change the room. A dot on a room's name says something new happened there: a line of the server's or one with the bot's name in the chat, an event that isn't another sale, a new kind of item. A link can open a room: `#topic=d4&o=c&room=inventory`.
- **SproutBot** was never online, and **Miner_2** is `sam`'s: what you may do with it is **Your right** in the bar. What you may not do says who can change that.
- **Stop** leaves nothing of what a bot had on its page, since its server keeps nothing either. **A stopped bot shows** in the panel compares that with what it last carried.
- By itself, BerryBot farms, sells, eats, gets hurt now and then, and opens a chest for a few seconds about once a minute.

### What “Make it happen” offers
| To see | Do this |
|---|---|
| A bot that's online and not doing its job | **The server restarts: into the lobby and back**, **Move it off its spot** |
| Armor and offhand that aren't known: nothing changes for ten seconds, then they fade | **It opens a chest for 15 seconds** |
| Hearts that go and come back | **It takes damage**, **It dies and comes back** |
| Ten hearts that are worth 40 | **The server raises its health to 40** |
| A slot, or everything, that isn't known any more | **One slot isn't known any more**, **It changed worlds** |
| A bot from which nothing comes | **Its machine is too old for live facts** |
| Everything as last known | **The connection to the fleet drops**. The whole fake world stands still until it's back |
| A value in the server's own words, and one that's gone from the sidebar | **Its balance can't be read**, **The sidebar has no line “Stars” any more** |
| A text of the server's that's too long for its place: the rest is behind its “?” | **The balance's line is very long** |
| A move that waits, is refused, or pauses the job | **The job uses the inventory now**, with the switch **When the job is using the inventory** |
| A move the server takes back | **The server refuses the next move**, then move something; or put bread on its head |
| A move nobody knows the end of | **The next move's answer gets lost**, then move something |
| Items that can't be moved, as somebody plays as the bot | **sam plays as this bot**, and **sam hands it back** |

## Trying the chat
Choose **D5 · Chat** in the bar, or open the file with `#topic=d5`. It opens BerryBot's page as the fleet's Owner; press **Chat**. This is the one chat the user decided on (option B, the channels, with D5-1 to D5-17 built in). The three other options are gone; the build with all four is kept as `target/afkfleet-prototype-d5-options.html`.

**The task: “BerryBot's chat on HugoSMP is full of the server's adverts. Did its last payout arrive? Did a player say something to it? Put the vote adverts away for yourself. Then give TPA requests a colour of your own and make them stand out.”** Every name and every line is made up.

- **Kinds.** Every line has a kind, and every kind a colour, an icon and a chip: payments, the bot's sales, the server's answers, private messages, TPA requests, players' chat, clan chat, lines about players, auctions, the server's messages, adverts and warnings. HugoSMP's preset brings them.
- **The chips over the lines** are the same kinds, each a filter, with **All** and **To the bot** first. Those that don't fit are under **More**. Under a chip, **Look further back** goes through the lines before those the app has, and **Show around it** leads back to where a line was said.
- **Filled or outlined.** A filled chip means the line looks exactly like the server's own message. An outlined one means a player could have written it. A player's line never gets the payments' chip.
- **A line that only mentions the bot** has a small @ behind it, and nothing louder.
- **What's put away folds** into one line with its count, where its newest line stands. A press opens it in place. A warning, a private message and a line that names the bot never fold.
- **A press on a line**, or Enter on it, opens **Show lines like this as …**: which lines are meant, their kind (one there is, or a new one), the chip's name, colour, icon, and one of four looks (stands out, normal, quiet, put away), with real lines as they'd look. **For me** is the default; the Owner also has **For the fleet**.
- **Kinds of line**, at the chat's foot, lists every kind with whose it is, and what you sorted yourself.
- **The band over the rooms is one row in the chat's room**, with the balance in it, so the chat has more lines. **Health, hotbar and job** shows it whole.
- **A payment line** has **In the Job room** behind it.

### What the app knows of a line
Three things, and no fourth: the server names a player for it; it has a player's form, where the name in the text is that of whoever wrote it, unchecked; or nobody is named. A line that fits a form of the preset's as a whole gets a filled chip. A look changes nothing a job or a script reacts to.

The clock starts at the real pace here (**Time: Real**). While the pointer or the keys are on a line, nothing moves; what comes meanwhile is counted at the lower right.

### The switches
Under **Tuning**, the part **Chat**. The switches that were about the other options are greyed.

| In the hash (`chat=`) | What it changes |
|---|---|
| `busy`: `calm`, `busy`, `very` | How much the server says |
| `edition`: `java`, `bedrock` | BerryBot's edition. On Bedrock every player's line is the server's text without a sender, so only a player's form tells it |
| `has`: `pages`, `hour` | What the app has of the chat: its last 50 lines and 50 more each time you scroll up; or, pretended, the whole hour |

**Your right** in the bar shows the same bots to the **Owner** or to a **Member**. A Member changes their own look; only the Owner has **For the fleet**.

### What “Make it happen” offers
| It | What happens |
|---|---|
| A payout arrives | `/pay`, and the server's two lines |
| A player whispers to the bot; A player names the bot | One line each |
| Forty adverts in a minute | One every second and a half |
| A player writes a line that looks like the server's | Eleven lines by `Trader22`. None gets a filled chip of payments |
| A player writes to the bot through a plugin | “[Fieldmouse -> me] …”: a private message that only the preset's form tells |
| The server changes its prefix | `[Vote]` becomes `[Voting]`, and back |
| Close afkfleet and open it again | The chosen chip and the open folds are gone (D5-14); the looks stay |

### The short check
`node scripts/look-d5.mjs [mine] [light] [1100]` opens every screen of the chat once, presses the main buttons and takes a picture of each into `target/shots/d5-look/` (T-10). The long checks of the four options went with them.

### What isn't built
- **Servers → “How a player's line looks”** for admins (D5-7): the chat says where it would be.
- **Somebody with View on a shared bot**, and the share sheet's sentence about who reads the chat (D5-11, D5-12).
- **A second server whose players' lines can look like anything**, where every payment's chip would be outlined.

## Trying the live view and playing
Choose **D7 · Live view and playing** in the bar, or open the file with `#topic=d7`. It opens the live view of BerryBot's page, as the fleet's Owner. The task stands under the bar; × puts it away, and **Start over** brings it back.

**The task: “BerryBot stands in its farm. Is anybody near it? Then play as it for a moment, leave it somewhere else, and give it back. Does it go on selling?”** The farm, the lobby and everybody in them are made up, and built by code.

**The room is decided (D7-1, 2027-01-01): two pictures at once.**
- **What the bot sees** is the large one at first. Drag to look around; the bot's own head doesn't turn. **Look ahead again** goes back.
- **The map** is the small one beside it: the ground from straight above, the bot as an arrow, everybody else as a dot. It shows only what's open to the sky or to the bot (D7-2).
- **A press on the small picture makes it the large one.** The choice is kept, here until **Start over**. The large map is moved by dragging and zoomed with the wheel or + and −, and names everybody.
- **A PC that can't draw in 3D** (the tuning panel's “View”, “This PC draws”) has the map in the whole room, and a line under it says why.
- **Playing is a state of the bot's page.** The screen of its own, and the pictures A (the bot's eyes alone) and B (from outside), were tried and aren't offered any more. A link with `o=a`, `o=b` or `playing=screen` still opens them, for the long checks of the rounds before (`check-d7.mjs`, `task-d7.mjs`, `shots-d7.mjs`), whose steps for C no longer fit the decided room.

`node scripts/look-d7.mjs [mine] [light] [1100]` is the short check of the decided room (T-10): the two pictures, the swap, a PC that can't draw, the task once, somebody else playing, a Bedrock bot and a person with Control, with a picture of each in `target/shots/d7-look/`.

Under the picture stands who's near, in words: “Fieldmouse, 6 blocks behind it”, or “BerryBot sees nobody within 32 blocks.” As many are named as fit into the line whole, up to four, and then it says how many more there are. What there is to say about the picture itself (plain colours, a slow PC) stands there too, and never on the bot. A name that a server sends has a light, square ground of its own, is cut at 32 characters, and only the nearest twelve are written: the app's own words never look like that.

In every option the picture is one stop of Tab: the arrows look or turn, + and − zoom, and Home puts it back. **Fill the window** gives it all the room; Esc goes back. **?** says what the picture leaves out, and in C what the map's signs mean.

**Playing** in the bar says how the app shows that you play: **On the page**, where the bot's page stays and what can't be changed meanwhile says so, or **A screen of its own**, one calm screen until you've read what came of it. For everybody else who sees the bot, both look the same. Both say who joined (“Your Minecraft joined as Robin_2.”), with **That wasn't me**, and every end says what the bot does next.

**A Bedrock bot has neither the view nor playing in the first version.** Set **BerryBot's edition** to Bedrock under **Tuning** to see how that's said, and **A Bedrock bot's view and playing** to **As built** for what was built for it.

### Your game is pretended
The prototype starts no game and looks for none. The strip under the app, **Your game, pretended**, stands for your own Minecraft once **Play as this bot** was pressed. Its buttons are off while they'd make no sense, and say why. Its last line says what your Minecraft shows, also when somebody else ended the game: “alex took BerryBot back.”

| It | What happens |
|---|---|
| Your Minecraft joins | You're in, and the bot's job waits. One time in two its job is in the middle of a sale, and your game joins after it |
| Walk 40 blocks away; Fall into a hole; Walk back onto its spot; Go to the lobby | The bot is somewhere else when you give it back |
| Take the berries out of its first slot | Its job has nothing to sell with. Afterwards **Move berries there** puts them back, without another game |
| Die; Respawn | The death screen. Who leaves there gives back a bot that comes to life by itself |
| Leave the game | The same as **Give it back** |
| The connection stalls | After a few seconds the bot is given back by itself |

### The switches
Under **Tuning**, the parts **View** and **Playing**. The first value of each is the start, and what's proposed: each switch is a question that isn't decided. One that's about another option is greyed.

| In the hash (`view=`) | What it changes |
|---|---|
| `edition`: `java`, `bedrock` | BerryBot's edition |
| `offers`: `not`, `built` | A Bedrock bot's view and playing. Not in this version, as the user decided for the first one: the live view's room is one sentence, another one stands in the place of **Play as this bot**, and **Make it happen** has nothing of either. BerryBot starts over when it becomes such a bot or is none any more, so no game is left. Or as built: it's played with Minecraft: Java Edition too, and its view knows no names. A Java bot is the same either way |
| `pc`: `well`, `slowly`, `not` | What this PC can draw: all of it, less far and fewer pictures a second, or nothing in 3D |
| `pictures`: `textures`, `flat` | The user's own file alone: Minecraft's textures, or the plain colours everybody else has |
| `over`: `nothing`, `hud` | A: hearts, hunger, the hotbar and the last chat lines over the picture |
| `reach`: `2`, `1`, `3` | How many chunks the view reaches each way |
| `full`: `again`, `line` | When all of the machine's views are in use: try again in a moment, or a place in a line |
| `asks`: `60`, `1`, `5`, `10`, `30` | After how many minutes a view nobody touches asks “Are you still watching?” (60, D7-3) |
| `hidden`: `out`, `shown` | Players the game hides, such as invisible ones |
| `background`: `pauses`, `goes-on` | The view of a window that can't be seen, such as a minimised one. A window that's only behind another one, or on a second monitor, goes on (D7-3) |
| `cannot`: `says`, `map` | A and B on a PC that can't draw them: a sentence, or C's map |
| `opens`: `room`, `filled` | At 800 × 600 the view opens in its room, or filling the window |
| `after`: `waits`, `walks` | A bot that's given back away from its spot: its job waits and you're asked, or it walks back by itself where it can |
| `spot`: `has`, `none` | Whether BerryBot's job has a spot. Without one it goes on where you left it |
| `worlds`: `named`, `plain` | Whether the preset names the server's worlds. Without, the lobby is “another world” |
| `here`: `undo`, `asks` | **Use where it stands now**: one press that can be undone, or a question first |
| `payout`: `waits`, `at-once` | A payout that fell due during a game, once the bot is given back in another world |
| `reminder`: `no`, `hour` | Whether the owner is told again of a bot that has stood away from its spot for an hour |
| `own`: `as-set`, `page` | A game that ended without you is told where you played, or always on the bot's page |
| `notice`: `always`, `first` | The sentence about unverified chat messages: every time, or for the first three games |
| `java`: `says`, `hides` | **Play as this bot** without Minecraft: Java Edition on this PC |
| `free`: `says`, `hides` | **Play as this bot** on a bot that waits for a free place in the fleet |
| `bedrock`: `small`, `asks` | On a Bedrock bot, that it takes Java Edition: in small letters, or asked at the first press. Greyed until `offers` is `built` |
| `stop`: `control`, `manage`; `restart`: `manage`, `control` | Who may stop or restart a bot somebody plays as |
| `watch`: `no`, `yes` | Whether others with Manage can watch while somebody plays |
| `place`: `stays`, `goes` | Whether they keep **Show where it stands** meanwhile |
| `chat`: `played`, `all` | What View and Control read of the chat of a played time |
| `changes`: `untold`, `told` | Whether the owner reads what the bot has less after somebody else played |
| `whose`: `own`, `shared` | Whose bot it is. **Your right** in the bar sets it |

**Your right** in the bar shows the same moment to the **Owner** and to a friend with **Manage**, **Control** or **View**, for whom alex has shared the bot.

### What “Make it happen” offers
| It | What happens |
|---|---|
| Fieldmouse goes away; … comes back | Nobody is near, and then somebody is |
| A player comes near; A mob walks into the farm | `NightOwl` comes up the path, or a zombie wanders in |
| An invisible player stands beside it | It's left out, unless the switch `hidden` says otherwise |
| A mob is named “This PC can't draw the view”; Somebody's name has 200 characters; 100 armour stands with names stand around it; Those with the odd names go | Names a server or a player can send |
| The view falls behind; … falls silent | What's shown is a few seconds old, or nothing comes any more, and it says so |
| The graphics are lost; …, and stay so | As after the PC slept: it's drawn once more, and if that fails it says so |
| Nobody touched the view for a while | “Are you still watching?” A little later the view ends by itself |
| All of the machine's views are in use; Your live view is opened on another PC | No picture, why, and **Try again** or **Use it here instead** |
| Its machine is too old for the view; … was updated | No picture until an admin has updated it |
| BerryBot changes worlds | Into the lobby, and back after a while |
| No machine of the fleet has a free place for BerryBot; A machine has … | It waits, with nothing to see and nobody to play as; then it joins |
| This PC can't draw the view; … draws slowly; … draws it well again | As the switch `pc` |
| The window was minimised for a minute | The view had stopped, and is fetched again |
| The next game arrives in the middle of a sale; … of a payout | Your game joins once that's finished |
| sam is faster (while your game is on its way) | sam began a moment before you |
| sam plays as this bot; sam gives it back | What everybody else sees while somebody plays |
| sam ends your game (while you play) | Your game ends, and not by your own hand. sam never had the bot, so it isn't “took it back” |
| HugoSMP kicks BerryBot: it restarts; … somebody joined with its account; … it's banned | The three kinds of kick. Only after the first it joins again by itself |
| A payout falls due | During a game it waits, and is told afterwards |
| alex lowers your right to View; alex stops sharing BerryBot with you; alex shares it with you again | For a friend's right in the bar, also while you watch or play. Nothing says then where the bot is |
| You close afkfleet (while you play); You update afkfleet (while you play) | It asks first |
| The connection to the fleet drops; … is back | The bot is given back by its machine, and that's told once the fleet answers again |
| Your Minecraft is another version than the bots'; There's no Minecraft: Java Edition on this PC; Minecraft: Java Edition is on this PC again | D6's answers, here on the bot's page |

### What to look at on the way
- Is it seen at once that somebody stands behind the bot? In A they aren't in the picture until you turn. Do you read the words under the picture, or look at it?
- In B, is the bot found under its roof, and does the cut confuse?
- In C, do you look at the map, at the window, or from one to the other?
- Before your game joins: is the sentence about chat messages clear enough that the game's own notice frightens nobody?
- After you gave it back: is it clear that the bot doesn't sell, why, and what to do?
- Let it be ended in every way “Make it happen” has: does one of the sentences leave open what the bot does next?
- Take the right away while you play, or look as Control or View while sam plays: is anything said that you shouldn't read, or missing that you'd want?
- On the page or on a screen of its own: which one would you want to see when you come back from your game?

## Trying the Bedrock accounts
Choose **D8 · Bedrock accounts** in the bar, or open the file with `#topic=d8`. The task stands under the bar.

**The task: “Your friend plays Bedrock. Add their account as a bot on Lantern Vale and let it sell sweet berries. Then find out two things: can it also put items into the auction house, and what must your friend do before they play on that account themselves?”**

**It's option C, “What works here” (D8-7), inside the decided screens (T-11):** the column and the overview of D1, the look of D2, D4's page with its rooms, D6's “Add a bot” and D7's live view. There's no screen that's only Bedrock's. Option A, a page of limits before linking, is taken out.

**Every Bedrock example is on a made-up server.** Lantern Vale, Amber Hollow, Pebble Realm, Gravel Kingdom and Northwind don't exist, and no Bedrock bot here plays on a real server or has a real date. Whoever adds a Bedrock example keeps to that (`src/shared/world/madeUp.ts`).

- **The fleet** is the other topics', with two more bots on Lantern Vale, which kim made a preset for: **MossyFox7**, a Bedrock bot that stands AFK there, and **MossyFox**, the Java edition of the same Microsoft account, linked and never started. “Java” or “Bedrock” stands beside every name.
- **“Add a bot” begins with two cards,** Java and Bedrock. After the Bedrock card the code's page also says “A Bedrock account is only for servers that allow bots.” Nobody signs in at Microsoft: after a few seconds the account is your friend's, **BerryFan**.
- **Where it plays:** Lantern Vale says that Bedrock players can join and that a Bedrock bot of this fleet last joined 12 days ago. **Another server** lists four more that the fleet knows, three of them dimmed with why (no way in for Bedrock players, on the list of servers that ban, a newer Bedrock version), and takes any other address.
- **Its job:** Shop sign, a made-up job of that server's preset, is dimmed, since its script writes on a sign. Auction and Click-farm say that it isn't known: the one types a command and nobody has tried it on Bedrock, the other presses whatever is in front of the bot. The others can be chosen.
- **What works here** stands on the last step, before the bot is started, and behind the word **Bedrock** beside the bot's name.
- **On its page:** no way to play as it, no live view, and at the Sell job whether the menu keeps its items.
- **Start MossyFox** to see the question before the second edition of one account joins the same server.

**Make it happen** has “To Bedrock accounts” first: who signs in next (your friend, the Microsoft account that's SpareAlt too, an account without an Xbox profile), three kinds of kick, “online already”, the machine's Bedrock part restarting, a job that meets a window it can't open, and what the first sale shows of the menu. Most of them are for the Bedrock bot whose page is open.

**Early version: admins alone** in the bar is the version in which only the fleet's owner and its admins link a Bedrock account. As a Member the two cards are gone then.

What the prototype doesn't have: the machine's page for an admin, and a head that's drawn differently for a Bedrock account (every head here is drawn from the name).

`node scripts/look-d8.mjs [mine] [light] [1100]` does the task once and presses what can happen, with a picture of each step in `target/shots/d8-look/`. It fails if a Bedrock account's way, its list or its page names a real server or a date.

## Trying the first run
Choose **D6 · First run** in the bar, or open the file with `#topic=d6`. It begins as a new friend, before the door.

**The task: “Your friend invited you. Get a bot online on HugoSMP, and then play as it yourself once.”** The invitation is in the clipboard: **Paste the invitation** in the bar puts it in. Do it as a **Member** first. Then choose **As: Owner** in the bar: they type their server's address (**Paste the address**) and sign in, and their bot waits for nobody.

What isn't yours to do in it:

- **Microsoft's page** signs you in by itself after a few seconds.
- **The admin's word:** once you've pressed **Start when approved**, press **Make it happen**, **An admin approves your bot**. The bot goes online by itself, wherever you are in the app then. Try **Close afkfleet and open it again** before, too: it goes on where it was.
- **Your Minecraft** arrives by itself, five seconds after the click. Which launcher the PC has is **This PC has** in the bar.
- **Fill in this page** types a name and a password, or the six digits, always the ones that fit the page. Where new recovery codes ask for the password, any is right but `wrong`.

### What to look at on the way
- **The door** has a first page with two ways in; you can also paste right there. An invitation is answered at once, a wrong one stays in the field with what's wrong under it. The six digits that switch 2FA on sign you in too.
- **The guide** has no bot in it. Its rail names three stages, **Joining**, **Your account** and **This PC**, and only counts the pages in one. **Your account** can't be put off. After it, **Later** puts one thing off and **Finish later** the rest.
- **The last page's answer** opens the app: the guide's card becomes the app's window, with a greeting. Any press or key ends that.
- **Which instance** is picked from a list: afkfleet reads the names of the folders in the launcher's instances folder, and opens no file there. **Mine isn't in the list** takes a typed name.
- **The start card** over the bots says the next thing alone: add your first bot, whom it waits for, what you left for later, one after the other, and at the end how to play as the bot. At the next visit it's gone.
- **“Add a bot”** begins at Microsoft's code. How your account is handled was said in the guide, and stays under **Accounts**.
- **What you left for later** is under your name, **Profile**, “This PC”.

### What “Make it happen” offers
At the door:

| To see | Do this |
|---|---|
| What the door doesn't take | **Paste an address that hides another one**, and the three below it. Each says what's wrong and leaves the text as it was |
| An address alone, a used invitation, a server that doesn't answer | **Paste only the address**, and the two below it |
| A fleet with its own certificate | **Paste one of a fleet with its own certificate**, then **Choose the certificate file**: the file's fingerprints are compared with the invitation's. **Choose a certificate file that's another one** shows them differ, and **Choose a certificate file with one more in it** one the invitation doesn't name: neither is taken |
| Signing in at such a fleet | **I have a sign-in already**, then **Type home-fleet.example.com, which has its own certificate** and **Connect**: its certificate isn't trusted. Choose the file or paste it as text (whatever begins with `-----BEGIN CERTIFICATE-----`), and compare the fingerprints yourself |
| Getting back in | **You closed afkfleet before your 2FA was set up**, or, at “Scan this”, **Close afkfleet and open it again** |
| Six digits that come too late | At “Scan this”, **The ten minutes for your 2FA are over**, then the digits: you sign in again, and there's a new picture |
| Recovery codes nobody saved | **You closed afkfleet on the recovery codes' page**, then sign in: the start card says it first, and makes new ones once you've typed your password. Under **Profile** you can too. **Later** puts it behind the other things, until the next visit |
| The Owner's very first time | **As: Owner** in the bar, then **The Owner's first time: their sign-in was just made on the host**: signing in leads to their 2FA and their recovery codes, and then into the guide |
| The end of the guide | **Go to the setup's last page**, and **Leave the setup half-way** straight into the app |

Once you're in the app:

| To see | Do this |
|---|---|
| What Microsoft's code can come to | At the code: **It's declined at Microsoft**, and the entries below it, down to **The account has no Minecraft: Java Edition**. **It's linked already, and it's yours** needs an account of your own, so be the **User** |
| The tries a day | **You have 3 tries left at Microsoft today**, then **Add a bot**: each code is one, used or not. **You have no tries left at Microsoft today**: it's said before any code |
| As many accounts as you may have | As a Member: **You have as many accounts as you may: 10**, then **Add a bot**: it's said before the code. **An admin raises your limit** while that stands there |
| Refused by an admin | **An admin refuses your bot**, then what to do about it |
| A full fleet | Once the bot is approved, **No machine of the fleet has room for your bot**: the start card says whom to ask, or as the **Owner** what to do. **A machine of the fleet has room again** ends it |
| Another PC | As the **User**, **Sit down at a new PC**: the whole guide again, without an invitation, and “Welcome back” at its end |
| An empty list of instances | **Your launcher's instances were moved**, then set up Prism: it says that it found none, and asks for the name |
| The game's file isn't there | **Minecraft's own file isn't on this PC yet**, as before a new version's first start, then **Look on this PC** at the pictures |
| The test's ends | **Your Minecraft is the wrong version**, **Its number means two versions**, **No Minecraft arrives**, **The port is taken**, then **Test it** or **Play as this bot**. A chosen end counts once |
| The bots move to a new Minecraft | **The bots move to a new Minecraft version**, with your Minecraft and the pictures set up: “This PC” says in one notice what's to do for each. The old pictures stay until the new ones are here |
| Somebody else has the bot | On a bot's page, **sam plays as this bot**. Its owner and the fleet's admins have **Take it back**. **Stop** asks first, since it ends sam's game, and the **Timeline** then names both |

And without it:

| To see | Do this |
|---|---|
| Wrong digits | Type `000000`; every other six digits are right |
| The wrong account | At “Where does it play?”, **Not this one? Remove it** |
| Another server | **Another server** at the same place, such as `play.example.org` |
| A day of waiting | After **Start when approved**, **Skip a day** in the bar: the card then offers a text to send to an admin |
| Who may play as a bot | **Right on a shared bot** in the bar, then `Miner_2`: **Play as this bot** and **Take it back** are there with **Manage** alone. With **Control** it says so, and **Stop** is there |
| An admin raises a limit | As the **Admin**, **Admin**, **People**: `robin` has 10 of 10. **Raise the limit** |
| What the invitation is made of | The same place, **Invite someone**. With **The fleet has a certificate of its own** the text also holds its fingerprints |
| What each launcher needs | As the **User**, under your name **Profile**, “This PC”, **Set it up**, for each **This PC has** |
| Doing it by hand | **This PC has: Only the official launcher**, **Modrinth** or **CurseForge**: the saved entry, the rule beside it, and what stands on the bot's page after the click |
| Playing from the overview | Once your Minecraft is set up, **Play as this bot** is on the card of each bot you manage |
| Taking an account away | **Accounts**, **Remove**: afterwards it says what's left at Microsoft |
| The game's pictures | “This PC” in **Profile**. **Prism** and the official launcher have the file. With the others there's nowhere to look, and it says so: **Download from Mojang** and **Choose a file**. Only the user's own file really changes the pictures |

What a program on a real PC would do is pretended: the instances are made-up names, no folder is read, no launcher is started, and nothing is downloaded.

## Trying the presets
A preset is what a bot knows about one server: the commands it types there, and what the server's texts mean. **HugoSMP** has one that comes with afkfleet. **Example Survival** has none, but `kim` made one and shared it, and `AfkBot1` goes by it. The admin (`alex`) also has `KelpBot`, which is `kim`'s: he manages it by his role, as he doesn't `Miner_2`, which is `sam`'s, the Owner's. Every command, title and text of a server is made up. **Start over** undoes everything.

### Making a preset by pointing
Try this first. Be the **user** (`kim`), open **Servers**, then **New preset**.

1. **Which bot do you look through?** On HugoSMP that's `BerryBot`, the only one that's online and that kim manages, so it's chosen already. Under it stands why the others can't be: one is stopped, one is `sam`'s.
2. **A line of the sidebar.** **Pick** beside "The balance's line" shows at once what BerryBot sees at the right of the game. Click **Money**: its name and how it's read are filled in, and under the field stands what it reads right now.
3. **A button in a menu.** Type `/sell` as the command that opens the menu. Under it stands what will happen, also that a command that does more than open a menu does that too; then press **Open menu**. BerryBot types the command, and the menu it got is shown. Click the green gem (**Sell all**): the menu's title and the button's name are filled in.
4. **What the server says.** **Pick** beside "What the server says after a sale" lists what HugoSMP said lately. **Use that, with blanks** takes the sentence, with a blank for what's different each time.
5. **The rest by hand.** Every field can be typed. Try `/pay AfkMain` as the command that pays: it's refused, with the reason.
6. Give it a name and press **Make it**. **Use it** beside BerryBot says what will be different, and puts it on the bot.

By keyboard: Tab goes to the sidebar's lines or the menu's buttons as one stop, the arrow keys go from one to the next, Enter picks.

| To see | Do this |
|---|---|
| The menu waits for a payout | **Make it happen**, **A payout runs when the next menu is opened**, then **Open menu**: it says that it waits, and opens by itself |
| A command that opens no menu | Type `/spawn`, then **Open menu**: it says so, and the fields stay to type by hand. That command also took BerryBot off its spot, so its job rests: its page says it. `/shop` opens nothing and does nothing else |
| Looking too often | Open the menu seven times: the seventh says when it's possible again |
| What a look leaves behind | `BerryBot`'s page, **What it sent and read**; as the admin also **Admin**, **Audit log** |
| No bot to look through | Choose **Example Creative** as its server: every field can still be typed |
| The game's own letters and chest | The same in the user's own file |

### The shipped preset
| To see | Do this |
|---|---|
| What everyone sees | **Servers**, then **HugoSMP**: what it brings, every value, one of them corrected by `sam`, and who uses it |
| The same with View alone | **Right on a shared bot: View** in the bar, then `Miner_2`: its preset and what it brings are there, and nothing to press on the bot |
| What a job types on the account, and the note on the server's rules | `BerryBot`, **Change job**, **Sell**; and **Settings** beside **Pay out** |
| The server renames its menu, for a user | Open `BerryBot`, then **Make it happen**, **HugoSMP renames its sell menu**: the job waits and says who can put it right, with a text to copy. **Another admin puts the HugoSMP preset right**: it goes on by itself |
| The same for the admin | **Put it right** leads to the value, with what the bot sees: **Use that**, then **Correct it for everyone**. Go back: the job goes on |
| Back to the shipped value | As the admin, **Servers**, **HugoSMP**, under "The button that sells" |
| A new release that asks nothing | **Make it happen**, **A new release, with a new HugoSMP preset** |
| A new release that asks | **A new release that also has a corrected or suggested value**, then **Servers**, **HugoSMP** as the admin: one of two, value by value |
| What only a release changes | **Servers**, **HugoSMP**: the note under the sidebar's values and under the texts for someone else's login |

### A payout's answer nobody knows (D9-7)
| To see | Do this |
|---|---|
| It stops, and what "It arrived" does | Open `BerryBot`, then **HugoSMP confirms a payout in other words**: that payout stops, the job goes on. **It arrived: go on** says whom the answer is suggested to; **Leave it stopped** suggests nothing |
| The suggestion, for the admin | As the admin, **Make it happen**, **Somebody else suggests a payout's answer to you**: a count at **Servers**, and the whole sentence at "What the server says after a payout", with blanks for who and how much. Once more, and it's suggested by 2 people. **Add it** puts it beside the answers the preset knows: a payout with any of them counts as paid. **Back to the shipped value** takes the added ones out again |
| An answer that isn't one | The same way, then **Don't add it**: the suggestion and its count go, the audit log has it, and nobody's payout suggests that sentence again. It can still be typed in with **Correct** |
| The same for a preset's owner | As the user: it's for `kim`'s shared **Example Survival** |
| Only a player wrote something | Open `BerryBot`, then **After a payout only a player writes something**: nothing is suggested, whatever you press |

### A renamed command (D9-8)
| To see | Do this |
|---|---|
| The admin suggests another one | As the admin, open `BerryBot`, then **HugoSMP renames its sell command**. **Suggest another command** leads to it: type `/sellall`, **Suggest it**. No bot changes. Go back: **Use it on my 4 bots** takes it, on `kim`'s `KelpBot` too, and `Miner_2` goes on waiting for `sam` |
| Somebody with Manage takes it | As the user, rename the command, then **Another admin suggests that command**: it stands on the waiting job, on the preset's line and on the overview. With **Right on a shared bot: Manage** it's for `Miner_2` too |
| The admin takes it back | On **HugoSMP**, **Take it back** beside the suggestion. As the user, **Another admin takes that suggestion back**: a bot that accepted it before goes on typing it and says so on its preset's line, with **Go back to /sell** for someone with Manage |
| What's left of it | As the admin, **Admin**, **Audit log**: the suggestion, and one line for each bot |
| A release brings a command itself | After a suggestion, **A new release, with a new HugoSMP preset** ends it, and every bot goes on. **A new release that also has a corrected or suggested value** brings another one, and the admin picks |

### People's own presets
| To see | Do this |
|---|---|
| A copy with another command | **Servers**, **HugoSMP**, **Make my own copy**: change `/balance` to `/bal`, then **Make it** |
| Picking it on a bot | `BerryBot`, **Use another**: what the bot types instead stands there before you take it |
| Sharing it | On your own preset, **Share with the fleet**. **Change it** then says whose bots get the change at once and whose don't |
| Its owner changes it | As the admin, open `AfkBot1`, which goes by `kim`'s, then **Make it happen**, **The owner of a shared preset changes it**: what changed, **Accept** or **Keep the old one**. After keeping it nothing asks again: **There's a newer version** on the preset's line opens the same once more |
| A private one, below Manage | As the user, **Make it happen**, **sam puts a private preset on Miner_2**, then `Miner_2`: its name and one line why. Where a job is set there, under **Settings of Pay out** or **Change job**, someone with Control reads the names of the commands it will type, and nothing else of the preset (D9-14). With **Right on a shared bot: Manage** the name leads to what's in it. **My HugoSMP** says to its owner who sees what |
| Deleting one's own | As the user, **Servers**, **My HugoSMP**, **Delete**: which bots it's on, and what becomes of each. For a server no preset ships for: give `AfkBot1` the job **Sell**, then delete **Example Survival** |
| Its owner deletes a shared one | As the admin, open `AfkBot1`, then **The owner of a shared preset deletes it**: **Keep it**, **Pick another** or **Make it my own copy** |
| The original of a copy changes | As the user, **A new release, with a new HugoSMP preset**, then **Servers**, **My HugoSMP**: **Take it over** or **Leave mine**, value by value |
| One's own preset that no longer fits | Put **My HugoSMP** on `BerryBot`, then rename the menu: now the user puts it right themselves |

The three people have a fake world each: what `kim` changes as the user isn't there when you switch to the admin. That's why what somebody else does is in "Make it happen".

### Where to find what the user wasn't asked
The design track added these to the decisions, or read them so. Each can be seen here:

| What | Where |
|---|---|
| Who was paid and how much are blanks in a suggested answer (D9-7) | **Add it**, on the preset's screen |
| A suggested answer can be turned down, and isn't suggested again (D9-7) | **Don't add it**, beside **Add it** |
| A preset can know several answers to a payout, and an added one replaces none (D9-7) | The same; **Correct** beside it has one answer a line |
| A suggested command can be taken back: who accepted it keeps it, and can go back (D9-8) | **Take it back**, beside the suggestion, and the bot's page afterwards |
| When a command opened no menu and moved the bot, the sheet says so too (D9-6) | **Servers**, **New preset**, through `BerryBot`, `/spawn`, **Open menu** |
| Once a release has a command of its own beside a suggested one, an admin picks (D9-8) | **A new release that also has a corrected or suggested value** |
| "What it sent and read" and the balance stay as they are under a private preset (D9-9) | `Miner_2`'s page after **sam puts a private preset on Miner_2** |
| Of other people's bots, the delete says only that they keep their version (D9-10) | **Example Survival**, **Delete**, as the user |
| The three ways on for a bot whose preset was deleted (D9-10) | **The owner of a shared preset deletes it** |
| What an admin sets for the server itself counts beside the preset's texts (D9-12) | **Servers**, **HugoSMP**, under "Someone else logged in" |

## Trying the jobs
D3 begins with **option A, the jobs, as they were decided** ([decisions.md](../docs/design/decisions.md), D3-1 to D3-12). Everything here is in topic D3, option A. **Start over** undoes all of it.

### The three things to try first
1. **The time, with the wheels.** Open `BerryBot`, then **Settings** beside **Pay out**, then **On a schedule**. The two wheels take the mouse's wheel, a drag or a throw, the arrow keys (Page up and down go further), and typed digits: `0830` sets both. They go round, and a wheel on its way can be caught. **Time zone** can be searched. The line below says what comes of it: "Next payout: Friday 25 Dec, 18:00 (Berlin), in 2 days".
2. **The payout's schedule.** Choose every day, every … days or chosen days, then press **Skip to the next payout** in the bar: the clock stops just before it, and the payout comes. Then **Make it happen**, **Stop it over a due payout**, and start the bot: it pays once, and says that it was due while the bot was off.
3. **A job without a payout.** Give `BerryBot` the job **AFK**, or **Mine**: the payout and the quick actions it can't use are gone, not greyed out. Go back to **Sell**: everything is as it was left, the payout's schedule too.

The wheels stand in a second place: the job **Auction**, **Every day at a time**.

### What else there is
| To see | Do this |
|---|---|
| Selling when the inventory is full | Open `BerryBot` and wait: a sale comes every 12 seconds or so. The timeline adds the hour up in one line, and the chat counts the sales in one that opens |
| No sale for five minutes | **Make it happen**, **No sale for 5 minutes**; then **It sells again** |
| A job off its spot | **Make it happen**, **Move it off its spot**: the job pauses. **Put it back**, or **Use current position** in the app. **The server restarts** puts the bot into the lobby for a while |
| A fault in a job | **Make it happen**, **A fault in its job**: one sentence, and what to copy for an admin. As the admin, **Look it up** opens the Workshop, which finds the error ID, also in the whole copied line |
| A payout the server never answers | **Make it happen**, **The server doesn't answer a payout** |
| What the bot sent and read | **What it sent and read** beside the timeline's title; a line that came several times opens |
| A shared bot | Be the admin and open `Miner_2`. **Right on a shared bot** in the bar changes between Control and Manage: with Control, who gets the money, prices, amounts, a payout's schedule and the time an auction lists say "Set by its owner", "Pay out now" isn't there, and no coordinates are shown |
| Presses while the bot is busy | Press three quick actions one after the other: the second waits its turn, the third is refused |

"Make it happen" acts on the bot whose page is open, and what can't happen now says why.

## Playing the three options
The task that was compared in all three: **make `AfkBot1` sell sweet berries, and pay out to `AfkMain` every two days.** In B and C, press **Skip a day** twice then: the payout comes on the second, not on the first. In A, **Skip to the next payout** does it.

- **`AfkBot1`** has 1,24M, only stays online, and carries sweet berries; a farm drops more onto it.
- **`BerryBot`** farms, sells and pays out already.
- **`SpareAlt`** is stopped. Started in B or C, its first payout gets no answer from the server and is tried again later. In A its job is Place, which has no payout.
- **`Miner_2`** (only the admin sees it) is shared by `sam`. In A it sells stone on HugoSMP, in B and C it plays on a server without a preset.

A payout always says what caused it: its schedule, "2 days were over", "it had more than 10M", or "the button was pressed". It stands on the card or line, in the bot's status and in its timeline. Nobody's payout begins before somebody chose when. In B and C, one that was just set up or changed waits at least five minutes, so it isn't sent while its settings are still open.

## Time
| In the bar | What it does |
|---|---|
| **Time: Fast** | The clock of D3 to D9 runs 15 times as fast: five minutes pass in 20 seconds, and a turn, such as a sale, takes two to four. What moves by itself (chat, health, kicks) keeps its real pace |
| **Time: Real** | A minute is a minute. D1 always goes at this pace |
| **Skip a day** | A day passes at once, with every sale and payout that came due on the way. Its sales stand in the timeline by the hour |
| **Skip to the next payout** | Time passes up to three seconds before the next payout of the bot whose page is open, so it's seen to happen; one from an amount has just been paid. If there's none, the button says why |

The fake world begins on Wednesday 23 December 2026, 14:32, in the PC's own time zone.

By itself, too, the world moves: chat comes in, a farm fills the inventory, hunger falls, and every few minutes a bot is kicked and comes back within seconds.

## The tuning panel
**Tuning** in the bar opens a panel beside the app, for all topics. It changes the running app at once, and the app stays usable beside it.

| Part | What it changes |
|---|---|
| **The bot's page** | D4 alone: what the page and the overview's cards show, and how moving an item, the live view and the bot's place behave (above) |
| **Chat** | D5 alone: how busy the server is, BerryBot's edition, what the app has of its chat, the classes' colours, what folds, what's kept and who can say what a line is (above) |
| **View** | D7 alone: BerryBot's edition, what this PC can draw and how far, what lies over the picture, and what happens after a game, when all views are in use and for others who want to watch (above) |
| **Problems and alternatives** | What goes wrong with the user's own values (below) |
| **Motions** | Every motion of the app with a **Play** button, which plays it in the app on the left. The arrow beside some turns it around half way. **Slow, 5×** makes all of them five times slower |
| **How it moves** | How long a motion takes, the spring's bounce and stiffness, and reduced motion |
| **Room and size** | Spacing, type size, and the corners: a control's, in pixels; cards and sheets follow in the look's proportion |
| **Depth** | The shadows, and the blur behind sheets |
| **Colours** | The state colours' strength, the accent's hue, the background's tint, light or dark |

If a motion has nothing to show on the screen that's open, it says what to open first.

**Copy settings** copies everything as one line of JSON, the look, the motion, the density and the alternatives that are on included, to paste to the design session. **Paste settings** takes such a line, also one from the first tuning panel, which had no look yet. **Reset** goes back to what the user decided, without an alternative. Switching the look while something is changed asks whether to keep the changes or take the new look's values. The values are in the hash too, so a link keeps them.

### Problems and alternatives
Each entry says what goes wrong with the user's values. **Go there** opens the screen it shows on. **Show the alternative** changes only what the entry is about, in the running app, and **Back to mine** undoes it. Several can be on at once.

| Entry | What goes wrong | The alternative |
|---|---|---|
| Two whole bots at 800×600 (`tight`) | The overview shows two bots whole; the third's card is cut off, and an admin has five | Less room in and around the cards: a normal user sees all three, an admin four of five. The type stays. In the user's own file the hearts and the food stand there without the words "Health" and "Hunger" |
| No inventory at 800×600 (`inventory`), not in D4 and D5, whose page answers it | A bot's page shows nothing of the inventory without scrolling | In a small window it stands first at the right, over the live view |
| “Start” is the loudest (`fix`) | The only button in the accent on the overview is "Start" on a bot that was stopped on purpose | The accent is on "Sign in again" and "See the agents"; "Start" on a card is quiet |
| Labels look like buttons (`labels`) | "Java", "Stopped" and "HugoSMP preset" have the buttons' grey ground | What can't be pressed has no ground |

The list is `src/frame/alternatives.ts`. An entry stands there only if it was measured or seen: contrast, blur and the spring's bounce were measured too, and gave none.

## The names
Every part a person might talk about has a name. Switch on **Names** in the bar, or hold **Alt**: the part under the pointer gets an outline and its name, and a click copies the name instead of pressing the part. With **Shift** held, it's the part around that one. On a PC with several keyboard layouts, Alt+Shift may also switch the layout; the switch in the bar avoids that.

| Where | Names |
|---|---|
| Around everything | `note`, `menu`, `sheet-shade`, `logo`, `screen-title`, `empty-state`, `badge`, `count-badge`, `state`, `state-dot`, `bot-head`, `needs-you`, `switch`, `choice`, `choice-card`, `select`, `counter`, `problem`, `balance`, `order-offer`, `pause-updates`, `new-count` |
| Over every screen of option E and D3 | `back-row`, `back` |
| The column | `column`, `column-fold`, `all-bots`, `bot-row`, `add-bot`, `user-menu`, `nav-accounts`, `nav-servers`, `nav-workshop`, `nav-admin` |
| The overview | `overview`, `overview-summary`, `bot-card`, `bot-doing`, `power-button`, `quick-action`, `vitals`, `health`, `hunger` |
| A bot's page | `bot-page`, `bot-parts`, `bot-header`, `take-over`, `sign-in-button`, `live-view`, `chat`, `chat-line`, `chat-input`, `chat-send`, `timeline`, `event`, `status`, `stars`, `last-payout`, `inventory`, `item-slot`, `lone-slot`, `quick-actions`, `status-line`, `progress`, `settings-button`, `set-up-like`, `set-up-like-window`, `set-up-like-choice`, `set-up-like-note`, `preset-off`, `no-preset` |
| D4, in every option | `slim-head`, `nothing-new`, `never-online`, `job-line`, `values`, `value-balance`, `value-gems`, `value-stars`, `value-kills`, `value-deaths`, `value-clan`, `value-ping`, `value-keyall`, `value-played`, `value-reason`, `no-values`, `card-values`, `not-known`, `not-online`, `not-at-work` (A), `place`, `copy-place`, `show-place`, `hide-place`, `view-switch`, `view-needs`, `view-frame`, `view-ground` |
| D4: the inventory | `inventory-grid`, `worn`, `slots-used`, `bag`, `hotbar-row`, `hotbar`, `offhand-beside` (B and C), `wear`, `on-its-way`, `move-line`, `worn-question`, `take-it-off`, `leave-it-on`, `item-tip`, `item-details`, `given-name`, `item-enchantments`, `item-lore`, `item-uses`, `item-uncertain`, `move-item`, `unpin-item` |
| D4, option B | `job-strip`, `next-step`, `earned-today`, `game-stage`, `stage-says`, `stage-chat`, `stage-sidebar`, `open-chat`, `open-inventory`, `open-timeline`, `over-stage`, `over-inventory`, `over-chat`, `over-job`, `over-timeline`, `close-over`, `beside-it` |
| D5, in every option | `chat`, `nameless`, `nameless-close`, `stream`, `earlier`, `shown-since`, `earlier-more`, `chat-line`, `line-text`, `line-mark`, `line-badge`, `unchecked-name`, `to-the-end`, `chat-input`, `chat-send`, `chat-rules`, `one-line`, `try-a-line`, `try-text`, `try-pick`, `try-clear`, `tried`, `tried-because`, `problem`, `for-whom`, `rule-stopped`, `private-note`, `keep`, `cancel` |
| D5, more than one option | `chips`, `chip-all` and so on, `chip-new`, `line`, `show-around`, `further`, `further-said`, `further-look` (B and D); `where-name`, `name-word`, `the-form`, `would-catch`, `would-change`, `caught`, `changing` (B, C and D); `fold`, `fold-noise` and so on, `fold-count`, `never-fold`, `said-again`, `said-count`, `only-for-you` (C and D); `rule`, `rule-pattern`, `rule-caught`, `rule-edit`, `rule-delete`, `new-rule`, `rule-form`, `kind-about`, `rule-class`, `rules-start`, `rules-whole`, `rules-form` (A and D); `rule-text`, `put-any` and so on, `rule-from-line` (A, B and D); `class-form`, `class-name`, `class-badge`, `own-name` (A and B); `rules-who` (A, C and D) |
| D5, option A | `preset-chat`, `open-chat-rules`, `chat-rules-screen`, `rules`, `rule-new-class`, `classes`, `class`, `class-edit`, `class-delete`, `new-class`, `class-sheet`, `try-panel` |
| D5, option B | `lines-like-this`, `who-wrote`, `by-player`, `by-server`, `class-choice`, `choose-reply` and so on, `choose-new`, `like-before`, `edit-the-rule`, `exact-rule`, `told-already`, `no-players`, `only-admins`, `chat-suggestion`, `look-at-suggestion`, `suggestion-sheet`, `take-suggestion`, `decline-suggestion`, `own-suggestion` |
| D5, option C | `known-rules`, `known-classes`, `known-noise` and so on, `known-many`, `unknown-lines`, `all-classes`, `catches-now`, `known-start`, `start-delete`, `what-else`, `to-tick`, `like-before`, `ticked` |
| D5, option D | `pointed-at`, `pointed-answers`, `in-my-way`, `a-players`, `like-before`, `told-already`, `open-chat-rules`, `pointed-rules` |
| D7, in every option | `view-grip`, `view-lines`, `view-live`, `view-behind`, `view-silent`, `view-starting`, `view-not-now`, `view-again`, `view-cannot`, `view-needs`, `view-name`, `still-watching`, `still-watching-yes`, `view-about`, `view-leaves-out`, `more-below`, `close-about`, `fill-window`, `filled-view`, `filled-bar`, `view-back`, `view-keys`, `not-shared` |
| D7: under the picture | `under-view`, `who-is-near`, `near-one`, `how-drawn`, `view-slow`, `view-plain`, `to-this-pc` |
| D7: the pictures | `view-picture-box` and `view-picture` (A and B), `view-hud` and `play-on-picture` (A), `its-eyes` and `its-own` (B and C), `zoom-in` and `zoom-out` (B and C), `map-instead` (A and B), `view-map-box`, `view-map`, `map-legend`, `view-window`, `spot-is-off` (C) |
| D7: playing | `play-as`, `play-with-java`, `java-too`, `on-its-way`, `cancel-waiting`, `who-you-are`, `only-chests`, `waits-for-the-job`, `chat-notice`, `give-back`, `playing`, `joined-as`, `not-mine`, `play-lasts`, `play-dead`, `play-stalled`, `play-lost`, `take-back`, `take-back-confirm`, `given-already`, `card-play`, `see-game`, `locked-note`, `play-screen`, `play-before` |
| D7: what came of it | `game-over`, `how-it-ended`, `server-said`, `where-it-is`, `payout-waits`, `what-to-do`, `move-berries`, `play-again`, `use-here`, `use-here-means`, `undo-spot`, `read-it`, `ends-game`, `restart-button`, `closing`, `close-anyway`, `keep-playing`, `place-not-now` |
| D4, option C | `glance`, `rooms`, `room-job`, `room-inventory`, `room-chat`, `room-view`, `room-news`, `in-job`, `in-inventory`, `in-chat`, `in-view`, `item-beside` |
| D3, option A: the job | `job-card`, `job-picture`, `job-settings`, `change-job`, `job-choices`, `job-choice`, `job-setup`, `job-needs-you`, `set-by-owner`, `item-field` |
| D3, option A: its spot | `spot`, `spot-line`, `spot-room`, `off-its-spot`, `use-position` |
| D3, option A: tasks and time | `background-tasks`, `background-task`, `task-state`, `task-settings`, `payout-to`, `comes-back`, `schedule`, `weekdays`, `time-picker`, `time-wheel`, `zone-picker`, `next-line` |
| D3, option A: what happened | `exchanges-link`, `exchanges`, `exchange`, `chat-sales`, `job-fault`, `copy-fault`, `fault-copied`, `fault-lookup`, `fault-log` |
| D3, option B | `template-card`, `change-template`, `template-choices`, `template-choice`, `template-form`, `form-field`, `item-button`, `background-templates`, `background-template`, `add-template` |
| D3, option C | `routine`, `first-line`, `routine-line`, `line-blank`, `blank-window`, `line-status`, `line-switch`, `do-it-now`, `remove-line`, `add-line`, `line-choices`, `line-choice`, `price-window` |
| D3, filling something in | `item-window`, `item-search`, `item-choice`, `price-row`, `number-field`, `interval-field`, `amount-field`, `player-field` |
| Accounts, and a new friend | `accounts`, `account-row`, `link-account`, `sign-in-again`, `microsoft-code`, `first-run`, `first-run-steps` |
| Servers | `servers`, `presets`, `server-row`, `ping` |
| D9: the list of servers | `shipped-presets`, `shipped-row`, `own-presets`, `own-row`, `no-own-presets`, `open-preset`, `new-preset`, `preset-news`, `version-check` |
| D9: the shipped preset | `shipped-preset`, `make-a-copy`, `preset-version`, `never-edited`, `command-stays`, `only-a-release`, `who-uses-it`, `uses-it`, `use-it-here`, `use-it-asks` |
| D9: a preset's values | `values-selling`, `values-paying`, `values-commands`, `values-sidebar`, `values-elsewhere`, `preset-value`, `blank`, `difference` |
| D9: correcting one | `correct`, `correct-form`, `correct-field`, `correct-means`, `correct-save`, `correct-cancel`, `corrected`, `back-to-shipped`, `back-asks`, `confirm-yes`, `confirm-no`, `seen-instead`, `use-that`, `preset-asks`, `preset-ask`, `keep-correction`, `take-shipped` |
| D9: suggesting one | `suggest-another`, `suggest-form`, `suggest-field`, `suggest-means`, `suggest-save`, `suggest-cancel`, `suggested-note`, `suggested-command`, `use-suggested`, `take-back-suggestion`, `take-back-asks`, `still-typed`, `left-command`, `leave-command`, `leave-asks`, `reached-bots`, `suggested-to`, `see-suggested`, `suggested-reply`, `add-reply`, `decline-reply`, `decline-asks` |
| D9: one's own preset | `own-preset`, `change-preset`, `sharing`, `share`, `share-asks`, `original-changed`, `original-value`, `take-over-value`, `leave-mine`, `delete-preset`, `delete-asks` |
| D9: the preset maker | `preset-maker`, `own-responsibility`, `preset-head`, `preset-name`, `look-through`, `look-through-bot`, `not-through-it`, `pick-value`, `read-now`, `open-menu`, `open-menu-says`, `keep-bar` |
| D9: what the bot sees | `sidebar-sheet`, `game-sidebar`, `game-sidebar-title`, `sidebar-line`, `menu-sheet`, `menu-opens`, `menu-waits`, `off-its-spot`, `game-menu`, `game-menu-title`, `menu-button`, `answers-sheet`, `server-answer`, `use-with-blanks`, `look-refused` |
| D9: on a bot's screens | `bot-preset`, `only-the-name`, `newer-version`, `newer-version-sheet`, `preset-deleted`, `keep-deleted`, `pick-another`, `own-deleted`, `use-another`, `pick-preset`, `pick-means`, `use-this`, `preset-changed`, `accept-change`, `keep-old`, `held-job`, `put-it-right`, `tell-who-fixes`, `copied-text`, `unsure-payout`, `unsure-said`, `it-arrived`, `leave-stopped`, `add-the-answer`, `types-on-account`, `command-names`, `rules-note`, `use-a-preset`, `not-known`, `only-view` |
| D6: the first screens | `door-hello`, `what-it-is`, `way-invitation`, `way-sign-in`, `first-heads`, `door-paste`, `to-hello`, `look-at-it`, `door-found`, `its-code`, `connect-back`, `door-address` |
| D6: the door | `invitation-field`, `found-in-invitation`, `cant-use-it`, `fleet-address`, `invite-code`, `has-sign-in`, `only-known-fleets`, `no-answer`, `certificate`, `has-certificate`, `choose-certificate`, `fingerprint`, `fingerprints`, `fingerprints-compared`, `compared-fingerprint`, `connect`, `cancel-waiting`, `door-sign-in`, `sign-in-name`, `sign-in-password`, `sign-in-again`, `invite-filled-in`, `invite-refused`, `sign-in-instead`, `another-invitation`, `make-sign-in`, `door-log-in`, `log-in`, `log-in-wrong`, `door-2fa`, `qr-code`, `key-as-text`, `copy-key`, `six-digits`, `no-phone`, `door-codes`, `recovery-codes`, `copy-recovery`, `saved-them`, `codes-done`, `door-log-in-code`, `not-trusted`, `paste-certificate`, `certificate-text`, `too-late`, `log-in-again`, `can-close` |
| D6: the guide | `guide-rail`, `guide-stage`, `stage-note`, `stage-here`, `page-body`, `guide-account`, `later`, `finish-later`, `main-window`, `welcome-window`, `greeting`, `what-finish-later-does` |
| D6: the start card | `next-thing`, `add-first-bot`, `ready-already`, `go-on`, `see-waiting`, `copy-reminder`, `see-refused`, `set-it-up`, `no-thanks`, `see-online`, `make-new-codes`, `codes-later`, `new-codes`, `see-no-room`, `codes-password`, `codes-password-done`, `profile-new-codes` |
| D6: how the account is handled | `how-handled`, `handled-sheet`, `account-handled` |
| D6: adding a bot | `add-bot-sheet`, `at-limit`, `limit-close`, `limit-go-on`, `get-code`, `code-back`, `microsoft-code`, `another-app`, `right-browser`, `open-microsoft`, `own-code-only`, `link-ended`, `open-accounts`, `signed-in-as`, `wrong-account`, `wrong-account-confirm`, `plays-on-hugo`, `plays-elsewhere`, `server-address`, `take-address`, `ready-summary`, `steps-aside`, `steps-aside-unsure`, `starts-later`, `goes-on`, `start-it`, `who-approves`, `tries-left`, `no-tries`, `no-tries-line`, `rules-note`, `first-spot` |
| D6: a person's own Minecraft | `your-minecraft`, `found-launchers`, `own-account-stays`, `old-version`, `next`, `what-was-read`, `empty-list`, `right-click-drawing`, `instance-name`, `no-instance`, `server-entry`, `entry-values`, `entry-name`, `entry-address`, `comes-later`, `here-first`, `add-server-drawing`, `failed-to-connect-drawing`, `test-it`, `skip-test`, `meanwhile`, `open-launcher`, `it-works`, `game-line`, `test-failed`, `keep-waiting`, `other-version`, `by-hand`, `try-again`, `done`, `connection`, `not-found-launchers`, `in-the-launcher`, `start-the-game` |
| D6: a bot that isn't there yet | `not-yet`, `go-on`, `change-waiting`, `remove-bot`, `remove-bot-confirm`, `was-refused`, `see-refused`, `add-again` |
| D6: playing as a bot | `play-as`, `card-play`, `on-its-way`, `play-failed`, `change-minecraft`, `leave-it`, `playing`, `see-game`, `hand-back`, `somebody-plays`, `take-back`, `take-back-confirm`, `ends-game`, `play-needs-manage` |
| D6: the accounts | `remove-account`, `remove-account-confirm`, `at-microsoft` |
| D6: this PC and the pictures | `this-pc`, `set-up-minecraft`, `test-minecraft`, `new-version`, `renew-minecraft`, `renew-pictures`, `keep-old`, `change-pictures`, `game-pictures`, `compare-pictures`, `no-pictures-here`, `look-here`, `keep-drawn`, `download`, `download-progress`, `choose-file`, `the-file`, `where-it-looks`, `nowhere-to-look` |
| D6: what an admin sends | `invites`, `invite-someone`, `invite-sheet`, `make-invitation`, `invitation-text`, `copy-invitation` |
| D6: how many accounts a Member may have | `person-limit`, `limit-now`, `raise-limit`, `raise-limit-confirm`, `limit-field` |
| Workshop | `workshop`, `script-row`, `script`, `script-text`, `script-example-row`, `script-example`, `script-declares`, `friend-sees` |
| Admin | `admin`, `admin-people`, `admin-agents`, `admin-audit`, `approvals`, `approval-row`, `users`, `user-row`, `invites`, `invite-row`, `agent-row`, `filters` |
| Profile and Connection | `profile`, `connection`, `setting-row` |
| The motion lab | `motion-lab`, `lab-style-1` to `-3`, `lab-row-…`, `lab-sheet-1` and so on (the moment `sheet`, `pickup`, `move`, `hearts`, `pay` or `list`, and the style), `lab-slots` |
| D1's options A to D | `back-button` |
| D1's option A | `sidebar`, `bots-home`, `nav-bots`, `nav-profile`, `nav-connection` |
| D1's option B | `rail`, `rail-tile`, `settings-list` |
| D1's option C | `top-bar`, `server-menu`, `tab-board`, `tab-activity`, `tab-setup`, `board`, `board-totals`, `board-row`, `board-strip`, `strip-tile`, `activity` |
| D1's option D | `bots-list` |

## Where things are
| Folder | What it holds |
|---|---|
| `src/frame/` | The bar, the looks' values (`looks.ts`), the tuning panel with its motions and its problems and alternatives, the names, the app window, and what the window gives the app (sheets, tips, notes) |
| `src/shared/` | What every option uses: the fake world, the placeholder icons, the primitives, the bot's page and all other screens |
| `src/shared/motion/` | The motion: the springs, the three styles, the engine, and what uses them (below) |
| `src/shared/pictures/` | The textures' names, how one is shown, and a line in the game's own letters |
| `src/lab/` | The motion lab |
| `src/shared/world/life.ts` | What happens by itself: chat, hunger, kicks, pings |
| `src/shared/world/turns.ts` | D3's fake bot: one main activity, and tasks that take turns with it, one at a time |
| `src/shared/world/schedule.ts` | When a schedule comes next, in its own time zone, over the days the clocks change |
| `src/shared/world/make.ts` | What “Make it happen” does to a bot |
| `src/shared/world/presets.ts` | D9: what's known of a server, as values, what follows from them, and what a bot sees there |
| `src/shared/world/known.ts` | D9: which preset a bot goes by, and what it knows by that |
| `src/shared/world/servers.ts` | D9: what people do about it: a correction, somebody's own preset, picking and deleting one, a look through a bot |
| `src/shared/world/suggest.ts` | D9: what one person suggests and another one takes: a payout's answer, a command |
| `src/shared/world/makeServer.ts` | D9: what “Make it happen” does to a server and to the presets |
| `src/shared/world/facts.ts` | D4: what the app is told of a bot while it's online, slot by slot, what isn't known, and a move with its answer |
| `src/frame/page.ts` | D4: the page's switches, as the tuning panel and the hash have them |
| `src/frame/chat.ts` | D5: the chat's switches, in the same way |
| `src/frame/view.ts` | D7: the view's switches and the two ways to show playing, in the same way. `GamePanel.tsx` is the pretended game |
| `src/shared/world/viewing.ts` | D7: what becomes of a bot while somebody plays as it and after it, what the pretended game does, and why there's no view |
| `src/shared/locked.tsx` | D7: what can't be changed while somebody plays, wherever it stands |
| `src/shared/world/chatRules.ts` | D5: classes, rules, and who wrote a line. All options read lines through it alone, and what no rule can get around stands there: a player's form is tried first and wins, and what stands out fits as a whole |
| `src/shared/world/hugoChat.ts`, `hugoRules.ts`, `room.ts` | D5: HugoSMP's made-up chat, what its preset says of it, and each bot's lines with what people do about them |
| `src/shared/world/setup.ts` | D6: how far a new friend is, what their PC is set to, and a game that's waited for |
| `src/shared/world/makeSetup.ts` | D6: what “Make it happen” does in the first run |
| `src/shared/world/invitation.ts` | D6: the invitation's text, until when it holds, and what gets pasted at the door |
| `src/shared/world/found.ts` | D6: what the door reads out of a pasted text |
| `src/shared/time/` | The wheels for a time of day, and the time zone's search |
| `src/d3/a/declared.ts` | What each job says about itself: its settings out of ten controls, its background tasks, its quick actions. Option A's screens are drawn from it |
| `src/d1/` | D1's five shells: `a/` to `e/` |
| `src/d3/` | D3's three ways to say what a bot does: `a/`, `b/` and `c/`. Each turns its own setup into the same kind of plan for the fake bot. `shared/` holds what they have in common, such as the item window |
| `src/d9/` | D9's screens: the list of servers, the shipped preset, one's own, the preset maker (`Maker.tsx`) with its sheets (`Looks.tsx`), the sidebar and the menu as the game draws them, and what a bot's screens say |
| `src/d4/` | D4's page of a bot: `Board.tsx` (A), `Stage.tsx` (B) and `Rooms.tsx` (C) lay out the same parts. `told.ts` is all they know of a bot, `Slots.tsx` the inventory, `useMoving.ts` how an item is moved |
| `src/d5/` | D5's chat: `a/`, `b/`, `c/` and `d/` are the options. `Stream.tsx` is the list that keeps still while somebody is on it, `Heads.tsx` what stands at its head, `Line.tsx` a line, `PressedRow.tsx` one that can be pressed, `Folds.tsx` and `foldRows.ts` what folds, `looks.tsx` how a class looks, `RuleForm.tsx` a rule as text, `WhereName.tsx` a player's form by a press on the name, `TryLine.tsx` “Try a line”, `draft.ts` and `Would.tsx` what a rule would catch before it's kept |
| `src/d7/` | D7's view and playing: `c/` is the decided room (D7-1); `a/` and `b/` are the two pictures that weren't chosen, which only a link opens. `stream.ts` says whether there's a view and why not, `Stage.tsx` what lies around, over and under a picture, `Shown.tsx` makes a picture, gives it back and makes it once more when it was lost, `Eyes.tsx` what the bot sees, in every option, `Playing.tsx` and `PlayScreen.tsx` are the two ways of playing, `EndsGame.tsx` what asks before a game ends, `words.ts` every sentence that says how a game ended and what the bot does next. `land/` is the made-up world: its blocks, who's in it, and what draws it in 3D (`Picture.ts`, with three.js) and as a map (`LandMap.ts`) |
| `src/d8/` | D8, Bedrock accounts inside the decided screens: `Parts.tsx` is what a Bedrock account adds to “Add a bot” and to a bot's page, `works.ts` the list “What works here”, `start.ts` the fleet it starts with. What happens to a Bedrock bot is in `src/shared/world/bedrock.ts` |
| `src/d6/` | D6's screens: the door (`FirstScreens.tsx`, `Door.tsx`, `TwoFactor.tsx`), the guide (`StartGuide.tsx`, with its rail in `Stages.tsx`), the passage into the app (`Welcome.tsx`), the start card (`NextCard.tsx`), adding a bot (`AddBot.tsx`, `Linking.tsx`, `Limit.tsx`), “Your Minecraft” with its instances (`YourMinecraft.tsx`, `Instance.tsx`), the game's pictures, playing as a bot, and “This PC” |
| `scripts/` | The one file, the textures, the screenshots, the checks and the measuring. `edge.mjs` is what they share, `screens.mjs` the screens the checks go through, `walks.mjs` the steps the screenshots of D4 to D9 are made of, `d5.mjs` and `d7.mjs` what D5's and D7's have in common |
| `src/tokens.css` | A copy of the app's tokens, and each look's values and surfaces (`[data-look]`); what only the prototype needs is marked "Prototype only" |

## How the motion works
- **One engine** (`engine.ts`) moves everything on springs, one step a frame. Whatever is under way keeps its place and its speed when it gets another goal: that's why everything can be turned around. It writes only transforms, opacity and, where a style asks for it, a blur. One thing moves without it: the mark on D6's first screen, which sways and breathes in `src/tokens.css` while nothing else happens. It goes with the panel's speed, and stands still with reduced motion. The one exception is the column's fold: the column gets its width at each step, while the page beside it is laid out once, for the width it ends with, and only moved.
- **The styles** (`styles.ts`) hold the times, and `acts.ts` what arriving, leaving, moving and changing mean in each.
- **What's gone is gone at once** for the app. What's seen leaving is a copy nobody can click, so nothing waits for a motion.
- **To use it:** `Sheet` and `Menu` grow by themselves (`useGrowth`); a list whose parts have a `data-key` inside `Moves` moves them; `Become` is for what changes inside a control, `Rolling` for a number, `useStacks` for slots.
- A style belongs to the nearest `data-moves` around an element, so two can stand side by side, as in the lab.

## Measuring
A script that's given a setting the prototype doesn't know stops with an error; so none measures something else than it says.

- **`node scripts/check-d2.mjs`** tries what D2's decisions say has to hold, one line each: nothing moves under the pointer, numbers, Pause updates, secrets, Back, every entry of "Problems and alternatives", and the faults that were found once. It ends with an error if one doesn't hold. Name checks to run only those.
- **`node scripts/measure-d2.mjs`** opens the built files and writes what it finds: how long each motion takes, whether it jumps or loses its speed when it's turned around, whether presses in the middle of one arrive, dropped frames, reduced motion, whether every button does something and every stop of the Tab key shows its focus, and whether the textures' pixels are sharp. `--screens=D9` takes only the screens with that in their name, for the buttons and the focus; D6's are named by their part: `"--screens=D6 door"`, then `guide`, `card`, `bot`, `Minecraft`, `pictures`, `play` and `admin`. Name parts to run only those: `times`, `turns`, `clicks`, `frames`, `reduced`, `controls`, `textures` (this one needs `pnpm mine`). Leave the PC alone while it measures frames.
- **`node scripts/contrast.mjs`** takes about eight minutes. It measures every text, icon, control and focus outline on the screen's own pixels, on every screen, in both themes and sizes, and pictures what's below its limit. Part of a screen's name runs only those and writes no report; `--decided` with it leaves the other looks and the alternatives out: `node scripts/contrast.mjs D9 --decided`.

### What the blur costs on your PC
1. Run `pnpm mine`, then `node scripts/measure-blur.mjs` in this folder.
2. An Edge window opens for about a minute and a half and opens and closes a sheet by itself, with the blur and without it. Leave it in front and don't touch anything. With Minecraft running beside it, the numbers say what the blur costs while you play.
3. The result is `target/shots/d2/blur.md`: how many frames came late, with the blur and without.

## Adding a later topic
1. Give it a folder beside `d1/`, such as `d5/`, with a component for each option.
2. Reuse `shared/`. A shell tells the shared screens how to get around through `ShellContext` (`shared/shell.ts`).
3. Add the topic and its options to `frame/choices.ts`, and render them where `frame/Prototype.tsx` renders `OptionApp`, `D3App`, `D4App`, `D5App`, `D6App`, `D7App` and `D9App` now.
4. If it changes what the shared screens say about a bot, give them its words through a context, as D3 does (`shared/activity.ts`).
5. Add its screens to `scripts/screens.mjs`, so the contrast and every control are checked there too.

## Rules
- Every colour is a token in `src/tokens.css`, for every look, light and dark. A look is values and a few surfaces by `data-look`: no screen is written twice.
- Every icon is from `lucide-react` or drawn here. Nothing from Minecraft or Mojang is in git or in the friends' file, and nothing drawn here looks like it.
- Names, addresses and numbers are placeholders. Nothing real, nothing personal.
- Every motion goes through `src/shared/motion/`, or through a `motion-…` utility of `src/tokens.css`, never with a duration of its own: that's how the look, the style, the tuning panel and reduced motion reach it.
- Every part a person might talk about has a `data-name` (a `name` on `Panel`, `Sheet` and `Menu`): short, in the app's own words, and in the list above.
- The app reacts to its window's width (`@container/app`), never to the browser's.
