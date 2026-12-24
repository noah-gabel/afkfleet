// What a waiting job, or a payout whose answer nobody knew, met on the server in the place of a value: it's
// offered right where the value is put right, to be taken with one press.
import { useComing } from "../shared/motion/useComing";
import { Button } from "../shared/ui";
import { type DetailKey, detailOf, type Picked } from "../shared/world/presets";
import { heldOn } from "../shared/world/servers";
import type { Bot } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Value } from "./Value";
import { presetsOf } from "./words";

export function SeenInstead({
  of,
  value,
  isOf,
  onUse,
}: {
  of: DetailKey;
  /** What's filled in now. */
  value: string;
  /** Whether a bot goes by the preset the value belongs to. */
  isOf: (bot: Bot, picks: Readonly<Record<string, Picked>>) => boolean;
  onUse: (value: string) => void;
}) {
  const { world } = useWorld();
  const { picks, real } = presetsOf(world);
  const held = heldOn(world, (bot) => isOf(bot, picks)).find((one) => one.key === of);
  const unsure =
    of === "paid"
      ? world.bots.find((bot) => isOf(bot, picks) && bot.turns?.unsure != null)
      : undefined;
  const bot = held?.bot ?? unsure;
  const sees = held?.sees ?? (unsure === undefined ? "" : real[unsure.server].paid);
  return bot === undefined || value === sees ? null : (
    <Offer key={sees} of={of} bot={bot} sees={sees} onUse={() => onUse(sees)} />
  );
}

function Offer({
  of,
  bot,
  sees,
  onUse,
}: {
  of: DetailKey;
  bot: Bot;
  sees: string;
  onUse: () => void;
}) {
  const coming = useComing<HTMLDivElement>();
  const { kind } = detailOf(of);
  // A command the server doesn't know says nothing about the one it does.
  const isCommand = kind === "command";
  return (
    <div
      ref={coming}
      data-name="seen-instead"
      className="relative flex flex-wrap items-center gap-x-3 gap-y-1.5 surface-alert"
    >
      <p className="min-w-0 flex-1 basis-44">
        {isCommand ? (
          `The server told ${bot.name}: “Unknown command”.`
        ) : (
          <>
            {bot.name} sees <Value of={of} value={sees} /> there.
          </>
        )}
      </p>
      {isCommand ? null : (
        <Button data-name="use-that" variant="outline" size="sm" onClick={onUse}>
          {kind === "pattern" ? "Use that, with blanks" : "Use that"}
        </Button>
      )}
    </div>
  );
}
