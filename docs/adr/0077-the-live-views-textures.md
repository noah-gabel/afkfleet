# 0077. The live view's textures are read from the person's own Minecraft jar, on their PC

- **Status:** Accepted. The desktop app uses the crate since [ADR-0079](0079-the-textures-on-the-persons-pc.md)
- **Date:** 2026-12-31
- **Related:** P18.9 (group 4d) in [the archived plan](../archive/Plan-2026-12-31.md), whose rules on the textures' source are the maintainer's; [spike S3](../spikes/S3.md), section C (what a jar holds, measured); [the threat model](../threat-model.md), "Desktop app"

## Context
The live view draws the blocks around a bot. How a block looks is in Minecraft's client jar, which nobody but Mojang may pass on. So the pictures come from the jar the person already has, or from Mojang's own download, and nothing of them may be in this repository, a release, CI, a test or a screenshot.

A jar is also a file from outside: a zip with JSON and PNG files, three formats made for exhausting a careless reader. The desktop app would read it in the process that holds the person's session.

## Decision
**A crate of its own, `fleet-textures`, reads the jar, and it opens nothing:** no file, no folder, no connection. The app hands it a reader and stores what it returns.

- **T1. The jar is known before it's read.** Its size and SHA-256 are constants (`MINECRAFT`), for one Minecraft version. A file is read as a stream, no further than one byte past that size, and only a match gives a `ClientJar`, the one type that can be unpacked. The SHA-256 was computed from the jar whose size and SHA-1 Mojang's version metadata names. There's no setting and no way in the app for another jar; tests and the fuzz target make theirs up behind the feature `fuzzing`.
- **T2. Everything has a bound all the same,** in one type, `Limits`: the files a zip lists, how many are kept and how large, a picture's width and height, a model's parents and boxes, a block's variants and conditions, a state's parts. Whatever grows with a file is bounded over the whole pack too, since a bound for each file is reached by thousands at once: what's inflated, the memory that everything parsed takes up until the pack is done, the models turned, the faces, the pictures and the states. Each is well above what this jar needs, and a test breaks each by one. All reached at once, a pack takes about 170 MB; the sum stands in `limits.rs`, and whoever raises a bound works it out again. The check makes them a second line for a jar; for a stored file (T5) they are the first.
- **T3. A state that can't be drawn stands alone.** It becomes its outline and says why (no shape in the jar, unknown, unreadable, over a bound); the others keep their faces. Without a jar every state is an outline, in a colour from a table of our own by the words in its name.
- **T4. The page gets bytes, not JSON:** states, faces and pictures in a layout with a version, whose text stands in `src/pack.rs`. Corners are whole numbers of 1/1024 block, so a pack is the same on every PC, and two golden files hold it for both sides. They're made from blocks we made up.
- **T5. What the app stores** is the 5,588 files the view needs, still compressed (1.2 MB of the jar's 43), under a mark, the form's number, the jar's hash and a hash of the whole. Another version's file and a damaged one are told apart, and neither is used. The hash finds damage, not malice: whoever can write the app's folder can compute it, and meets the bounds. A file forged to reach nearly all of them took 126 MB, and the slowest ones a second or so.
- **T6. Nothing leaves the PC.** The crate has no networking dependency and logs nothing, and no error or debug output holds a file's content. Its callers may hand a pack to the app's own window and nowhere else.

**Dependencies:** `flate2` (inflating, in Rust alone) and `png` (decoding), both in the lockfile before. The zip container is read by a small, strict reader of our own (`src/zip.rs`). A jar needs the end record, the directory and two methods; a zip crate brings encryption, writing, ZIP64 and a wide choice of methods, and we'd still have to bound it from outside. Ours refuses what it doesn't know.

**What the models leave to the game's code** (which blocks are tinted, which hide their own kind, where fluids stand) is written from what one sees in the game, simplified: one green for grass, one for leaves, animations stand still, the first of several random models. No code of Mojang's was copied or translated.

## Consequences
- Checking the jar takes about 40 ms and unpacking 3 ms (release build, this PC); a place with 300 kinds of states takes about 12 ms and 0.4 MB. All 37,840 states at once take 0.1 s, 1,267 pictures and 41 MB; checking the jar before took 73 MB, most of it the jar itself. 36,453 states are drawn from the jar, 84 are nothing or a fluid, and 1,303 are outlines: chests, banners, shulker boxes, heads and the like, which the game draws with code.
- **A Minecraft bump moves `MINECRAFT`** together with azalea ([Releasing](../releasing.md)). An app that isn't updated shows plain colours to someone who has only the new jar.
- No test in CI reads a real jar. `examples/measure.rs` does, by hand, at a bump.
- Pictures of 32 pixels (signs, shelves) are thinned to 16, so that all fit into one texture array.

## Alternatives considered
- **Shipping pictures of our own** for 1,300 blocks: nothing to check, but months of drawing and it wouldn't look like the game.
- **Accepting any jar, with the bounds alone:** newer and modded jars would work, and every parser here would face files a stranger wrote.
- **Reading the jar in the page:** no crate, but the parsers would run in the webview on a whole jar, and the check with them.
- **Storing finished packs:** faster by milliseconds, but one for every list of states, and all of them stale at each change of the layout.
