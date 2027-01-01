// Whether a Bedrock bot can do it, read from what it does (D8-9): a script that writes on a sign or opens an
// anvil can't be done. Whatever else is "not known" until a Bedrock bot of this fleet has done it (D8-10).
import type { JobFit } from "../shared/world/bedrock";
import type { Made } from "./types";

export function fitOfMade(made: Made, hasRun = false): JobFit {
  const text = made.does === "script" ? made.script.replace(/\/\/[^\n]*/g, "") : "";
  const steps = [...made.steps.join, ...made.steps.online, ...made.steps.respawn];
  if (made.does === "script" && (/\bsign\./.test(text) || /\bfn on_sign_open/.test(text))) {
    return {
      is: "not",
      needs: "It writes on a sign, and a Bedrock bot can't write on signs in this version.",
    };
  }
  if (/\bmenu\.(?:rename|select_trade|button)\b/.test(text)) {
    return {
      is: "not",
      needs: "It uses an anvil, a villager or another window a Bedrock bot can't open.",
    };
  }
  if (hasRun) {
    return { is: "works", how: "A Bedrock bot of this fleet has done it." };
  }
  const presses =
    /\bmouse\.(?:left|right)\./.test(text) ||
    (made.does === "steps" && steps.some(({ does }) => ["use", "hold", "attack"].includes(does)));
  if (/\bmenu\./.test(text)) {
    return {
      is: "unknown",
      why: "It opens a chest menu, which a Bedrock bot can do. But nobody has tried it with one yet.",
    };
  }
  return presses
    ? {
        is: "unknown",
        why: "It presses whatever is in front of the bot. Nobody can tell before it runs whether that opens a window a Bedrock bot can't.",
      }
    : {
        is: "unknown",
        why: "It opens no window. But nobody has tried it with a Bedrock bot yet.",
      };
}
