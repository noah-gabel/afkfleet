# 0076. The live view's form: pictures of messages, late where they must be and never wrong

- **Status:** Accepted
- **Date:** 2026-12-31
- **Related:** Plan.md P18.9, P18.15 to P18.19; [spike S3](../spikes/S3.md) (its measurements, and the six points its own form lacked); [ADR-0063](0063-a-bots-live-facts.md) (who may see where a bot stands)

## Context
The app draws the blocks and entities around a bot. Only the agent has them, a Minecraft server decides how much changes and how often, and between agent and app any message can be late or lost. S3 showed that the data is small and that the spike's form breaks: a dropped message turns blocks into air for good. The form is hard to change once a release carries it.

## Decision
**The form is `fleet_core::live_view`, pure:** an encoder, a decoder, a reference viewer, the caps and a byte budget. Its bytes are in `message.rs`'s table and held by the files in `live_view/golden/`, which the app's decoder will be tested with too. Deflating is the agent's, inflating the client's.

- **F1. A picture is a `Begin` and the messages behind it,** each with the picture's number and its place. A viewer takes a message only if it's the next one of its picture. One that joined late, missed a message or couldn't read one ignores everything until the next `Begin`, and knows that it's behind.
- **F2. The server doesn't read the form and keeps no picture.** It stays a carrier: no parser of an agent's largest input in it, and no memory for each watched bot. The price is that a new picture is one for everyone. Whoever needs one asks. It begins once the last one has been told whole, at the latest 30 s after that one began, and never sooner than 5 s after it; until then the last one goes on. So whoever keeps up sees every picture whole that can be within 30 s, however often somebody else falls behind. Two things make that hold: the first picture's number is random, so a restarted agent's picture is never taken for the old one's continuation; and the bot's place is told at least every 5 s, so a viewer that lost the last message before a silence finds out.
- **F3. A message carries values, never steps,** read from the world when it's made. The reader only marks what changes, and says when all of it is written in the world (`settle`); until then nothing is told. So azalea's own guesses while the bot mines are marks like any other, and no block is told as it was before a change.
- **F4. The encoder hears what became of each message** (`sent`, `lost`), eight on their way at most. A lost one takes those behind it along, and what they told, names and all, is told again, from the lost one's place on. A message's place is used again then, so each draft has a ticket that never is: a word may come late, twice or after the word about a later draft, and one about a void draft changes nothing.
- **F5. Missing is a mark of its own, apart from air:** for a chunk that isn't there, and for a block nobody can name. Kinds of messages say that a chunk left, that the middle moved, that the bot came into another world, and that it was put somewhere.
- **F6. States and kinds travel by name,** once a picture, a state with its outline as up to 16 boxes. The app needs no table of Minecraft's numbers, and can draw a block without a texture.
- **F7. Bounds, each a constant with its reason in `caps.rs`:** 25 chunks of 24 sections, 512 entities (the bot's own always among them, and whoever stands over the world's highest block or falls under its lowest), 2,048 block entities, 48 × 1,024 names, 255 KiB a message before it's deflated and so 256 KiB behind it, and 64 KiB a second after a burst of 512 KiB. The largest chunk there can be takes 197 KB, so no message is ever too large to send. A section with 1,024 changed blocks waits whole. At a bound the rest waits, in turns, or is counted as left out; so are entities at a height that isn't shown, in a world of more than 24 sections.
- **F8. Room for later without a new version:** an entity and a block entity have an open place (entries of a tag, a length and bytes), and kinds of messages from 128 on may be skipped. Both are skipped by an app that doesn't know them. Whatever an older app would draw wrong raises the version byte at a picture's start, and that app says that it's too old.
- **F9. A reader refuses what breaks a bound or the form, never a text for its characters.** Which characters are cleaned from a name can change with a release, and a server picks the name: refused, one mob would keep an app of another release from every picture. So each reader, the app's too, cleans an entity's name itself, as security rule 7 wants, and takes what's left; a state's or a kind's name with characters it doesn't know is one without a name, and such a dimension is `minecraft:unknown`. The `odd-…` golden files hold this.

**What P18.15 to P18.19 add:** shapes of chests, signs and banners need only the kinds and states that travel today. A sign's text and a banner's patterns go into the block entity's open place; a skin, armour, the held item and a pose into the entity's, whose head already turns apart from its body. The bot's own number says which of the entities it is. An animation is a kind from 128 on, or an entry.

## Consequences
- **A viewer that joins costs everyone a new picture:** 0.3 to 113 KB in S3's six places. The app may keep showing the old one until the new one says that it's whole.
- **A viewer that falls behind all the time makes everyone's picture begin anew,** as soon as each is whole, and after 30 s where one isn't by then: in such a place the others lose what they had of it. It sees little itself. The way there is TCP, where a message is dropped only on purpose: whoever builds the hand-over decides when, and may let a viewer go that never keeps up.
- **A server that changes everything all the time gets a late view,** not a wrong one: the bound is the budget's.
- **No error and no `Debug` of an encoder, a viewer or a draft shows where a bot stands.** A decoded message's does, so none is ever logged. Who may receive the messages is the server's to decide, as for a bot's place (ADR-0063); the form says nothing of rights.
- **Nothing uses it yet.** The reader in fleet-mc, the wire, the server's hand-over, the app and a fuzz target for the decoder come after.

## Alternatives considered
- **The server keeps each watched bot's picture** and gives it to whoever joins: no new picture for the others, but a parser of hostile bytes and megabytes a bot in the server.
- **A picture for each viewer:** the agent would encode and send the same world several times over its one line.
- **Every message whole by itself** (a chunk with its names): a lost one harms no other chunk, but every message repeats its names, and entities and changes still need an order.
- **protobuf for the parts:** it reads whole lists before a bound of ours can look at them, and the app's page would need a library for it.
- **Minecraft's own numbers with a table in the app:** a table for each version, and the version is the agent's.
