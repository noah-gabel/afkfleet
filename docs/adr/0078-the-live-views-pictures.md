# 0078. The live view draws two pictures with three.js, and says what it doesn't know

- **Status:** Accepted. The component is built; no screen shows it before the reader, the wire and the bot's page
- **Date:** 2027-01-01
- **Related:** P18.9 (group 4c) in [the archived plan](../archive/Plan-2026-12-31.md); [ADR-0076](0076-the-live-views-form.md), the form it reads; [ADR-0077](0077-the-live-views-textures.md), its textures; [spike S3](../spikes/S3.md), which measured three.js in WebView2; [the threat model](../threat-model.md)

## Context
The app gets a bot's surroundings as messages in ADR-0076's form and has to draw them. What arrives comes from an agent and, through it, from a Minecraft server: nothing in it is trusted, and a server decides how much of it there is. The CSP stays as it is. The maintainer decided on 2027-01-01 (the design track's D7): what the bot sees is the large picture by default and the map the small one beside it; the map shows only what's open to the sky or to the bot, since servers send made-up blocks inside rock; the view pauses only while its window can't be seen, and asks after an hour without a touch. Plain boxes with names are enough at first for mobs, signs and chests.

## Decision
**`packages/ui/src/features/live-view` takes bytes and a pack of textures and hands out typed states.** It knows no bot, no API and no route.

- **V1. three.js draws the eyes,** `three` 0.187.0, pinned exactly (MIT, no dependencies of its own). It's the release S3 measured in the app's own webview; 0.188.0 had nothing we need. It runs under the CSP without a change. Its types, `@types/three` 0.187.0, are for the build alone. Only `eyes/` imports it.
- **V2. Nothing of it is in the app's start.** The component is a lazy chunk (65 KB with its words), its worker a file of its own (37 KB), and three.js a third chunk (547 KB, 136 KB gzipped) that's fetched only once a graphics context was made. A PC without one never loads it and has the map.
- **V3. A worker reads and builds, the page draws.** The worker holds the one picture, reads the messages and makes the faces and the map, nearest first. Where a worker can't start, the same code runs in the page in slices of 8 ms. A frame is drawn only when something changed, and nothing is drawn while nothing moves.
- **V4. Two pictures of one world, side by side.** The eyes look from the bot's head; dragging and the arrow keys turn the look and never the bot. The map is a 2D canvas, north up, moved and zoomed while it's the large one. A press on the small one or M swaps them, and the one that gets small goes back to the bot. The choice is kept on the PC for every bot: `afkfleet.live-view-big`, one of two words, is the second key in `localStorage` after the theme's (ADR-0020, S92). A PC that can't draw the eyes has the map alone, and its kept choice stays.
- **V5. Late, never wrong, to the eye too.** What isn't known is hatched and what nobody can see is dotted, in both pictures and never as air or as a block. Behind, the old picture stays and a line says so; a new one takes its place once it's whole, or after 30 s with what there is. A jump isn't glided. With the bot's head inside a block the eyes show nothing of the world. 7.5 s without a message, which is one sign of life and a half, and the view isn't live any more.
- **V6. A reader of its own, with the form's rules.** It's total, counts before it takes anything, and a refused message changes nothing but that it's behind. It's tested with the golden files of `fleet-core` where they lie.
- **V7. Bounds on the PC.** At most 1,048,576 faces: a section that would be too much is drawn as plain cubes, then the farthest ones as not known, and the state counts them. Twelve names in a picture, players first, each cut at 32 letters and none over another. Everything is freed on closing; a lost graphics context leaves the map, and the eyes come back with the card.
- **V8. A name is painted as text** onto a canvas, and the words under the pictures are text nodes, in a look of their own: no HTML is ever made from a server's text.
- **V9. One place for each kind's shape and its sign on the map,** `shapes.ts`, which P18.15 to P18.19 replace kind by kind.
- **V10. The map's rule is drawn here,** whatever was sent: in each place the highest block under open sky, and under a roof or underground the space that air joins to the bot, inside that roof's outline (`map/space.ts`, 131,072 places at most). A block that doesn't fill its sides, such as a slab or a door, lets the space through where it's open; glass and leaves end it. Whoever is under another roof or in a cave isn't on it. Where the world goes on above what's sent, no sky is known, and only the bot's space is shown.
- **V11. Nobody's machine sends for nobody.** A minute after its window went out of sight the view draws and takes nothing and says `paused`; it goes on by itself. Its holder says whether the window is minimised; without that word the page's own visibility counts, which Chromium also ends for a window that another one covers whole. The focus never counts. After an hour without a touch it asks, and ends 30 s later. Its holder gives the stream back on that word, and the picture is behind until another one comes.
- **V12. A PC that draws slowly is found out once:** more than half of 24 pictures kept the page for over 50 ms. Then it's ten pictures a second and one chunk to every side, until the view is closed.
- **V13. No text says where the bot is,** neither seen nor only heard, and not what its holder is told: no coordinate, no chunk and no world's name, which can be a server's own. That's shown to Manage alone and after a press (D4, criterion 10), and the view can judge neither. Its words say which way the bot looks, and how far and on which side of it someone stands.

## Consequences
- Measured on the development PC in headless Edge, with a made-up world of S3's largest size (25 chunks, 1,225 KB inflated, 56,000 faces): first blocks after 0.04 s, the whole picture after 0.16 to 0.23 s, and 0.67 s at most without a graphics card. A frame's script takes 0.2 to 0.3 ms (median) and 1.5 ms at most in 99 of 100. The map takes 2 ms under the sky and 17 ms in a hall without an end, both in the worker. Open, it takes about 13 MB of memory; after ten openings 0.9 MB more than after the first.
- The app's start grows by nothing in JavaScript and by 1.5 KB of styles.
- **A three.js bump** is tried with `apps/desktop/e2e/specs/live-view.spec.ts`, which reads the drawn pixels, and brings its licence's text along into `THIRD-PARTY-NOTICES.md`: a test holds the two equal.
- The specs draw in software, so a fault of one graphics driver shows only by hand.

## Alternatives considered
- **WebGL by hand:** no dependency, but the lost context, the matrices and the sprites would be ours to keep right, and P18.15 to P18.19 bring models.
- **Another 3D library:** nothing S3 measured speaks against three.js, and it's known to run under this CSP in this webview.
- **A ready Minecraft viewer:** built around Minecraft's own chunks and pictures, where we have a form of our own and may pass on none of Mojang's.
- **One picture at a time:** less to draw, but the map is what tells where one is while looking around.
- **A map cut at the bot's height,** as it was first built: it drew every cave at that height, and with it the ores a server makes up.
