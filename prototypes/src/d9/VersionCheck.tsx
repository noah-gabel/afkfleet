// Whether a server runs the Minecraft version the bots speak, in a word.
import { cx } from "../shared/ui";
import { botsVersion, serverOf, versionOf } from "../shared/world/jobs";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";

export function VersionCheck({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const version = versionOf(serverOf(server), world);
  const matches = version === botsVersion(world);
  return (
    <span
      data-name="version-check"
      className={cx("text-note", matches ? "text-muted-foreground" : "tone-warning tone-word")}
    >
      {matches
        ? `Minecraft ${version}, matches your bots`
        : `Runs Minecraft ${version}, your bots run ${botsVersion(world)}`}
    </span>
  );
}
