# The design prototypes

Clickable prototypes for the design track. They exist to choose between ways of building the app, by clicking through them. **Nothing here ships:** no part of the app imports this folder, all data is fake and in memory, and nothing is requested from any network.

So far it holds two topics:

- **D1, structure and navigation:** five ways to structure the app, as [docs/design/D1-structure.md](../docs/design/D1-structure.md) describes them. Option E was chosen.
- **D3, what a bot does:** three ways to say what a bot does and to set it up, as [docs/design/D3-modes.md](../docs/design/D3-modes.md) describes them, inside D1's option E.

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
| `node scripts/shots.mjs` | D1's screenshots, into `target/shots/d1/` |
| `node scripts/shots-d3.mjs` | D3's screenshots, into `target/shots/d3/` |

Both screenshot scripts open the one file, so run `pnpm single` first. They use the installed Edge and borrow Playwright from `apps/desktop`, so the repository's root needs `pnpm install` once. Each writes an `index.md` that says which clicks led to each picture; D3's shows the task everyone tries, “make this bot sell sweet berries, and pay out every two days”, one picture per click up to the first payout, and counts its clicks. It fails if a payout comes too early or gives another reason.

## The one file
`pnpm single` writes `target/afkfleet-prototype.html`, with both topics in it. It holds the script, the styles and the fonts, opens with a double click, and needs no server and no network. A Content-Security-Policy inside it refuses every request. The script fails if anything in the file still points outside it.

## The bar on top
The dark bar isn't part of the app. Its choices stay in the URL's hash, so a link or a reload keeps them:

| Parameter | Values | What it chooses |
|---|---|---|
| `topic` | `d1`, `d3` | The topic: Structure, or What a bot does. Without it, D3 |
| `o` | D1: `a` to `e`; D3: `a`, `b`, `c` | The option. In D3: Jobs, Templates, Routine |
| `who` | `new`, `user`, `admin` | Who is looking: a new friend, a normal user, an admin who also writes scripts |
| `w` | `800`, `1100`, `fill` | The app window: 800×600, 1100×720, or the rest of the page |
| `t` | `light`, `dark` | The theme |
| `p` | `on`, `off` | D3 only: whether the person has the HugoSMP preset switched on. The app's Servers screen has the same switch |
| `time` | `fast`, `real` | D3 only: how fast the fake world's clock goes (below) |
| `tune` | such as `speed:1.5,tint:warm` | What the tuning panel changed (below); without it, everything is as designed |
| `panel` | `open` | The tuning panel is open |
| `names` | `on` | The names are on (below) |
| `only` | as `o` | One option, with the choices of topic and option hidden: for a friend who shouldn't see the others |

For example `#topic=d3&o=c&who=user&w=800&t=dark`, or `#topic=d3&only=a&who=new&w=1100&t=light`.

**Start over**, or another person, makes new data. Switching the option differs between the topics:

- **D1 keeps it:** its options share one fake world, so the same bots can be compared in all five.
- **D3 starts over,** as Start over does. So A, B and C are played from exactly the same start: the same balances, inventories, counters and clock. Nothing set up in one option is there when you come back to it.

## Playing D3
The task to play in each option: **make `AfkBot1` sell sweet berries, and pay out to `AfkMain` every two days.** Then press **Skip a day** twice: the payout comes on the second, not on the first.

- **`AfkBot1`** has 1,24M, only stays online, and carries sweet berries; a farm drops more onto it. That's far below the 10M a payout by amount suggests, so it doesn't come before the one by time.
- **`BerryBot`** farms, sells and pays out already.
- **`SpareAlt`** is stopped. Started, its first payout gets no answer from the server and is tried again later.
- **`Miner_2`** (only the admin sees it) plays on a server without a preset.

A payout always says what caused it: "2 days were over", "it had more than 10M", or "the button was pressed". It stands on the card or line, in the bot's status and in its timeline. Nobody's payout begins before somebody chose when, and one that was just set up or changed waits at least five minutes, so it isn't sent while its settings are still open.

## Time
| In the bar | What it does |
|---|---|
| **Time: Fast** | D3's clock runs 15 times as fast: five minutes pass in 20 seconds, and a turn, such as a sale, takes two to four. What moves by itself (chat, health, kicks) keeps its real pace |
| **Time: Real** | A minute is a minute. D1 always goes at this pace |
| **Skip a day** | A day passes at once, with every sale and payout that came due on the way. Its sales stand in the timeline by the hour |

By itself, too, the world moves: chat comes in, a farm fills the inventory, hunger falls, and every few minutes a bot is kicked and comes back within seconds.

## The tuning panel
**Tuning** in the bar opens a panel beside the app, for both topics. It changes the running app at once: how long a motion takes and how it springs, the spacing, the corners, the accent, the background's tint, light or dark, and reduced motion. The app stays usable beside it.

**Copy settings** copies everything as one line of JSON, to paste to the design session. **Reset** puts the designed values back. The values are in the hash too, so a link keeps them.

## The names
Every part a person might talk about has a name. Switch on **Names** in the bar, or hold **Alt**: the part under the pointer gets an outline and its name, and a click copies the name instead of pressing the part. With **Shift** held, it's the part around that one. On a PC with several keyboard layouts, Alt+Shift may also switch the layout; the switch in the bar avoids that.

| Where | Names |
|---|---|
| Around everything | `note`, `menu`, `logo`, `screen-title`, `back-button`, `empty-state`, `badge`, `count-badge`, `state`, `state-dot`, `bot-head`, `needs-you`, `switch`, `choice`, `choice-card`, `select`, `counter`, `problem`, `balance` |
| The column | `column`, `column-fold`, `all-bots`, `bot-row`, `add-bot`, `user-menu`, `nav-accounts`, `nav-servers`, `nav-workshop`, `nav-admin` |
| The overview | `overview`, `overview-summary`, `bot-card`, `bot-doing`, `power-button`, `quick-action`, `vitals`, `health`, `hunger` |
| A bot's page | `bot-page`, `bot-header`, `take-over`, `sign-in-button`, `live-view`, `chat`, `chat-line`, `chat-input`, `chat-send`, `timeline`, `event`, `status`, `stars`, `last-payout`, `inventory`, `item-slot`, `quick-actions`, `status-line`, `progress`, `settings-button`, `set-up-like`, `set-up-like-window`, `set-up-like-choice`, `set-up-like-note`, `preset-off`, `no-preset` |
| D3, option A | `job-card`, `job-picture`, `job-settings`, `change-job`, `job-choices`, `job-choice`, `job-setup`, `background-tasks`, `background-task`, `task-settings`, `payout-window`, `auction-window` |
| D3, option B | `template-card`, `change-template`, `template-choices`, `template-choice`, `template-form`, `form-field`, `item-button`, `background-templates`, `background-template`, `add-template` |
| D3, option C | `routine`, `first-line`, `routine-line`, `line-blank`, `blank-window`, `line-status`, `line-switch`, `do-it-now`, `remove-line`, `add-line`, `line-choices`, `line-choice`, `price-window` |
| D3, filling something in | `item-window`, `item-search`, `item-choice`, `price-row`, `number-field`, `interval-field`, `amount-field`, `player-field`, `spot` |
| Accounts, and a new friend | `accounts`, `account-row`, `link-account`, `sign-in-again`, `microsoft-code`, `first-run`, `first-run-steps` |
| Servers | `servers`, `presets`, `server-row`, `ping` |
| Workshop | `workshop`, `script-row`, `script`, `script-text`, `script-example-row`, `script-example`, `script-declares`, `friend-sees` |
| Admin | `admin`, `admin-people`, `admin-agents`, `admin-audit`, `approvals`, `approval-row`, `users`, `user-row`, `invites`, `invite-row`, `agent-row`, `filters` |
| Profile and Connection | `profile`, `connection`, `setting-row` |
| D1's option A | `sidebar`, `bots-home`, `nav-bots`, `nav-profile`, `nav-connection` |
| D1's option B | `rail`, `rail-tile`, `settings-list` |
| D1's option C | `top-bar`, `server-menu`, `tab-board`, `tab-activity`, `tab-setup`, `board`, `board-totals`, `board-row`, `board-strip`, `strip-tile`, `activity` |
| D1's option D | `bots-list` |

## Where things are
| Folder | What it holds |
|---|---|
| `src/frame/` | The bar, the tuning panel, the names, the app window, and what the window gives the app (sheets, tips, notes) |
| `src/shared/` | What every option uses: the fake world, the placeholder icons, the primitives, the bot's page and all other screens |
| `src/shared/world/life.ts` | What happens by itself: chat, hunger, kicks, pings |
| `src/shared/world/turns.ts` | D3's fake bot: one main activity, and tasks that take turns with it, one at a time |
| `src/d1/` | D1's five shells: `a/` to `e/` |
| `src/d3/` | D3's three ways to say what a bot does: `a/`, `b/` and `c/`. Each turns its own setup into the same kind of plan for the fake bot. `shared/` holds what they have in common, such as the item window |
| `scripts/` | The one file, and the screenshots |
| `src/tokens.css` | A copy of the app's tokens; what only the prototype needs is marked "Prototype only" |

## Adding a later topic
1. Give it a folder beside `d1/`, such as `d4/`, with a component for each option.
2. Reuse `shared/`. A shell tells the shared screens how to get around through `ShellContext` (`shared/shell.ts`).
3. Add the topic and its options to `frame/choices.ts`, and render them where `frame/Prototype.tsx` renders `OptionApp` and `D3App` now.
4. If it changes what the shared screens say about a bot, give them its words through a context, as D3 does (`shared/activity.ts`).

## Rules
- Every colour is a token in `src/tokens.css`, in both `:root` and `.dark`.
- Every icon is from `lucide-react` or drawn here. Nothing from Minecraft or Mojang, and nothing that looks like it.
- Names, addresses and numbers are placeholders. Nothing real, nothing personal.
- Every motion in the app uses `motion-sheet`, `motion-note`, `motion-knob`, `motion-fade` or `motion-progress` from `src/tokens.css`, never a duration of its own: that's how the tuning panel and reduced motion reach it.
- Every part a person might talk about has a `data-name` (a `name` on `Panel`, `Sheet` and `Menu`): short, in the app's own words, and in the list above.
- The app reacts to its window's width (`@container/app`), never to the browser's.
