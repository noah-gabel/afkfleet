# 0068. A server's sidebar on the agent: the board, when it's whole, and how a value is read

- **Status:** Accepted. The user approved the task and its order (Plan.md, P18.11; their message of 2026-12-29: the first part of balance and stars comes after v0.5.1); what that left open is decided here under ADR-0025
- **Date:** 2026-12-30
- **Related:** Plan.md P18.11, P18.13, P18.26; [spike S5](../spikes/S5.md) (the answer this is built on); [ADR-0062](0062-a-packet-azalea-cant-read.md) (a packet azalea can't read leaves only its name), [ADR-0064](0064-azaleas-pin-at-the-shadow-colours-fix-and-ring.md) (dark shadows are read since the pin's update), [ADR-0063](0063-a-bots-live-facts.md) (the live facts this will join), [ADR-0060](0060-the-build-track-and-the-design-track.md); `docs/design/needs.md` ("A value read from the sidebar", "The preset's values")

## Context
A server shows a player their balance and other values in the sidebar, the scoreboard at the right of the screen. S5 answered that a bot can read them there, and the user set three rules:

- "HUD values: match lines by their label, never by position or icon. The balance there is rounded, so payouts keep using /balance."
- "the HUD reader must only send the values a preset asks for (Geld and Stars), and only when they change."
- "Accept decimal comma, thousands dot and suffixes. If a value can't be read for certain, show the server's own text, never a guessed number."

A sidebar isn't one packet. It's an objective in a slot, an entry a line, and often a team round each entry whose prefix carries the whole text. A server changes one of these at a time, several times a second. And a packet azalea can't read leaves only its name (ADR-0062): the bot knows that something of the scoreboard changed, never what.

**This is the first part, on the agent's side only.** A bot keeps what its server's sidebar shows and answers one value by its label. Nothing goes over the wire, and nothing in the shipped code asks yet: which values are asked for comes with the presets (P18.13), and sending one only when it changed is the next part. `docs/ui-contract.md` is unchanged.

## Decisions

### H1. The board's rules are fleet-core's; fleet-mc only tells it the packets
`fleet_core::hud` is pure: `Board` is told by `BoardUpdate`s (objectives, scores, resets, slots, teams) and by `Board::unread(BoardPacket)` for a packet nobody could read, and `Board::sidebar(me)` gives what the player `me` sees. fleet-mc's `HudPlugin` tells it each packet in the order it arrived, the unread ones in their places, and publishes once a frame. What a line looks like, and when it's known, is never fleet-mc's to say.

### H2. One look, a copy of one moment, and a required method
`SessionHandle::sidebar()` answers a `Sidebar`: the lines, and `read(&Label, ValueKind)` for any label. So several values are of one moment, one job on the host thread is enough, and no label reaches fleet-mc.

- **It's a required method** (decided after the review). As a provided one it answered "not known" for every type that wraps a session and forgets to hand it on, without an error. Now such a type doesn't compile.
- **A look can fall between two packets that belong together** (a team's new prefix and its entry's new score). So whoever sends a value on, stores it or acts on it waits until it stood for two looks some time apart. That makes half a line unlikely and never impossible: a lost network segment comes again after 200 ms or more, and a plugin may send the two halves in different ticks. How long is the caller's to choose, and for a value that's only shown a second is better than a tick. That belongs to the next part, and the port's doc says it.
- A bot that isn't in the world knows no sidebar, and that is an answer, not an error.

### H3. A value is found by its label, at the start of exactly one line
Never by the line's place or an icon (the user's rule).

- **The label is what stands on the line, a colon included.** The value is exactly what follows. For `Money: 5M` a preset names `Money:`; with `Money` it gets the server's text `: 5M`, never a number.
- A label ends at a word's end: `Money` isn't `Moneybags`, `Top 1` isn't `Top 10`.
- An icon in a server's own font in front of the label is skipped. An icon that's an ordinary character (`★`) belongs to the label: `★ Stars`.
- Two lines that begin with the label are "not known", also where one of them isn't current.

### H4. Four answers, and a number only where it has one reading
`ValueRead` is `Read` (the value and the server's own text of it), `OwnText` (the line is there, its value can't be read for certain), `Missing` (no such line, or no sidebar) or `NotKnown` (nobody can say).

- **Amounts go through `script::amount::parse_amount`:** there is no second parser. Without a known decimal mark both are tried, and only an amount with one reading is read: `270,30M` is, `1.234` is the server's text. `ValueKind::Amount { mark }` lets a preset say which.
- **A dash right behind the label is a minus sign only where the label ends in `:` or `=`** (both reviews' findings, `Label::is_parted_by_a_dash`): `Money-270,30M`, `Lobby 1-5` and `Guthaben €-270,30M` answer with the server's own text, `Money -5` and `Money:-5` are −5. Anywhere else on a line the coordinates rule asks `is_a_sign_behind`, which a test holds equal to the script engine's `find_amount` over every printable ASCII character. `find_amount` itself isn't shared: it leaves out letters beyond ASCII on purpose, and sharing it would change what stored scripts read.
- An icon behind the label, a cut text or a value over 64 characters is the server's text: `1<icon>5` isn't 15.
- **A score alone is never a value,** since many servers number their lines with it. A fixed number text is one; behind another value the two are one text and no number.
- A formatting code counts inside one piece of text alone, as a client reads it. Otherwise `1§` and `50M` would read as 10 million.

### H5. What a player can't read as it's written is no value
A number is given only from text a player reads as it's written. These are `Piece::Masked`, an icon where they stand, never text:

- **a font of the server's own** (any but none, `default` and `uniform`);
- **obfuscated text** (the review's finding: a player sees noise, and the bot read the digits under it);
- **struck-through text** (my decision: a crossed-out amount is an old price, not the balance);
- **characters drawn as a gap:** the Hangul fillers, a tab, a line break, every other control character, a soft hyphen and the like;
- **a character that turns the text round** (the twelve bidirectional controls; the second review's finding): a player may read the digits behind it in another order;
- **every character of a masked text,** the ones without a width too: in a font of the server's own the pack decides what they look like.

A style reaches a text by itself, from its parent, as a translation's argument or as a raw code (`§k`, `§m`, in either case of the letter) in a text azalea doesn't split; each way is masked, and `false` or `§r` takes it back. A key's name, an unresolved score, selector or NBT value, a sprite, a head and a decimal number among a translation's arguments are icons too.

### H6. A lost packet makes unsure what it may have changed, until each part was told again
The board notes when it was told each thing. A line is known once everything it's made of was told after the last lost packet that may have changed it:

| Lost | What it may have changed | Told again by |
|---|---|---|
| a team's | what every team draws, and which team every owner is in | the team added or changed, **and** the owner joining, or leaving into none |
| a score's, a reset | every entry | the entry's score |
| an objective's | every entry, every format, what every slot shows | the entry's score, the objective added or changed (for a line without a format of its own), the slot |
| a slot's | what every slot shows | the slot |
| a login, a configuration's start | nothing: its name alone says that another server's board begins | (the board begins anew) |
| one without a name | anything | everything, the bot's own team or every team's slot included |

- A label is `Missing` only while every line is known and the objective was added after the last lost packet that may have added an entry to it.
- **A member the board had no room for** makes only the owners without a record unknown (`lacks_members`), not every line. That doubt stays until the board begins anew, also once every team is gone: it errs on the safe side, and few servers have more than 4,096 members. A kept owner whose team is removed meanwhile becomes unknown too.
- The last value is never kept over a lost packet: it would show an old value as current.

### H7. The board begins anew at a configuration's start and at every login, never at a respawn
A line of the last server is never read as the next one's. A world change keeps every line, as the game does.

### H8. A line that reads as coordinates is never given out, not as text either
It tells where a base is, and a line given out can't be taken back. Such a line is `SidebarLine::Coordinates` without its text, a read of it is `NotKnown`, and `Debug` of a `Sidebar` or a `Board` doesn't print it.

**The rule is wide on purpose** (`hud/coordinates.rs`, whose header is the full list). A line reads as coordinates with an axis and its number (`X: 100`, `y 64`), two directions with a number each, a word for coordinates and a number, a word for a place and two, or numbers in a row with nothing but spaces and marks between them. Two numbers are let through only where one mark says what else they are: a count of a whole or a range where the first isn't above the second (`12/40`, `1-5`), a product, a clock's time, a full date, a version. With one comma or dot between them, digits are one number while some server would write an amount so: `270,30` and `1,234` are, `1234,5678` and `1234,567` aren't (the second review's finding: `Base 1234,5678` was read as the amount 1234.5678). A first number glued to a word counts in the row (`Base100/64/200`).

- **What that costs:** an amount with spaces between its groups can't be read from 1,000 up (`1 234 567`); nor can one printed ungrouped with three decimals from 1,000 up (`1234.567`), or with four decimals or more behind three digits; a label that ends in a number (`Top 1 500`); kills and deaths where the first is higher (`12/5`); a value and its change; three measurements in a row; a duration of weeks and seconds alone (`2w 10s`, written as west and south are).
- **What it can't tell:** a place written as something servers show far more often is let through: `100,200` (as `270,30` is written), `1234/5678`, `1234-5678`, `100x200`, `10:20:30`, `10.64.20`, `100,120,200`, `X100`, one direction alone, a height with both directions as units (`64Y 100W 200S`), and axes in letters the rule's folding doesn't know.

### H9. Every bound is a constant, and what goes beyond is dropped and counted
A server chooses how much it tells.

| What | Bound | Why |
|---|---|---|
| Objectives | 64 | a server shows 19 at most, one a slot |
| Entries of one objective | 512 | 15 are drawn; the rest is room for servers that keep offline players in it |
| Entries in all | 2,048 | bounds the memory over all objectives |
| Teams | 1,024 | tab-list plugins make one a player |
| Members over all teams | 4,096 | the same |
| A name (objective, team, owner) | 256 bytes | it's an identity: a longer one is dropped, never cut |
| One text | 256 characters | a line on a screen is under 100; a longer one says that it's cut |
| A line given out | 128 characters | |
| A value | 64 characters | |
| A label | 32 characters | |
| Work on one text (fleet-mc) | 16,384 | nested translations grow as a power |

What goes beyond is never kept in place of something else: it's dropped and counted (`Board::dropped`), and the lines it may belong to aren't known. fleet-mc says it once a board, at `debug`, without a word of the server's. **Work that looks at everything the board keeps is done once for a packet, never for each name in it:** one team packet may name more than a million members.

### H10. The packet fuzz target reads the sidebar
`minecraft_packet` hands the five scoreboard packets to the board, which already knows the objective, the owner and the team a packet names, so that a packet changes something.

## For a preset's author
- The colon belongs to the label: for `Money: 5M` a preset names `Money:`.
- An icon that isn't a private-use character belongs to the label too when it stands in front of it: `★ Stars`, not `Stars`.
- An amount with spaces between its groups (`1 234 567`) can't be read from 1,000 up, since it's written as coordinates are.

These go into the preset's guide with P18.13.

## Consequences
- **One lost team packet can blind a sidebar built from teams until the next join.** A server that only ever changes a team never says its members again, and only the packet's name survives. The first preset's server isn't hit as far as S5 saw: its losses were the dark shadow, which azalea reads since the pin's update. A test and the slow scenario hold that.
- **A capital formatting code hides nothing from the bot.** The game takes `§K` as it takes `§k`; azalea's reader knows only small letters, drops the code and leaves plain digits, and fleet-mc can't tell any more. `Money §K12` reads as 12 where a player sees noise. Only an owner's name, a bare argument and a template still carry the code, and there both cases are masked. No server is known to write capitals; the mend belongs in azalea.
- A `§` followed by `#rrggbb` is a colour to azalea, where the game shows the six characters: a value written so would lose them.
- Which team is the bot's goes by the name in its profile. A server that puts nicknames into its teams shows the bot everybody's sidebar.
- Behind a lost score packet a value may be read from a line the game no longer draws (the last of fifteen, pushed out by a new line the bot didn't hear of). The value is still the server's own and current, so nothing is hidden for it.
- Values drawn as glyphs stay unread, as S5 says: boxes in the server's text.
- Not seen on any server, and so only covered by the tables: an amount below a million or in the billions, a count above 999.

## Rejected
- **Reading by the line's place or its icon:** the user's rule.
- **Guessing a decimal mark.**
- **Keeping the last value over a lost packet:** an old value would look current.
- **Reusing the chat's renderer (`events/render.rs`):** it drops fonts and icons without a trace, so `1<icon>5` would read as 15.
- **A provided `sidebar()` that answers "not known":** a wrapper that forgets it is a silent fault.
- **Hiding the last line after a lost score packet:** it would make a current value unknown after every such loss.
- **One rule for signs shared with `find_amount`:** it would change what stored scripts read.

## Not built here
The agent's side that asks for a preset's labels, waits for two looks and sends a value only when it changed (after P18.13); the action bar, boss bars and the tab list; countdowns and durations as kinds of value.

## What was run
On vanilla 26.4.1, the slow scenario `slow_sidebar_on_vanilla` reads a line built in every way S5 names: the owner's name, a display name in two colours, a fixed number, a team's prefix and suffix, an icon in front of the label, a translation with its fallback, a formatting code, the objective's own format, and the first preset's server's form (everything in the prefix, a blank number, a dark shadow). It holds a hidden and a crossed-out amount back, sees a changed value about 29 ms after its command, keeps every line over a world change, holds a line with coordinates back, and after an icon azalea can't read knows exactly the lines the server said again.

The board's property test compares what's known behind a loss with a board that heard everything, and asks that one case in forty reads a value behind a loss and one in forty finds one missing. Mutations by hand in three rounds, 92 in all, most of them on the coordinates rule and the board, each fail a test. The fuzz target ran ten minutes on all packets and ten on the five scoreboard packets alone, and found nothing.
