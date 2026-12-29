// "Use current position", wherever that's offered: where the bot stands now becomes the spot of its job.
import { postHere } from "../../shared/world/post";
import type { Bot } from "../../shared/world/types";
import { useSetup } from "../shared/useSetup";

/** Null for a job that has no spot. */
export function useSpotHere(bot: Bot): (() => void) | null {
  const [setup, change] = useSetup(bot, "a");
  const { turns } = bot;
  const { job } = setup;
  const post = turns?.plan.post;
  return turns === null || post === undefined || job === "afk"
    ? null
    : () =>
        change(
          {
            ...setup,
            [job]: {
              ...setup[job],
              spot: {
                ...post,
                ...postHere(turns, post.block),
                room: post.room,
                waitS: post.waitS,
              },
            },
          },
          { phrase: `set a new spot for ${bot.name}` },
        );
}
