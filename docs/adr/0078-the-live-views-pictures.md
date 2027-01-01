# 0078. The live view draws two pictures with three.js, and says what it doesn't know

- **Status:** Accepted. The component is built; no screen shows it before the reader, the wire and the bot's page
- **Date:** 2027-01-01
- **Related:** P18.9 (group 4c) in [the archived plan](../archive/Plan-2026-12-31.md); [ADR-0076](0076-the-live-views-form.md), the form it reads; [ADR-0077](0077-the-live-views-textures.md), its textures; [spike S3](../spikes/S3.md), which measured three.js in WebView2; [the threat model](../threat-model.md)

## Context
The app gets a bot's surroundings as messages in ADR-0076's form and has to draw them. What arrives comes from an agent and, through it, from a Minecraft server: nothing in it is trusted, and a server decides how much of it there is. The CSP stays as it is. The maintainer decided (2027-01-01) that the bot's eyes are the big picture by default and the map is the small one, that plain boxes with names are enough for mobs, signs and chests at first, and that nobody is shown what a player standing there couldn't see.

## Decision
**`packages/ui/src/features/live-view` takes bytes and a pack of textures and hands out typed states.** It knows no bot, no API and no route.

- **V1. three.js draws the eyes,** `three` 0.187.0, pinned exactly (MIT, no dependencies of its own). It's the release S3 measured in the app's own webview; 0.188.0 had nothing we need. It runs under the CSP without a change. Its types, `@types/three` 0.187.0, are for the build alone. Only `eyes/` imports it.
- **V2. Nothing of it is in the app's start.** The component is a lazy chunk (52 KB), its worker a file of its own (34 KB), and three.js a third chunk (546 KB, 134 KB gzipped) that's fetched only once a graphics context was made. A PC without one never loads it and has the map.
- **V3. A worker reads and builds, the page draws.** The worker holds the one picture, reads the messages and makes the faces and the map, nearest first. Where a worker can't start, the same code runs in the page in slices of 8 ms. A frame is drawn only when something changed, and nothing is drawn while nothing moves.
- **V4. Two pictures of one world.** The eyes look from the bot's head; dragging and the arrow keys turn the look and never the bot. The map is a 2D canvas: from above, north up, cut at the bot's height. One press or M swaps which is big.
- **V5. Late, never wrong, to the eye too.** What isn't known is hatched and what nobody can see is dotted, in both pictures and never as air or as a block. Behind, the old picture stays and a line says so; a new one takes its place once it's whole, or after 30 s with what there is. A jump isn't glided. With the bot's head inside a block the eyes show nothing of the world, and an entity in a place nobody can see isn't drawn or named.
- **V6. A reader of its own, with the form's rules.** It's total, counts before it takes anything, and a refused message changes nothing but that it's behind. It's tested with the golden files of `fleet-core` where they lie.
- **V7. Bounds on the PC.** At most 1,048,576 faces: a section that would be too much is drawn as plain cubes, then the farthest ones as not known, and the state counts them. 64 names at once, the nearest. Everything is freed on closing; a lost graphics context leaves the map, and the eyes come back with the card.
- **V8. A name is painted as text** onto a canvas, and the words for screen readers are text nodes: no HTML is ever made from a server's text.
- **V9. One place for each kind's shape,** `shapes.ts`, which P18.15 to P18.19 replace kind by kind.

## Consequences
- Measured on the development PC in headless Edge, with a made-up world of S3's largest size (25 chunks, 1,225 KB inflated, 56,000 faces): first blocks after 0.04 s, the whole picture after 0.17 to 0.23 s, and 0.67 s at most without a graphics card. A frame's script takes 0.3 ms (median) and 1.5 ms (99 %). Open, it takes about 13 MB of memory; after ten openings 0.9 MB more than after the first.
- The app's start grows by nothing in JavaScript and by 0.9 KB of styles.
- **A three.js bump** is tried with `apps/desktop/e2e/specs/live-view.spec.ts`, which reads the drawn pixels.
- The specs draw in software, so a fault of one graphics driver shows only by hand.

## Alternatives considered
- **WebGL by hand:** no dependency, but the lost context, the matrices and the sprites would be ours to keep right, and P18.15 to P18.19 bring models.
- **Another 3D library:** nothing S3 measured speaks against three.js, and it's known to run under this CSP in this webview.
- **A ready Minecraft viewer:** built around Minecraft's own chunks and pictures, where we have a form of our own and may pass on none of Mojang's.
- **One picture at a time:** less to draw, but the map is what tells where one is while looking around.
