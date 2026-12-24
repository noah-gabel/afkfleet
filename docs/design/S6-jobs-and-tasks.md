# S6: one main job, background tasks and quick actions on one bot

The one-page answer of the design track's spike, for [D3](D3-modes.md). The spike ran the real script engine (`fleet-script`) against a simulated bot and server, with an arbiter between them that lets one script at a time have the bot. Nothing of it ships. Its code (`spikes/s6-jobs/`), its timeline page and its table of numbers are on the design track's local branch; the file names below are the spike's.

- **Date:** 2026-12-23
- **Tested:** nine cases, each in four variants, and each rule with what goes wrong without it (27 tests).

**V1:** a pause looks like a short disconnect to the job; no engine change. **V2:** jobs and tasks have hooks for it, and a task says when it's finished.

## The answer

**It works. Build V2, let a job's timers stand still during a pause, and start with one lease.**

1. **An instance for each script?** Yes. In all nine cases and four variants no two scripts had the same thing at once, and none tried to act without its turn. (One rule allows an exception: V1 with two leases drops the "let go of everything" the engine puts before each `on_join`.) In two hours all 24 sales and 4 payouts happened, and the farm's button was down again within 50 ms of every resume.
2. **What does a job's author see?** In V1, `on_join(false)` at every resume, which goes wrong in three ways:
   - A job that types `/home` at its join types it at every pause too: 13 times in an hour instead of once.
   - Its timers start over: a ten-minute timer never fires beside a sale every five minutes (0 times in two hours; 11 in V2).
   - "Finished" is guessed from "waits for nothing". A sale that keeps no timer is ended before its menu opens: ten of ten sold nothing and counted as finished.

   In V2 a job gets `on_pause()` and `on_resume()` and **needs neither**: without them the runtime puts back the slot, the look and what was held. V1's farm, unchanged, does exactly as well that way. A task gets `on_run()`, `task.done()` and `task.fail("why")`.
3. **One lease or two?** Both pass everything. Two save the farm 1.8 s in two hours. They matter for something that asks often: a balance check every minute costs the farm 0.38 % with one lease, one every ten seconds 2.3 %, and nothing with two.
4. **The awkward cases?** See the table.
5. **The cost?**
   - **Waiting:** usually none; 4.6 s at most in the two hours, 3.5 s behind a sale. The bound is the time limit of what runs first, or 30 s behind a job that never closes its screen.
   - **The farm's time:** 112 s of two hours (1.55 %). The one script by hand loses 110 s.
   - **Hooks:** under 0.2 ms at the longest (release build) and 465 operations; the limits are 5 ms and 10,000.
   - **Lines:** farm, sell, pay out and eat are 99 (V1) or 117 (V2), in four files that don't know each other. The one script is 122 and arbitrates by hand.
   - **The engine:** 3 hooks, 2 calls and a way to move timers; see the last table.

## The cases, and the rule for each

| Case | Rule |
|---|---|
| Due while another has a screen | It waits for the safe point: no screen, no click without its fate, no open reply window, no command on its way out. Then it starts without waking the farm in between. |
| The server never answers | A task whose reply window ran out and that waits for nothing else ends at once, with "the server didn't answer /balance in time": 5 s lost, not its limit of 30. Everything else ends at its limit. |
| Kicked, or dead, in the middle | The turn is cut and runs again 5 s after the bot is back. A task that asks the server before it acts is safe: a payout cut right after it paid, paid once. |
| Clicked again and again | One waits, the next is refused at once: "already waiting". A schedule that's due twice also waits once. |
| A screen nobody asked for | Whoever has the hands is told: Check balance with one lease, the farm with two. For a script without `on_menu_open` it's closed. |
| Two due in the same moment | Clicks first, then who asked first, then the list's order. In 60 rounds neither starved; the longest wait was 3.0 s. |
| A person plays | They wait 5 s at most, then a running task is cut. All scripts stand still. What came due runs once, then the job goes on. |
| A job's timers at the return | **They stand still,** and are due as much later as the pause was long. If all fire at once, two timers half a minute apart fall into one moment and never come apart: the farm never looked at its second row again (11 looks refused). |

**Two rules I hadn't expected,** each with a test that turns it off:

- **A resume waits until the hands are past every limit** (0.5 s at most). A button pressed sooner is refused, and the farm stands idle.
- **A screen closed for a job is a short pause.** Today's engine closes it and presses again at once, and if that's refused the button stays up (`Turn::press_again` says so). So a screen that opens within half a second of a press can stop a farm today.

## What speaks against it

- **V2 needs API level 4:** tasks don't run on an agent that isn't updated.
- **A task that forgets `task.done()` keeps the bot until its limit.** V2's hanging sale cost 60 s; V1's brought its own 10 s timer. A window for a screen, `menu.expect(ms)`, would close that gap.
- **"Every ten minutes" becomes ten minutes of the job's own time,** not the clock's.
- **One lease interrupts the job for every chat errand.** If the bot's page should show a balance that refreshes by itself, or jobs mine (a pause starts the block again), build two at once. In the arbiter that's one `match`; what it adds is that every script must say what it needs.
- **Nothing here protects the job from its tasks:** two that are always due left the farm nothing. The smallest interval a person may set has to.

## What the real one needs

| Where | What |
|---|---|
| `fleet-core::script` | `Hook` and `HookEvent`: `Run`, `Pause`, `Resume`. `ScriptApiLevel::V4`. A pure module with the decisions of `src/arbiter.rs`: `Needs`, `Schedule`, `Ask`, `Turn`, `TurnEnd` (finished, failed, stopped, interrupted). |
| `fleet-script` | An object `task` with `done()` and `fail(why)`, handed out in `Ran`. `Timers::shift(by)`, called at a resume. Without an `on_resume`, what was held is pressed again. `press_again` waits for the limit instead of giving up. Perhaps `menu.expect(ms)`. |
| `fleet-runtime::script` | The arbiter lives in `ScriptRunner`, so one task still talks to the session. `ScriptSlot` holds an instance and chat windows for the job and each task; the limiter stays the bot's. `life()` hands an event to its owner, `perform()` drops what isn't the owner's. A command `run(action)` answers *next*, *waits for …* or *already waiting*. |
| Events to the app | `ScriptEvent::Activity { who, since, job_paused, waiting }` at every change and every join, and `ScriptEvent::TurnEnded { who, how, why }`; `Status` and `Log` say which script they're about. That's enough for "Paying out… the farm is paused". Each needs its message in `agent.proto`, a DTO and its place in the server's ingest. |

That's 3 hooks, 2 calls (3 with `menu.expect`), about 8 types, 2 events and 1 command. The spike's arbiter is about 1,000 lines without tests, part of it modelling; my estimate for the real one is 600 to 800, plus tests.

**How V2 is modelled here:** the hooks are timers named `s6:run`, `s6:pause` and `s6:resume`; the calls are the log lines `s6:done` and `s6:failed …`. A job's timers stand still because its clock does (`src/limits.rs`). The real change moves the timers: a slow clock would break `clock.local`.

## Not tested

- A real server: lag, game ticks, a real click's fate. The simulated one answers within a quarter of a second, or never.
- The real `ScriptRunner`: many bots, Stop or a changed mode in the middle of a turn, an agent that restarts.
- A job that mines, rides or writes signs; `on_world_change`; a job that reads chat beside a task that uses it.
- Reading a script's needs off the API objects it names, instead of asking its author.
- The one script by hand in the awkward cases: only its two quiet hours are compared.
- Who may click a quick action, and how often.
