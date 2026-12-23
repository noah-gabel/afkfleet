# Spike S3, the live view (throwaway)

The answer is in [`docs/spikes/S3.md`](../../docs/spikes/S3.md). From this folder, with everything written to the gitignored `target/s3/` at the repository's root:

| What | Command |
|---|---|
| Build | `cargo build --release` |
| Every state's name, and azalea's outline of it | `s3-feed states ../../target/s3/states.json`, `s3-feed shapes ../../target/s3/shapes.json` |
| A place recorded by a bot on `127.0.0.1` | `s3-feed record <place> <seconds> ../../target/s3/rec [port] [bots]`; the bot is moved in the first 25 s |
| The busy farm, on `just mc-up`'s server | `node scripts/places.mjs`, its lines into `rcon-cli` |
| Normal terrain | the server in `compose.normal.yaml` |
| A snapshot as one message a chunk | `node scripts/chunks.mjs <place>…` |
| The textures of a client jar, for all states or one place | `s3-textures <client.jar> <states.json or <place>.counts.json> ../../target/s3/pack` |
| The same with no jar | `s3-textures flat ../../target/s3/shapes.json ../../target/s3/flat` |
| The page, then three.js's parts and a scene in Edge | `node scripts/build.mjs`, `node scripts/run.mjs probes`, `… jsm`, `… jar`, `… scene <place> [greedy] [seconds]` (`S3_GPU=low\|software`, `S3_PACK=flat`) |
| The same in the app's real WebView2 | `just app-build-check`, `S3_FORMAT=iife node scripts/build.mjs`, `node scripts/webview.mjs <place> [greedy] [seconds]` |

Nothing of Mojang's is in git: a jar, what's read from it and pictures of it stay under `target/s3/`.
