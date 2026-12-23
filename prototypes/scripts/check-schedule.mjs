// Proves the payout's schedule on the days that go wrong elsewhere: the two on which the clocks change, a
// zone without summer time, and zones east and west of the PC's. It runs the prototype's own module
// (src/shared/world/schedule.ts), which node reads as it is.
//
//   node scripts/check-schedule.mjs
//
// It runs the cases once for each of a few zones a PC may be in, since none may depend on that.
import { spawnSync } from "node:child_process";
import process from "node:process";
import { fileURLToPath } from "node:url";

const PCS = ["Europe/Berlin", "America/New_York", "Asia/Tokyo", "UTC"];
if (process.env.TZ === undefined || process.env.CASES_OF === undefined) {
  let failed = 0;
  for (const zone of PCS) {
    const { status, stdout, stderr } = spawnSync(
      process.execPath,
      [fileURLToPath(import.meta.url)],
      { env: { ...process.env, TZ: zone, CASES_OF: zone }, encoding: "utf8" },
    );
    process.stdout.write(`\nA PC in ${zone}\n${stdout}${stderr}`);
    failed += status === 0 ? 0 : 1;
  }
  process.stdout.write(failed === 0 ? "\nAll cases hold.\n" : `\n${failed} PCs with a failure.\n`);
  process.exit(failed === 0 ? 0 : 1);
}

const { awayWords, clockAt, dayIn, isMoved, momentAt, momentWords, nextRun, PC_ZONE, wallAt } =
  await import("../src/shared/world/schedule.ts");

const day = (text) => Date.parse(`${text}T00:00:00Z`) / 86_400_000;
const plan = (hour, minute, zone, more = {}) => ({
  days: "every",
  apart: 1,
  since: 0,
  chosen: [0],
  at: { hour, minute, zone },
  ...more,
});
/** The next `many` times of `schedule` after `from`, in UTC. */
function runs(schedule, from, many) {
  const found = [];
  let after = Date.parse(from);
  for (let left = many; left > 0; left -= 1) {
    after = nextRun(schedule, after);
    found.push(new Date(after).toISOString().replace(":00.000Z", "Z"));
  }
  return found;
}

let wrong = 0;
function check(name, got, wanted) {
  const good = JSON.stringify(got) === JSON.stringify(wanted);
  wrong += good ? 0 : 1;
  process.stdout.write(`  ${good ? "ok  " : "FAIL"} ${name}\n       ${[got].flat().join("  ")}\n`);
  if (!good) {
    process.stdout.write(`       wanted: ${[wanted].flat().join("  ")}\n`);
  }
}

check("the PC's zone is read from the browser", PC_ZONE, process.env.CASES_OF);

// Berlin, the last Sunday of March: 02:00 becomes 03:00, so 02:30 doesn't exist.
check(
  "Berlin, daily 02:30 over 28 March 2027: at 03:00 summer time (01:00 UTC), once",
  runs(plan(2, 30, "Europe/Berlin"), "2027-03-26T12:00:00Z", 4),
  ["2027-03-27T01:30Z", "2027-03-28T01:00Z", "2027-03-29T00:30Z", "2027-03-30T00:30Z"],
);
check(
  "… and it says so: the time it comes at isn't the one that was set",
  [
    momentWords(Date.parse("2027-03-28T01:00:00Z"), "Europe/Berlin"),
    isMoved(Date.parse("2027-03-28T01:00:00Z"), plan(2, 30, "Europe/Berlin").at),
    isMoved(Date.parse("2027-03-29T00:30:00Z"), plan(2, 30, "Europe/Berlin").at),
  ],
  ["Sunday 28 Mar, 03:00", true, false],
);
// Berlin, the last Sunday of October: 03:00 becomes 02:00, so 02:30 comes twice.
check(
  "Berlin, daily 02:30 over 31 October 2027: the first 02:30 (00:30 UTC), and not the second",
  runs(plan(2, 30, "Europe/Berlin"), "2027-10-29T12:00:00Z", 4),
  ["2027-10-30T00:30Z", "2027-10-31T00:30Z", "2027-11-01T01:30Z", "2027-11-02T01:30Z"],
);
check(
  "Berlin, daily 18:00 over both: 18:00 there on every day, another hour in UTC",
  [
    ...runs(plan(18, 0, "Europe/Berlin"), "2027-03-27T12:00:00Z", 2),
    ...runs(plan(18, 0, "Europe/Berlin"), "2027-10-30T12:00:00Z", 2),
  ],
  ["2027-03-27T17:00Z", "2027-03-28T16:00Z", "2027-10-30T16:00Z", "2027-10-31T17:00Z"],
);
check(
  "Tokyo has no summer time: daily 02:30 is 17:30 UTC in March and in October",
  [
    ...runs(plan(2, 30, "Asia/Tokyo"), "2027-03-27T00:00:00Z", 2),
    ...runs(plan(2, 30, "Asia/Tokyo"), "2027-10-30T00:00:00Z", 2),
  ],
  ["2027-03-27T17:30Z", "2027-03-28T17:30Z", "2027-10-30T17:30Z", "2027-10-31T17:30Z"],
);
check(
  "Kolkata, east, half an hour off: daily 08:00 is 02:30 UTC",
  runs(plan(8, 0, "Asia/Kolkata"), "2026-12-23T13:32:00Z", 2),
  ["2026-12-24T02:30Z", "2026-12-25T02:30Z"],
);
check(
  "New York, west, changes on another Sunday: 02:30 on 14 March 2027 comes at 03:00 (07:00 UTC)",
  runs(plan(2, 30, "America/New_York"), "2027-03-13T12:00:00Z", 2),
  ["2027-03-14T07:00Z", "2027-03-15T06:30Z"],
);
check(
  "Lord Howe changes by half an hour: 02:15 on 3 October 2027 comes at 02:30 (15:30 UTC)",
  runs(plan(2, 15, "Australia/Lord_Howe"), "2027-10-02T00:00:00Z", 2),
  ["2027-10-02T15:30Z", "2027-10-03T15:15Z"],
);
check(
  "every 2 days, set on Wednesday 23 December: Friday, Sunday, Tuesday",
  runs(
    plan(18, 0, "Europe/Berlin", { days: "apart", apart: 2, since: day("2026-12-23") }),
    "2026-12-23T13:32:00Z",
    3,
  ),
  ["2026-12-25T17:00Z", "2026-12-27T17:00Z", "2026-12-29T17:00Z"],
);
check(
  "every 2 days over the end of March keeps its days",
  runs(
    plan(2, 30, "Europe/Berlin", { days: "apart", apart: 2, since: day("2027-03-26") }),
    "2027-03-26T12:00:00Z",
    2,
  ),
  ["2027-03-28T01:00Z", "2027-03-30T00:30Z"],
);
check(
  "Mondays and Fridays at 08:30",
  runs(plan(8, 30, "Europe/Berlin", { days: "chosen", chosen: [0, 4] }), "2026-12-23T13:32:00Z", 3),
  ["2026-12-25T07:30Z", "2026-12-28T07:30Z", "2027-01-01T07:30Z"],
);
const friday = Date.parse("2026-12-25T17:00:00Z");
const wednesday = Date.parse("2026-12-23T13:32:00Z");
check(
  "in plain words",
  [
    `${momentWords(friday, "Europe/Berlin")}, ${awayWords(friday, wednesday, "Europe/Berlin")}`,
    `${momentWords(friday, "America/New_York")}, ${awayWords(friday, wednesday, "America/New_York")}`,
    `${momentWords(friday, "Asia/Tokyo")}, ${awayWords(friday, wednesday, "Asia/Tokyo")}`,
  ],
  [
    "Friday 25 Dec, 18:00, in 2 days",
    "Friday 25 Dec, 12:00, in 2 days",
    "Saturday 26 Dec, 02:00, in 3 days",
  ],
);
// The fake world's clock is what the PC's clock shows, and comes back to itself through real moments.
const back = [0, 52_320, 86_400, 95 * 86_400 + 9 * 3_600].map((clock) => clockAt(momentAt(clock)));
check("the world's clock, there and back", back, [0, 52_320, 86_400, 95 * 86_400 + 9 * 3_600]);
check(
  "14:32 on the world's clock is 14:32 on this PC",
  new Date(wallAt(momentAt(52_320), PC_ZONE)).toISOString(),
  "2026-12-23T14:32:00.000Z",
);
check(
  "a day in Tokyo begins while New York still has the one before",
  dayIn(Date.parse("2026-12-23T20:00:00Z"), "Asia/Tokyo") -
    dayIn(Date.parse("2026-12-23T20:00:00Z"), "America/New_York"),
  1,
);
process.exit(wrong === 0 ? 0 : 1);
