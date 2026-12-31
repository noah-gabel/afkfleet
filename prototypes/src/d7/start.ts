// The fake fleet D7 starts with, the same in its three options and both ways of playing: D4's, seen by the
// fleet's Owner. BerryBot stands on its spot and sells, and Fieldmouse stands six blocks behind it.
import { startPage } from "../d4/start";
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import type { Edition, World } from "../shared/world/types";
import { freshView, PLAYED } from "../shared/world/viewing";

/** The Admin of the other topics' data whose Member's bot isn't needed here. */
const NOT_HERE = "KelpBot";
/** What's wrong with a bot whose machine is off, without the machine's name: it means nothing to a Member. */
const MACHINE_GONE =
  "The computer in the fleet that keeps it online went offline at 09:41. The bot goes on by itself when that's back.";

/** `edition`: BerryBot's, and its account's. */
export function startView(edition: Edition = "java"): World {
  const page = startPage("admin", "member");
  return {
    ...page,
    bots: page.bots
      .filter(({ name }) => name !== NOT_HERE)
      .map((bot) => ({
        ...bot,
        gives: true,
        ...(bot.name === PLAYED ? { edition } : {}),
        ...(bot.agent === "agent-2" && bot.problem !== null ? { problem: MACHINE_GONE } : {}),
      })),
    people: page.people.map((one) =>
      one.name === "alex"
        ? { ...one, role: "Owner" }
        : one.name === "sam"
          ? { ...one, role: "Admin", bots: "Owns Miner_2" }
          : one,
    ),
    accounts: page.accounts.map((one) => (one.name === PLAYED ? { ...one, edition } : one)),
    events: page.events.filter(({ bot }) => bot !== NOT_HERE),
    setup:
      page.setup === null
        ? null
        : {
            ...page.setup,
            role: "Owner",
            // The friends' file has none of the game's textures, and says what the real app says without them.
            ...(HAS_TEXTURES ? {} : { pictures: "declined", picturesVersion: null }),
          },
    view: freshView(),
  };
}
