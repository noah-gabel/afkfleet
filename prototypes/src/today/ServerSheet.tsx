// A server in a window of its own: what it is, which bots play there, its preset, and for an admin what's set for it
// for the whole fleet. The list beside it only says its name and how many bots it has.
import { ChevronRightIcon } from "lucide-react";
import { type ReactNode, useState } from "react";
import { Confirm } from "../d9/Confirm";
import { linesScreen, newScreen, ownScreen, shippedScreen } from "../d9/screens";
import { presetsOf } from "../d9/words";
import { useAppWindow } from "../frame/window";
import { stateOf } from "../shared/bot/state";
import { plural } from "../shared/format";
import { BotTile } from "../shared/icons";
import { Sheet } from "../shared/Sheet";
import { Block } from "../shared/screens/Block";
import { BotRow } from "../shared/screens/PersonSheet";
import { useShell } from "../shared/shell";
import { Button, Rows, StatusLine } from "../shared/ui";
import { rulesOfKind } from "../shared/world/chatRules";
import { botsVersion, serverOfPreset, versionOf } from "../shared/world/jobs";
import { setOf } from "../shared/world/room";
import type { Bot, Server } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { KicksSheet } from "./KicksSheet";
import { readNow, setNow, useNow } from "./now";
import { AddressSheet } from "./ServerAddress";
import { kicksOf } from "./servers";

export function ServerSheet({
  server,
  bots,
  isEntry,
  onClose,
}: {
  server: Server;
  bots: readonly Bot[];
  /** An admin put it there by its address. */
  isEntry: boolean;
  onClose: () => void;
}) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { note } = useAppWindow();
  const now = useNow();
  const [open, setOpen] = useState<"kicks" | "address" | null>(null);
  const [asked, setAsked] = useState(false);
  const { id, name, address, motd } = server;
  const admin = world.persona === "admin";
  const { shipped, own } = presetsOf(world);
  const presets = [
    ...(shipped[id] === undefined
      ? []
      : [{ key: "shipped", label: `${name}, comes with afkfleet`, screen: shippedScreen(id) }]),
    ...own
      .filter((one) => serverOfPreset(one).name === name && (one.owner === world.me || one.shared))
      .map((one) => ({
        key: one.id,
        label: `${one.name}, ${one.owner === world.me ? "yours" : `by ${one.owner}`}`,
        screen: ownScreen(one.id),
      })),
  ];
  const forms = rulesOfKind(setOf(world, id), "form").length;
  const kicks = kicksOf(name, now);
  const version = versionOf(server, world);
  const runs =
    version === botsVersion(world) ? (
      `Minecraft ${version}`
    ) : (
      <span className="tone-warning tone-word">
        Minecraft {version}, your bots run {botsVersion(world)}
      </span>
    );
  const facts: readonly (readonly [string, ReactNode])[] = [
    ...(address === null || address === name
      ? []
      : [
          [
            "Address",
            <span key="a" className="font-mono select-text">
              {address}
            </span>,
          ] as const,
        ]),
    ...(bots.length === 0
      ? []
      : ([
          ["Runs", runs],
          [
            "Answers in",
            <span key="p" data-name="ping">
              {world.life.pings[id]} ms
            </span>,
          ],
        ] as const)),
  ];
  return (
    <Sheet name="server-sheet" title={name} onClose={onClose}>
      {motd === "" ? null : <p>{motd}</p>}
      {facts.length === 0 ? null : (
        <dl className="grid grid-cols-[auto_1fr] items-baseline gap-x-6 gap-y-1.5">
          {facts.map(([what, is]) => (
            <div key={what} className="contents">
              <dt className="text-muted-foreground">{what}</dt>
              <dd>{is}</dd>
            </div>
          ))}
        </dl>
      )}
      <Block name="server-bots" title={admin ? "Bots here" : "Your bots here"}>
        {bots.length === 0 ? (
          <p className="text-muted-foreground">None plays here yet.</p>
        ) : (
          <Rows>
            {bots.map((bot) => (
              <BotRow key={bot.name} bot={bot.name}>
                <BotTile name={bot.name} colour={bot.tile} />
                <span className="min-w-0 flex-1 truncate font-mono font-semibold">{bot.name}</span>
                <StatusLine tone={stateOf(bot).tone} bare>
                  {stateOf(bot).word}
                </StatusLine>
              </BotRow>
            ))}
          </Rows>
        )}
      </Block>
      <Block
        name="server-presets"
        title={presets.length > 1 ? "Presets for it" : "Its preset"}
        aside={
          presets.length > 0 ? null : (
            <Button
              data-name="preset-for-it"
              variant="outline"
              size="sm"
              onClick={() => openServer(newScreen(id))}
            >
              Make one
            </Button>
          )
        }
      >
        {presets.length === 0 ? (
          <p className="text-muted-foreground">
            None. Selling, payouts and the auction need one; other jobs don't.
          </p>
        ) : (
          <Rows>
            {presets.map(({ key, label, screen }) => (
              <Way key={key} name="server-preset" onOpen={() => openServer(screen)}>
                {label}
              </Way>
            ))}
          </Rows>
        )}
      </Block>
      {admin ? (
        <Block name="server-fleet" title="Set for the whole fleet">
          <Rows>
            <Way
              name="open-kicks"
              onOpen={() => setOpen("kicks")}
              about={plural(kicks.length, "message")}
            >
              When somebody else joins
            </Way>
            <Way
              name="players-lines"
              onOpen={() => openServer(linesScreen(id))}
              about={forms === 0 ? "No form" : plural(forms, "form")}
            >
              How a player's line looks
            </Way>
          </Rows>
        </Block>
      ) : null}
      {admin && isEntry ? (
        <div className="mt-auto flex flex-wrap gap-2 rule-t pt-3">
          <Button
            data-name="change-address"
            variant="outline"
            size="sm"
            onClick={() => setOpen("address")}
          >
            Change its address
          </Button>
          <Button
            data-name="remove-server"
            variant="destructive"
            size="sm"
            onClick={() => setAsked(!asked)}
          >
            Remove it
          </Button>
          {asked ? (
            <Confirm
              name="remove-server-confirm"
              yes="Remove it"
              onNo={() => setAsked(false)}
              onYes={() => {
                setNow({ gone: [...readNow().gone, name] });
                note(`${name} is off the list.`);
                onClose();
              }}
            >
              What's set for it goes too: its bots then don't notice by its own messages that
              somebody joined with their account.
            </Confirm>
          ) : null}
        </div>
      ) : null}
      {open === "kicks" ? (
        <KicksSheet server={name} bots={bots} onClose={() => setOpen(null)} />
      ) : null}
      {open === "address" ? (
        <AddressSheet
          was={name}
          onClose={() => setOpen(null)}
          onDone={() => {
            setOpen(null);
            onClose();
          }}
        />
      ) : null}
    </Sheet>
  );
}

/** A row that leads somewhere, with what's there in two words. */
function Way({
  name,
  about,
  onOpen,
  children,
}: {
  name: string;
  about?: string;
  onOpen: () => void;
  children: ReactNode;
}) {
  return (
    <li>
      <button
        type="button"
        data-name={name}
        onClick={onOpen}
        className="flex min-h-11 w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
      >
        <span className="min-w-0 flex-1 font-semibold">{children}</span>
        {about === undefined ? null : (
          <span className="text-note text-muted-foreground">{about}</span>
        )}
        <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
      </button>
    </li>
  );
}
