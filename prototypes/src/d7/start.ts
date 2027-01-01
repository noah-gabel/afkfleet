// The live view in the fake fleet: BerryBot stands on its spot and sells, and Fieldmouse stands six blocks
// behind it.
import { HAS_TEXTURES } from "../shared/pictures/Pixels";
import type { World } from "../shared/world/types";
import { freshView } from "../shared/world/viewing";

/** What's wrong with a bot whose machine is off, without the machine's name: it means nothing to a Member. */
const MACHINE_GONE =
  "The computer in the fleet that keeps it online went offline at 09:41. The bot goes on by itself when that's back.";

/** `page` with a live view of every Java bot in it. */
export const withView = (page: World): World => ({
  ...page,
  bots: page.bots.map((bot) => ({
    ...bot,
    gives: true,
    ...(bot.agent === "machine-2" && bot.problem !== null ? { problem: MACHINE_GONE } : {}),
  })),
  setup:
    // The friends' file has none of the game's textures, and says what the real app says without them.
    page.setup === null || HAS_TEXTURES || page.setup.pictures === null
      ? page.setup
      : { ...page.setup, pictures: "declined", picturesVersion: null },
  view: freshView(),
});
