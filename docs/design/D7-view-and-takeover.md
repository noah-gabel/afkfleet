# D7: the live view, and playing as a bot

- **Status:** decided, 2027-01-01 (D7-1, D7-2): option C with the bot's eyes large and the map small, and playing as a state of the bot's page. What the design track settled itself stands with the user's two changes (D7-3).
- **Date:** 2026-12-29
- **Builds on:** [D4](D4-bot-page.md) (the page is a band and four rooms; the live view has a room of its own, starts when the room is opened and needs Manage: D4-1, D4-2, D4-8, D4-10), [D6](D6-setup.md) ("Play as this bot", your Minecraft, the saved entry, who plays and "Take it back": D6-3, D6-4, D6-7, D6-27, D6-28), [D3](D3-modes.md) (a job has a spot and waits while the bot isn't on it), [D2](D2-look-and-motion.md), and the build track's spikes [S1](../spikes/S1.md) (the takeover), [S3](../spikes/S3.md) (the live view) and [S7](../spikes/S7.md) (a Bedrock bot).
- **Prototype:** `prototypes/`, the room "Live view" on a bot's page and "Play as this bot", with the task "Play as a bot". Options A and B and the screen of its own were tried and are out of it.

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

## What the reviews found
Two reviewers who hadn't seen the work, on 2026-12-29: a player who has never seen the app and can't code, on the pictures alone; and an architecture and security review, for Java and Bedrock alike, against the code and documents on `main`. Neither ran the prototype.

### The player
- **Would choose C, then B, and A last.** The map answers "is anybody near?" in one look, says which way the spot lies after a hand-back, and still works on a PC that can't draw. B is "the prettiest, and the only one that looks like my farm". **A is the one they expected to like and gave up on:** it looked empty while two players and a zombie stood around the bot.
- **"Use where it stands now" is a trap.** With little patience they'd press it, and the app then says "it goes on selling in a few seconds" on a path without a bush. They expected "Go back to your spot", or a bot that walks home. It's offered even after a death, at the server's start.
- **"Stop" beside "Give it back" says only "This ends your game."** That the bot leaves the server and stops selling comes one picture later.
- **For playing: on the page,** because things go wrong afterwards and the page shows the place; with the screen of its own's calm card while in the game. At 800×600 the card pushes the view out of sight.
- **Fears the page doesn't answer:** a kick or ban for two logins, which account is played with, what happens to the items after a death, and what "0:02 of 3:00" runs towards. The sentence that answers the account ("Whichever account your launcher is signed in with, you'll play as BerryBot.") stands only in the panel for a Minecraft that wasn't found.
- **Twelve sentences that contradict another or the picture,** among them: "Back on its spot" for a bot that never went back; "it comes back to life where everybody begins" two lines above "BerryBot stays where you leave it"; "sam took BerryBot back" on a bot sam never had; "plain boxes with their names" and then "but no names" on a Bedrock bot.
- **Words they didn't know:** "Prism", "machine", "agent-2", "Manage", "shipped", "signed", "instance", and the map's dots, dashed line and yellow frame, which nothing explains.
- **As the bot's owner they'd want to watch** while sam plays, and to know why sam may put them out of their own bot.

### The architecture review
Below Manage the design holds: no picture and no place, in all three options. **What isn't designed is a game that doesn't go by plan.** Its findings, most serious first:

1. **Restart gives Control what D6-4 keeps for Manage.** Restart ends the game and lets the bot go on, which is "Take it back" by another name. D6-27's reading "Restart is the same" was never asked.
2. **"It joins again by itself" is false for the kicks that matter.** Only a passing kick reconnects. A second login pauses the bot until somebody resumes it, and a ban fails it.
3. **While somebody plays, the chat room shows View what the person types and reads:** a command's answer with coordinates, private messages, and on some servers a typed password.
4. **The ends nobody chose are missing:** the right lowered or taken during a game, the person disabled, the fleet's server or the agent restarting, the app closed or updated. A result written for somebody who just lost Manage would tell them the bot's place. And if the hand-back waits for a server that's away, the agent holds a bot with no player and no job.
5. **How a game begins isn't designed.** The bot sells until the game has joined, so a payout can be cut after its command went out, and paid again afterwards.
6. **A payout that falls due during a game** is sent as soon as the game ends, even in a lobby.
7. **The results assume every job has a spot.** An AFK bot left in a lobby reads "back on its spot".
8. **Neither way of showing a game says who joined.** D6 showed "Your Minecraft arrived as …"; here it's gone, and it's the only sign that another program got there first.
9. **The person's own Minecraft says nothing when the game ends:** a bare "Disconnected" after "Take it back".
10. **The view shows more of other players than the game does:** behind walls, sneaking, invisible, each with a name. The cut roof and the map make it a radar.
11. **"Nobody is near" says more than the app knows.** True is "BerryBot sees nobody within 32 blocks."
12. **"Another window of yours" can't happen:** the app has one window. What can happen is another PC, or a connection that died.
13. **"2 others are watching bots on this machine"** counts the wrong thing (the limit is on watched bots) and tells a Member what they aren't told elsewhere.
14. **A place can be held for ever** by a window left open, and the view shouldn't use one of a person's three connections.
15. **"Live" needs a sign of life:** a quiet farm and a dead connection look the same.
16. **The view was never tried on a moving bot** (S3), which is what it shows right after a hand-back.
17. **A name from the server lies on the same chip as the app's own words,** with no limit on its length or on how many there are.
18. **"Lobby" and "farm world" are words no server sends.** Behind a proxy both can be the same world's name, and the job could go on in a lobby.
19. **"Use where it stands now":** by D3-11 the spot is Control's to change, the place must be taken at the press, a job whose spot is a block needs that block, and the old spot is lost.
20. **The distance ignores height:** a bot that fell 20 blocks reads "0 blocks from its spot".
21. **On a Bedrock bot "Play again" can't put berries back into the first slot,** because moving things inside the inventory isn't translated.
22. **Smaller:** a lost graphics context has no state; an update of the app ends the person's game without asking; the game's version is known only when it connects; no option can answer "does the water flow"; A needs the bot's look more than B and C; C is the most to build, not the least; the software-drawing numbers come from a small farm.

**It would choose B, with the bot's eyes a press away, and playing as a state of the page.** C is the strongest radar and two pictures to keep right; the screen of its own hides the place and doubles every end.

**The check proves less than some of its sentences:** the right is tried with a different person, never taken from the same one while they watch; the ends are tried as the bot's owner with one kind of kick; the lock is tried in the app as the Owner.

### What the design track checked itself
- "Restart is the same" stands in D6-27 as a reading, not an answer. Chat is read with View in the contract. D3-10 says "AFK doesn't need one" and "the bot doesn't walk back by itself". D3-11 gives the spot to Control. The app has one window. `needs.md` already lists the ends the review misses here. All as the review says.
- "Back on its spot" after "Use where it stands now", and "This ends your game." at Stop, are in the pictures as the player says.
- **A mistake of the design track's own:** four pictures were left out of the reviewers' folders at first (the person's Minecraft is another version, or isn't found). The player looked at them afterwards; the architecture review had them for the later part of its run.

## After the reviews: what changes
Proposals for a mending round, before the user is asked anything. The round follows D5's.

**The view**
1. **Both reviews drop A as the room's picture.** It stays a press away ("Its eyes").
2. **Who's near, in words, in every option,** for Manage alone: "Fieldmouse, 6 blocks behind it", or "BerryBot sees nobody within 32 blocks."
3. **Notes stand under the picture,** not on the bot, and B starts far enough away that the farm's entrance fits.
4. **A name from the server looks unlike the app's own words,** is cut at 32 characters, and only the nearest are shown.
5. **Say what is true of the limits:** "BerryBot's machine can't send another live view right now." and "Your live view is open on another PC" with "Use it here instead".
6. **A view that lost its picture** (after sleep) draws once more and then says so. "Live" goes when nothing has come for a while.
7. **The map gets a small legend.**

**Playing**
8. **Every end says what the bot does next,** as the state machine decides it: joins again, waits for somebody, or is refused, with the kick's reason where the app knows one.
9. **Ends for what nobody chose:** the right taken away (nothing about the place), the fleet's server away, the app closing.
10. **A fifth result,** for a job without a spot: "It goes on where you left it."
11. **"Use where it stands now"** isn't offered after a death or in another world, says what it does without promising a sale, and can be undone.
12. **Stop during a game** says: "This ends your game. BerryBot leaves the server and stops selling until somebody starts it."
13. **"Your Minecraft joined as …"** in both ways, with "That wasn't me".
14. **The pretended game shows the sentence the person's Minecraft gets** when the game is ended from outside.
15. **A game begins at the job's safe point:** "Waiting for the sale to finish…". A payout is never cut.
16. **"A payout is waiting"** where one fell due and the bot isn't back.
17. **Before the game:** the account's sentence, and one about items and a death.
18. **At 800×600 the notice doesn't push the picture out of the window.**
19. **The twelve contradicting sentences,** and the words nobody explained.
20. **On a Bedrock bot** the result "needs sweet berries in its first slot" offers the app's own move, not another game.

**What the build track can't deliver as shown,** told to the user before they decide:
- The bot walking back by itself. D3-10 already says it doesn't.
- "2 others are watching", worlds called "lobby" and "farm world", and the game's version before the game connects.
- The view on a moving bot, which S3 never ran.
- **On a Bedrock bot, the whole topic, in the first version** (T-9, 2026-12-30): "No takeover and no live view for Bedrock bots in the first version." There the room and "Play as this bot" say that they aren't there yet. What this round showed for a Bedrock bot (a view without names, putting the first slot right) is for a later version.
- **Three records disagree on who may play and watch:** Plan.md's P18.8 and ADR-0060 say Control for playing, S3 says View for the view, and the decisions say Manage for both (D6-3, D4-10). `needs.md` on `main` already carries both decisions, and says that D6-3 changes P18.8.

## The mending round, as built
Built on 2026-12-30 and 2026-12-31 by one coder, from the list above. All of it is in A, B and C and in both ways of playing. A stays an option of its own, so that the user can still compare it; B and C got "Its eyes" as a press.

### The task, counted again
The same in both window sizes, both themes and both files.

| Option | Playing | Who's near, in words at once | Fieldmouse in the picture at once | Clicks | Drags to see it too | By keys: Tab, other keys |
|---|---|---|---|---|---|---|
| A · Through its eyes | On the page | yes | no | 2 | 1 | 13, 8 |
| A · Through its eyes | A screen of its own | yes | no | 2 | 1 | 15, 8 |
| B · From outside | On the page | yes | yes | 2 | 0 | 3, 2 |
| B · From outside | A screen of its own | yes | yes | 2 | 0 | 5, 2 |
| C · A map and a window | On the page | yes | yes | 2 | 0 | 3, 2 |
| C · A map and a window | A screen of its own | yes | yes | 2 | 0 | 5, 2 |

- **"Is anybody near?" is answered at once in every option now,** by the words under the picture. In the first round A needed the picture turned for it. A's higher count by keys is the way until Fieldmouse is in the picture as well; whoever trusts the words needs what B and C need.
- **"Does it go on selling?"** is answered with "BerryBot is 40 blocks from its spot. Its job waits until somebody brings it back." Nothing scrolls in any of them.

### Where it differs from the list
- **Players come before nearer armour stands** among the names in a picture (at most twelve, cut at 32 characters). Otherwise a hundred signs somebody put up would hide a person.
- **A payout only waits while the bot is in another world.** 40 blocks from its spot in the same world it's paid at once, since the command works there.
- **"Give it back" moves in A.** On the page of a small window the notice pushes the picture down, and the button on the picture was below the window's edge while somebody played. From the press until the game's end it stands with the words. In B and C it's in the page's head.
- **The notice keeps one height** while a game is on its way, is played and is ended by somebody else, because nothing may move by itself under the pointer (D2-8). After the person's own hand-back it shrinks, and the picture is in sight again: between 88 and 100 % of it, the same in A, B and C.
- **Under the picture as many names stand as fit whole,** at most four, then "and 7 more". Only the coder's last look at its own pictures found that four long names ran over each other in the large window; no check had.
- **Machines have no name for whoever a bot is shared with,** in every topic: "Goes on when its machine is back".
- **"Undo" of "Use where it stands now" stays for 2 minutes.**
- **Two questions were shown by switches,** which are gone since the user decided: "Play as this bot" on a bot that waits for a free place says why not (question 7), and the bot doesn't walk back by itself (question 4).

### What it shows at 800×600
The room is about 700 × 190 px, with two lines of words under it.

- **A:** five bushes and a wall. Fieldmouse isn't in the picture, and "Fieldmouse, 6 blocks behind it" says so at once.
- **B:** the hut, the bot under its cut roof, the yellow frame of its spot, the path and Fieldmouse whole, with the farm's entrance at the lower edge.
- **C:** the map is about 485 px wide and the bot's own window 210. Everybody is a dot with a name. It answers fastest. The "?" box shows four rows of signs, then "There's more below".
- **With 100 armour stands** B and C show twelve names at most, none over another.
- **While a game is on its way and while somebody plays on the page,** the notice is about 175 px high (200 on a Bedrock bot), and only the picture's upper edge is left. The picture is off then anyway. "Give it back" is always in sight.
- **After an end that somebody else caused,** one sentence stands in a mostly empty box until it's closed. It's the least pretty state, and the price for nothing jumping.
- **On a screen of its own** everything fits without scrolling. Where the bot stands can't be seen from there, so "Use where it stands now" is still decided without looking.

### Sentences that still say more than the app could know
- **"HugoSMP restarted."** What's known is the server's text at the kick.
- **"Somebody joined with BerryBot's account."** Some servers say this also when an old connection hasn't ended yet.
- **"If it's refused for good, starting it doesn't help"** is a guess at what a ban means.
- **"Your Minecraft joined as Robin_2."** It's the name the game gives itself, as long as nobody asks Mojang.
- **"Your launcher, Prism, starts the game, which takes a minute."** The minute is a guess.
- **"BerryBot sees nobody within 32 blocks."** Somebody invisible may stand there. Behind "?" it says so; the sentence doesn't.
- **"On its spot, and its job goes on"** says that the job starts, not that it finds anything to do.

### A Bedrock bot, not in this version (T-9)
A Bedrock bot has neither the view nor playing in the first version, and the prototype shows nothing else. (Until 2027-01-01 a switch in the tuning panel also showed both as built for a later version. It's gone, and so is that build; git has it.)

- **The room "Live view"** says "A Bedrock bot has no live view in this version." Nothing to press, and no picture is asked for.
- **In the button's place,** on the page and on the bot's card: "A Bedrock bot can't be played as in this version."
- **Its job, when the bot is off its spot:** "BerryBot isn't on its spot, so its job waits. A Bedrock bot can't be played as in this version, so nobody can walk it back." "Use where it stands now" stays.
- **With less than Manage** nothing says "You need Manage", since Manage wouldn't help.
- **A gap this shows:** a Bedrock bot that has left its spot can't be brought back in this version. Only "Use where it stands now" helps, and that isn't offered after a death or in another world.

### Checked
- **By the coder, on its last commits:** typecheck, biome, both builds, `check-d7.mjs` in eight pieces on Java and on Bedrock (234 cases), the task in both files, the controls and the contrast of D7's screens, 523 pictures, and the other topics' checks (D5, D4, D2, D6) before its last change to D7's own files. One case failed once on Bedrock, as the first of a fresh browser, and never again in 40 more tries. After T-9 was built in, it ran only a short list (T-10): both editions, and ten pictures.
- **By the design track, on 2026-12-31, on the merged source:** `pnpm typecheck` (exit 0), `pnpm mine` and `pnpm single` (exit 0, "Nothing of Mojang's in it"; both files are byte for byte the coder's), `task-d7.mjs mine` (exit 0, "Nothing failed."), `check-d7.mjs bedrock not-yet` (exit 0, 3 done), and five pictures at 800×600 looked at: B and C as they open, B while somebody plays, B after the hand-back, and a Bedrock bot's room.
- **Not run again after that** (T-10): the contrast and the focus of the new Bedrock screens, and D4's, D5's and D6's checks, though the change touched the bot's page and the job's card that they share.

## The decision
On 2027-01-01, after the user had tried the mended build. The words are in [decisions.md](decisions.md).

- **D7-1. Option C, with one change:** "the bot's eyes are the big picture and the map is the small one, by default. A click on the small one swaps them, and the app remembers my choice. If a PC can't draw the eyes view, the map is big."
- **D7-2. What the map may show:** "The map shows only what's open to the sky or to the bot, never ores or caves inside rock, because servers send fake blocks there."
- **Everything else** was left to the design track: "For D7's other questions, take your own recommendation and list them, so I can object."
- **D7-3. The list, with two changes:** "The view pauses only when its window can't be seen, for example minimised. On a second monitor it keeps running while I do something else." And: "\"Are you still watching?\" comes after 60 minutes, not 10."

### The room, as decided
- **Two pictures, always.** What the bot sees is the large one at first, about two thirds of the room. The map is the small one beside it.
- **The large picture is moved by hand:** the eyes look around from the bot's head, the map is moved and zoomed. The small one is a single button; a press makes it the large one. The choice is kept on the PC, for every bot.
- **A PC that can't draw in 3D** has the map in the whole room, with one line that says why. A PC that draws slowly keeps the eyes large and shows less of them.
- **The map** draws, in each place, the highest block under open sky, and the space the bot stands in where it's under a roof or underground. Nothing else the server sent. The bot is an arrow, everybody else a dot with a name, the job's spot a frame.
- **Nothing of the game's own screen lies over a picture** (this closes D4-2).
- **Under the pictures, in words:** who's near, and how the view is drawn.

### Built and checked
Built into the prototype on 2027-01-01 by the design track itself (T-10). A, B and the screen of its own are out of the prototype's bar.

- **At 800×600** the bot's eyes are about 485 px wide and the map 210. The small map has the bot, its spot and a dot for everybody, without names; the names stand on the large map and in the words under the pictures.
- **The picture that becomes small goes back to the bot first,** since it can't be moved there.
- **A PC that can't draw in 3D** has the map as wide as the room, with "This PC can't draw what BerryBot sees, so the map has the whole room." under it.
- **The box behind "?"** is one for both pictures. It has the map's signs and the sentence "The map shows only what's open to the sky or to BerryBot. Nothing inside rock is drawn: servers send made-up blocks there."
- **What the prototype doesn't show:** its farm has no closed cave, so D7-2 is said and not seen. The choice is kept until "Start over", not over a restart.
- **Checked:** `pnpm typecheck`, `npx biome ci prototypes`, `pnpm mine` and `pnpm single` ("Nothing of Mojang's in it"), each exit 0. `node scripts/look-d7.mjs` in the user's own file at 800×600 in dark and in the friends' file at 1100×720 in light, "Nothing failed.": the two pictures, the swap and that it's kept over another room, the "?" box, the filled window, the task once, somebody else playing, a PC that can't draw in 3D, a slow PC, a Bedrock bot, and a person with Control. Three pictures looked at. After D7-3 the check ran once more in the user's own file. The long checks of the rounds before weren't run again; their steps for C no longer fit.

### What the design track settled itself
Each is the recommendation the user was given with the build on 2026-12-31, but the row for questions 9 and 25, which is the user's own (D7-3). The numbers are the questions below.

| Question | Settled |
|---|---|
| 2 | The picture alone: no hearts, hotbar or chat over it |
| 3, 14 | Playing is a state of the page; whoever's game ends by itself comes back to a notice there |
| 4 | Away from its spot the job waits, with "Play again" and "Use where it stands now". The bot doesn't walk back (D3-10) |
| 5, 26 | While somebody plays, nobody watches the bot's live view, its owner included |
| 6 | "Try again in a moment", no waiting line |
| 7 | "Play as this bot" on a bot that waits for a free place is offered and says why not |
| 8 | Without Minecraft: Java Edition on the PC the button stays and says what's missing |
| 9, 25 | **The user's:** the view pauses only while its window can't be seen, such as minimised, and goes on behind another window or on a second monitor. "Are you still watching?" comes after 60 minutes |
| 10 | Who's near stands in words under the pictures |
| 11 | A bot left away from its spot counts among those that need somebody; nothing reminds later |
| 12, 29 | "Use where it stands now" is one press with "Undo" for 2 minutes; Undo gives the old spot back, and the page says again that the bot is away from it |
| 13 | Control can stop a bot somebody plays as, and can't take it back |
| 15 | Others with Manage keep "Show where it stands" |
| 16 | The sentence about the game's chat notice stands there every time |
| 18 | Answered by D7-1: the map is large on such a PC |
| 19 | At 800×600 the room opens as it is; "Fill the window" is one press |
| 20 | Restart while somebody plays needs Manage |
| 21 | Below Manage the chat of a time somebody played is one line: "sam played from 14:02 to 14:20" |
| 22, 35 | Invisible players are left out, and no setting shows them |
| 23, 31 | A payout that falls due during a game waits for its end; it's then paid if the bot is in its world, and waits while it's in another |
| 24 | After somebody else played, one line says what changed in the balance and the items |
| 27, 28 | The notice keeps one height, also over the pictures at 800×600 |
| 30 | Players first among the names, twelve at most |
| 32 | Gone with D7-1: both pictures are always there |
| 33 | "Give it back" stands in the page's head |
| 34 | Whoever lost the right to play still reads how the bot is doing, if they still see it |
| 17, 36 | Not in the first version on a Bedrock bot (T-9) |
| 37 | "Choose an instance" stays: it's the launchers' own word |

## The questions, as they were asked
Written before the decision, and kept for the table above. D4-2 was asked again here.

1. **Which picture the room shows:** A, B, C, or a main one with another a press away.
2. **Hearts, hotbar and chat over the picture** (D4-2), or the picture alone.
3. **Playing:** a state of the page, or a screen of its own.
4. **After a hand-back away from its spot:** the job waits and the page offers both ways (proposed). The player reviewer expected the bot to walk home. D3-10 says "the bot doesn't walk back by itself", and no spike has shown a way: asking for it reopens that decision.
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
15. **While somebody plays,** do others with Manage keep "Show where it stands"? Below Manage the place stays hidden (D4-10, D3-10).
16. **The sentence about the game's chat notice** stands there every time. Should it go once it's been read a few times?
17. **On a Bedrock bot** the button says "with Minecraft: Java Edition" in small letters. Enough for somebody who only owns Bedrock, or should a press say it first?
18. **A PC that can't draw the view** keeps only C's map. If A or B is chosen, is the map still there for such a PC?
19. **At 800×600 the room's picture is about 235 px high.** Should the room open filled there?

From the reviews:

20. **Restart while somebody plays:** Manage only (proposed), or Control as D6-27's reading has it. The same for Stop followed by Start.
21. **What View and Control read of the chat while somebody plays:** everything, or only "sam played from 14:02 to 14:20" (proposed).
22. **Players the game would hide** (invisible, sneaking, behind a wall): shown by name in the view, or left out (proposed for invisible ones).
23. **A payout that falls due during a game:** it waits until the bot is back in its world (proposed), or is paid as soon as the game ends.
24. **After somebody else played as your bot:** do you want to see what changed in its balance and items?
25. **A view nobody touches:** after how long does it ask "Are you still watching?"
26. **As the bot's owner, watching while somebody else plays** (question 5, asked by the player reviewer from the other side).

From the mending round:

27. **While somebody waits for their game and plays, the notice takes the picture's place at 800×600.** Is that right, since the picture is off then, or should the notice say less?
28. **After an end that somebody else caused, the notice keeps its height,** so one sentence stands in a mostly empty box. Better than a page that jumps (D2-8)?
29. **"Undo" gives the job its old spot back, but the bot stands where it stands,** so it's away from its spot again. Is that what "Undo" should do?
30. **Which names a picture shows when there are too many:** players first (built), or strictly the nearest twelve.
31. **A payout waits only while the bot is in another world** (built). Should it also wait while the bot is in the right world but away from its spot?
32. **"Its eyes" makes a new picture each time,** with a moment of "Getting BerryBot's view…".
33. **"Give it back" stands beside the words in A and in the page's head in B and C.** The same place in all of them?
34. **Somebody whose right to play was just taken away still reads how the bot is doing,** as everybody with View does.
35. **"Hidden players: Shown"** together with the words under the picture tells of somebody the game itself hides (question 22). Should the app be able to show them at all?
36. **On a Bedrock bot the tag over somebody says "Player"** in the look that names from the server have, though no server sent that word. Later than the first version (T-9).
37. **D6's card "Your Minecraft is 1.21.4" says "Choose an instance",** a word the player reviewer didn't know.

**Settled since the list was written:** question 17 for the first version (T-9: a Bedrock bot offers no playing and no view), and question 10 is built in every option, so it's only asked if the user wants the words gone.

## What the build track would have to deliver
The list as it stood before the decision. What the decided room and playing need is in [needs.md](needs.md), "D7: the live view, and playing as a bot"; where the two differ, that file counts. The build track's [ADR-0076](../adr/0076-the-live-views-form.md) has since given the stream its form, with the bot's own entity in it.

- **The view's socket** with its right (Manage on the bot, judged again while it's open), a place among a person's connections, and its ends as reasons the app can tell apart: not online, somebody plays, the machine's limit (with how many watch), the person's limit, the agent too old, a change of worlds.
- **"Behind"** as a state the stream itself tells, and "missing" told apart from air (S3's own list).
- **For option B and C:** the bot's own place and look in the stream (S3 left them out), and the job's spot, both under Manage as today.
- **For option C's map:** nothing more than the same blocks, read from above.
- **Whether this PC can draw it,** found out once, and the smaller radius.
- **Who plays, since when,** for everyone who sees the bot; "Give it back" and "Take it back" as actions; the game's end as an event with its reason (left, taken back, stopped, the connection stalled, the bot was kicked).
- **The hand-back's result:** where the bot is against its job's spot, and whether the job goes on, as one answer when the game ends.
- **The game's version** against the bots', before the game is started.

**What the mending round pretends as well.** Each needs the build track, or its sentence has to go:

- **Where the job's spot is against the bot at the moment of the hand-back,** with the height.
- **That the job is in the middle of a sale,** and when that's over: a safe point in the job and an upper limit, or a stuck sale holds the person's game for ever. The prototype's 3 seconds for a sale and 20 for a payout are made up.
- **Which kick it was.** A second login is known for certain only on some servers; a ban, a full server and "you're not on the list" all look like a refusal with a text.
- **"It comes back to life by itself":** the agent has to press Respawn once the person has left the death screen.
- **"BerryBot's machine gives it back by itself"** while the fleet's server is away: the agent needs that rule of its own, and has to keep the result until the server is back.
- **"The view was stopped to leave room for others":** the server counts each machine's views and can end one from outside.
- **"Open on another PC", "Use it here instead":** one view for each person, known to the server.
- **Undo of "Use where it stands now":** the old spot is kept for a while.
- **"sam played from 14:02 to 14:20"** below Manage: each chat line has to know that it was said during a game.
- **"A payout is waiting":** the job holds one back, by the bot's world.
- **Asking before the app closes:** the window's close has to be stopped. Task Manager or a crash asks nothing.

## How this will be tested
**Acceptance criteria**
1. The room "Live view" has two pictures at once: what the bot sees, and a map from straight above. On a PC that has never chosen, the bot's eyes are the large one.
2. A press on the small picture makes it the large one. The choice is the same in another room, on another bot and after the app was closed.
3. On a PC that can't draw in 3D the map has the room and one line says why. Nothing is asked of the PC that it can't draw, and its kept choice is untouched.
4. The map never shows a block that neither the open sky nor the bot's own space reaches. In a test world with a closed cave of ores under the bot's field, the map shows the field and nothing of the cave.
5. Who's near stands in words under the pictures, with name, distance and side. With nobody near it reads "… sees nobody within 32 blocks." A player hidden by invisibility is in neither picture and not in the words.
6. Below Manage there's no picture, no map, no word about who's near and nothing about where the bot stands. The room says who can give the right.
7. Nothing is drawn, and nothing is asked of the bot's machine, before the room is opened or after it's left.
8. Every state without a picture says why and what helps: the bot isn't online, it's changing worlds, somebody plays as it, its machine can't send another view, the view is open on another PC, its machine is too old.
9. Nothing of the game's own screen lies over a picture.
10. While somebody plays as a bot, its page, card and row say who and since when, to everyone who sees it. Both pictures are off for everybody. No quick action, move of an item or chat from the app goes through, and each says why.
11. "Give it back" stands where "Play as this bot" was. A button that changed takes no press for 0.7 seconds.
12. Each way a game ends has its own sentence, which says what the bot does next. A bot left away from its spot never goes on by itself.
13. "Use where it stands now" is never offered after a death or in another world, and can be undone for 2 minutes.
14. With Control, Stop works and says whose game it ends. "Take it back" and Restart need Manage while somebody plays.
15. A payout that falls due during a game is never sent during it, and never while the bot is in another world.
16. Below Manage the chat of a time somebody played is one line with who played, from when to when.
17. On a Bedrock bot the room and the button's place each say in one sentence that this isn't in this version. Nothing is offered, and no picture is asked for.
18. Nothing that arrives moves what's under the pointer. The notice about a game keeps its height from "on its way" to its end.
19. The view goes on while its window can be seen, also when the person works in another window or the app stands on a second monitor. It pauses after a minute only while the window is minimised or hidden, and comes back by itself.
20. "Are you still watching?" comes after 60 minutes without a touch, and the view ends 30 seconds later.

**The task a friend must manage without help:** "BerryBot stands in its farm. Is anybody near it? Then play as it for a moment, leave it somewhere else, and give it back. Does it go on selling?"
