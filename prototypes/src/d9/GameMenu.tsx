// A server's menu as the game shows a chest: its title over nine slots a row, with the items that are its
// buttons. Whoever fills in a preset clicks the button that's meant. The user's own file draws it on the
// game's own screen, in whole pixels; every other draws our own slots.
import { useTip } from "../frame/window";
import { useSlots } from "../shared/bot/Inventory";
import { ItemIcon } from "../shared/icons";
import { chestPicture, useScreens } from "../shared/pictures/GameText";
import { Pixels, textureOf } from "../shared/pictures/Pixels";
import { itemLook } from "../shared/world/items";
import type { MenuButton } from "../shared/world/presets";
import { Words } from "./GameSidebar";
import { moveByArrows } from "./useArrows";

export interface MenuParts {
  title: string;
  slots: readonly (MenuButton | null)[];
  /** The button that's filled in already. */
  now: string;
  /** `at`: which slot, for whoever asks for that. */
  onPick: (button: string, at?: number) => void;
}

export function GameMenu(props: MenuParts) {
  return useScreens() ? <Chest {...props} /> : <Slots {...props} />;
}

const nameOf = (button: MenuButton, title: string) => `${button.name}, a button in ${title}`;

/** Our own slots, as the inventory has them. */
function Slots({ title, slots, now, onPick }: MenuParts) {
  const tip = useTip();
  const row = useSlots();
  const first = firstOf(slots, now);
  return (
    <div data-name="game-menu" className="@container flex max-w-[26rem] flex-col gap-1.5">
      <p data-name="game-menu-title" className="font-mono font-semibold">
        {title}
      </p>
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
      <div onKeyDown={moveByArrows} className={row}>
        {slots.map((button, at) => {
          const key = `slot ${at}`;
          return button === null ? (
            <span
              key={key}
              data-name="item-slot"
              className="relative block aspect-square surface-slot-empty"
            />
          ) : (
            <button
              key={key}
              type="button"
              data-name="menu-button"
              aria-label={nameOf(button, title)}
              aria-pressed={button.name === now}
              tabIndex={at === first ? 0 : -1}
              onClick={() => onPick(button.name, at)}
              {...tip(button.name, "top")}
              className="relative flex aspect-square items-center justify-center surface-slot motion-fade hover:bg-accent aria-pressed:border-2 aria-pressed:border-primary"
            >
              <ItemIcon item={itemLook(button.item)} className="size-3/5" />
            </button>
          );
        })}
      </div>
    </div>
  );
}

const firstOf = (slots: MenuParts["slots"], now: string): number => {
  const at = slots.findIndex((one) => one !== null && one.name === now);
  return at === -1 ? slots.findIndex((one) => one !== null) : at;
};

/** The chest's screen in its own pixels: how wide it is, its head, a row, where slots begin, and its foot. */
const CHEST = { width: 176, head: 17, row: 18, left: 7, foot: 7, footAt: 215, sheet: 256 } as const;
const px = (many: number) => `calc(var(--pixel) * ${many})`;

/** The game's own screen: the head with as many rows as the menu has, and the foot under them. */
function Chest({ title, slots, now, onPick }: MenuParts) {
  const tip = useTip();
  const first = firstOf(slots, now);
  const rows = slots.length / 9;
  const height = CHEST.head + rows * CHEST.row;
  const ground = {
    backgroundImage: chestPicture(),
    backgroundSize: `${px(CHEST.sheet)} ${px(CHEST.sheet)}`,
    imageRendering: "pixelated",
    width: px(CHEST.width),
  } as const;
  return (
    <div
      data-name="game-menu"
      className="flex justify-center overflow-hidden rounded-lg bg-game-scene py-6 [--ring:var(--game-menu-ring)]"
    >
      {/* biome-ignore lint/a11y/noStaticElementInteractions: only the arrow keys between its buttons */}
      <div onKeyDown={moveByArrows} className="relative shrink-0">
        <div style={{ ...ground, height: px(height) }} />
        <div
          style={{
            ...ground,
            height: px(CHEST.foot),
            backgroundPosition: `0 calc(var(--pixel) * -${CHEST.footAt})`,
          }}
        />
        <p
          data-name="game-menu-title"
          className="absolute text-game-menu-fg"
          style={{ left: px(8), top: px(6) }}
        >
          <Words text={title} />
        </p>
        {slots.map((button, at) => {
          const key = `slot ${at}`;
          return button === null ? null : (
            <button
              key={key}
              type="button"
              data-name="menu-button"
              aria-label={nameOf(button, title)}
              aria-pressed={button.name === now}
              tabIndex={at === first ? 0 : -1}
              onClick={() => onPick(button.name, at)}
              {...tip(button.name, "top")}
              className="absolute flex items-center justify-center -outline-offset-2 hover:bg-game-menu-lit focus-visible:bg-game-menu-lit aria-pressed:bg-game-menu-lit"
              style={{
                left: px(CHEST.left + (at % 9) * CHEST.row),
                top: px(CHEST.head + Math.floor(at / 9) * CHEST.row),
                width: px(CHEST.row),
                height: px(CHEST.row),
              }}
            >
              <Pixels name={textureOf(button.item) ?? ""} side={16} />
            </button>
          );
        })}
      </div>
    </div>
  );
}
