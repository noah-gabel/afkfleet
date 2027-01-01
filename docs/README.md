# afkfleet's documents

Start with the repository's [README](../README.md). What's being worked on is in [`Plan.md`](../Plan.md), at the root: one page.

## Guides
- [Using the afkfleet app](using-the-app.md), for friends: installing the app, connecting to a server, registering with an invite, 2FA, the first bot, chat, scripted modes, updates and removing it.
- [The runbook](runbook.md), for whoever hosts afkfleet on a Linux host with Docker: installing, settings, updates, backups and restores, metrics, agents on other hosts, incident response.
- [Releasing afkfleet](releasing.md), for the maintainer: GitHub's setup, the updater's key, each release's steps and the Minecraft version bump.
- [Scripted modes: the script reference](scripting.md), for whoever writes a mode as a script.
- [Developing afkfleet](development.md), for contributors: the architecture, a local fleet, the binaries' settings and the API, the commands, and the checks only the maintainer runs.

## Security and design
- [The threat model](threat-model.md): what afkfleet protects, from whom, and how, each mitigation with the tests behind it.
- [The ASVS Level 2 self-review](asvs-review.md): every Level 1 and 2 item of OWASP ASVS 5.0.0 with its verdict at v0.1.3.
- [What the interface can use](ui-contract.md): the data and the actions the app's interface can build on, with their types and limits.
- [The design brief](design-brief.md): the desktop app's users, screens and constraints, the starting point of its design.

## Folders
- [`adr/`](adr/): the architecture decision records, one decision each, numbered in the order they were made. An accepted one is never rewritten: a later one supersedes it. A new one is written only for security or for what's hard to undo, on one page at most, from [the template](adr/0000-template.md).
- [`design/`](design/): the design track's documents: [the decisions](design/decisions.md), [what the approved screens need](design/needs.md), [where each part of today's app is in the new one](design/from-todays-app.md), [the plan for building it](design/build-plan.md), and one document for each topic (D1, D2, …).
- [`spikes/`](spikes/): each spike's answer (S1, S2, …): one question, tried with throwaway code in `spikes/` at the root, answered yes, no or partly.
- [`dod/`](dod/): the kit for checking a release on your own host.
- [`archive/`](archive/): what is kept and no longer kept current: the plan as it was until 2026-12-31 ([`Plan-2026-12-31.md`](archive/Plan-2026-12-31.md), which the task numbers in code comments and older documents refer to), and [where each part of the Bedrock early version stood](archive/2026-12-31-bedrock-handover/README.md) that day.
