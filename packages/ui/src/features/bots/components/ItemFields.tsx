// An item as the server names it, every field on a line of its own (Plan.md P16.20, P18.7): its
// identifier and count, its name, its lore, a potion's kind, its enchantments and the uses it has
// left. Its texts are the Minecraft server's, cleaned on their way and shown as plain text.
import { cn } from "cn";

import type { BotScreenItem } from "../../../generated/BotScreenItem";
import { enchantmentsLine, itemLine, potionLine, usesLeft } from "../texts";

/** `item`; `maxUses` are the uses it has when new, and `faded` shows all of it muted. */
export function ItemFields({
  item,
  maxUses,
  faded = false,
}: {
  item: BotScreenItem;
  maxUses?: number | undefined;
  faded?: boolean;
}) {
  const tone = faded ? "text-muted-foreground" : undefined;
  return (
    <>
      <p className={cn("font-mono text-sm break-words", tone)}>{itemLine(item.id, item.count)}</p>
      <p className={cn("text-sm break-words", tone)}>{item.name}</p>
      {item.lore.length === 0 ? null : (
        <p className="text-sm break-words whitespace-pre-line text-muted-foreground">
          {item.lore.join("\n")}
        </p>
      )}
      {item.potion === undefined ? null : (
        <p className={cn("font-mono text-xs break-words", tone)}>{potionLine(item.potion)}</p>
      )}
      {item.enchantments.length === 0 ? null : (
        <p className={cn("font-mono text-xs break-words", tone)}>
          {enchantmentsLine(false, item.enchantments)}
        </p>
      )}
      {item.stored_enchantments.length === 0 ? null : (
        <p className={cn("font-mono text-xs break-words", tone)}>
          {enchantmentsLine(true, item.stored_enchantments)}
        </p>
      )}
      {item.durability === undefined ? null : (
        <p className="text-xs text-muted-foreground">{usesLeft(item.durability, maxUses)}</p>
      )}
    </>
  );
}
