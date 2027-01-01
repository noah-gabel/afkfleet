# 0080. The live view's reader: an opening waits for the server's whole word

- **Status:** Accepted
- **Date:** 2027-01-01
- **Related:** Plan.md P18.9, P18.19; [ADR-0076](0076-the-live-views-form.md) (the form, and F10, what may be told at all); [ADR-0049](0049-the-paper-harness.md) (the test server)

## Context
fleet-mc reads azalea's world for the form. F10 holds only while every open cell is truly open: a server with anti-xray writes fakes into rock, and says what's true there only when a block beside it goes. It says so in the same tick, but behind the block's own change, and the bot's client may have taken the block away before the server did.

## Decision
- **R1. A block that goes and may have hidden another is told as it was until the server's whole word is in.** Paper sends the true neighbours in the tick of the change and flushes the tick at once, but a packet ends nowhere a client could see. So the word counts as whole once the server was heard again at least 3 of the bot's ticks later, and 2 more have passed. Silence proves nothing. That's about 0.3 s on a server that talks, at most 1.2 s on one that only tells the time. Every other change is told at once.
- **R2. The bot's own mining guess is never told.** Where azalea has guessed, the reader takes the server's last word, which azalea keeps to go back to. So a block the server refuses to give was never gone.
- **R3. What nobody could read counts as said, whether or not anybody watches.** Nothing but its name is known of such a packet. Behind one with blocks, what opened around then stays as it was until it closes or its chunk goes. While nobody watches, nobody notes what opens: then **every chunk the bot has is missing from the view until the server sends it again.** So are the chunks around a block in doubt once its watch ends. Behind one about entities' looks, everyone the bot knows is left out until their looks are told again or they come anew. Behind one without a name nothing is told at all until another world, since it may have moved the bot (the live facts' rule).
- **R4. Invisible players are left out, of the words and the counts too, and no setting shows them** (the user's decision, D7). **Two additions are the first mate's:** invisible mobs are left out as well, and so is an invisible player with armour or an item in hand, whom the game does show by those pieces: the form carries neither yet, and a box with a name would say more than the game. To be looked at again when armour travels (P18.19). Whoever comes near waits as an opening does, since their looks come behind them.
- **R5. The two lists of states are in doubt no,** and held against Paper's own table: `crates/fleet-mc/src/view/paper.txt` names its version and the number of states. A new Minecraft version makes the lists' tests red until the table is written anew (`just test-slow` writes it to `target/paper.txt`).
- **R6. A bot nobody watches costs nothing.** All of it is one component that the first look brings and 15 s without a look take away. Without it the reader's systems skip the frame's packets; only a packet of R3 leaves a mark on the bot, or on the entities it knows. **A watch's number stands for one run of messages:** its first picture's number comes from it. So whoever watches takes another number after 10 s without a look and behind a look that failed, and may at any moment, halfway through a picture too. What the world still owes an opening holds for the next number as well.
- **R7. fleet-mc names `parking_lot` 0.13,** azalea's own version and nothing else of it: the trait through which azalea says what it would go back to (R2) has one of its locks in a signature.

## Consequences
- **Held on a Paper server,** without anti-xray, in mode 1, and in mode 2 with holes among the fakes (`slow_view_…`): no block that was shown at any moment near the bot, and none of the whole picture at each step's end, differs from the server's own word. With F10 switched off the same view shows the fakes, which is the control. A relay between the bot and the server brings about what a good line hides: a tick's packets that come one at a time, and an answer held back while a watch begins anew. Without R1, or without R2, fakes show there.
- **What it costs there,** two chunks to every side, optimized but with debug assertions, one run a mode on the development PC:

  | | Deflated | The bot's thread |
  |---|---|---|
  | First picture, on the surface; whole after 0.5 to 1.4 s | 57 to 71 KB | 18 to 26 ms, the worst message 4.4 ms |
  | A room in the rock | 15 KB | 11 to 13 ms |
  | A second standing still / walking | | 0.7 / 0.9 ms |
  | A second beside a farm with 150 changes a tick | 6 KB | 1.6 ms |

  **What a server can make of it,** in a release build: a world of nothing but chests 1.1 ms a second, at the greatest height too (looking at each took 220 ms, and 2 s there); a chest in each of 600 sections 1.9 ms; 40,000 entities 4.4 ms, beside 100 ms for azalea's own ticks. So the reader looks for both from the bot outwards, as far as the work of one look goes, and pays from the same second's work as for blocks. What's farther off than about 190 sections with chests, or behind 4,000 entities, is neither told nor counted. Following the changes themselves can't wait: 16,384 a tick cost 1.4 ms, half of what azalea needs for the same packets.

  The sizes don't depend on the mode. A generated surface has many more states than ADR-0076's made-up hills, so its picture is larger.
- **Not covered:** a server tick whose packets reach the bot more than 3 of its ticks apart. A server with `update-radius: 0` never says what's true behind a mined block, so its own players see the fakes there, and so does the view.
- **A closed door or trapdoor doesn't hide the room behind it,** since it doesn't fill its block. Paper doesn't fake anything there either.
- **At a bound the view knows less, never something wrong:** past 16 × 1,024 openings at once a section is missing until its word is in, and past 4,096 newcomers everybody waits. A section that goes missing so takes over the doubt about any of its blocks (R3).

## Alternatives considered
- **The server's answer to a click** (`BlockChangedAck`) as the end of its word: it comes behind the true blocks, but only for what the bot itself mines.
- **Asking the server with a ping:** exact, and a packet no vanilla client sends unasked.
- **Waiting with everything:** then the whole view would be late, for the few changes that open something.
