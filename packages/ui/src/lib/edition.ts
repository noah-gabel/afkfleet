// The edition of Minecraft an account plays (ADR-0067), as every account and every bot says it: "Java"
// and "Bedrock" alike (the maintainer's decision, 2026-12-31).
import type { Edition } from "../generated/Edition";

/** The label of an account's edition among its facts and its bot's. */
export const EDITION = "Edition";

/**
 * What holds of every Bedrock account until an agent can run its bot (ADR-0067, part G1, which takes
 * it away): at linking one, at approving it, and at its bot. What an admin does then about a missing
 * translator waits in docs/design/needs.md, "D8: Bedrock accounts".
 */
export const BEDROCK_NOT_YET =
  "No bot can play on a Bedrock account yet. That comes with a later version of afkfleet.";

/** What a Bedrock account is for (D8-8): where one is linked, on its page and at its bot's server. */
export const BEDROCK_SERVERS = "A Bedrock account is only for servers that allow bots.";

/** How the app names `edition`; one this version doesn't know shows as the server sent it. */
export function editionLabel(edition: Edition): string {
  switch (edition) {
    case "java":
      return "Java";
    case "bedrock":
      return "Bedrock";
    default:
      return edition;
  }
}
