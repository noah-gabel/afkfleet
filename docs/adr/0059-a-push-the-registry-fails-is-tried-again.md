# 0059. A push the registry fails is tried again; v0.4.0 is never released

- **Status:** Accepted. Decided under ADR-0025
- **Date:** 2026-12-22
- **Related:** [ADR-0022](0022-deployment-and-phase-12-refinements.md) (S22, U31: the release workflow and its push jobs), [ADR-0047](0047-the-releases-indexes-without-annotations.md) (v0.2.0, the other release that failed after a push), [ADR-0025](0025-a-simpler-workflow.md); `scripts/release.mjs`, `docs/releasing.md`

## Context
v0.4.0's release run failed in `push (arm64)`. The guard, both builds with their tests, the installer and `push (amd64)` were green. The job loaded both tested images, logged in, pushed the server's image, and 4.5 s later the agent's push ended:

```
pushed ghcr.io/<owner>/afkfleet-server:0.4.0-arm64@sha256:09fff156…
release push: refused: pushing ghcr.io/<owner>/afkfleet-agent:0.4.0-arm64 failed: unknown blob
```

`merge`, `bundle` and `release` were skipped. The registry holds `afkfleet-server:0.4.0-arm64`, `afkfleet-server:0.4.0-amd64` and `afkfleet-agent:0.4.0-amd64`, no `afkfleet-agent:0.4.0-arm64`, no index and no draft release.

**What is known.** `unknown blob` is the registry's answer to `docker push`, not a check of ours. Nothing on the push path changed since v0.3.0, whose run passed: `release.mjs`'s push and the workflow's push job are the same, and the amd64 job ran the same script against the same registry in the same minute. The pushed manifest is a Docker one, as before, so the runner's Docker stores images as it did. The runner image was `ubuntu-24.04-arm` 20261213.212.1 (v0.3.0's was 20261122.193.1).

**What isn't.** Which blob the registry didn't know, and at which request: `release.mjs` kept `docker push`'s error line and threw its other lines away. Both images share their base's layers, and `docker push` asks a registry to take a layer over from the repository it pushed a moment before, so that request is the likely one; the log can't show it.

**Why the run can't be finished.** The push step refuses when any of its tags exists (a release never overwrites a tag), and that job's first tag does. A re-run of the job stops there. `docs/releasing.md` already orders what follows a push that failed halfway: the tag stays, and the next patch version is the release.

**Why a new tag alone isn't enough.** Nothing of ours caused the failure, so a version bump with no change runs the same single `docker push` against the same registry. Each failure of this kind costs a version number and a release run of an hour or two.

## Decisions

### P1. A failed push is tried again, at most three times, while its tag is still absent
`release.mjs push` pushes each image with `pushImage`: `docker push`, and on a failure a look at the tag (`docker buildx imagetools inspect`, the check it makes before the first push), a pause of ten seconds, and the next try. After the third failure it refuses with the last error.

- **Never over a tag.** A failed push usually leaves layers and no manifest, so the tag is absent and the next try pushes the same image, by the same recorded ID, to the same free tag. If the tag exists after a failed push (the registry took the manifest and the answer was lost), or can't be checked, the step refuses at once and pushes nothing more: the rule that nothing is ever overwritten is the one it had, checked once more before every further try.
- **Bounded.** Three tries and two pauses of ten seconds per image, far inside the push job's 30 minutes. A registry that is down still fails the job, in under a minute more than before.
- **In the script, not the workflow.** The push jobs check out `release.mjs` alone and run nothing else of the repository, so the retry needs no new action and no new step in the jobs that hold the registry token.
- **The pause blocks** (`Atomics.wait`): the script's steps are synchronous and nothing else runs meanwhile. Tests hand in a stand-in that records each pause and takes no time.

### P2. A failed push leaves docker's own lines in the log
Each failure prints `push <n> of 3 of <reference> failed: <docker's error>` and the last 40 lines `docker push` wrote, which name each layer and what happened to it (pushed, already there, or taken over from another repository). They hold layer digests and repository names, nothing secret. The next failure of this kind shows which request the registry failed.

### P3. v0.4.0 is never released; v0.4.1 is
As for v0.2.0 (ADR-0047, D3): v0.4.0's tag stays where it was pushed, nothing is released from it, and its three per-architecture images stay in the registry, in no index. v0.4.1 carries v0.4.0's code with P1 and P2, which change `scripts/release.mjs` alone: no crate, no image content, no file a host runs and no part of the app differs. So v0.4.1 is the release after v0.3.0, the runbook and the notes name it, and the stack test's last release stays v0.3.0.

### Not done: a re-run that takes over a half-finished push
A push job that pushed its first image and failed its second three times still ends as v0.4.0's did. The step could instead accept an existing tag whose image is exactly the recorded one and go on with the rest, so **Re-run failed jobs** would finish the release. That changes what ADR-0022 set (a re-run of a push job that pushed is refused), on the path that holds the registry token, to save a version number in a case P1 already makes rare. It's left for the day it happens again, as a decision of its own.

## As built
- **Red first:** three new tests in `scripts/release.test.mjs` failed against the old step, the first with the release's own error: `release push: refused: pushing ghcr.io/owner/afkfleet-agent:0.2.0-arm64 failed: unknown blob`.
- **The tests:** a push that fails once is tried again after one pause, with a look at the tag between, and its digests are recorded; three failures refuse with the last error, after two pauses, and write no digests file; a tag that exists after a failed push, and one that can't be checked, each end the step after that one push.
- **The rehearsal is unchanged** (`just release-images-check`, ADR-0047, R1): it runs the same `release.mjs push` against its own registry, where no push fails, so it shows the path with no failure still works on the runner.

## Consequences
- A single failed answer from the registry no longer ends a release.
- The cause on the registry's side isn't found. If it comes back three times in a row, the job fails as before, and its log then says more.
- No security control is weaker: no tag is overwritten, no check is skipped, and no job gets a new permission, action or secret.
