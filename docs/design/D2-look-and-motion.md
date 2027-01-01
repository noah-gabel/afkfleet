# D2: the look and the motion

- **Status:** decided on 2026-12-23 and 24: look 2 and motion 2 with the user's own values (see "What was decided"). The looks, the styles, the reviews and the first recommendation stay below as the record of how it got there.
- **Date:** 2026-12-23
- **Builds on:** [D1](D1-structure.md) (the structure: a rail of bots that opens into a list). It's shown on D1's screens and on [D3](D3-modes.md)'s, whichever of D3's options is chosen.
- **Prototype:** three looks, switchable over every screen of the prototype, each tunable in the tuning panel (speed, spring, spacing, corners, colours), on the design track's local branch. Since 2027-01-01 all topics are one app there, with what was chosen alone.

## The problem
The app works and passes its checks (contrast, focus, both themes), and the user still says it doesn't feel finished. Three things are behind that.

- **Everything has the same weight.** Every part of a screen is a white card with a hairline border and a 4 px corner. The bot's state, a setting and a log line look alike, so the eye has nowhere to start.
- **Nothing moves, so nothing explains itself.** A sheet appears; an item is suddenly in a slot; a list jumps when a bot changes state; a button is pressed and, some time later, a number is different. The app never shows *what turned into what*.
- **The look was chosen for a tool,** in Phase 11: cool graphite and blue, terse, dense. The new app shows a bot's health, its inventory and its money, and is used by friends for a minute at a time. It may be warmer and calmer than an admin console.

**What is decided already:**
- The direction: calm, in the spirit of Apple's interfaces. Motion explains, it never decorates. 200 to 350 ms, soft springs with little or no overshoot, interruptible, and "reduce motion" respected with crossfades.
- The typefaces (Geist and IBM Plex Mono), the wordmark and the logo (ADR-0020, U93 to U95). D2 doesn't reopen them.
- What holds for any look: every colour is a token in both themes; WCAG AA with visible focus; nothing from Minecraft or Mojang; the fonts and pictures ship with the app.

**What D2 decides:** the surfaces and their depth, the corners, the spacing, the colours' temperature and how much colour there is, the type's sizes, how a state is shown, and the motions: which there are, how long, with which spring, and how they're built.

## Who it's for
| Who | What the look must do for them |
|---|---|
| **A new friend** | Feel safe and guided in the first minute: one thing to do per screen, large and calm |
| **A normal user** | See at a glance what's fine and what needs them; enjoy pressing "Sell now" and watching it happen |
| **An admin** | Still read a dense table (the audit log, the agents) without the look getting in the way |
| **A script author** | An editor that stays an editor: the look ends where the code begins |

## What every look shares
- **Motion has a small vocabulary,** each with one meaning:
  - **Grow from the source:** a sheet or a menu grows out of the control that opened it and shrinks back into it. It says where this came from and where it goes.
  - **Move, don't jump:** a row, a card or an item that changes its place travels there. Lists reorder in place.
  - **Become:** a button that starts something turns into its progress and then into its result, in the same place. A number that changes rolls to its new value.
  - **Arrive and leave:** something new fades and rises in by a few pixels; something removed fades and makes room.
  - **The fold:** the column widens and narrows; names appear after the room is there, and go before it closes.
- **Every motion can be interrupted.** A second click never waits; a motion in flight turns around from where it is.
- **Reduce motion** keeps the meaning without the travel: a crossfade in place of a move, an instant change in place of a roll.
- **State is never colour alone:** a shape and a word go with it, as today.
- **The numbers are the tuning panel's:** a look is a set of values (durations, a spring, a spacing scale, corner sizes, colours), and the user can change each and hand the set back.

## The motion styles
By the user's word (T-6), the motion is chosen by comparing styles on the same six moments, in a "Motion lab" of the prototype: a sheet opens and closes; an item arrives in a slot; an item moves between slots; hearts change; "Pay out now" goes from button to progress to result; a line is added to a list. Three styles, each a whole, independent of the look:

- **Travel:** things move from where they come from to where they belong, on a spring with no overshoot. It shows origin and destination best, and has the most movement on the screen.
- **Settle:** things arrive with a little depth (a small scale and lift) and a hint of overshoot that dies at once. It feels the most physical, and is the easiest to overdo.
- **Dissolve:** things change in place, by opacity and a very small scale, with almost no travel. The quietest and the cheapest, and the least able to show what turned into what.

In every style a motion can be interrupted and keeps its speed when it turns around, only position, scale and opacity move, and "Reduce motion" keeps the meaning without the travel. The names and the exact character are the prototype's to settle; what the user picks, and the values they tune, replace this section.

## The textures
By the user's word (T-5), the hearts, the hunger and the items look like the game's own. In the user's own prototype file they are the game's own, read from the client jar downloaded from Mojang's server; in a file for friends, and in everything that goes into git, they are our drawn ones. In the real app the textures come from the person's own Minecraft, as the live view's do (the build track's spike S3), with our drawn ones as the fallback: a look must work with both. Pixels are never smoothed: a sprite is scaled by whole numbers only.

## The looks

### Look 1: "Graphite", today's look made consistent
The app as it is, with its rough edges taken off and the motion added.

- **Surfaces:** flat. Cards with a hairline border, no shadow; the column is a slightly darker flat tone.
- **Corners:** 4 px, everywhere.
- **Spacing:** dense. As much on an 800×600 window as possible.
- **Colour:** cool graphite, one blue accent. State colours as today.
- **Type:** 14 px body, small uppercase mono labels for states.
- **Motion:** short (about 180 ms), no spring. Things slide a few pixels and fade.

**Good:** nothing to relearn; the densest; the cheapest (the tokens exist); tables and the editor look right.
**Bad:** it's what the user called unfinished. Motion alone won't change how it feels; with 4 px corners and hairlines it reads as a developer's tool.

### Look 2: "Soft depth", layers that say what's on top
Depth for hierarchy, as the brief asks: what's nearer is more important or more temporary.

- **Surfaces:** three levels. The window's ground; cards that rest on it with a soft, short shadow and no border; and things that float above (sheets, menus, the item window) with a larger shadow and a ground that dims and blurs a little behind them. The column is a translucent pane beside the content.
- **Corners:** 12 px on cards, 16 px on sheets, 8 px on controls, full on switches and small buttons.
- **Spacing:** roomier, about 1.2 times today's. Fewer things per screen, each with air.
- **Colour:** neutral, slightly warm greys; one accent used sparingly (the one thing to do on a screen); state colours softened into tinted grounds with a strong word.
- **Type:** 15 px body, larger and lighter headings, the numbers that matter (balance, counters) large.
- **Motion:** 240 to 320 ms with a soft spring and almost no overshoot. Sheets grow from their button; cards lift a little under the pointer.

**Good:** the nearest to what the user described; hierarchy without lines; sheets and the item window feel like things; the bot's page can lead with one large fact.
**Bad:** the roomiest: an 800×600 window shows less, and an admin's table needs its own denser setting. Shadows and blur are the easiest thing to overdo, and blur costs frames on a weak PC. Soft state colours must still pass AA.

### Look 3: "Quiet", almost no chrome
Content first: no cards at all. Space and type do the grouping.

- **Surfaces:** one ground. Sections are separated by space and a small heading, lists by thin dividers that don't reach the edge. Only what floats (a sheet, a menu) is a surface.
- **Corners:** 8 px, seen only on controls and sheets.
- **Spacing:** generous between sections, tight inside them.
- **Colour:** near monochrome. Text in three strengths of ink; colour appears only for state and for the one action. The accent can be the user's choice.
- **Type:** carries the hierarchy: a large number, a medium label, a small note. Mono only for names and numbers.
- **Motion:** the most important here, because there are no boxes to show what belongs together: 260 ms, a spring with no overshoot; things move as groups.

**Good:** the calmest, and the most "finished" when it's right; the least to draw, so the least to get wrong per screen; dense where it needs to be (tables look native in it).
**Bad:** the hardest to get right: without boxes, a busy screen (a bot's page with inventory, chat and timeline) can fall apart into a list of things. A new friend gets less of a hint what's clickable. It leans the most on type sizes, which a small window gives little room for.

## Side by side

| | 1: Graphite | 2: Soft depth | 3: Quiet |
|---|---|---|---|
| Hierarchy by | borders | layers and shadow | space and type |
| Corners | 4 px | 8 to 16 px | 8 px, rarely seen |
| Room it needs | least | most | medium |
| Colour | cool, one blue | warm neutral, one accent | ink, colour only for state |
| Motion | short, plain | soft spring, things lift and grow | soft spring, things move as groups |
| Tables and the editor | fit | need a denser setting | fit |
| A weak PC | no cost | shadows and blur cost a little | no cost |
| Distance from today | none | large | large |
| Risk | still feels like a tool | overdone, cramped at 800×600 | falls apart on busy screens |

## What changed after the first draft, and what building showed
**The user's values (D3-9) are every look's starting point:** accent hue 262, a cool background, 8 px corners, a spring with 35 % bounce at stiffness 0.5, speed and spacing 1. So what the looks above say about their own corners, colour temperature and spring no longer holds: look 1 has 8 px corners and the same spring, look 2 is cool, not warm. The three now differ in their surfaces, depth, type, room and structure.

**Found while the prototype was built** (2026-12-23; measured in Edge on the user's PC, at about 165 frames a second):

*The looks*
- **Look 1** still reads as a tool: the summary, a card and a log line have nearly the same weight. With the user's corners and spring it's nearer to the others than drawn.
- **Look 2 is tight at 800×600:** the admin's overview shows two whole bots and the top of two more, where looks 1 and 3 show four. Its compact setting takes back the room, not the shadows' margins. A bot's page is nine cards of about the same weight. The column as a "translucent pane" hardly shows, since nothing passes behind it.
- **Look 3 nearly falls apart on the bot's page,** as feared: with the inventory, chat and timeline nothing says where a section ends; at 800×600 one has to look for its start. Things that can be pressed keep a line around them, or nothing says they can be.
- **Contrast:** 1,078 texts per look and theme, none below AA **of what was measured** (see the architecture review: placeholders, faded and disabled text, text over textures and a really focused control weren't); the accent at hue 262 passes everywhere with its lightness set per look and theme.
- **Blur behind sheets:** the first draft of this line said it cost no frames. **That isn't shown:** the review found that the "blur off" runs had blur on (the measuring script's setting was ignored), and they ran without a window. Nothing is known yet about blur on a real screen or a weak PC.

*The motion*
- **An engine of the prototype's own** (a spring stepped per frame, no library) keeps a motion's speed when it's turned around: at most 0.09 px of jump at the press, and a sheet moving 1.28 px in the millisecond before the press moves 1.22 px in the one after.
- **Each moment is "there" within 174 to 353 ms** in all three styles; the last swing of the user's spring, under a pixel wide, ends later.
- **Nothing blocks a press:** the sheet's close button worked 66 of 66 times at eleven moments of its opening. It didn't at first in Travel: about one press in 30 was lost because the sheet slid under the pointer; a larger press area fixed it.
- **The column's fold is the one motion that lays the page out at every step,** about 65 times, because the page beside it reflows.
- **Travel's cost:** a sheet's words are scaled while it grows and aren't sharp for about 100 ms; closing, it's an empty box for about 60 ms.
- **Dissolve's cost:** an item that moves between slots is in both at once for a moment.
- **The browser's view-transition call was no way:** it takes a picture of the page and blocks clicks while it runs. It's used nowhere.
- **Two limits put on the user's spring:** a long way swings at most 5 px past its end, and the fold and rolling numbers don't swing (a balance would show more than there is).
- **The coder's own choice:** Travel, because it's the only one that shows what turned into what; Settle as the safe second.

*The textures (T-5)*
- The user's own file reads 66 textures from the 26.4.1 client (42,629,497 bytes, checked against the manifest's hash) and shows them at whole multiples: 0 pixels differ from the enlarged texture at 100, 125, 150 and 200 % Windows scaling.
- The friends' file's build proves it holds none (454 pieces of the 66 textures searched for; it fails on five kinds of smuggled copies).
- Seventeen items are blocks and are shown by the block's own texture as a flat face. A number over a texture needs a thin rim to be read over stone or coal.

*Not tried:* the real app's check build and its Content-Security-Policy (the motion sets styles through the element's style object, which the policy allows, but that isn't proven there); a weak PC; a screen reader.

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-23, from the screenshots without Mojang's textures.

**A friend who can't code** (from stills and from four or five frames of each motion; looks in the order 3, 1, 2):
- **Looks, small window: 2, 1, 3.** Look 2 is "a finished app like the ones on my phone, for players like me"; its coloured state labels answer "are they fine?" fastest; it wastes room. Look 1 is "a control panel for a server, for the person who runs the server, not for me", and close behind only because so much fits. Look 3 is calm, but they had to read to find things, and its gaps "look like something didn't load"; it's better in the dark.
- **Motion: Settle, Dissolve, Travel.** Settle: things land where they belong, most like the game. Dissolve: the calmest, the best for words changing on a button, but an item between slots shows as two pale copies. Travel: the clearest about where a window comes from, and the one with the frames that look broken (an empty white box while a sheet closes, words cut in half on a button, an arriving item on the wrong slot for a moment). **Their mix: Settle for windows and items, Dissolve for buttons and lists.**
- **In every look, the wrong thing is loudest:** the eye lands first on the blue Start of a bot the person stopped themselves; the bot that needs them has a grey button.
- **In look 2, labels look like buttons:** "Java", "Stopped" and "HugoSMP preset" are grey pills, like "Stop". Buttons have two shapes (pills on the overview, rounded boxes on the bot's page).
- **A payout's result is gone too fast** (the amount after about 3 s), its progress bar jumps from a sixth to done, and the button grows and pushes its neighbour.
- **"Stopping…" stands on a bright blue button with a play triangle,** and looks like Start.
- **Look 2, dark:** the item window's tiles melt into the window; the window's title doesn't say whose bot.

**Whether the real app can carry it:**
- **All three looks can be built under the app's rules; the motion can too, but not as it stands.** Its own choices: look 2, and **Settle without the page's step back** for a first version; Travel last ("the dearest"), Dissolve the easiest.
- **The app's tests can't see this engine.** It moves things per frame; the contrast sweep and the pixel-exact baselines only finish what the browser itself animates. A row could measure half-faded text, or a baseline differ at every run. The motion needs a real "off" for tests and a "nothing moves" signal, or fades and moves through the browser's own animations, which a spring that is a formula allows.
- **A closed sheet keeps its content on the page while it fades,** as a ghost. A sheet with a secret on it (a Microsoft link's code) must close at once or be emptied first: the app's rule is that a secret is dropped when its step ends.
- **Sheets themselves are a decision:** the app has none, the usual component is blocked by the app's policy, and ADR-0017 records "Inline confirmations, no dialog" as the user's choice.
- **Things that move by themselves can put the wrong button under the pointer:** in the pictures, the first card's "Stop" belongs to one bot at 16 ms and to another at 200 ms. Proposed: the order never changes while the pointer or the focus is on the list, and a changed order is offered ("2 bots need you") instead of done; a number that changes by itself changes in place and rolls only after the person's own action; one "Pause updates" for chat and timeline (WCAG 2.2.2).
- **The looks reopen decisions the user made in Phase 11** (ADR-0020), which the first draft didn't name: U91 (the direction "Bridge": small corners, hairlines), U92 (cool graphite and blue), U100 (4 px corners), U101 (one corner scale of four steps; look 2's 16 px sheets and its pills don't fit it or its test). The user's own values (D3-9) already replace U92 and U100.
- **Only one look can ship;** several to choose from in the app would loosen the theme guard. A person's own accent can't be a free hue (contrast isn't kept by turning the hue, and the checks test one set of colours): a closed list of about six accents, each checked, could.
- **The fold runs through the column switch:** unfolding the column between 912 and 1055 px of window width drops the page from two columns to one in the middle of the motion. A way with one layout: set the final width at once and move the content from its old place.
- **A rolling number jumps** when a second change in the same direction arrives while it rolls (several stacks sold one after another). A small fix.
- **Settle scales the whole page a little while a sheet is open,** which softens text and takes textures off whole pixels. Leave the step back out.
- **The textures need their own small reader:** spike S3 reads block models for a 3D view; the inventory needs the flat item pictures and the hearts and food from the game's interface. Chests, heads and banners have no flat picture even with the jar; a real bot can hold any item, so the fallback needs one neutral tile with the item's name beside the drawn set. At 125 % Windows scaling a whole-pixel picture is 25.6 px where it's 32 at 100 % and 150 %.
- **All 280 screenshot baselines are made anew,** each read before it's accepted, so the look should change in one pull request.
- **Checked and found right:** nothing of Mojang's is in git, and the friends' file's build fails on a picture; the spring keeps its place and speed when a sheet, an item or the fold is turned around; every colour of the looks is a token in both themes; reduce motion keeps the engine from moving anything; no animation library is needed. Setting styles on elements passes the app's policy: the app does it today.

## How the motion is built
A question for the build, decided here because it changes what's possible.

- **Proposed: no animation library.** The prototype shows it can be done: a small spring of our own, stepped per frame, moves position, scale and opacity, and keeps its speed when a motion is turned around (plain CSS transitions lose it). In the first draft's words: CSS transitions and the browser's own animation and view-transition calls cover the whole vocabulary: a spring is a computed easing curve (the prototype's tuning panel already does it), a move is measured and played (first position, last position, play the difference), and a sheet's origin is its button's rectangle. It keeps the app's rule that nothing adds styles at runtime that the Content-Security-Policy doesn't allow; each technique has to be tried in the real app's check build, not only in a browser.
- **The alternative:** a library (Motion, formerly Framer Motion) makes interruptible springs and layout moves easy, and is one more dependency with its own way of writing styles, which the app's policy may refuse. Only if the first way fails a real case.

## Recommendation
**Look 2, soft depth,** started from its calmer end: shadows short and few, blur only behind sheets, and a compact setting for the admin's tables and for an 800×600 window.

Why: it's the only one of the three that answers all three parts of the problem (weight, motion, warmth), and it's what "depth for hierarchy" in the brief describes. Look 1 keeps the problem. Look 3 may be the better app in the end, but it's the easiest to get wrong, and the bot's page (D4) isn't designed yet to carry it.

**This is a recommendation before anyone has seen the three.** Both earlier first recommendations changed after the prototypes. The user tunes the numbers themselves; what they hand back replaces the values here.

## What was decided
On 2026-12-23 and 24, after the user had tuned the prototype in their own file. Each is in [decisions.md](decisions.md) with its reason and what it binds.

| | Decision |
|---|---|
| D3-9, D2-1 | **Look 2, "Soft depth", and motion 2, "Settle",** with the user's values as the defaults: dark, accent hue 262 on a cool ground, 8 px corners as the base, a spring with 35 % bounce at stiffness 0.5, type at 1.07, shadow 1, state colours at 1. Settle doesn't scale the page while a sheet is open |
| D2-2, D2-10 | Blur behind sheets at 5, with a switch to turn it off; everything stays readable without it. Not measured beside a running game: the switch is the answer |
| D2-3 | Dark is the preferred theme; light is as finished |
| D2-4 | Density adapts to the window by itself; no setting |
| D2-5 | Contrast is checked with these values, also for placeholders, disabled text, text over textures and focused controls |
| D2-7 | Sheets for choosing and setting up; confirming stays inline |
| D2-8 | Nothing changes place by itself under the pointer or the focus; a new order is offered; a number rolls only after the person's own action; chat and timeline can be paused |
| D2-9 | Of the five problems found with the user's values, one changes: a result stays 8 seconds. The other four stay as the user has them |
| T-5 | Hearts, hunger and items are the game's own textures; ours are the fallback |
| D1-11 | The Back button stays as it is in the app today |

**This look replaces the one chosen in Phase 11** (ADR-0020): U91 ("Bridge"), U92 (graphite and blue) and U100 (4 px corners); U101's corner scale changes. The typefaces, the wordmark and the logo stay.

**What the check found with these values** (2026-12-23, in Edge, from the screen's own pixels; 44 screens, both themes, 800×600 and 1100×720, with and without the game's textures): nothing below its limit. The least text is 4.71 in dark and 5.06 in light, against 4.5; a field's line 3.29 and 3.13, against 3; a focus outline 6.38 and 4.87. Disabled text, which the standard exempts, is 3.16 and 2.50. Three things were below their limit and were put right in the prototype: a count over an item's picture at 800×600, the line of a price field in a dark sheet, and a switched-off line. For the real app: a count over a texture needs its rim in the card's colour, or it falls to 2.34 on the worst texture.

**What the build track has to deliver for it** is in [needs.md](needs.md), under D2.

## Carried on
- **Which theme the app starts in on a new PC** (dark, or Windows' own setting as today) wasn't asked.
- **The accent** is one fixed colour, the user's hue. A person's own accent wasn't asked for; if it ever is, it's a closed list of checked colours, not a free hue.
- **No animation library:** the prototype shows a small spring of our own does it. That's the proposal for the build; it becomes a decision with its ADR there.
- **The four problems the user keeps** (D2-9) are decided, not open: a small window shows two whole bots of an admin's five; a bot's inventory is below the fold at 800×600; "Start" on a stopped bot is in the accent; labels have a ground like buttons. D4 may place the inventory anew for its own reasons.
- **Not tried in the prototype:** the real app's check build; a weak PC; a screen reader; a real press of the mouse's side button for Back.

## How this will be tested
### Acceptance criteria
The look and the motion are right when all of these hold, in dark and in light, at 800×600 and 1100×720.

1. **The values:** the app's tokens give the user's values (D2-1) in both themes, and nothing in a component has a colour, a corner or a duration of its own.
2. **Contrast:** every text, placeholder and typed value holds 4.5 to 1 (large text 3), every line of a control and every focus outline 3 to 1, on the ground it really stands on, texts over a picture and over a progress fill included. The app's own sweep measures it on every screen; "none below" is said only of what it measured.
3. **Both themes are finished:** no screen in light is a weaker copy of its dark one, or the other way round.
4. **Depth says what's on top:** a card rests on the ground, a sheet and a menu float above it with the page dimmed and blurred behind. With the blur switched off, a sheet still reads as on top and everything stays readable.
5. **Settle, everywhere:** a sheet, a menu, an arriving item, an item changing slots, hearts and hunger, a button becoming its progress and its result, a line added or removed, and the column's fold each move as in the prototype's motion 2. The page behind a sheet isn't scaled.
6. **Each is in place within 350 ms,** and the last settling is under a pixel.
7. **Interruptible:** a second press in the middle of a motion acts at once; the motion turns around from where it is, with its speed, without a jump. Nothing is unclickable while it moves.
8. **A second press never undoes an action** that has begun.
9. **Nothing moves under a press:** while the pointer or the focus is on a list, its order holds, and a new order is offered. A number that changes by itself doesn't roll. Chat and timeline can be paused.
10. **Reduce motion,** the PC's and at once when it changes: nothing travels; each change still shows by a fade or in place.
11. **A sheet with a secret on it** closes at once, and nothing of it is left on the page.
12. **Pictures of the game** are never smoothed: every one is a whole multiple of its own pixels, at 100, 125, 150 and 200 % Windows scaling.
13. **A result stays 8 seconds,** or until another screen opens.
14. **Density:** a window under about 960 px wide is compact by itself, and the admin's tables are compact anywhere.
15. **The tests can see it:** the motion has an "off" for tests and says when nothing moves, so the contrast sweep and the pixel-exact baselines never catch a frame in between.
16. **Back** is where and what it is today.

### What a friend is asked
There's no task for a look. A friend who has never seen the app gets it for two minutes beside a running game, in a small window, and is then asked three things, without the app in front of them:

> "Were all your bots fine? What was the last thing one of them did? Was there anything on the screen you weren't sure you could press?"

**It's right when** they answer the first two correctly from memory, and name nothing for the third that is in fact a button or in fact a label. What they call ugly, loud or confusing is written down, whatever the outcome.
