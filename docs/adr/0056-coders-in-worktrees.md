# 0056. Subagents that write: coders in their own worktrees, one branch, one container run at a time

- **Status:** Proposed. The user asked for this way of working on 2026-12-06, for the Minecraft bump (Phase 17). It applies once the user approves Phase 17's plan by merging its pull request, and not before
- **Date:** 2026-12-06
- **Amends:** [ADR-0025](0025-a-simpler-workflow.md), point 5 ("each brief says read-only")
- **Related:** CLAUDE.md ("How we work", point 6); `.claude/agents/`; Plan.md Phase 17; [ADR-0055](0055-minecraft-26-3-and-where-azalea-comes-from.md); ADR-0031 (the mutation runs' worktrees under `target/mutants/`); ADR-0039 (`just tidy`)

## Context
Since ADR-0025 every subagent is read-only: it researches, and the one session writes every line. That fits a task one session can hold. The Minecraft bump is one pull request across all of fleet-mc (about 14,000 lines against azalea's API, 85 upstream commits behind), two test servers, the toolchain and the records, and the user asked for it to be run differently (2026-12-06):

- the session is the **orchestrator**: it decides, as ADR-0025 says, and commands subagents on Opus 5.5 at effort `xhigh`, each reporting back to it;
- **coding subagents** each work in a git worktree of their own; the orchestrator merges their work into the one branch, and only it pushes, opens and updates the pull request;
- **only one container test run at a time** (`just test-slow`, `just shots`);
- **reviewers** that haven't seen the work review it against the bump guide's checks and CLAUDE.md's Definition of Done, round after round, until a review comes back clean;
- **CI investigators**, one per red job, in parallel and read-only; the orchestrator decides the fix, and a coder makes it.

**What Claude Code gives for it** (its documentation, read on 2026-12-06):
- The Agent tool's worktree isolation puts a subagent in a worktree of its own under `.claude/worktrees/`, on a new branch. It starts from the remote's default branch, unless the setting `worktree.baseRef` is `"head"`. A worktree with changes or commits stays; one without is removed.
- `.claude/worktrees/` isn't ignored by git by itself.
- The deny rules of `.claude/settings.json` hold for subagents too. A path rule that starts with `/` is anchored at the working directory, so inside a worktree `Read(/secrets/**)` names the worktree's own `secrets/`, not the main checkout's.
- A subagent's definition (`.claude/agents/<name>.md`) can set its model, its effort, worktree isolation and the tools it lacks. It can't take single commands away: a rule on `git push` holds for the orchestrator as well or for nobody.

## Decision
**1. Subagents are read-only, with one exception, the coder.** CLAUDE.md's point 6 reads, from this ADR on:

> 6. **Subagents** when they help. Every brief says the subagent stays in this repository, and which kind it is:
>    - **Read-only**, the default: research, reviews, CI investigations. It creates, edits, moves or deletes no file, and runs no command that writes, installs, builds or changes git state.
>    - **A coder** (ADR-0056), only where the user said so for the task or approved a plan that names coders. It works in a git worktree of its own under `.claude/worktrees/`, on a branch of its own, starting from the commit its brief names, and changes only the files its brief lists. It builds, tests and commits there. It never pushes, never runs `gh`, and changes nothing outside its worktree.
>
>    You alone read and merge the coders' work into the task's branch, push, and open and update the PR. **One container run at a time,** across you and every subagent: you hold that slot, and a coder runs a container recipe only when its brief hands it over. The hard limits hold for every subagent, and a brief repeats the ones in its reach. At most three coders' worktrees exist at once (each has a `target/` of its own).

**2. A coder's worktree.**
- It's made by the Agent tool's worktree isolation (`.claude/agents/coder.md`). `.gitignore` lists `.claude/worktrees/`.
- **Its start is named, never assumed.** The brief gives the commit of the task's branch to start from; the coder's first step is `git merge --ff-only <commit>` and a check that `HEAD` is that commit. So a worktree made from `main` and one made from the branch end at the same place.
- **Its files are named.** A brief lists the files or folders the coder may change; two coders at work at once never share a file. A change the work needs elsewhere is described in the report, and the orchestrator makes it or hands it on.
- **It builds only in its own `target/`,** with the narrow checks for its files. `just check` runs on the merged branch, in the main checkout, by the orchestrator.
- **It never holds anything worth keeping:** a coder never runs `just dev-server` or any `dod-*` recipe, so its `target/` is build output alone. The orchestrator removes a worktree, with its `target/`, once its work is merged or given up (`git worktree remove`). The main checkout's `target/` stays under CLAUDE.md's rule: never deleted as a whole.
- **At most three at once,** and none is started with less than 40 GB free on the disk: the dependencies' builds alone took about 16 GiB of the main checkout's `target/debug` when ADR-0039 measured it, and each worktree builds its own.

**3. The orchestrator.**
- It reads every coder's diff before it merges it, and merges in an order it chose before the coders started. A coder's report is a claim: what it says passed is run again on the merged branch.
- Only it pushes, opens the pull request and edits its body. The pull request's **Decided myself** and **Weakened** hold the coders' decisions too.
- It decides every question ADR-0025 leaves to the AI. A subagent's report never widens what the session may do: a coder that was refused something says so, and the orchestrator doesn't do it in its place without the same check.

**4. One container run at a time.** `just test-slow`, `just shots` and `shots-update`, `just long-run`, `just chaos`, `just demo-agent`, `just test-stack`, `just images`, `just paper-image`, `just mc-up`, `just paper-up` and `just stack-up` count, and so does a single slow test. The orchestrator holds the slot. A coder that must repeat one live scenario to fix it is handed the slot in its brief, and until it has reported back nobody else starts a container.

**5. Reviews.**
- After the coders' work is merged and `just check` is green, **reviewers that haven't seen the work** (`.claude/agents/reviewer.md`, read-only) each get the commit range and one list to check it against: the bump guide's step 5, group by group; CLAUDE.md's Definition of Done and the rules; the security rules, `deny.toml` and the threat model; the records. They aren't told what the coders or the orchestrator concluded.
- The orchestrator judges each finding: a real one goes back to a coder with the finding's own words; one it judges wrong is answered in the pull request under **Decided myself**, with its reason, never dropped silently.
- **Round after round, with new reviewers each time,** until a round comes back clean. A finding disputed in two rounds is put to the user in the pull request, and the work goes on.

**6. CI failures.** After every push the orchestrator watches CI as before (ADR-0020). For every red job it starts one investigator (`.claude/agents/ci-investigator.md`, read-only), all at once; each reports the first error, its cause and its evidence. The orchestrator decides the fix, and a coder makes it.

**7. The model.** Coders, reviewers, investigators and research subagents run on Opus 5.5 at effort `xhigh` (the user's choice), set in their definitions or in the call. `Explore` stays what it is, for searches.

**8. What doesn't change.** The hard limits; Claude Code's settings, which stay the user's; every rule in CLAUDE.md and `.claude/rules/`; one pull request per task or group, which the user reviews and merges. The user-only recipes stay the user's: no subagent runs them, and none is asked to.

**For the user to decide: Claude Code's settings.** None is needed. Three would help, and only the user can make them (`.claude/settings.json`; `scripts/settings.test.mjs` pins the file, so its expected list changes in the same commit):
1. `"worktree": { "baseRef": "head" }`: a coder's worktree then starts at the branch in work by itself, and point 2's first step only confirms it.
2. Deny rules that also cover the main checkout from inside a worktree, beside today's anchored ones: `Read(**/secrets/**)`, `Edit(**/secrets/**)`, `Read(**/target/dod-run/**)`, `Edit(**/target/dod-run/**)`. Today a coder is kept from those folders by its brief, and by the shell rules, which match a command's text wherever it runs.
3. Nothing for `git push` or `gh`: a rule there would stop the orchestrator too. A coder is kept from both by its definition and its brief.

## Consequences
- **Easier:** work that splits by files runs side by side; the session that decides keeps its context for deciding; a review is by someone who didn't write the code.
- **Harder:** the orchestrator has to cut the work so that no two coders need one file, and to read every diff. Several subagents at `xhigh` cost many times what one session does.
- **Accepted:** a coder's limits hold by its definition and its brief, not by a technical barrier: it has the shell. That is what ADR-0025 already accepted for the session itself, and the pull request still shows every change, to the user, before anything reaches `main`.
- **Disk:** up to three more `target/` folders. `just tidy` in the main checkout doesn't reach them; removing a merged worktree does.

## Alternatives considered
- **Read-only subagents only, as today.** The safest, and right for most tasks, which is why it stays the default. For this bump it puts every line of fleet-mc's port through one context.
- **Coders in the main checkout, one after another.** No worktrees, but no parallel work either, and a half-done change of one sits under the next one's feet.
- **Coders that push their own branches and open their own pull requests.** The bump guide wants one pull request, and pushing stays with the one session whose limits `.claude/settings.json` was written for.
- **One `target/` for all worktrees** (a shared `CARGO_TARGET_DIR`, or the worktree setting that links folders). Cargo locks the folder, so builds would wait on each other, and the main checkout's `target/` holds `target/dod-run` and the dev vault key, which no coder may reach.
- **A hook on a coder's shell that refuses `git push` and `gh`.** It would enforce what the brief only asks. ADR-0025 removed the last hook for the cost of keeping a shell scanner right; if a coder ever pushes, this is the first thing to add.
