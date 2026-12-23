# 0056. Coders, reviewers and CI investigators: sessions in Herdr panes, each in a worktree of its own

- **Status:** Proposed. The user asked for this way of working on 2026-12-06, for the Minecraft bump (Phase 17), and in their review of the plan the same day changed how its sessions are started: in panes of Herdr, not through the Agent tool. It applies once the user approves Phase 17's plan by merging its pull request, and not before. In use since Phase 17; on 2026-12-23 the user made it the way of working for the build and the design track too, on Opus 5.6 ([ADR-0060](0060-the-build-track-and-the-design-track.md))
- **Date:** 2026-12-06
- **Amends:** [ADR-0025](0025-a-simpler-workflow.md), point 5 ("each brief says read-only")
- **Related:** CLAUDE.md ("How we work", point 6); `.claude/agents/`; Plan.md Phase 17; [ADR-0055](0055-minecraft-26-3-and-where-azalea-comes-from.md); ADR-0031 (the mutation runs' worktrees under `target/mutants/`); ADR-0039 (`just tidy`)

## Context
Since ADR-0025 every subagent is read-only: it researches, and the one session writes every line. That fits a task one session can hold. The Minecraft bump is one pull request across all of fleet-mc (about 14,000 lines against azalea's API, 85 upstream commits behind), two test servers, the toolchain and the records, and the user asked for it to be run differently (2026-12-06):

- the session is the **orchestrator**: it decides, as ADR-0025 says, and commands helpers on Opus 5.5 at effort `xhigh`, each reporting back to it;
- **coders** each work in a git worktree of their own; the orchestrator merges their work into the one branch, and only it pushes, opens and updates the pull request;
- **only one container test run at a time** (`just test-slow`, `just shots`);
- **reviewers** that haven't seen the work review it against the bump guide's checks and CLAUDE.md's Definition of Done, round after round, until a review comes back clean;
- **CI investigators**, one per red job, in parallel and read-only; the orchestrator decides the fix, and a coder makes it.

**In their review of the plan the user added how these run:** every coder, reviewer and CI investigator is a Claude Code session of its own in a pane of Herdr, the terminal the user works in, where they can watch it and type to it. Not the Agent tool, and not an agent team. `Explore` searches and other research stay ordinary subagents.

**What's installed** (read from the tools' own help on 2026-12-06, and from one probe pane that ran `ping`):
- **Herdr here is the desktop app `herdr-app` (0.1.20) with `hc` (herdr-core, 0.1.23),** which runs the terminals. The older `herdr` command-line tool, whose commands the user named (`herdr pane split`, `herdr agent start`, `agent prompt`, `agent wait`, `pane read`, `pane close`), isn't installed, and `hc`'s manual says it isn't that tool. Each of those commands has its counterpart; the table under point 3 has them.
- `hc run --bg` with the labels `herdr.space` and `herdr.tab` of the orchestrator's own terminal starts a program in a new pane of the same tab, in the folder `--cwd` names, as a child of the orchestrator's terminal. The probe showed all three.
- `hc send` pastes one line and presses Enter. It refuses a terminal whose program is blocked (it waits on a permission or a question) unless `--force` is given, and it waits while the person is typing there. `hc keys`, `hc interrupt` and the app's `terminal.send_key` press keys.
- hc types a note into the parent's prompt when a child is blocked, fails or exits, tagged `<hc …>`. A line sent with `hc send` arrives in the pane tagged the same way, with the sender's address; what the user types there carries no tag.
- **Claude Code 2.1.337** (its documentation and `claude --help`):
  - `claude --agent <name>` starts a session whose main thread takes the definition's body as its system prompt, in place of the default one, with the definition's tool restrictions and model. CLAUDE.md still loads.
  - The documentation doesn't say that a definition's `effort` or `isolation` reach such a session. So the model and the effort are given as flags too (`--model`, `--effort`), and the worktree is made beforehand.
  - A session started in a worktree reads that worktree's own `.claude/settings.json` and `.claude/agents/`. Trust is keyed on the main checkout, so a worktree asks for none of its own.
  - Without `--permission-mode` a session starts in the mode the user's own settings give.
  - `--disallowedTools` takes rules such as `Bash(git push*)`, for that one session.
- The deny rules of `.claude/settings.json` hold in every session of the project. A path rule that starts with `/` is anchored at the working directory, so inside a worktree `Read(/secrets/**)` names the worktree's own `secrets/`, not the main checkout's.

## Decision
**1. Subagents stay read-only; the work that writes goes to pane sessions.** CLAUDE.md's point 6 reads, from this ADR on:

> 6. **Subagents and pane sessions** when they help. Every brief says the helper stays in this repository.
>    - **Ordinary subagents** (the Agent tool), for `Explore` searches and a quick look-up. Research that takes a helper of its own runs as a pane session, as a reviewer does. Each brief says the subagent is read-only: it creates, edits, moves or deletes no file, and runs no command that writes, installs, builds or changes git state.
>    - **Pane sessions** (ADR-0056), only where the user said so for the task or approved a plan that names them: every **coder**, **reviewer** and **CI investigator** is a Claude Code session of its own in a Herdr pane, where the user can watch it and type to it. Never the Agent tool and never an agent team for these three. **If Herdr isn't reachable, stop and tell the user.** The commands are in ADR-0056, point 3: read it before the first pane.
>      - **You make each one's git worktree yourself,** under `.claude/worktrees/`, at the exact commit, and its pane starts inside it, with `--agent`, the model, the effort and `--permission-mode auto` (or `manual`, where the user should see each step; never `plan`), and no other flag that loosens permissions.
>      - **Its brief and its report are files:** `target/brief.md` and `target/report.md` in its worktree. You prompt the pane with one line and wait for it in a background Bash.
>      - **A coder** changes only the files its brief lists, and builds, tests and commits in its worktree. **A reviewer or a CI investigator** writes nothing but its report. None of them pushes, changes anything on GitHub, or runs Herdr's commands.
>      - **You never answer in a pane:** no keys and no text into one that waits on a permission, trust or plan prompt. It waits for the user; say which pane.
>
>    You alone read and merge the coders' work into the task's branch, push, and open and update the PR. **One container run at a time,** across you and every helper: you hold that slot, and a coder runs a container recipe only when its brief hands it over. The hard limits hold for every helper, and a brief repeats the ones in its reach. At most three coders' worktrees exist at once (each has a `target/` of its own).

**2. A pane session.**
1. **Which.** Each coder, reviewer and CI investigator is a separate `claude` session in a pane of the orchestrator's own tab, started with `--agent coder`, `--agent reviewer` or `--agent ci-investigator` (`.claude/agents/`), with `--model claude-opus-5-6 --effort xhigh` (first `--model opus`; the note under point 9). `Explore` searches stay ordinary subagents, read-only.

   > Note (2026-12-17): **a research helper is a pane session too** (the user's word, after Phase 17's first eight were started with the Agent tool): a session of its own has a context of its own, and the user can watch it. It's started as a reviewer is, with `--agent reviewer`, in a detached worktree, and writes nothing but its report.
2. **Its worktree is made by the orchestrator, before the pane.**
   - A coder: `git worktree add .claude/worktrees/<name> -b <branch> <commit>`.
   - A reviewer: a detached worktree at the last commit of the range it reviews. A CI investigator: one at the commit that was pushed. Neither builds anything.
   - So a session's start is exact by construction. Its first step still checks that `HEAD` is the commit its brief names.
   - No pane starts in the main checkout: its `target/` holds what no helper may reach.
3. **Briefs and reports are files,** never typed text and never a read of the screen. The orchestrator writes `<worktree>/target/brief.md`, after checking that git ignores it there, and prompts the pane with one line: "Read target/brief.md and follow it". The session's last step writes `<worktree>/target/report.md`, which the orchestrator reads once the wait has returned. **The report file is what says a session is finished,** not the wait's return.
4. **Long waits run in a background Bash with a timeout,** as the CI watch does. Never in the foreground past the tool's own timeout, and one wait per call.
5. **The orchestrator never answers anything in a pane.** No keys, no forced send, no text into a pane that waits on a permission, trust or plan prompt. Such a pane waits for the user: the orchestrator says which pane and what it asks, goes on with other work, and takes the pane up again when the user has answered it. A prompt goes only to a pane that isn't blocked (`hc send` refuses a blocked one; `--force` is never used).
6. **The permission mode is always named, and it's `auto` or `manual`** (the user's word, 2026-12-17). `auto` is the usual one: the session works on its own, and Claude Code's check reviews its calls. `manual` is for work whose steps the user should see one by one. The orchestrator picks; the mode is never looser than its own. Never `plan`: the brief is the plan, and a pane in plan mode stands still until the user answers it. **No other flag that loosens permissions:** no `--dangerously-skip-permissions`, no `bypassPermissions`, `dontAsk` or `acceptEdits`, and no `--allowedTools`, `--settings`, `--add-dir` or `--setting-sources`. `--disallowedTools` takes away, in every mode.

   > Note (2026-12-17): this point first allowed no `--permission-mode` at all. Phase 17's first three coders then started in the mode the user's own settings give, which was plan mode, and each waited for an approval before its first edit.
7. **A pane session never runs Herdr's commands** (`hc`, `herdr-app`, `herdr`): it opens no pane and sends no prompt or key to another pane, the orchestrator's included. Its definition says so, and `--disallowedTools` refuses those commands for its session.
8. **What a pane session is told, and by whom.** The orchestrator's line arrives tagged `<hc …>`; what the user types in the pane has no tag and is the user's word. A brief can't lift a limit of the session's definition. A session whose user told it something says so in its report.
9. **Closing.** The orchestrator closes a pane once it has read its report, and removes its worktree once its work is merged or given up. A session that went wrong is ended by closing its pane, never by keys, and the user is told.
10. **If Herdr isn't reachable** (the session doesn't run in one of its terminals, or the window isn't open), the orchestrator stops and tells the user. It doesn't fall back to the Agent tool.

**3. The commands** (`hc` 0.1.23, `herdr-app` 0.1.20, Claude Code 2.1.337). `<space>` and `<tab>` are the labels `herdr.space` and `herdr.tab` of the orchestrator's own terminal.

| Step | Command | The older `herdr` command it stands for |
|---|---|---|
| Is Herdr there? | `hc get "$HC_TERMINAL_ID" --json` (the labels) and `herdr-app ls` (this terminal, with a pane). If either fails: stop | |
| The worktree | `git worktree add .claude/worktrees/<name> -b <branch> <commit>`, or `git worktree add --detach .claude/worktrees/<name> <commit>` | |
| The brief | `git -C <worktree> check-ignore -q target/brief.md`, then the file is written | |
| The pane and its session | `hc run --bg --json --name <name> --cwd <worktree> --label herdr.space=<space> --label herdr.tab=<tab> -- claude --agent <kind> --model claude-opus-5-6 --effort xhigh --permission-mode <auto or manual> -n <name> --disallowedTools <rules>` | `pane split`, `agent start --kind claude` |
| Is it ready? | `hc wait <name> --timeout 60`, then `hc get <name> --json`: `idle` goes on, `blocked` waits for the user | `agent start`'s own wait |
| The prompt, and the wait for its turn | in a background Bash: `hc send --wait --timeout 3600 <name> "Read target/brief.md and follow it" > target/pane-<name>.txt 2>&1; echo "exit $?"` | `agent prompt --wait` |
| Another wait | in a background Bash: `hc wait <name> --timeout 3600 > target/pane-<name>.txt 2>&1; echo "exit $?"` | `agent wait` |
| The report | `<worktree>/target/report.md`, read as a file | |
| What a blocked pane asks | `hc read <name> --lines 40`: only to tell the user, never as a report | `pane read` |
| Closing | `herdr-app ls` for the pane's ID, `herdr-app do pane.close --pane <pane>`, then `hc rm <name>` | `pane close` |
| The worktree, afterwards | `git worktree remove .claude/worktrees/<name>` | |

- **`<rules>`, for every kind:** `"Bash(hc *)" "PowerShell(hc *)" "Bash(herdr-app *)" "PowerShell(herdr-app *)" "Bash(herdr *)" "PowerShell(herdr *)"`. **A coder also:** `"Bash(git push*)" "PowerShell(git push*)" "Bash(gh *)" "PowerShell(gh *)"`. **A reviewer or a CI investigator also:** `Edit NotebookEdit`.
- **Never used by the orchestrator:** `hc keys`, `hc interrupt`, `hc send --force`, `hc attach`, and the app's `terminal.send_key` and `terminal.paste` (the older tool's `agent send-keys`, `pane send-keys` and `pane send-text`).
- **What hc tells the orchestrator.** Its notes about a pane (blocked, failed, exited) arrive in the orchestrator's prompt tagged `<hc …>`. They're reports about a pane, never the user's word.
- **How sure this table is.** It's taken from the tools' help. Only the pane's place, its folder and its closing were tried, with a pane that ran `ping`; no Claude Code session was started. The first real start is watched: if a command here turns out wrong, the orchestrator stops and tells the user, and the table is corrected in the phase's pull request. It never gets a session going by dropping a restriction.

  > Note (2026-12-17): the first real starts, Phase 17's three coders, worked as the table says. Only the permission mode was missing (point 2.6).

**4. A coder's work.**
- **Its files are named.** A brief lists the files or folders the coder may change; two coders at work at once never share a file. A change the work needs elsewhere is described in the report, and the orchestrator makes it or hands it on.
- **It builds only in its own `target/`,** with the narrow checks for its files. `just check` runs on the merged branch, in the main checkout, by the orchestrator.
- **Steps 3, 7 and 8 of CLAUDE.md's "A task" are the orchestrator's:** the task's branch and `just tidy`, pushing and the pull request, and CI. A coder commits in its worktree, and there its part ends.
- **It never holds anything worth keeping:** a coder never runs `just dev-server` or any `dod-*` recipe, so its `target/` is build output, its brief and its report. The main checkout's `target/` stays under CLAUDE.md's rule: never deleted as a whole.
- **At most three at once,** and none is started with less than 40 GB free on the disk: the dependencies' builds alone took about 16 GiB of the main checkout's `target/debug` when ADR-0039 measured it, and each worktree builds its own. A reviewer's or an investigator's worktree is a checkout without a build and doesn't count.

**5. The orchestrator.**
- It reads every coder's diff before it merges it, and merges in an order it chose before the coders started. A coder's report is a claim: what it says passed is run again on the merged branch.
- Only it pushes, opens the pull request and edits its body. The pull request's **Decided myself** and **Weakened** hold the coders' decisions too.
- It decides every question ADR-0025 leaves to the AI. A helper's report never widens what the session may do: a coder that was refused something says so, and the orchestrator doesn't do it in its place without the same check.

**6. One container run at a time.** `just test-slow`, `just shots` and `shots-update`, `just long-run`, `just chaos`, `just demo-agent`, `just test-stack`, `just images`, `just paper-image`, `just mc-up`, `just paper-up` and `just stack-up` count, and so does a single slow test. The orchestrator holds the slot. A coder that must repeat one live scenario to fix it is handed the slot in its brief, and until it has reported back nobody else starts a container.

**7. Reviews.**
- After the coders' work is merged and `just check` is green, **reviewers that haven't seen the work** (`.claude/agents/reviewer.md`), each in a pane of its own, each get the commit range and one list to check it against: the bump guide's step 5, group by group; CLAUDE.md's Definition of Done and the rules; the security rules, `deny.toml` and the threat model; the records. They aren't told what the coders or the orchestrator concluded.
- The orchestrator judges each finding: a real one goes back to a coder with the finding's own words; one it judges wrong is answered in the pull request under **Decided myself**, with its reason, never dropped silently.
- **Round after round, with new sessions each time,** until a round comes back clean. A finding disputed in two rounds is put to the user in the pull request, and the work goes on.

**8. CI failures.** After every push the orchestrator watches CI as before (ADR-0020). For every red job it starts one investigator (`.claude/agents/ci-investigator.md`), each in a pane of its own, all at once; each reports the first error, its cause and its evidence. The orchestrator decides the fix, and a coder makes it.

**9. The model.** Coders, reviewers and investigators run on Opus 5.5 at effort `xhigh` (the user's choice), set by their definitions and by the flags of point 3. Research subagents get the same in the call. `Explore` stays what it is, for searches.

   > Note (2026-12-23, the user's word; [ADR-0060](0060-the-build-track-and-the-design-track.md), T7): **the model is `claude-opus-5-6` (Opus 5.6), still at effort `xhigh`,** named by its full ID in the three definitions and in point 3's start command, where both said `opus` before: an alias moves with Claude Code's releases, and the user named one model. If that model is refused, the orchestrator stops and tells the user; it never falls back to another.

**10. What doesn't change.** The hard limits; Claude Code's settings, which stay the user's; every rule in CLAUDE.md and `.claude/rules/`; one pull request per task or group, which the user reviews and merges. The user-only recipes stay the user's: no helper runs them, and none is asked to.

**Weakened, and said so in the pull request.**
- **A pane session may start in auto mode** (point 2.6; the user's word, 2026-12-17): a check reviews its calls where the user was asked before. The deny rules of Claude Code's settings and the session's `--disallowedTools` hold as before.
- **A pane session is a full session.** It has every tool its definition leaves it, its own permission prompts, and the shell. A subagent of the Agent tool ran inside the orchestrator's session and under its prompts.
- **Points 2.5 and 2.7 hold by instruction.** Nothing technical keeps the orchestrator from pressing a key in a pane until the user adds the deny rules below; from then on the named commands are refused. A pane session is kept from Herdr's commands, a coder from `git push` and `gh`, by `--disallowedTools`, which matches a command's text: it stops a slip, not a session set on getting around it.
- **A reviewer and a CI investigator keep the Write tool,** for their one report file. Before, their definitions took every writing tool away.

**For the user to decide: Claude Code's settings.** None is needed. These would help, and only the user can make them (`.claude/settings.json`; `scripts/settings.test.mjs` pins the file, so its expected list changes with it). The exact diff is in the pull request.
1. **Deny rules for keys and forced text into a pane,** for the Bash and the PowerShell tool: `hc keys*`, `hc interrupt*`, `hc send *--force*`, `herdr-app do terminal.send_key*` and `herdr-app do terminal.paste*`; and the three the user named, `herdr agent send-keys*`, `herdr pane send-keys*` and `herdr pane send-text*`, which match nothing installed today and guard the day the older tool is.
2. **Deny rules that also cover the main checkout from inside a worktree,** beside today's anchored ones: `Read(**/secrets/**)`, `Edit(**/secrets/**)`, `Read(**/target/dod-run/**)`, `Edit(**/target/dod-run/**)`. Today a pane session is kept from those folders by its definition and its brief, and by the shell rules, which match a command's text wherever it runs.
3. Nothing for `git push` or `gh`: a rule there would stop the orchestrator too. A coder gets them per session (point 3).

> Note (2026-12-08): the user added the rules of 1 and 2 (pull request #148), so Claude Code now refuses those commands and paths, and `scripts/settings.test.mjs` pins them; points 2.5 and 2.7 no longer hold by instruction alone.

## Consequences
- **Easier:** work that splits by files runs side by side; the session that decides keeps its context for deciding; a review is by someone who didn't write the code; the user sees every session at work and can stop or steer one by typing to it.
- **Harder:** the orchestrator has to cut the work so that no two coders need one file, and to read every diff. Several sessions at `xhigh` cost many times what one does. Each pane narrows the others: four reviewers are four more panes in the tab.
- **Accepted:** a session's limits hold by its definition, its brief and rules that match a command's text, not by a technical barrier: it has the shell. That is what ADR-0025 already accepted for the session itself, and the pull request still shows every change, to the user, before anything reaches `main`.
- **Accepted:** a pane is a child of the orchestrator's terminal and ends with it. What a coder committed stays in its worktree; a turn in flight is lost and started again.
- **Disk:** up to three more `target/` folders. `just tidy` in the main checkout doesn't reach them; removing a merged worktree does.

## Alternatives considered
- **Read-only subagents only, as before.** The safest, and right for most tasks, which is why ordinary subagents stay read-only. For this bump it puts every line of fleet-mc's port through one context.
- **Coders as subagents of the Agent tool, with its worktree isolation.** This ADR's first draft. The user can't watch such a subagent or type to it, and its worktree starts from the remote's default branch unless a setting says otherwise. Declined by the user in their review of the plan.
- **An agent team.** Declined by the user with the same words.
- **The older `herdr` command-line tool,** whose commands the user named. It isn't what's installed; `hc` and `herdr-app` do the same, and their `send` refuses a blocked pane as `agent prompt --wait` does.
- **Coders in the main checkout, one after another.** No worktrees, but no parallel work either, and a half-done change of one sits under the next one's feet.
- **Coders that push their own branches and open their own pull requests.** The bump guide wants one pull request, and pushing stays with the one session whose limits `.claude/settings.json` was written for.
- **One `target/` for all worktrees** (a shared `CARGO_TARGET_DIR`, or the worktree setting that links folders). Cargo locks the folder, so builds would wait on each other, and the main checkout's `target/` holds `target/dod-run` and the dev vault key, which no coder may reach.
- **The first prompt as an argument of `claude`,** not a line sent afterwards. Claude Code's documentation doesn't show it together with `--agent`, and a line sent with `hc send` is refused when the pane is blocked, which is the behaviour wanted here.
- **A hook on a pane session's shell that refuses `git push` and `gh`.** It would enforce more than a rule on a command's text does. ADR-0025 removed the last hook for the cost of keeping a shell scanner right; if a coder ever pushes, this is the first thing to add.
