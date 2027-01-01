# afkfleet

**Minecraft Java Edition AFK bots** that you host yourself and run from a Windows app, together with your friends.

> **Use responsibly.** Run bots only on servers whose rules allow them. afkfleet isn't affiliated with Mojang or Microsoft.

## Contents
- [Current version](#current-version)
- [Features](#features)
- [Getting started](#getting-started)
- [Safety notice: Windows warns at the install](#safety-notice-windows-warns-at-the-install)
- [Guides](#guides)
- [About this project](#about-this-project)
- [License](#license)

## Current version
**Status:** v0.5.1 is released: [downloads and release notes](https://github.com/noah-gabel/afkfleet/releases/latest).

| | |
|---|---|
| **Minecraft** | Java Edition **26.4.1**. A server on another version needs ViaVersion or ViaBackwards. |
| **The app** | Windows 10 and 11, 64-bit |
| **The server** | Linux with Docker, on x86-64 or ARM64 |

## Features
### Bots
- **One bot per Microsoft account,** each on the Minecraft server you choose.
- **They stay online by themselves:** a bot joins again after a kick or a server restart, and makes way when a person logs into its account.
- **Modes** say what a bot does: the built-in `afk` and `farm`, your own list of steps, or a script.
- **Scripts** play like a person at the keyboard: they press keys, click in the inventory and in a server's menus, answer signs and react to the server's messages. Templates for selling and auctions come with the app.
- **Chat:** read what a bot hears, live, and have it send a line or a command.
- **What a bot sees:** its inventory, or the menu it has open, on its page in the app.
- **Live:** a bot's health, hunger and inventory on its page as they change, and its position for whoever manages it.

### The app
- **Start, stop and watch** your bots, in a light or a dark theme.
- **Made for friends:** accounts by invite only, three roles (Owner, Admin, Member) and two-factor authentication for everyone.
- **Your Microsoft account stays yours:** you link it on Microsoft's own sign-in page, and can share its bot with friends.
- **Updates come through the app,** and it installs only the ones signed with afkfleet's key.

### The server
- **One Linux host with Docker:** a setup script creates the keys and starts everything, with HTTPS from Let's Encrypt or behind your own proxy.
- **Backups** every day, kept apart from the keys that open them.
- **Bots can run on other hosts** too, each connected to the server with its own certificate.

## Getting started
### Use the app
Your admin runs a server and gave you its address and an invite code.
1. Download `afkfleet_X.Y.Z_x64-setup.exe` from the [latest release](https://github.com/noah-gabel/afkfleet/releases/latest) and run it. Windows warns once: see the [safety notice](#safety-notice-windows-warns-at-the-install).
2. Enter the server's address, register with your invite code, and set up two-factor authentication.
3. Link your Microsoft account and start your bot from Home.

Every step, with what to expect: [Using the afkfleet app](docs/using-the-app.md).

### Host a server
You need a Linux host with Docker and a domain name pointing at it.
1. Download the release's server files, check them and fill in `.env`.
2. Run the setup script, then create the Owner.
3. Copy the keys off the host, and let your PC pull the backups.
4. Log in from the app and invite your friends.

Every command, with what success looks like: [the runbook](docs/runbook.md#installing).

## Safety notice: Windows warns at the install
The first time you run the installer, Microsoft Defender SmartScreen shows **"Windows protected your PC"**.

- **Why:** Windows shows this for an installer that isn't signed with a paid code-signing certificate, and afkfleet, a hobby project, has none. It means Windows doesn't know the publisher, not that it found something harmful.
- **What to do:** click **More info**, check that the app reads `afkfleet_X.Y.Z_x64-setup.exe` and the publisher "Unknown publisher", then click **Run anyway**.
- **Stay safe:** do this only for an installer you downloaded from [this repository's releases](https://github.com/noah-gabel/afkfleet/releases/latest). To check that your download is complete, compare its SHA-256 with the release's `SHA256SUMS` ([how](docs/using-the-app.md#checking-the-download)).

Later updates come through the app and are checked against afkfleet's key, so Windows normally doesn't warn again.

## Guides
| Guide | For |
|---|---|
| [Using the afkfleet app](docs/using-the-app.md) | Friends who use the app |
| [The script reference](docs/scripting.md) | Whoever writes a mode as a script |
| [The runbook](docs/runbook.md) | Whoever hosts afkfleet |
| [Releasing](docs/releasing.md) | The maintainer |
| [Developing afkfleet](docs/development.md) | Contributors |

[docs/](docs/README.md) lists every other document, the [threat model](docs/threat-model.md) among them.

## About this project
afkfleet is **a hobby project** I'm building for my friends with Claude Code. I use Claude to code faster and follow production standards to keep the risk of vulnerabilities low, but the code hasn't been professionally audited: use it at your own risk. A lot of the structure is deliberately overkill for a hobby project; it's also an experiment in how far strict tooling can keep AI-written code safe.

- **Written by AI:** Claude Code writes the code, and the maintainer reviews and merges every pull request.
- **No support, no feature requests.**
- **Security reports are welcome:** see [SECURITY.md](SECURITY.md).

## License
[GPL-3.0-or-later](LICENSE). Copyright (C) 2026 the afkfleet contributors.

afkfleet is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

### Additional permission under GNU GPL version 3 section 7
If you modify this Program, or any covered work, by linking or combining it with the Microsoft Edge WebView2 Loader, as Microsoft publishes it in its WebView2 SDK, containing parts covered by the terms of that SDK's license (BSD-3-Clause), the licensors of this Program grant you additional permission to convey the resulting work. This permission covers that loader and nothing else.
