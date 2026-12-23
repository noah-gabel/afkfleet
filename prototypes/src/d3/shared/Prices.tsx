// What goes to auction: each item with its price, for up to 64 of it together. A first price is what
// the shop would pay for them, so nothing starts at zero.
import { PlusIcon, XIcon } from "lucide-react";
import { useState } from "react";
import { count } from "../../shared/format";
import { ItemIcon } from "../../shared/icons";
import { Button, Rows } from "../../shared/ui";
import { countOf, knownItem, priceOf } from "../../shared/world/items";
import type { Bot } from "../../shared/world/types";
import { AmountField } from "./fields";
import { ItemWindow } from "./ItemPicker";

type Prices = Readonly<Record<string, number>>;

export function PriceList({
  bot,
  prices,
  onChange,
}: {
  bot: Bot;
  prices: Prices;
  onChange: (prices: Prices) => void;
}) {
  const [picking, setPicking] = useState(false);
  const names = Object.keys(prices);
  return (
    <div className="flex flex-col gap-2">
      {names.length === 0 ? null : (
        <Rows>
          {names.map((name) => (
            <li data-name="price-row" key={name} className="flex items-center gap-2.5 px-3 py-2">
              <ItemIcon name={knownItem(name)?.icon ?? "paper"} className="size-6 shrink-0" />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="truncate">{name}</span>
                <span className="text-[0.8rem] text-muted-foreground">
                  it has {count(countOf(bot.slots, name))}
                </span>
              </span>
              <AmountField
                label={`Price of up to 64 ${name.toLowerCase()}`}
                hideLabel
                value={prices[name] ?? 0}
                onChange={(price) => onChange({ ...prices, [name]: price })}
              />
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={`Leave out ${name}`}
                onClick={() => {
                  const { [name]: _gone, ...rest } = prices;
                  onChange(rest);
                }}
              >
                <XIcon aria-hidden />
              </Button>
            </li>
          ))}
        </Rows>
      )}
      <Button
        variant={names.length === 0 ? "default" : "outline"}
        className="self-start"
        onClick={() => setPicking(true)}
      >
        <PlusIcon aria-hidden />
        {names.length === 0 ? "Pick items" : "Pick more items"}
      </Button>
      {picking ? (
        <ItemWindow
          bot={bot}
          title="What goes to auction?"
          picked={names}
          onDone={(picked) => {
            onChange(
              Object.fromEntries(picked.map((name) => [name, prices[name] ?? priceOf(name) * 64])),
            );
            setPicking(false);
          }}
        />
      ) : null}
    </div>
  );
}
