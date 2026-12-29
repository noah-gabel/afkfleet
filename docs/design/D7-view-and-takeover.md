# D7: the live view, and playing as a bot

- **Status:** draft, 2026-12-29. Nothing here is decided. The options are built and checked; their reviews are next. The user tries all of them with one task before any question is asked (T-3).
- **Date:** 2026-12-29
- **Builds on:** [D4](D4-bot-page.md) (the page is a band and four rooms; the live view has a room of its own, starts when the room is opened and needs Manage: D4-1, D4-2, D4-8, D4-10), [D6](D6-setup.md) ("Play as this bot", your Minecraft, the saved entry, who plays and "Take it back": D6-3, D6-4, D6-7, D6-27, D6-28), [D3](D3-modes.md) (a job has a spot and waits while the bot isn't on it), [D2](D2-look-and-motion.md), and the build track's spikes [S1](../spikes/S1.md) (the takeover), [S3](../spikes/S3.md) (the live view) and [S7](../spikes/S7.md) (a Bedrock bot).
- **Prototype:** `prototypes/`, "D7 · Live view and playing": options A, B and C for the view, and "On the page" or "A screen of its own" for playing.

## The problem
Two things let a person see a bot's world, and they answer different questions.

**The live view** is a picture in the app. Its questions:
1. **Is its farm running?** Do the crops grow, does the water flow, is the bot where it should be.
2. **Is somebody there?** A player beside it, a mob in its farm.
3. **Why did it stop?** It stands in a lobby, in a hole, in front of a closed door.

**Playing as the bot** hands it to the person's own Minecraft. Its questions:
4. **What happens to my bot while I play,** and to its job?
5. **How do I give it back,** and does it go on?
6. **Who has it now,** for everyone else who sees the bot.

D6 decided how a game is started (the launchers, the saved entry, the fixed port) and who may (Manage). D4 decided where the view sits and who may open it (Manage). What's left is what each of them shows, from the first press to the last, and in every state the spikes found.

## What is fixed
- **The view's room** is the fourth room of the bot's page. The view starts when the room is opened and stops when it's left; one view a person (D4-8). Below Manage the room says who can give the right (D4-10).
- **Playing needs Manage,** everyone with Manage can take a bot back, Stop works under Control and says whose game it ends, and everyone who sees the bot reads who plays (D6-3, D6-4, D6-27, D6-28).
- **"Play as this bot"** turns into its progress in place: "Starting Prism…", "Waiting for your Minecraft…" (D6). What comes after is this topic's.
- **The job has a spot** (D3-10). A bot that isn't on it is "Paused, not on its spot", in the warning colour (D4).
- **Nothing moves by itself under the pointer** (D2-8); sheets for choosing, inline for confirming (D2-7).
- **Mojang's textures** come from the person's own Minecraft, never from the app (D6, S3). Without them the picture is drawn in flat colours.
- **Java and Bedrock alike** (T-7).

## What the spikes say the screens must be honest about
**The live view (S3):**
- **It shows 5×5 chunks around the bot,** with no light: a cave is as bright as a field. Animated textures stand still. All grass is one green.
- **Mobs and players are plain boxes with their names** (the user's answer of 2026-12-23). Signs, chests and banners are plain boxes too, at first.
- **It can be late.** A busy farm costs most, and at a cap the picture falls behind. It should then say that it's behind, and never show something as there that isn't.
- **An agent sends only a few bots' views at once.** A person has three connections. An agent of an older release can't send a view at all.
- **A weak PC** may draw it slowly or not at all (no graphics card support): it needs a plain sentence and a smaller radius.
- **The first picture** takes about a third of a second once the data is there; the way through the network comes on top.

**Playing (S1):**
- **The person's own Minecraft joins and is the bot:** the real world, inventory and menus. It must be the bots' version.
- **The game shows a notice that chat messages can't be verified.** It isn't a fault, and the screen should say so before it frightens somebody.
- **Chat goes out unsigned,** and a command that carries a message (`/msg`) fails on servers that insist on signatures.
- **A stalled connection hands the bot back** after a few seconds without a word from the game.
- **A death:** the game respawns the bot; if the person leaves at the death screen, the bot respawns by itself.
- **After the hand-back** the bot is wherever the person left it, with whatever they left in its inventory.
- **A Bedrock bot is played with a Java game too** (S7): to the app it's the same bot.

## Who does what
| | View | Control | Manage |
|---|---|---|---|
| Reads that somebody plays as the bot, and who (D6-28) | sees | sees | sees |
| Stop, which ends that game and says so first (D6-27) | - | does | does |
| The live view (D4-10) | - | - | sees |
| "Play as this bot", "Give it back", "Take it back" (D6-3, D6-4) | - | - | does |

## What every option shares
### The view's states
The room always says which of these it's in, in words, over or in place of the picture.
- **Starting:** the room's frame with "Getting BerryBot's view…". No spinner over an old picture.
- **Live:** the picture, and a quiet mark that it's live.
- **Behind:** "The view is a few seconds behind." The picture stays; nothing in it is guessed.
- **Not now, with the reason and what helps:** the bot isn't online; somebody plays as it (the view stays off: their game is theirs); its machine already sends as many views as it can ("2 others are watching bots on this machine. Try again in a moment."); the person's own connections are used up (another window); its machine is too old ("An admin has to update it."); the bot is changing worlds.
- **Can't be drawn here:** "This PC can't draw the view." with what was tried, and the smaller picture where that works.
- **Without your Minecraft's textures:** flat colours, and one line with the way to "This PC" (D6) to add them.
- **What the picture leaves out** is said once, behind a "?": no light, boxes for mobs, players, chests and signs.

### While somebody plays
- **The bot's state is "sam plays as this bot" or "You're playing as it",** on its page, its card and its row, for everyone who sees it. Its job's line says that the job waits.
- **For the player:** "Give it back" in the app does what leaving the game does.
- **For everyone else with Manage:** "Take it back" (D6-4). With Control: Stop, with "This ends sam's game" (D6-27).
- **Nothing can be changed on the bot meanwhile** that the player would fight with: no quick action, no moving of items (D4-5), no chat from the app. Each says why.

### Giving it back
The moment that decides whether the bot goes on. The page says what it found:
- **On its spot:** "BerryBot is back on its spot and goes on selling."
- **Not on its spot:** "You left BerryBot 40 blocks from its spot. Its job waits." with what can be done: "Play again" to walk it back, or "Use where it stands now" as the job's new spot.
- **Another world:** "It's in the lobby. Its job waits until it's back in the farm world."
- **Its tool is gone:** "Its job needs sweet berries in its first slot." (D3's own check, said at the hand-back).

## The options
### For the view: what the picture is
**Option A: through its eyes.** The room shows what the bot sees, first person, the whole room wide. Over it, as the game has them: hearts and hunger, the hotbar, the last chat lines (the stage that D4's option B had). The person looks around by dragging; the bot's head doesn't turn. "Play as this bot" stands on the picture: the game then shows the same view.
- **For it:** it's the brief's wish ("a live view of its point of view"); nobody has to learn it; it leads into playing without a break; it's what the player reviewer of D4 wanted.
- **Against it:** a bot that stands in a corner sees a wall, and its farm is behind it; "is somebody there" can be out of sight; hearts and hotbar are then on the page twice, in the band and on the picture; it's the dearest to draw well (hands, the held item).

**Option B: from outside.** The camera looks at the bot from above and behind, and the person turns and zooms it: the bot as a box with its head and name, its farm around it, players and mobs as boxes with theirs. No overlays; the band has health and hotbar.
- **For it:** it answers the view's three questions better than the bot's own eyes: the farm, who's there, and where the bot is stuck are all in one picture; a bot facing a wall is no problem; nothing is shown twice.
- **Against it:** it isn't "what the bot sees", and playing then looks different from watching; a roof or a cave's ceiling hides the bot (it needs a cut through the world, or a camera that goes inside); turning a 3D picture is a skill not everybody has.

**Option C: a map, and a window.** The room's main picture is a map from straight above, in flat colours: the 5×5 chunks, the bot as an arrow, players and mobs as named dots, the job's spot marked. Beside it a small window with the bot's own view, which can be made large.
- **For it:** "is somebody there" and "is it on its spot" are answered at a glance, with names; a map is cheap and works on a PC that can't draw 3D; the distance to its spot after a hand-back is seen on it; it needs no textures.
- **Against it:** a map says little about whether a farm runs (water, pistons, crops are seen from above only); two pictures in a room of 250 px; under a roof it shows the roof, unless it cuts at the bot's height; it's the least "live view" of the three.

### For playing: where the app says it
**1. A state of the page (proposed).** The bot's page stays as it is. The band says "You're playing as BerryBot", the job's line that it waits, and "Give it back" takes the place of "Play as this bot". What's switched off says why.

**2. A screen of its own.** While the person plays, the page is replaced by one calm screen: how long they've played, what the job was doing, what the game's notice about chat means, "Give it back", and after it the hand-back's result. The page comes back afterwards.

- **For 1:** the person is in their game and hardly looks at the app; everyone else sees the same page as always, with one state more; less to build.
- **For 2:** the hand-back, the moment that matters, gets room; nothing half-working is in sight.

## Side by side: the view
| | A: through its eyes | B: from outside | C: a map and a window |
|---|---|---|---|
| Is its farm running? | only what it faces | yes | from above only |
| Is somebody there? | if in sight | yes, with names | yes, with names |
| Why did it stop? | often | mostly | where it is, not what blocks it |
| On a weak PC | the small picture, or nothing | the small picture, or nothing | the map still works |
| Leads into playing | without a break | a change of view | a change of view |
| At 800×600 (a room of about 250 px) | one picture | one picture | two, small |
| To build | most | medium | least for the map; the window as A |

## Recommendation
**Draft, before any prototype or review: B as the view, with A's picture one press away ("Its eyes"), and playing as a state of the page (1) with the hand-back's result as a notice of its own.**

- **The view's questions are about the bot's surroundings,** and the bot's own eyes are the worst place to see them from. A bot that farms looks at a wall or a crop all day.
- **A's picture is the right one for one moment:** just before playing, to see what the game will show. That's a press, not the room's main picture.
- **C's map is the honest fallback** for a PC that can't draw the view, and its marked spot is worth taking into B (the spot as a mark on the ground).
- **The player reviewer of D4 wanted B's stage** (hearts, hotbar and chat over the picture). In option C of the page those are in the band already, a few pixels above the picture.

The reviews and the user's own try decide whether that holds.

## What building the prototypes showed
The three views and the two ways of showing a game are built, on a small made-up farm: BerryBot at its spot in front of a wall and its berry rows, part of the farm under a roof, a player called Fieldmouse six blocks behind the bot, a cow, and a lobby world. A panel of pretended events ("Make it happen") and a pretended game stand in for the machine and for the person's own Minecraft. The picture is drawn with three.js 0.187.0, the version spike S3 ran in the app's window.

### The task, counted
From the open page to the answer "does it go on selling?", by the task's script. What's done in the person's own game isn't counted. The counts are the same at 800×600 and 1100×720, in light and dark, and nothing had to be scrolled.

| Option | Fieldmouse in the picture at once | Clicks | Drags | By keys: Tab | By keys: others |
|---|---|---|---|---|---|
| A, through its eyes | **no** | 2 | 1 | 13 | 8 |
| B, from outside | yes | 2 | 0 | 3 | 2 |
| C, a map and a window | yes | 2 | 0 | 3 | 2 |

- **A answers "is anybody near it?" wrongly unless the person turns the picture.** At its spot the bot looks at a wall and bushes, so the first picture is grey and green, and the only hint is that it can be dragged. Somebody who doesn't think of turning says "nobody".
- **The two ways of showing a game cost the same:** the screen of its own needs one Tab more.
- The task ends when the person has read that the job waits. Getting the bot back to work is one more press ("Use where it stands now") or another game.

### What the options needed that the draft didn't say
**All three**
- **"Fill the window"** makes the picture as large as the app's window, with a slim bar that keeps the bot's picture, name and state. It's off while the person's own game is on, and it ends by itself when a game joins.
- **Names are pushed apart.** Two players who stand close would else read as one, which is the case the task asks about. Marks and names lie on a ground of their own, so they can be read over any world.
- **A wide, low room needs a narrower lens,** or everything at the sides is stretched: 100° through its eyes, 84° from outside.
- **A slow PC is a state of its own:** "This PC draws slowly, so the view shows less: 16 blocks around, a few pictures a second." The draft only had "can't be drawn".
- **While the person's own game is on, the view is off for them too:** what the bot sees is in their Minecraft.

**A, through its eyes**
- With the game's hotbar and chat over it, about half of the picture is covered at 800×600. That part is of use only in the filled window.

**B, from outside**
- **The roof is cut away in the drawing:** what lies between the camera and the bot isn't drawn. Drawing it thin would cost more for each picture and leave the bot behind a veil.
- **The camera doesn't turn with the bot,** or the whole world would swing whenever a bot looks somewhere.

**C, a map and a window**
- The roof over the bot is taken off the map and its outline stays. The map says when the bot is off its spot and which way the spot lies.
- The window beside the map is 230 px wide at 800×600: enough to see that the bot stands in front of its bushes, too small to recognise anybody. "Make it large" swaps the two.

**Showing a game**
- **On the page** needs one fixed place for everything that's said about the game, equally high from "on its way" to what came of it, or the page jumps at every step.
- **A screen of its own** comes only when the game has joined. Before that the person may still cancel, and the bot still sells.
- **The screen of its own hides where the bot stands,** so "Use where it stands now" is decided without seeing the place. On the page the view is right below it.
- **A late press:** when a game ends by itself, "Give it back" turns into "Play as this bot" under the finger. The changed button takes no press for 0.7 seconds. Without that, a press meant to end a game began a new one.
- **What's switched off while somebody plays stays in its place, dimmed,** and says why at a press. "Take it back" asks first, since it ends somebody's game at once.

### Ideas that want to cross between options
- **"Who's near", in words,** with distances, beside any picture. It answers the task's first question in all three, and a person who can't see the picture hears it already.
- A's free look in C's small window, and C's map in a corner of B.

### What the prototype pretends
A real app couldn't know or do these as shown:
- **When the person's game stalls or joins.** The prototype knows at once; the app learns of a dead connection only after some seconds (S1).
- **That a second launcher or another version is there** before the game has tried to join.
- **"The connection stalled" as a sentence of its own.** The app sees that nothing comes any more, not why.
- **The bot walking back by itself** (a switch, off by default). It walks a straight line here. A real bot would need a way around fences and walls, which no spike has shown.
- **"2 others are watching".** The machine would have to count watchers over several bots and tell the server (S3 left that cap to be built).
- **The view's lag as a number,** which needs a time stamp on what the stream sends.
- **The roof's cut and the outline on the map** work on a small world. In a cave everything around the bot is roof.
- **On a Bedrock bot (S7):** names in the view (the stream knows that somebody is a player, not who), about 6 in 100 block states (drawn as one that looks alike), the height of boats and minecarts, item frames. In the person's own game only chest-like menus work, and moving things inside the inventory isn't translated yet.
- **Private messages while playing:** on servers that insist on signed chat, `/msg` from the person's own game fails (S1). The prototype speaks of the game's notice only.

### How it drew
The picture asks for 30 pictures a second at most, the map for 15. Measured on the build PC, in the scripts' browser:

| | Graphics card | Drawn in software |
|---|---|---|
| A and B, both window sizes | 33 a second | 30 to 31 |
| C, window / map | 33 / 15 | 27 to 31 / 14 to 15 |
| Longest gap in the page | 9 ms | 73 to 104 ms |

The built file grew from about 1200 to 1800 KB, nearly all of it three.js.

### Checked
On 2026-12-29, on the merged build, by the design track itself unless said:
- **The check's 102 cases pass,** 17 kinds in three options, on a Java bot and on a Bedrock bot: nothing is drawn before the room is opened or after it's left; below Manage there's no picture; where a picture should be there is one; every state without one says why and what helps; while somebody plays nothing of the bot can be changed; each way a game ends gives its own result; a bot left away from its spot never goes on by itself; and nothing that arrives moves what's under the pointer.
- **Two of them were seen to fail first,** by the coder, against builds without the guard: with Control there was a picture, in all three options; and without the lock "Pay out" went through and four buttons opened their sheets while somebody played.
- **The task's script passes** in the friends' file and in the user's own, with the counts above.
- **Nothing of Mojang's is in the friends' file** (84 textures compared).
- **Only by the coder:** the contrast of all 59 D7 screens (nothing below its limit), every button of those screens pressed (one dead button and one cut-off outline found, mended and measured again), and the older topics' checks.
- **300 pictures** of 85 ways through it, of which the design track looked at twelve at 800×600. Seen there: after a hand-back on the page, the notice pushes the picture down until only its upper edge is in the window; and on a Bedrock bot the box behind "?" is longer than the room, so its last lines are reached only by scrolling inside it.
- **Faults the checks found on the way, all mended:** a press meant for "Give it back" began a new game; "BerryBot changes worlds" never said so over the picture; names lay over each other; a PC that can't draw the view still read "Live"; after a hand-back the map put the bot 10 blocks from its spot while the words said 40.

## Open questions for the user
Asked one at a time, after the options were tried. D4-2 is asked again here.

1. **Which picture the room shows:** A, B, C, or a main one with another a press away.
2. **Hearts, hotbar and chat over the picture** (D4-2), or the picture alone.
3. **Playing:** a state of the page, or a screen of its own.
4. **After a hand-back away from its spot:** the job waits and the page offers both ways (proposed), or the bot walks back by itself where it can.
5. **While somebody plays, can others with Manage watch** the live view of that bot? Proposed: no.
6. **When the machine sends as many views as it can:** "try again in a moment" (proposed), or a place in a line that starts by itself.
7. **"Play as this bot" on a bot that waits for a free place** (left by D6): offered and refused with the reason, or not offered.
8. **Somebody who has no Minecraft: Java Edition on this PC:** the button stays and says what's missing (proposed), or it's hidden.
9. **The view while the window is in the background or small:** it pauses after a while (proposed: a minute), to leave the machine's few views to others.

From building it:

10. **"Who's near" in words** beside the picture ("Fieldmouse, 6 blocks behind it"), in whichever option is chosen.
11. **A bot left away from its spot** waits until somebody comes. Should the app tell its owner again later, if nobody has touched it for an hour?
12. **"Use where it stands now"** changes the job's spot with one press, and the old spot is gone. One press, a question first, or "Undo"?
13. **Control can stop a bot while another person plays, but can't take it back.** Stop is the harsher of the two. Is that the order wanted?
14. **When the person's own game ends by itself:** do they come back to a notice on the page, or to the screen of its own?
15. **While somebody plays,** should a person who shares the bot at least see where it is, as a dot on a map?
16. **The sentence about the game's chat notice** stands there every time. Should it go once it's been read a few times?
17. **On a Bedrock bot** the button says "with Minecraft: Java Edition" in small letters. Enough for somebody who only owns Bedrock, or should a press say it first?
18. **A PC that can't draw the view** keeps only C's map. If A or B is chosen, is the map still there for such a PC?
19. **At 800×600 the room's picture is about 235 px high.** Should the room open filled there?

## What the build track would have to deliver
A first list, to be made exact after the reviews and written into [needs.md](needs.md) once the questions are answered.

- **The view's socket** with its right (Manage on the bot, judged again while it's open), a place among a person's connections, and its ends as reasons the app can tell apart: not online, somebody plays, the machine's limit (with how many watch), the person's limit, the agent too old, a change of worlds.
- **"Behind"** as a state the stream itself tells, and "missing" told apart from air (S3's own list).
- **For option B and C:** the bot's own place and look in the stream (S3 left them out), and the job's spot, both under Manage as today.
- **For option C's map:** nothing more than the same blocks, read from above.
- **Whether this PC can draw it,** found out once, and the smaller radius.
- **Who plays, since when,** for everyone who sees the bot; "Give it back" and "Take it back" as actions; the game's end as an event with its reason (left, taken back, stopped, the connection stalled, the bot was kicked).
- **The hand-back's result:** where the bot is against its job's spot, and whether the job goes on, as one answer when the game ends.
- **The game's version** against the bots', before the game is started.

## How this will be tested
After the decision: acceptance criteria, and one task a friend must manage without help.

**The task the user tries every option with:** "BerryBot stands in its farm. Is anybody near it? Then play as it for a moment, leave it somewhere else, and give it back. Does it go on selling?"
