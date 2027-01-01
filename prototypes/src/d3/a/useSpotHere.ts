// "Use current position", wherever that's offered: where the bot stands now becomes the spot of its job.
import { postHere } from "../../shared/world/post";
import type { Post } from "../../shared/world/turnTypes";
import type { Bot } from "../../shared/world/types";
import { useSetup } from "../shared/useSetup";
import { withSetting } from "./declared";

/** Null for a job that has no spot. */
export function useSpotHere(bot: Bot): (() => void) | null {
  const [setup, change] = useSetup(bot);
  const { turns } = bot;
  const { job } = setup;
  const post = turns?.plan.post;
  return turns === null || post === undefined || job === "afk"
    ? null
    : () =>
        change(
          withSetting(setup, job, "spot", {
            ...post,
            ...postHere(turns, post.block),
            room: post.room,
            waitS: post.waitS,
          } satisfies Post),
          { phrase: `set a new spot for ${bot.name}` },
        );
}
