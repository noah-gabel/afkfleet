# The translator

The image a bot on Bedrock Edition talks to a server through (ADR-0067, part A): [ViaProxy](https://github.com/ViaVersion/ViaProxy)'s official release with a plugin of ours. `just images` builds it from `deploy/docker/translator.Dockerfile`, with this folder as its context. `deploy/compose.bedrock.yaml` runs it, in a network of its own.

- `plugin/`: our plugin for ViaProxy ([ADR-0075](../docs/adr/0075-the-translators-plugin-and-a-bots-login.md)): a bot gets through with a login the agent handed over for it, and nobody else does. It also makes a Java bot's clicks, drops and rides work on a Bedrock server. Its tests run in the image's build, beside a real ViaProxy.
- `keeper/`: the image's first process. It starts ViaProxy in a fresh folder in memory and reads all it writes. Nothing of that leaves the container: the keeper prints its own fixed texts and counts by kind. It's the image's health check too. `just translator-check` runs its lints and tests.
- `planted/`: the image's own checks, run in its build. A stand-in for ViaProxy writes names, addresses, tokens and chat on every way out Java has, and none may come out. Then the image's own start is rehearsed: bots with made-up logins come and go, and nothing of a login may be in what came out or in a file.
- `protocol/`: what the agent, its gate and the plugin say to each other, as a text and as files that the tests of all three can read.
- `log4j2.xml` and `viabedrock.yml`: the settings ViaProxy runs with. Its log goes to the keeper alone, never to a file.
- `NOTICES.md`: what the image carries, under which licenses, and where its source is. It's in the image too.
