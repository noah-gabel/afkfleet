// The screens under Servers, each as the short name the shell keeps for the way back: a preset's own
// screen, a server's details for an admin, and in option B one of a preset's own jobs.
import { type Group, JOBS, TASKS_BESIDE } from "../d3/a/declared";
import { DETAIL_KEYS, type DetailKey } from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";

export type Screen =
  | { at: "list" }
  | { at: "preset"; server: ServerId }
  /** `focus`: the value the person came for. */
  | { at: "details"; server: ServerId; focus: DetailKey | null }
  | { at: "job"; server: ServerId; group: Group };

export const presetScreen = (server: ServerId): string => server;
export const detailsScreen = (server: ServerId, focus?: DetailKey): string =>
  focus === undefined ? `${server} details` : `${server} details ${focus}`;
export const jobScreen = (server: ServerId, group: Group): string => `${server} job ${group}`;

const SERVER_IDS: readonly ServerId[] = ["hugo", "example", "creative"];
const GROUPS: readonly Group[] = [
  ...JOBS.map((job) => job.id),
  ...Object.values(TASKS_BESIDE).map((task) => task.id),
];

/** The screen named `name`; the list for none, and for a name nobody gave. */
export function readScreen(name: string | null): Screen {
  const [first, what, which] = (name ?? "").split(" ");
  const server = SERVER_IDS.find((one) => one === first);
  if (server === undefined) {
    return { at: "list" };
  }
  if (what === "details") {
    return { at: "details", server, focus: DETAIL_KEYS.find((key) => key === which) ?? null };
  }
  const group = GROUPS.find((one) => one === which);
  return what === "job" && group !== undefined
    ? { at: "job", server, group }
    : { at: "preset", server };
}
