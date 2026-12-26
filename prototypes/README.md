# The design prototypes

Clickable prototypes for the design track. They exist to choose between ways of building the app, by clicking through them. **Nothing here ships:** no part of the app imports this folder, all data is fake and in memory, and nothing is requested from any network.

It holds four topics:

- **D1, structure and navigation:** five ways to structure the app, as [docs/design/D1-structure.md](../docs/design/D1-structure.md) describes them. Option E was chosen.
- **D3, what a bot does:** three ways to say what a bot does and to set it up, as [docs/design/D3-modes.md](../docs/design/D3-modes.md) describes them, inside D1's option E. Option A was chosen; B and C stay as they were.
- **D6, the first run:** five ways to lead a new friend from the installer to a running bot, and to set up their own Minecraft for “Play as this bot”, as [docs/design/D6-setup.md](../docs/design/D6-setup.md) describes them, inside D1's option E, D3's option A and D9. **It's the one to choose now;** option D is the one the reviews led to, and option E the user's own. Beside them stands a second choice, the first screens as they were or new.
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
| `node scripts/shots-d6.mjs` | D6's screenshots, into `target/shots/d6/`; words take only the ways with one of them in their title, such as `door`. With the user's own file there, the ways to the game's pictures are walked in it too (`…-mine-…`) |
| `node scripts/task-d6.mjs` | Does D6's task in each option, as a Member, an Admin and the Owner, by mouse and by keyboard alone, in both windows, counts its pages and clicks, and checks that every stop on the way shows its focus, into `target/shots/d6/task.md`; `mine` does it in the user's own file, with the themes the other way round, a letter in one option alone, `new` with the new first screens alone. Without it they're tried in one option of each file. About forty minutes |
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
| `topic` | `d1`, `d3`, `d6`, `d9` | The topic: Structure, What a bot does, First run, or Presets. Without it, D9 |
| `o` | D1: `a` to `e`; D3: `a`, `b`, `c`; D6: `a` to `e` | The option. In D3: Jobs, Templates, Routine. In D6: One guide, A list, When needed, One card, and a guide, then a card. D9 has none |
| `first` | `old`, `new` | D6: the first screens, as they were or new (**First screens**). It goes with every option. Without it, as they were |
| `look` | `1`, `2`, `3` | The look: Graphite, Soft depth, Quiet. Without it, 2 |
| `m` | `1`, `2`, `3` | The style of motion: Travel, Settle, Dissolve. Without it, 2 |
| `lab` | `open` | The motion lab is open instead of the app (below) |
| `who` | `new`, `user`, `admin` | Who is looking: a new friend, a normal user, an admin who also writes scripts. Without it, the user; in D6, the new friend |
| `role` | `member`, `admin`, `owner` | D6: what the new friend is (**As**). A Member's bot waits for an admin and an Admin's for the Owner; the Owner's waits for nobody, and nobody invited them. Without it, Member |
| `pc` | `prism`, `official`, `modrinth`, `lunar`, `norisk`, `atlauncher`, `multimc`, `nothing` | D6: what afkfleet “finds” on the PC (**This PC has**). Nothing is looked for on yours. Without it, Prism and the official launcher |
| `inst` | `shortcut`, `name`, `both` | D6: how Prism's instance is told, in the tuning panel. Without it, both |
| `w` | `800`, `1100`, `fill` | The app window: 800×600, 1100×720, or the rest of the page |
| `t` | `light`, `dark` | The theme. Without it, dark |
| `p` | `on`, `off` | D3: whether the person has the HugoSMP preset switched on. The app's Servers screen has the same switch there. D9 has none: a preset applies by itself |
| `right` | `control`, `manage`; D6 and D9 also `view` | D3, D6 and D9: what the person may do with `Miner_2`, which `sam` shares with them: the admin, and in D6 and D9 the user too. Without it, Control |
| `time` | `fast`, `real` | D3, D6 and D9: how fast the fake world's clock goes (below) |
| `tune` | such as `speed:1.5,radius:4` | What the tuning panel changed (below); without it, everything is as designed |
| `alt` | such as `tight,fix` | Which alternatives of the tuning panel are on: `tight`, `inventory`, `fix`, `labels` |
| `panel` | `open` | The tuning panel is open |
| `names` | `on` | The names are on (below) |
| `only` | as `o` | One option, with the choices of topic and option hidden: for a friend who shouldn't see the others |

How dense the app is nobody chooses: a window narrower than 960 px is compact, and the admin's tables are in any window.

For example `#topic=d9&who=admin&w=1100&t=dark`, or `#topic=d3&only=a&who=new&w=1100&t=light`.

**Start over**, or another person, makes new data. Switching the option differs between the topics:

- **D1 keeps it:** its options share one fake world, so the same bots can be compared in all five.
- **D3 and D6 start over,** as Start over does. The first screens are no option: switching them leaves you where you are. So all their options are played from exactly the same start: the same balances, inventories, counters and clock. Nothing set up in one option is there when you come back to it.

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

## Trying the first run
Choose **D6 · First run** in the bar, or open the file with `#topic=d6`. It begins as a new friend, before the door.

**The task, the same in each option: “Your friend invited you. Get a bot online on HugoSMP, and then play as it yourself once.”** The invitation is in the clipboard: **Paste the invitation** in the bar puts it in. Do it in **A**, **B**, **C**, **D** and **E**; each begins from the same start. Then once **As: Owner**, who types their server's address (**Paste the address**), signs in, and whose bot waits for nobody.

What isn't yours to do in it:

- **Microsoft's page** signs you in by itself after a few seconds.
- **The admin's word:** once you've pressed Start, press **Make it happen**, **An admin approves your bot**. The bot goes online by itself, wherever you are in the app then. Try **Close afkfleet and open it again** before, too: it goes on where it was.
- **Your Minecraft** arrives by itself, five seconds after the click. Which launcher the PC has is **This PC has** in the bar.
- **Fill in this page** types a name and a password, or the six digits, always the ones that fit the page.

| Option | What to look at |
|---|---|
| **A · One guide** | One step a page, with the steps beside it. **Later** puts one off. **Leave the setup** leads into the app, where a card leads back |
| **B · A list** | “Getting started” on the overview. **Put it away**, and bring it back under your name, **Profile**, “This PC” |
| **C · When needed** | The empty overview, and nothing more until it's needed: “Your Minecraft” comes with the first **Play as this bot**, the pictures with one line under the first inventory |
| **D · One card** | One card over the bots, with the next thing alone: add your first bot, who it waits for, and once it's online two offers, one after the other. **No thanks** ends each for good. After that there's no card |
| **E · Guide, then a card** | A guide with no bot in it: joining, how your account is handled, this PC, ready. **Later** puts one thing off, **Finish later** the rest. Its last page becomes the app, with a welcome. There a card adds the first bot, and offers only what you left for later |

### Option E, and the new first screens
**E** does once what's done once. Its rail names four stages, **Joining**, **Your account**, **This PC** and **Ready**, and only counts the pages in one (“2 of 5”).

- **Leaving it:** once you've signed in, **Finish later** stands under the rail. In the app the greeting says where the rest is: “This PC” under **Profile**, and how your account is handled under **Accounts**.
- **Closing it in the middle:** **Close afkfleet and open it again** comes back to the page you were on.
- **Another PC:** as the **User**, **Sit down at a new PC**, **Fill in this page**, and sign in. The guide then has only this PC's two pages, and the app says “Welcome back”.
- **The welcome** plays once, when the guide gives way to the app. Any press or key ends it. To see it again: **Make it happen**, **Go to the setup's last page**, then **Open afkfleet**. **Leave the setup half-way** goes straight into the app.
- **The card** says who the bot waits for, as in D. Once it's online the card offers what you left. If you left nothing, it says once how to play as the bot, and is gone at the next visit.

**First screens: New**, beside the option, changes the pages before you're signed in, in every option:

- **The first page** has the name, one line and two ways in. You can also paste right there, without choosing one.
- **An invitation** is answered at once: what was found in it takes the field's place, with the server's name large. A wrong one stays in the field, and what's wrong stands under it. A certificate is asked for only where the fleet has its own.
- **A sign-in** asks for the server's address, then for your name and password.

Good to compare: `#topic=d6&o=e&first=new`, and `#topic=d6&o=d&first=old` beside `#topic=d6&o=d&first=new`.

### What changed in “Add a bot”
In A to E it begins at Microsoft's code now. **How your account is handled** was the page before it, each time. It's read once:

| Option | Where it's read |
|---|---|
| **A** | On the guide's own page before the first code |
| **B, C, D** | Before the very first bot, once. Later bots begin at the code |
| **E** | In the guide, before there's any bot |

In all of them it stays under **Accounts**, **How your account is handled**. What the page said and one needs at the code stands there: that Microsoft's page names another app, and the warning about codes from others. That the bot steps aside when you join HugoSMP yourself stands where you choose HugoSMP.

### What changed in A, B and C
They were built before the reviews. What was wrong or missing is put right in all of them:

- **The wait comes last.** You say where the bot plays and what it does, press Start, and only then an admin has a say. Nothing is asked of you after that: the bot begins by itself. Before, the wait stood in the middle, and somebody who came back a day later had two steps left.
- **An Admin waits too,** for the Owner. And an admin can refuse: **An admin refuses your bot**, then what to do about it.
- **The door has five pages,** the last one asks for the next six digits, as the server does. Whoever has a sign-in already gets in without an invitation. The Owner comes in that way alone.
- **A bot is seen online** before Minecraft is spoken of.
- **“Your Minecraft” says more:** what “one click” needs, what's true for your own account in that launcher, the rule for the saved server, and what to do about each end of the test.

### What there is to see
| To see | Do this |
|---|---|
| What the door doesn't take | At the door, **Make it happen**: **Paste an address that hides another one**, and the three below it. Each says what's wrong and leaves the text as it was |
| An address alone, a used invitation, a server that doesn't answer | The same: **Paste only the address**, and the two below it |
| The setup left half-way | In E: **Leave the setup half-way** |
| Getting back in | **You closed afkfleet before your 2FA was set up**, or, at “Scan this”, **Close afkfleet and open it again**. **Sit down at a new PC** shows the door to someone who has a sign-in |
| A fleet with its own certificate | **Paste one of a fleet with its own certificate**, then **Choose the file**: the two fingerprints are compared. **Choose a certificate file that's another one** shows them differ |
| Wrong digits, and used ones | Type `000000`; every other six digits are right. On the page after the recovery codes, the ones you used before (`246810`) are refused |
| What Microsoft's code can come to | At the code: **It's declined at Microsoft**, and the four below it |
| The wrong account | At “Where does it play?”, **Not this one? Remove it** |
| Another server | **Another server** at the same place, such as `play.example.org` |
| A day of waiting | After Start, **Skip a day**. In D the card then offers a text to send to an admin |
| What the invitation is made of | As the **Admin**, **Admin**, **People**: **Invite someone**. With **The fleet has a certificate of its own** the text also holds its fingerprint |
| What each launcher needs | As the **User**, under your name **Profile**, “This PC”, **Set it up**, for each **This PC has** |
| Prism's instance, three ways | **Tuning**, “How Prism's instance is told”: a shortcut, a typed name, or both |
| The test's ends | **Make it happen**: **Your Minecraft is the wrong version**, **Its number means two versions**, **No Minecraft arrives**, **The port is taken**, then **Test it**. A chosen end counts once |
| Playing, when nothing arrives | The same, then **Play as this bot** on a bot's page |
| Playing from the overview | Once your Minecraft is set up, **Play as this bot** is on each bot's card |
| Somebody else has the bot | On a bot's page, **sam plays as this bot**. On your own bot there's **Take it back** |
| The bots move to a new Minecraft | **The bots move to a new Minecraft version**: “This PC”, and the next **Play as this bot**, say what's to do |
| Doing it by hand | **This PC has: Only the official launcher**: the saved entry, the rule beside it, and what stands on the bot's page after the click |
| Taking an account away | **Accounts**, **Remove**: afterwards it says what's left at Microsoft |
| The game's pictures | “This PC” in **Profile**, or in C under a bot's inventory. **Prism** and the official launcher have the file; with the others it isn't found: **Download from Mojang** and **Choose a file**. Only the user's own file really changes the pictures |

What a program on a real PC would do is pretended: the shortcut is a button, no launcher is started, and nothing is downloaded or read.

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
| **Time: Fast** | The clock of D3, D6 and D9 runs 15 times as fast: five minutes pass in 20 seconds, and a turn, such as a sale, takes two to four. What moves by itself (chat, health, kicks) keeps its real pace |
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
| **How Prism's instance is told** | Only in D6: by a shortcut, by a typed name, or both |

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
| D9: the list of servers | `shipped-presets`, `shipped-row`, `own-presets`, `own-row`, `no-own-presets`, `open-preset`, `new-preset`, `preset-news`, `version-check` |
| D9: the shipped preset | `shipped-preset`, `make-a-copy`, `preset-version`, `never-edited`, `command-stays`, `only-a-release`, `who-uses-it`, `uses-it`, `use-it-here`, `use-it-asks` |
| D9: a preset's values | `values-selling`, `values-paying`, `values-commands`, `values-sidebar`, `values-elsewhere`, `preset-value`, `blank`, `difference` |
| D9: correcting one | `correct`, `correct-form`, `correct-field`, `correct-means`, `correct-save`, `correct-cancel`, `corrected`, `back-to-shipped`, `back-asks`, `confirm-yes`, `confirm-no`, `seen-instead`, `use-that`, `preset-asks`, `preset-ask`, `keep-correction`, `take-shipped` |
| D9: suggesting one | `suggest-another`, `suggest-form`, `suggest-field`, `suggest-means`, `suggest-save`, `suggest-cancel`, `suggested-note`, `suggested-command`, `use-suggested`, `take-back-suggestion`, `take-back-asks`, `still-typed`, `left-command`, `leave-command`, `leave-asks`, `reached-bots`, `suggested-to`, `see-suggested`, `suggested-reply`, `add-reply`, `decline-reply`, `decline-asks` |
| D9: one's own preset | `own-preset`, `change-preset`, `sharing`, `share`, `share-asks`, `original-changed`, `original-value`, `take-over-value`, `leave-mine`, `delete-preset`, `delete-asks` |
| D9: the preset maker | `preset-maker`, `own-responsibility`, `preset-head`, `preset-name`, `look-through`, `look-through-bot`, `not-through-it`, `pick-value`, `read-now`, `open-menu`, `open-menu-says`, `keep-bar` |
| D9: what the bot sees | `sidebar-sheet`, `game-sidebar`, `game-sidebar-title`, `sidebar-line`, `menu-sheet`, `menu-opens`, `menu-waits`, `off-its-spot`, `game-menu`, `game-menu-title`, `menu-button`, `answers-sheet`, `server-answer`, `use-with-blanks`, `look-refused` |
| D9: on a bot's screens | `bot-preset`, `only-the-name`, `newer-version`, `newer-version-sheet`, `preset-deleted`, `keep-deleted`, `pick-another`, `own-deleted`, `use-another`, `pick-preset`, `pick-means`, `use-this`, `preset-changed`, `accept-change`, `keep-old`, `held-job`, `put-it-right`, `tell-who-fixes`, `copied-text`, `unsure-payout`, `unsure-said`, `it-arrived`, `leave-stopped`, `add-the-answer`, `types-on-account`, `command-names`, `rules-note`, `use-a-preset`, `not-known`, `only-view` |
| D6: the door | `door-connect`, `invitation-field`, `found-in-invitation`, `cant-use-it`, `fleet-address`, `invite-code`, `has-sign-in`, `only-known-fleets`, `no-answer`, `certificate`, `has-certificate`, `choose-certificate`, `fingerprint`, `fingerprints`, `fingerprints-compared`, `compared-fingerprint`, `connect`, `cancel-waiting`, `door-sign-in`, `sign-in-name`, `sign-in-password`, `sign-in-again`, `invite-filled-in`, `invite-refused`, `sign-in-instead`, `another-invitation`, `make-sign-in`, `door-log-in`, `log-in`, `log-in-wrong`, `door-2fa`, `qr-code`, `key-as-text`, `copy-key`, `six-digits`, `no-phone`, `door-codes`, `recovery-codes`, `copy-recovery`, `saved-them`, `codes-done`, `door-next-code`, `door-log-in-code` |
| D6: the new first screens | `door-hello`, `what-it-is`, `way-invitation`, `way-sign-in`, `first-heads`, `door-paste`, `to-hello`, `look-at-it`, `door-found`, `for-role`, `its-code`, `connect-back`, `door-address` |
| D6: how the account is handled | `how-handled`, `handled-sheet`, `account-handled` |
| D6: adding a bot | `add-bot-sheet`, `before-linking`, `get-code`, `code-back`, `microsoft-code`, `another-app`, `right-browser`, `open-microsoft`, `own-code-only`, `link-ended`, `open-accounts`, `signed-in-as`, `wrong-account`, `wrong-account-confirm`, `plays-on-hugo`, `plays-elsewhere`, `server-address`, `take-address`, `ready-summary`, `steps-aside`, `steps-aside-unsure`, `starts-later`, `goes-on`, `start-it` |
| D6: a person's own Minecraft | `your-minecraft`, `found-launchers`, `own-account-stays`, `old-version`, `next`, `shortcut-drop`, `right-click-drawing`, `instance-name`, `no-instance`, `server-entry`, `entry-values`, `entry-name`, `entry-address`, `here-first`, `add-server-drawing`, `failed-to-connect-drawing`, `test-it`, `skip-test`, `meanwhile`, `open-launcher`, `it-works`, `game-line`, `test-failed`, `keep-waiting`, `other-version`, `by-hand`, `try-again`, `done`, `connection` |
| D6: a bot that isn't there yet | `not-yet`, `go-on`, `change-waiting`, `remove-bot`, `remove-bot-confirm`, `was-refused`, `see-refused`, `add-again` |
| D6: playing as a bot | `play-as`, `card-play`, `on-its-way`, `play-failed`, `change-minecraft`, `leave-it`, `playing`, `see-game`, `hand-back`, `somebody-plays`, `take-back`, `take-back-confirm` |
| D6: the accounts | `remove-account`, `remove-account-confirm`, `at-microsoft` |
| D6: this PC and the pictures | `this-pc`, `set-up-minecraft`, `renew-minecraft`, `test-minecraft`, `change-pictures`, `show-list`, `pictures-offer`, `offer-pictures`, `decline-pictures`, `game-pictures`, `compare-pictures`, `no-pictures-here`, `look-here`, `keep-drawn`, `download`, `download-progress`, `choose-file`, `the-file` |
| D6, option A | `guide-rail`, `guide-stop`, `guide-starts`, `started-bot`, `later`, `leave-guide`, `guide-ready`, `open-app`, `back-into-guide`, `go-on-with-guide`, `drop-guide` |
| D6, option B | `getting-started`, `add-line`, `approve-line`, `where-line`, `job-line`, `minecraft-line`, `pictures-line`, `put-list-away`, `list-goes` |
| D6, option C | `add-first-bot` |
| D6, option D | `next-thing`, `add-first-bot`, `go-on`, `see-waiting`, `copy-reminder`, `see-refused`, `set-it-up`, `no-thanks` |
| D6, option E | `guide-rail`, `guide-stage`, `stage-note`, `stage-here`, `finish-later`, `guide-account`, `later`, `guide-ready`, `ready-summary`, `set-up-now`, `found-again`, `open-app`, `main-window`, `welcome-window`, `greeting`, `next-thing`, `ready-already`, `see-online` |
| D6: what an admin sends | `invites`, `invite-someone`, `invite-sheet`, `make-invitation`, `invitation-text`, `copy-invitation` |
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
| `src/shared/world/setup.ts` | D6: how far a new friend is, what their PC is set to, and a game that's waited for |
| `src/shared/world/makeSetup.ts` | D6: what “Make it happen” does in the first run |
| `src/shared/world/invitation.ts` | D6: the invitation's text, until when it holds, and what gets pasted at the door |
| `src/shared/world/found.ts` | D6: what the door reads out of a pasted text |
| `src/shared/time/` | The wheels for a time of day, and the time zone's search |
| `src/d3/a/declared.ts` | What each job says about itself: its settings out of ten controls, its background tasks, its quick actions. Option A's screens are drawn from it |
| `src/d1/` | D1's five shells: `a/` to `e/` |
| `src/d3/` | D3's three ways to say what a bot does: `a/`, `b/` and `c/`. Each turns its own setup into the same kind of plan for the fake bot. `shared/` holds what they have in common, such as the item window |
| `src/d9/` | D9's screens: the list of servers, the shipped preset, one's own, the preset maker (`Maker.tsx`) with its sheets (`Looks.tsx`), the sidebar and the menu as the game draws them, and what a bot's screens say |
| `src/d6/` | D6's screens: the door (`Door.tsx`, `TwoFactor.tsx`, and the new first screens in `FirstScreens.tsx`), adding a bot (`AddBot.tsx`, `Linking.tsx`), “Your Minecraft”, the game's pictures, playing as a bot, “This PC”, and the five options: `Guide.tsx` (A), `GettingStarted.tsx` (B), C, which is the app itself, `NextCard.tsx` (D and E), and E's `StartGuide.tsx`, `Stages.tsx` (its rail) and `Welcome.tsx` |
| `scripts/` | The one file, the textures, the screenshots, the checks and the measuring. `edge.mjs` is what they share, `screens.mjs` the screens the checks go through, `walks.mjs` the steps the screenshots of D6 and D9 are made of |
| `src/tokens.css` | A copy of the app's tokens, and each look's values and surfaces (`[data-look]`); what only the prototype needs is marked "Prototype only" |

## How the motion works
- **One engine** (`engine.ts`) moves everything on springs, one step a frame. Whatever is under way keeps its place and its speed when it gets another goal: that's why everything can be turned around. It writes only transforms, opacity and, where a style asks for it, a blur. One thing moves without it: the mark on D6's new first screen, which sways and breathes in `src/tokens.css` while nothing else happens. It goes with the panel's speed, and stands still with reduced motion. The one exception is the column's fold: the column gets its width at each step, while the page beside it is laid out once, for the width it ends with, and only moved.
- **The styles** (`styles.ts`) hold the times, and `acts.ts` what arriving, leaving, moving and changing mean in each.
- **What's gone is gone at once** for the app. What's seen leaving is a copy nobody can click, so nothing waits for a motion.
- **To use it:** `Sheet` and `Menu` grow by themselves (`useGrowth`); a list whose parts have a `data-key` inside `Moves` moves them; `Become` is for what changes inside a control, `Rolling` for a number, `useStacks` for slots.
- A style belongs to the nearest `data-moves` around an element, so two can stand side by side, as in the lab.

## Measuring
A script that's given a setting the prototype doesn't know stops with an error; so none measures something else than it says.

- **`node scripts/check-d2.mjs`** tries what D2's decisions say has to hold, one line each: nothing moves under the pointer, numbers, Pause updates, secrets, Back, every entry of "Problems and alternatives", and the faults that were found once. It ends with an error if one doesn't hold. Name checks to run only those.
- **`node scripts/measure-d2.mjs`** opens the built files and writes what it finds: how long each motion takes, whether it jumps or loses its speed when it's turned around, whether presses in the middle of one arrive, dropped frames, reduced motion, whether every button does something and every stop of the Tab key shows its focus, and whether the textures' pixels are sharp. `--screens=D9` takes only the screens with that in their name, for the buttons and the focus. Name parts to run only those: `times`, `turns`, `clicks`, `frames`, `reduced`, `controls`, `textures` (this one needs `pnpm mine`). Leave the PC alone while it measures frames.
- **`node scripts/contrast.mjs`** takes about eight minutes. It measures every text, icon, control and focus outline on the screen's own pixels, on every screen, in both themes and sizes, and pictures what's below its limit. Part of a screen's name runs only those and writes no report; `--decided` with it leaves the other looks and the alternatives out: `node scripts/contrast.mjs D9 --decided`.

### What the blur costs on your PC
1. Run `pnpm mine`, then `node scripts/measure-blur.mjs` in this folder.
2. An Edge window opens for about a minute and a half and opens and closes a sheet by itself, with the blur and without it. Leave it in front and don't touch anything. With Minecraft running beside it, the numbers say what the blur costs while you play.
3. The result is `target/shots/d2/blur.md`: how many frames came late, with the blur and without.

## Adding a later topic
1. Give it a folder beside `d1/`, such as `d4/`, with a component for each option.
2. Reuse `shared/`. A shell tells the shared screens how to get around through `ShellContext` (`shared/shell.ts`).
3. Add the topic and its options to `frame/choices.ts`, and render them where `frame/Prototype.tsx` renders `OptionApp`, `D3App`, `D6App` and `D9App` now.
4. If it changes what the shared screens say about a bot, give them its words through a context, as D3 does (`shared/activity.ts`).
5. Add its screens to `scripts/screens.mjs`, so the contrast and every control are checked there too.

## Rules
- Every colour is a token in `src/tokens.css`, for every look, light and dark. A look is values and a few surfaces by `data-look`: no screen is written twice.
- Every icon is from `lucide-react` or drawn here. Nothing from Minecraft or Mojang is in git or in the friends' file, and nothing drawn here looks like it.
- Names, addresses and numbers are placeholders. Nothing real, nothing personal.
- Every motion goes through `src/shared/motion/`, or through a `motion-…` utility of `src/tokens.css`, never with a duration of its own: that's how the look, the style, the tuning panel and reduced motion reach it.
- Every part a person might talk about has a `data-name` (a `name` on `Panel`, `Sheet` and `Menu`): short, in the app's own words, and in the list above.
- The app reacts to its window's width (`@container/app`), never to the browser's.
