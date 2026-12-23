# The design prototypes

Clickable prototypes for the design track. They exist to choose between ways of building the app, by clicking through them. **Nothing here ships:** no part of the app imports this folder, all data is fake and in memory, and nothing is requested from any network.

So far it holds **D1, structure and navigation**: three ways to structure the app, as [docs/design/D1-structure.md](../docs/design/D1-structure.md) describes them.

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

## The one file
`pnpm single` writes `target/afkfleet-prototype-d1.html`. It holds the script, the styles and the fonts, opens with a double click, and needs no server and no network. A Content-Security-Policy inside it refuses every request. The script fails if anything in the file still points outside it.

## The bar on top
The dark bar isn't part of the app. Its choices stay in the URL's hash, so a link or a reload keeps them:

| Parameter | Values | What it chooses |
|---|---|---|
| `o` | `a`, `b`, `c` | The option: Bots home, Bot rail, Server board |
| `who` | `new`, `user`, `admin` | Who is looking: a new friend, a normal user, an admin who also writes scripts |
| `w` | `800`, `1100`, `fill` | The app window: 800×600, 1100×720, or the rest of the page |
| `t` | `light`, `dark` | The theme |
| `only` | `a`, `b`, `c` | One option, with the switch between them hidden: for a friend who shouldn't see the others |

For example `#o=b&who=user&w=800&t=dark`, or `#only=a&who=new&w=1100&t=light`.

Switching the option keeps the fake data, so the same bots can be compared in all three. **Start over**, or another person, makes new data.

## Where things are
| Folder | What it holds |
|---|---|
| `src/frame/` | The bar, the app window, and what the window gives the app (sheets, tips, notes) |
| `src/shared/` | What every option uses: the fake world, the placeholder icons, the primitives, the bot's page and all other screens |
| `src/d1/` | D1's three shells: `a/`, `b/` and `c/` |
| `src/tokens.css` | A copy of the app's tokens; what only the prototype needs is marked "Prototype only" |

## Adding a later topic
1. Give it a folder beside `d1/`, such as `d4/`, with a component for each option.
2. Reuse `shared/`. A shell tells the shared screens how to get around through `ShellContext` (`shared/shell.ts`).
3. Add its options to `frame/choices.ts`, and render them where `frame/Prototype.tsx` renders `OptionApp` now.

## Rules
- Every colour is a token in `src/tokens.css`, in both `:root` and `.dark`.
- Every icon is from `lucide-react` or drawn here. Nothing from Minecraft or Mojang, and nothing that looks like it.
- Names, addresses and numbers are placeholders. Nothing real, nothing personal.
- The app reacts to its window's width (`@container/app`), never to the browser's.
