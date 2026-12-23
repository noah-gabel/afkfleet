# 0060. After Phase 17: a build track and a design track, spikes before anything is built, and presets that may name public servers

- **Status:** Accepted. The decisions marked "the user's" are the user's, of 2026-12-21 to 2026-12-23; the rest are the orchestrator's (ADR-0025)
- **Date:** 2026-12-23
- **Amends:** CLAUDE.md, "How we work", point 6, and security rule 11; [ADR-0056](0056-coders-in-worktrees.md), points 3 and 9 (the model)
- **Related:** Plan.md, Phases 18 and 19, and §10 (the bot's-eyes panel, the sell routine); [ADR-0025](0025-a-simpler-workflow.md); [ADR-0022](0022-deployment-and-phase-12-refinements.md), U2 (the user's hosting stays private); [ADR-0036](0036-scripted-modes.md)

## Context
With Phase 17 released, the user set out what comes next (2026-12-21 and 2026-12-22):

- **Three features whose outline is decided,** but which nobody has shown to be possible yet: a bot's session taken over with the user's own Minecraft client, a live view of what a bot sees inside the app, and Bedrock accounts as bots. Beside them, on every bot's page: health, hunger and a live inventory, and on a server whose preset knows them, values the server shows in its own HUD.
- **A rebuild of the app's interface and of how a normal user sets a bot to work,** which is not decided at all: the user wants to see and try options before choosing.
- **Presets for public servers,** shipped in this public repository, so that a user of such a server never types a menu's title.

Two things in the records stood in the way. CLAUDE.md's rule 11 forbids "real server addresses or domains" in git, which a preset for a public server needs. And CLAUDE.md's point 6 allowed pane sessions "only where the user said so for the task or approved a plan that names them", which makes the orchestrator ask again for each helper of a long piece of work.

## Decision

**T1. Two tracks, side by side, each a Claude Code session of its own** (the user's).
- **The build track** (Plan.md, Phase 18) owns the main checkout, the crates, Plan.md, CLAUDE.md and the one container slot. It tests whether the three features can work, then builds them with minimal screens.
- **The design track** (Plan.md, Phase 19) works in a worktree of its own, `.claude/worktrees/design`, and writes only `docs/design/`, `prototypes/` and `spikes/s6-*`. It never starts a container. Nothing it makes ships.
- **Then the new interface is built once,** with the build track's features in it, from a plan the design track ends with and the user approves. That is a phase of its own, written when that plan is.

**T2. A spike before a feature** (the user's).
- Each of the questions S1 to S6 (Plan.md, Phase 18 and P19.2) is answered by throwaway code in `spikes/s<n>-<name>/`: a Cargo project of its own outside the workspace, as Phase 1's was, or whatever else the question needs. It is never shipped and never a dependency of anything that is.
- **A spike is stopped after four hours of work at most** and reports what it has. A clear "no" is a good result.
- **Each ends in `docs/spikes/S<n>.md`:** yes, no or partly; the numbers; the risks; what building it takes.
- **Everything runs locally and offline.** No spike connects to a real server or a real account. Where an answer needs the user's own account or client (S5's log of what a real server sends, S1's last check with a real client), the spike builds the tool, tests it on the local harness, and gives the user the exact command; the run is the user's, and what it prints stays in the gitignored `target/`.
- **If a spike says no, that feature stops,** and the alternatives go to the user.

**T3. What is built, and in which order** (the user's), after the user's go, and only what its spike proved:
1. **The bots' live facts as a stream to the app:** health, hunger, inventory, position. Everything else uses them.
2. **The takeover, with the live view's data, and Bedrock accounts,** side by side. The shared changes (`fleet-proto`, `fleet-api-types`) are made by the orchestrator before the coders start.
- Tests first, a review round per group, one pull request per group. Screens stay minimal: the final ones come from the design track.
- **Rules these features keep:**
  - Agents never receive Microsoft tokens (security rule 6), a Bedrock account's included.
  - A takeover needs the Control grant, is audited at its start and its end, and opens a port only on `127.0.0.1` of the user's own PC. An agent opens none.
  - A HUD value is matched by its line's label, never by its position or its icon. What a HUD shows may be rounded, so anything that needs an exact amount keeps asking the server by command.
  - What a server sends stays untrusted (security rule 7) and size-capped, on every new path.
- **Plan.md §1's non-goals stand until a group lifts one:** "Bedrock Edition" is lifted by the group that builds Bedrock accounts, with its own ADR, if S2 says yes.

**T4. How the two tracks meet.**
- `docs/design/needs.md` (the design track's): which data and actions each approved screen needs, how fresh the data must be, and what a screen shows while it's missing. The build track reads it on `main` before it plans a group.
- `docs/ui-contract.md` (the build track's): which data and actions the interface can use, with their types and limits. It's brought up to date with every group.
- **A backend that depends on a design decision waits for it:** jobs and background tasks, quick actions, presets and chat classes are built once the user has approved their topic.
- The design track's pull requests leave Plan.md alone; the build track ticks Phase 19's boxes in its own next pull request after a topic's is merged.

**T5. In the design track the user decides** (the user's): how things look, are grouped and behave. For those topics this replaces ADR-0025's "you decide". Each topic gets a document with two or three options that really differ, a clickable prototype of each, two reviewers that haven't seen the work, and then the user's decisions, one question at a time, recorded in `docs/design/decisions.md`.

**T6. Presets may name public servers** (the user's; CLAUDE.md's rule 11 gains its second exception).
- A preset may name a public Minecraft server's public name and address, and the texts its plugins show: menu titles, button names, the lines of its chat and its HUD.
- **Never** account names, payout receivers or coordinates. Those are a user's own settings, filled in per bot.
- **The user's own host stays private,** as ADR-0022's U2 says: rule 11's other lines are unchanged.
- Each preset notes that its users must check that server's rules on automation.
- **Read narrowly by the orchestrator:** the exception is for presets, and what tests and describes a preset. Plan.md, the spikes' answers and pull requests keep describing a server without naming it, and no value read from the user's own account (a balance, a name, a position) goes into git anywhere.

**T7. The orchestrator and its helpers** (the user's; CLAUDE.md's point 6).
- **The session the user talks to is the orchestrator.** For a task whose plan the user approved, it starts coders, reviewers and CI investigators without asking again.
- **They run on `claude-opus-5-6` at effort `xhigh`,** named by its full ID in `.claude/agents/` and in ADR-0056's start command. If that model is refused, the orchestrator stops and tells the user; it never falls back to another.
- **In the build track at most two coders work at once;** ADR-0056's limit of three worktrees stays the ceiling elsewhere. The design track has reviewers and one coder.
- Everything else of ADR-0056 holds: a worktree per session, the brief and the report as files, one container run at a time, and no answer typed into a pane.

## Consequences
- **Easier:** nothing is built on a guess. A feature that can't work is found out in hours, with its numbers written down, and what the user will look at is tried before it's built.
- **Easier:** the two sessions share no file, so neither waits on the other's pull request; the two documents of T4 are the only place they meet.
- **Harder:** two sessions and their helpers cost more than one, and share one PC: one container run at a time holds across both, which is why the design track starts none.
- **Harder:** `spikes/` grows by throwaway code that isn't linted, tested or scanned as the workspace is. It's outside every build that ships, and each spike's answer says whether its folder is worth keeping.
- **Accepted:** a preset names a real, public server in a public repository. That's a fact anyone can read from the server's own site; what stays out is everything about a person.
- **To revisit:** the narrow reading in T6, if the user wants a server named outside its preset; and T7's limit of two coders, when the spikes are done and the groups' sizes are known.

## Alternatives considered
- **One track, design first.** The three features' feasibility decides what the interface can show at all; designing first risks screens for something a spike then refuses.
- **One track, build first with final screens.** The interface would be built twice: once now, and again when the structure is decided.
- **Presets outside the repository** (a file each user writes, or a second, private repository). No friend could use one without writing it, and the user asked for presets everyone can use.
- **Placeholders in presets, the real names filled in at install.** A preset whose menu titles are placeholders tests nothing a real server sends.
- **The model by its alias (`opus`).** It is what ADR-0056 had. An alias moves when Claude Code's releases move it, and the user named one model and asked to be told if it's refused.
