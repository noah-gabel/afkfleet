# The design prototypes

Clickable prototypes for the design track. They exist to choose between ways of building the app, by clicking through them. **Nothing here ships:** no part of the app imports this folder, all data is fake and in memory, and nothing is requested from any network.

It holds three topics:

- **D1, structure and navigation:** five ways to structure the app, as [docs/design/D1-structure.md](../docs/design/D1-structure.md) describes them. Option E was chosen.
- **D3, what a bot does:** three ways to say what a bot does and to set it up, as [docs/design/D3-modes.md](../docs/design/D3-modes.md) describes them, inside D1's option E. Option A was chosen; B and C stay as they were.
- **D9, server presets:** three ways a server's preset can be, as [docs/design/D9-presets.md](../docs/design/D9-presets.md) describes them, inside D1's option E and D3's option A. **Not decided yet; a link without a topic opens it.**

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
| `node scripts/shots-d9.mjs` | D9's screenshots, into `target/shots/d9/`; `a`, `b` or `c` takes one option's alone |
| `node scripts/check-schedule.mjs` | Checks the schedule's rules on the days the clocks change, on PCs in four time zones |

The scripts open the one file, so run `pnpm single` first; `check-schedule.mjs` needs no build. They use the installed Edge and borrow Playwright from `apps/desktop`, so the repository's root needs `pnpm install` once. Each screenshot script writes an `index.md` that says what each picture shows.

D3's shows the task everyone tries, “make this bot sell sweet berries, and pay out every two days”, step by step up to the first payout, and counts its clicks. It fails if a payout comes too early or gives another reason. For option A it also shows everything under “Trying the jobs” below, and once more from the user's own file where that's built: those pictures are named `…-mine-…` and are never passed on. `node scripts/shots-d3.mjs a` takes option A's alone.

## The one file
`pnpm single` writes `target/afkfleet-prototype.html`, with all topics in it. It holds the script, the styles and the fonts, opens with a double click, and needs no server and no network. A Content-Security-Policy inside it refuses every request. The script fails if anything in the file still points outside it, and if anything of a Mojang texture is in it (`scripts/no-mojang.mjs`): it's the file for friends.

## The user's own file
`pnpm mine` writes `target/afkfleet-prototype-mine.html`: the same app, with Minecraft's own textures for items, hearts and hunger. **It's for the user alone and is never passed on;** its bar says so too.

- `scripts/mojang.mjs` fetches the client of the pinned Minecraft version from Mojang, checks its size and SHA-1 against Mojang's manifest, and takes only the textures `src/shared/pictures/names.json` names. Everything stays in `target/mojang/`; the script refuses to write where git doesn't ignore it. It needs the network once.
- Git holds the textures' names, never a picture.
- A texture is always enlarged by a whole number of the screen's pixels, so its own pixels stay square and sharp at every size, look and Windows scaling.
- An item without a texture in that list, and everything in the friends' file, shows the drawn icon.

## The bar on top
The dark bar isn't part of the app. Its choices stay in the URL's hash, so a link or a reload keeps them:

| Parameter | Values | What it chooses |
|---|---|---|
| `topic` | `d1`, `d3`, `d9` | The topic: Structure, What a bot does, or Presets. Without it, D9 |
| `o` | D1: `a` to `e`; D3 and D9: `a`, `b`, `c` | The option. In D3: Jobs, Templates, Routine. In D9: From the repository, With its own jobs, The fleet's copy |
| `look` | `1`, `2`, `3` | The look: Graphite, Soft depth, Quiet. Without it, 2 |
| `m` | `1`, `2`, `3` | The style of motion: Travel, Settle, Dissolve. Without it, 2 |
| `lab` | `open` | The motion lab is open instead of the app (below) |
| `who` | `new`, `user`, `admin` | Who is looking: a new friend, a normal user, an admin who also writes scripts |
| `w` | `800`, `1100`, `fill` | The app window: 800×600, 1100×720, or the rest of the page |
| `t` | `light`, `dark` | The theme. Without it, dark |
| `p` | `on`, `off` | D3 and D9: whether the person has the HugoSMP preset switched on. The app's Servers screen has the same switch |
| `right` | `control`, `manage` | D3 and D9: what the admin may do with `Miner_2`, which `sam` shares with them. Without it, Control |
| `time` | `fast`, `real` | D3 and D9: how fast the fake world's clock goes (below) |
| `tune` | such as `speed:1.5,radius:4` | What the tuning panel changed (below); without it, everything is as designed |
| `alt` | such as `tight,fix` | Which alternatives of the tuning panel are on: `tight`, `inventory`, `fix`, `labels` |
| `panel` | `open` | The tuning panel is open |
| `names` | `on` | The names are on (below) |
| `only` | as `o` | One option, with the choices of topic and option hidden: for a friend who shouldn't see the others |

How dense the app is nobody chooses: a window narrower than 960 px is compact, and the admin's tables are in any window.

For example `#topic=d9&o=c&who=admin&w=1100&t=dark`, or `#topic=d3&only=a&who=new&w=1100&t=light`.

**Start over**, or another person, makes new data. Switching the option differs between the topics:

- **D1 keeps it:** its options share one fake world, so the same bots can be compared in all five.
- **D3 and D9 start over,** as Start over does. So A, B and C are played from exactly the same start: the same balances, inventories, counters and clock. Nothing set up in one option is there when you come back to it.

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

## Trying the presets
D9 asks what a server's preset is, and who may change what the bots know of a server. **HugoSMP** has a preset, **Example Survival** has none; `AfkBot1` plays there, the other bots on HugoSMP. Every command, title and text of a server is made up. **Start over**, or another option, undoes everything.

| Option | What an admin can do with a server's details |
|---|---|
| **A · From the repository** | Read them. They change with a new version of afkfleet |
| **B · With its own jobs** | The same, and the preset brings its own jobs, each with what it declares and its script to read. Or they write a job in the Workshop |
| **C · The fleet's copy** | Change them value by value, try them with a bot, fill them in for a server without a preset, and save them as a file |

### The four things to try first
1. **Switch a preset on.** Be the **user**, set **HugoSMP preset** in the bar to **Off**, open **Servers** and press the switch: it says what the preset does on your account before it's on. **HugoSMP preset** beside it opens the preset's own screen. A new friend is asked in the first run.
2. **The server renames its sell menu.** Open `BerryBot`, then **Make it happen**, **HugoSMP renames its sell menu**. As the user you get one sentence and **Copy what to tell them**. As the admin, open **Servers**:
   - A and B wait. **Make it happen**, **A new afkfleet brings a new version of HugoSMP's preset**, then **Restart 2 bots**.
   - C has **Fix it**, which opens the form at the value, beside what the bot saw: **Use that**, **Save**, **Save it for 2 bots**.
3. **A server without a preset.** As the admin, **Servers**, then **Details** of Example Survival. A and B say what works there and why the rest doesn't. In C, type `/sell` as the command, press **Open the sell menu now**, take the title and the button from what the bot sees, and type what the server says after a sale: `Sold {count} {item}, you got {amount}`. Once it's saved, `AfkBot1` can get the job **Sell**.
4. **A new version of the preset.** **Make it happen**, **A new afkfleet brings a new version of HugoSMP's preset**, and look at the admin's **Servers**. In A and B it's applied. In C one value is the fleet's own from the start (the text for someone else's login), so **Decide** leads to **Keep yours** and **Take the preset's**.

### What else there is
| To see | Do this |
|---|---|
| A preset for the server without one | **Make it happen**, **A preset for Example Survival appears**: once as it is, and in C once after filling the form in |
| The rename ending for a user in C | **Make it happen**, **Another admin puts HugoSMP's details right** |
| A server that renames it again | The same entry once more: the menu is "Sell Items 3" then |
| The preset's own jobs (B) | As the admin, **Details** of HugoSMP, then **Its own jobs**; and **Change job** on a bot there, where they're "by the HugoSMP preset" |
| A value that differs from the preset's (C) | **Details** of HugoSMP, under **Someone else logged in**: "Yours", "The preset says", and **Take the preset's** |
| The file (C) | **Details** of a server, **Show the file** |
| Which version a bot runs with | The bot's page for an admin, its timeline, **Bots there** under a server's details, and **Admin**, **Audit log** |

A running bot takes a new version of a preset **at its next start**. That's one of the document's open questions, and the notice says so. What an admin saves in C, it has at once.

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
| **Time: Fast** | The clock of D3 and D9 runs 15 times as fast: five minutes pass in 20 seconds, and a turn, such as a sale, takes two to four. What moves by itself (chat, health, kicks) keeps its real pace |
| **Time: Real** | A minute is a minute. D1 always goes at this pace |
| **Skip a day** | A day passes at once, with every sale and payout that came due on the way. Its sales stand in the timeline by the hour |
| **Skip to the next payout** | Time passes up to three seconds before the next payout of the bot whose page is open, so it's seen to happen; one from an amount has just been paid. If there's none, the button says why |

The fake world begins on Wednesday 23 December 2026, 14:32, in the PC's own time zone.

By itself, too, the world moves: chat comes in, a farm fills the inventory, hunger falls, and every few minutes a bot is kicked and comes back within seconds.

## The tuning panel
**Tuning** in the bar opens a panel beside the app, for all topics. It changes the running app at once, and the app stays usable beside it.

| Part | What it changes |
|---|---|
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
| No inventory at 800×600 (`inventory`) | A bot's page shows nothing of the inventory without scrolling | In a small window it stands first at the right, over the live view |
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
| D3, option A: the job | `job-card`, `job-picture`, `job-settings`, `change-job`, `job-choices`, `job-choice`, `job-setup`, `job-needs-you`, `set-by-owner`, `item-field` |
| D3, option A: its spot | `spot`, `spot-line`, `spot-room`, `off-its-spot`, `use-position` |
| D3, option A: tasks and time | `background-tasks`, `background-task`, `task-state`, `task-settings`, `payout-to`, `comes-back`, `schedule`, `weekdays`, `time-picker`, `time-wheel`, `zone-picker`, `next-line` |
| D3, option A: what happened | `exchanges-link`, `exchanges`, `exchange`, `chat-sales`, `job-fault`, `copy-fault`, `fault-copied`, `fault-lookup`, `fault-log` |
| D3, option B | `template-card`, `change-template`, `template-choices`, `template-choice`, `template-form`, `form-field`, `item-button`, `background-templates`, `background-template`, `add-template` |
| D3, option C | `routine`, `first-line`, `routine-line`, `line-blank`, `blank-window`, `line-status`, `line-switch`, `do-it-now`, `remove-line`, `add-line`, `line-choices`, `line-choice`, `price-window` |
| D3, filling something in | `item-window`, `item-search`, `item-choice`, `price-row`, `number-field`, `interval-field`, `amount-field`, `player-field` |
| Accounts, and a new friend | `accounts`, `account-row`, `link-account`, `sign-in-again`, `microsoft-code`, `first-run`, `first-run-steps` |
| Servers | `servers`, `presets`, `server-row`, `ping` |
| D9: the list of servers | `preset-row`, `open-preset`, `open-details`, `version-check`, `preset-version`, `switch-on`, `switch-off`, `switch-it-on`, `switch-it-off`, `on-your-account`, `rules-note` |
| D9: what an admin is told | `outdated`, `fix-it`, `restart`, `preset-news`, `decide`, `got-it`, `open-question` |
| D9: a preset's screen | `preset`, `preset-head`, `brings`, `sample`, `chat-styles`, `account-panel`, `bots-there`, `bot-there`, `own-jobs`, `own-job`, `own-job-screen` |
| D9: a server's details | `server-details`, `details-list`, `detail`, `no-details` |
| D9, option C: the form | `details-form`, `details-selling`, `details-commands`, `details-sidebar`, `details-elsewhere`, `detail-…` and the value (`detail-title`), `fit`, `use-seen`, `own-value`, `back-to-preset`, `preset-asks`, `preset-ask`, `keep-yours`, `take-presets`, `works-there`, `save-bar`, `save-details`, `save-means`, `save-for-bots`, `as-file`, `show-file`, `copy-file`, `file-text` |
| D9, option C: trying it | `try-it`, `open-sell-menu`, `what-it-saw`, `verdict`, `seen-menu`, `menu-button`, `seen-lines` |
| D9: on a bot's screens | `bot-preset`, `misfit`, `tell-an-admin`, `copied-text`, `try-again`, `fill-in`, `by-preset`, `not-known`, `introduce-preset` |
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
| `src/shared/pictures/` | The textures' names, and how one is shown |
| `src/lab/` | The motion lab |
| `src/shared/world/life.ts` | What happens by itself: chat, hunger, kicks, pings |
| `src/shared/world/turns.ts` | D3's fake bot: one main activity, and tasks that take turns with it, one at a time |
| `src/shared/world/schedule.ts` | When a schedule comes next, in its own time zone, over the days the clocks change |
| `src/shared/world/make.ts` | What “Make it happen” does to a bot |
| `src/shared/world/presets.ts` | D9: what's known of a server, as values, and what follows from them |
| `src/shared/world/servers.ts` | D9: how that changes: a rename, a new version, an admin's change, a bot that starts |
| `src/shared/time/` | The wheels for a time of day, and the time zone's search |
| `src/d3/a/declared.ts` | What each job says about itself: its settings out of ten controls, its background tasks, its quick actions. Option A's screens are drawn from it |
| `src/d1/` | D1's five shells: `a/` to `e/` |
| `src/d3/` | D3's three ways to say what a bot does: `a/`, `b/` and `c/`. Each turns its own setup into the same kind of plan for the fake bot. `shared/` holds what they have in common, such as the item window |
| `src/d9/` | D9's screens: the list of servers, a preset, a server's details, the form with “Try it”, and what a bot's screens say. The three options share all of it; which one is on is in the fake world (`presets.option`) |
| `scripts/` | The one file, the textures, the screenshots, the checks and the measuring. `edge.mjs` is what D2's share, `screens.mjs` the screens they go through |
| `src/tokens.css` | A copy of the app's tokens, and each look's values and surfaces (`[data-look]`); what only the prototype needs is marked "Prototype only" |

## How the motion works
- **One engine** (`engine.ts`) moves everything on springs, one step a frame. Whatever is under way keeps its place and its speed when it gets another goal: that's why everything can be turned around. It writes only transforms, opacity and, where a style asks for it, a blur. The one exception is the column's fold: the column gets its width at each step, while the page beside it is laid out once, for the width it ends with, and only moved.
- **The styles** (`styles.ts`) hold the times, and `acts.ts` what arriving, leaving, moving and changing mean in each.
- **What's gone is gone at once** for the app. What's seen leaving is a copy nobody can click, so nothing waits for a motion.
- **To use it:** `Sheet` and `Menu` grow by themselves (`useGrowth`); a list whose parts have a `data-key` inside `Moves` moves them; `Become` is for what changes inside a control, `Rolling` for a number, `useStacks` for slots.
- A style belongs to the nearest `data-moves` around an element, so two can stand side by side, as in the lab.

## Measuring
A script that's given a setting the prototype doesn't know stops with an error; so none measures something else than it says.

- **`node scripts/check-d2.mjs`** tries what D2's decisions say has to hold, one line each: nothing moves under the pointer, numbers, Pause updates, secrets, Back, every entry of "Problems and alternatives", and the faults that were found once. It ends with an error if one doesn't hold. Name checks to run only those.
- **`node scripts/measure-d2.mjs`** opens the built files and writes what it finds: how long each motion takes, whether it jumps or loses its speed when it's turned around, whether presses in the middle of one arrive, dropped frames, reduced motion, whether every button does something and every stop of the Tab key shows its focus, and whether the textures' pixels are sharp. `--screens=D9` takes only the screens with that in their name, for the buttons and the focus. Name parts to run only those: `times`, `turns`, `clicks`, `frames`, `reduced`, `controls`, `textures` (this one needs `pnpm mine`). Leave the PC alone while it measures frames.
- **`node scripts/contrast.mjs`** takes about eight minutes. It measures every text, icon, control and focus outline on the screen's own pixels, on every screen, in both themes and sizes, and pictures what's below its limit. Part of a screen's name runs only those and writes no report.

### What the blur costs on your PC
1. Run `pnpm mine`, then `node scripts/measure-blur.mjs` in this folder.
2. An Edge window opens for about a minute and a half and opens and closes a sheet by itself, with the blur and without it. Leave it in front and don't touch anything. With Minecraft running beside it, the numbers say what the blur costs while you play.
3. The result is `target/shots/d2/blur.md`: how many frames came late, with the blur and without.

## Adding a later topic
1. Give it a folder beside `d1/`, such as `d4/`, with a component for each option.
2. Reuse `shared/`. A shell tells the shared screens how to get around through `ShellContext` (`shared/shell.ts`).
3. Add the topic and its options to `frame/choices.ts`, and render them where `frame/Prototype.tsx` renders `OptionApp`, `D3App` and `D9App` now.
4. If it changes what the shared screens say about a bot, give them its words through a context, as D3 does (`shared/activity.ts`).

## Rules
- Every colour is a token in `src/tokens.css`, for every look, light and dark. A look is values and a few surfaces by `data-look`: no screen is written twice.
- Every icon is from `lucide-react` or drawn here. Nothing from Minecraft or Mojang is in git or in the friends' file, and nothing drawn here looks like it.
- Names, addresses and numbers are placeholders. Nothing real, nothing personal.
- Every motion goes through `src/shared/motion/`, or through a `motion-…` utility of `src/tokens.css`, never with a duration of its own: that's how the look, the style, the tuning panel and reduced motion reach it.
- Every part a person might talk about has a `data-name` (a `name` on `Panel`, `Sheet` and `Menu`): short, in the app's own words, and in the list above.
- The app reacts to its window's width (`@container/app`), never to the browser's.
