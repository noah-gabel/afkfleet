# The design prototype

One clickable app that shows what the design track decided, screen by screen, so that it can be tried before it's built. **Nothing here ships:** no part of the app imports this folder, all data is made up and in memory, and nothing is asked of any network.

What was decided, and why, is in [docs/design/decisions.md](../docs/design/decisions.md). Where the prototype and that file disagree, the file is right. Only D10, making a job, still has two options, which the bar's "Making a job" changes between while the Owner looks. The options that weren't chosen elsewhere are out of the prototype; the topics' documents describe them, and git has them as they were (before 2027-01-01).

## Run it
It's a pnpm project of its own, outside the root workspace. In this folder:

| Command | What it does |
|---|---|
| `pnpm install`, then `pnpm dev` | Serves it on `http://localhost:5190` |
| `pnpm typecheck` | Checks the types |
| `pnpm single` | Writes `target/afkfleet-prototype.html`, the file for friends |
| `pnpm mine` | Writes `target/afkfleet-prototype-mine.html`, the user's own file with Minecraft's textures |

Both files open with a double click and need no server and no network. A Content-Security-Policy inside them refuses every request.

**The file for friends** has nothing of Mojang's: `pnpm single` fails if something outside the file is still pointed at, or if anything of a texture is in it (`scripts/no-mojang.mjs`). Besides the fonts it may hold two line drawings that come with the script editor's library, letter for letter. It opens with the first of the five tasks.

**The user's own file is for the user alone and is never passed on.** `scripts/mojang.mjs` fetches the client of the pinned Minecraft version from Mojang, checks it against Mojang's manifest, and takes only the textures that `src/shared/pictures/names.json` names. They stay in `target/mojang/`; git holds their names and never a picture. Pictures of its screens show them too, so those stay in `target/` as well.

## The five tasks
They stand in the strip over the app, each with how one knows that it's done. Nobody should need help with them; where somebody gets stuck is what the design still has to learn.

1. **Get in.** You're robin. sam runs a fleet of Minecraft bots and sent you an invitation. Get in, and let your first bot sell sweet berries.
2. **Give a job.** You're kim. AfkBot1 only stands around. Let it sell its sweet berries each time it's full, and let it pay everything out to AfkMain every two days in the evening.
3. **Read the chat.** You're kim. BerryBot's chat is full of adverts. Did its last payout arrive? Did a player write to it? Then put the vote adverts away.
4. **Fix it.** You're kim, back after a day. Some of your bots need you. Find out which ones and why, and get them going again.
5. **Play as a bot.** You're kim. Is a player near BerryBot? Play as it yourself, walk away from its farm, and give it back. Does it go on selling?

## Around the app
What's outside the app's window isn't part of it.

- **The strip "Outside the app, pretended"** has what a person would do elsewhere, as buttons: paste the invitation, sign in at Microsoft, read six digits off a phone, walk around in the game, be the admin who approves. It offers only what fits the moment.
- **The bar** chooses who looks (a new friend, a Member, the Owner), the window's size, the theme, how fast the clock goes, whether the fleet's server answers, and what the PC has. **Start over** makes new data.
- **Make it happen** lets something happen that one would wait for otherwise, such as a kick, a declined sign-in, a lost connection or a job that somebody else saves meanwhile.
- **The tuning panel** has speed, spring, spacing and colours, with **Copy settings** (T-2).
- **Names:** with it on, a click on a part of the app copies that part's name, to talk about it.

The choices are kept in the address behind the `#`, so a link keeps them: `who` (`new`, `user`, `admin`), `role`, `right`, `w` (`800`, `1100`, `fill`), `t` (`light`, `dark`), `time` (`real`, `fast`), `data` (`here`, `loading`, `failed`), `pc`, `draws`, `room` (`job`, `inventory`, `chat`, `view`), `make` (`list`, `page`: D10's two options), `task` (`1` to `5`), `tune`, `tools`, `panel` and `names`. For example `#who=admin&w=800&t=light`. `src/frame/choices.ts` has every value.

## What's pretended
- **The people:** alex is the Owner, sam an Admin, kim a Member, robin new. kim sees BerryBot, which is alex's, and Miner_2, which is sam's. In the Owner's view some of kim's bots are alex's, so that both have enough to look at.
- **The servers:** HugoSMP has a preset that ships. Every server with a Bedrock bot is made up (Lantern Vale and others).
- **The game.** Playing as a bot opens no game. The strip stands for it, and only BerryBot can be played as.
- **A job's script** is really read and played, by a small reader of its own (`src/d10/rhai/`) that knows what the examples use. It sends nothing anywhere, and the real engine knows more.
- **Not drawn:** a closed cave for the map to leave out (D7-2).

## Checking it
The scripts open the built file in the installed Edge and borrow Playwright from `apps/desktop`, so the repository's root needs `pnpm install` once.

| Script | What it does |
|---|---|
| `node scripts/pictures.mjs <800\|1100\|wide> <light\|dark> [screen…] [--friends] [--sheet]` | Opens each of the 55 screens, fails on one that doesn't open or an error on the page, and takes a picture into `target/shots/`. About 20 seconds |
| `node scripts/walk.mjs "who=user&w=1100" <step>…` | Goes through the app step by step; its head says what a step can be |
| `node scripts/sheet.mjs <folder> <out> [picture…]` | Lays pictures beside each other |
| `node scripts/check-schedule.mjs` | The schedule's rules on the days the clocks change, in several time zones |
| `node scripts/check-invitation.mjs` | What the door reads out of a pasted text, and what it refuses |

## Where things are
| Folder | What's in it |
|---|---|
| `src/app/` | The app itself: the column and the content, the overview, the way back, and the fleet each person starts with (`start.ts`) |
| `src/frame/` | What's around the app: the bar, the tasks, the strip, "Make it happen", the tuning panel |
| `src/shared/screens/` | Accounts, Servers, Workshop, Admin, Profile and the rest of the plain screens |
| `src/shared/bot/` | What every screen says of a bot: its state, its problem, its buttons |
| `src/shared/motion/` | The one engine behind every motion (D2), on springs |
| `src/shared/world/` | The fake fleet: what a bot, a job, a server, a game and a sign-in do, without any screen |
| `src/d3/` | What a bot does: jobs, background tasks, quick actions. `a/declared.ts` has what each job says about itself |
| `src/d4/` | A bot's page: the band, the rooms, the inventory |
| `src/d5/` | The chat, its kinds of line, and how a player's line looks |
| `src/d6/` | The first run, "Add a bot", signing in, "Your Minecraft" |
| `src/d7/` | The live view and playing as a bot. `land/` is the made-up world, drawn with three.js and as a map |
| `src/d8/` | What a Bedrock account adds |
| `src/d9/` | Server presets and the preset maker |
| `src/d10/` | The Workshop: making a job or a background task. `editor/` is the script editor, `rhai/` reads and plays a script |
| `src/today/` | What today's app had and no topic had drawn: notices, a machine's and a server's window, the audit log's entries, "What a bot sees" ([the list](../docs/design/from-todays-app.md)) |
| `src/tokens.css` | Every colour, size and surface |

## Rules
- Every colour is a token in `src/tokens.css`, light and dark. Every icon is from `lucide-react` or drawn here, and nothing drawn here looks like Mojang's.
- Names, addresses and numbers are placeholders. Nothing real, nothing personal, and no real server beside a Bedrock bot.
- Every motion goes through `src/shared/motion/` or a `motion-…` utility of `src/tokens.css`, never with a duration of its own: that's how the tuning panel and reduced motion reach it.
- Every part a person might talk about has a `data-name`, short and in the app's own words.
- The app reacts to its window's width (`@container/app`), never to the browser's.
