// The edition of Minecraft an account plays (ADR-0067), as every account and every bot says it: "Java"
// and "Bedrock" alike (the maintainer's decision, 2026-12-31).
import type { Edition } from "../generated/Edition";

/** The label of an account's edition among its facts and its bot's. */
export const EDITION = "Edition";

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
