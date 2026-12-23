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

Both screenshot scripts open the one file, so run `pnpm single` first. They use the installed Edge and borrow Playwright from `apps/desktop`, so the repository's root needs `pnpm install` once. Each writes an `index.md` that says which clicks led to each picture; D3's also counts the clicks of the first task a friend tries.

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
| `only` | as `o` | One option, with the choices of topic and option hidden: for a friend who shouldn't see the others |

For example `#topic=d3&o=c&who=user&w=800&t=dark`, or `#topic=d3&only=a&who=new&w=1100&t=light`.

**Start over**, or another person, makes new data. Switching the option keeps it:

- **D1's options share one fake world,** so the same bots can be compared in all five.
- **D3's options have one each.** What one option sets up can't be said in another's words, and what was sold in one would be missing in the next. Going back to an option finds it as it was left.

## Time in D3
D3's clock runs 15 times as fast: five minutes pass in 20 seconds, and a turn, such as a sale, takes two to four. Every time and countdown in the app follows that clock. What to try:

- **`AfkBot1`** only stays online and carries sweet berries: the first task is to make it sell them.
- **`BerryBot`** farms, sells and pays out already.
- **`SpareAlt`** is stopped. Started, its first payout gets no answer from the server and is tried again later.
- **`Miner_2`** (only the admin sees it) plays on a server without a preset.

## Where things are
| Folder | What it holds |
|---|---|
| `src/frame/` | The bar, the app window, and what the window gives the app (sheets, tips, notes) |
| `src/shared/` | What every option uses: the fake world, the placeholder icons, the primitives, the bot's page and all other screens |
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
- The app reacts to its window's width (`@container/app`), never to the browser's.
