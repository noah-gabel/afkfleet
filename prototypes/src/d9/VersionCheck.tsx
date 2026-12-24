// Whether a server runs the Minecraft version the bots speak, in a word.
import { cx } from "../shared/ui";
import { BOTS_VERSION, serverOf } from "../shared/world/jobs";
import type { ServerId } from "../shared/world/types";

export function VersionCheck({ server }: { server: ServerId }) {
  const { version } = serverOf(server);
  const matches = version === BOTS_VERSION;
  return (
    <span
      data-name="version-check"
      className={cx("text-note", matches ? "text-muted-foreground" : "tone-warning tone-word")}
    >
      {matches
        ? `Minecraft ${version}, matches your bots`
        : `Runs Minecraft ${version}, your bots run ${BOTS_VERSION}`}
    </span>
  );
}
