// A preset that comes with afkfleet, on a screen of its own. Everyone reads what it brings and every value;
// it's never edited itself. An admin can correct what bots read on the server, for the whole fleet, and a
// correction says who made it and has a way back (D9-1). A command can't be corrected, only suggested (D9-8),
// and how a number is read and the texts of someone else's login come with a release alone (D9-12).
import { CopyIcon, LockIcon } from "lucide-react";
import { useActivity } from "../shared/activity";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Button, Panel, ScreenHead } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import {
  type DetailGroup,
  type DetailKey,
  inWords,
  type Shipped,
  withCorrections,
} from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Differences } from "./Differences";
import { ShippedValue } from "./ShippedValue";
import { copyScreen } from "./screens";
import { Values } from "./Values";
import { VersionCheck } from "./VersionCheck";
import { WhoUses } from "./WhoUses";
import { asksWords, broughtBy, presetsOf, together, versionWords } from "./words";

export function ShippedScreen({ server, focus }: { server: ServerId; focus: DetailKey | null }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const ChatRules = useActivity()?.presets?.ChatRules;
  const { name } = serverOf(server);
  const shipped = presetsOf(world).shipped[server];
  const admin = world.persona === "admin";
  if (shipped === undefined) {
    return <ScreenHead title={`${name} has no preset`} />;
  }
  return (
    <div data-name="shipped-preset">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={`${name} preset`}>
          <Button
            data-name="make-a-copy"
            variant="outline"
            onClick={() => openServer?.(copyScreen(server))}
          >
            <CopyIcon aria-hidden />
            Make my own copy
          </Button>
        </ScreenHead>
        <div data-key="about" className="flex flex-col gap-1">
          <p>
            Brings {together(broughtBy(shipped.details))}. It applies by itself to every bot on{" "}
            {name}.
          </p>
          <p className="flex flex-wrap gap-x-3 text-note text-muted-foreground">
            <span data-name="preset-version">
              {versionWords(shipped)}. A new one comes with afkfleet.
            </span>
            <VersionCheck server={server} />
          </p>
        </div>
        {ChatRules === undefined ? null : <ChatRules server={server} />}
        {admin && shipped.asks.length > 0 ? <Asks server={server} shipped={shipped} /> : null}
        <p data-key="never-edited" data-name="never-edited" className="text-muted-foreground">
          {admin
            ? "The shipped preset is never edited itself. What your bots read on the server you can correct for the whole fleet; every correction stands beside the shipped value."
            : "The shipped preset is never edited itself. An admin can correct what bots read on the server. To change anything else, make your own copy."}
        </p>
        <Values
          details={withCorrections(shipped)}
          focus={focus}
          extra={(key) => <ShippedValue server={server} shipped={shipped} of={key} />}
          foot={(group) => <Stays of={group} admin={admin} />}
        />
        <WhoUses server={server} preset={null} />
      </Moves>
    </div>
  );
}

/** At the end of a part: what no admin can correct in it, and what there is instead. */
function Stays({ of, admin }: { of: DetailGroup; admin: boolean }) {
  const isRelease = of === "sidebar" || of === "elsewhere";
  return (
    <p
      data-name={isRelease ? "only-a-release" : "command-stays"}
      className="mt-2 flex items-start gap-1.5 text-note text-muted-foreground"
    >
      <LockIcon aria-hidden className="mt-0.5 size-3.5 shrink-0" />
      {of === "sidebar"
        ? "How a number is read changes only with a new afkfleet."
        : of === "elsewhere"
          ? "These texts change only with a new afkfleet. What an admin sets for the server itself counts beside them."
          : admin
            ? "A command can't be corrected here, but you can suggest another one. Each bot types it only once someone with Manage on it accepts."
            : "A command can't be corrected, but an admin can suggest another one. A bot types it only once someone with Manage on it accepts."}
    </p>
  );
}

/** A new version says something else about a value that was corrected, or a command that's suggested. */
function Asks({ server, shipped }: { server: ServerId; shipped: Shipped }) {
  const { act } = useWorld();
  return (
    <Panel
      name="preset-asks"
      title={`Version ${shipped.version} has its own value for ${asksWords(shipped)}`}
    >
      <p className="mb-1 text-muted-foreground">
        Until you decide, bots go on with the corrected value, and with the suggested command where
        it was accepted. What you pick counts from their next turn on.
      </p>
      <Moves as="ul" className="-mb-1 rule-y">
        {shipped.asks.map((key) => {
          const suggested = shipped.suggested[key];
          const ours = suggested ?? shipped.corrections[key];
          const keeps = `Keep the ${suggested === undefined ? "corrected value" : "suggestion"}`;
          return (
            <li key={key} data-name="preset-ask" className="flex flex-col gap-2 py-2.5">
              <Differences
                of={key}
                one={{
                  label: `${suggested === undefined ? "Corrected" : "Suggested"} by ${ours?.who ?? "an admin"}`,
                  value: ours?.text ?? "",
                }}
                other={{ label: `Version ${shipped.version}`, value: shipped.details[key] }}
              />
              <div className="flex flex-wrap gap-2">
                <Button
                  data-name="keep-correction"
                  variant="outline"
                  size="sm"
                  aria-label={`${keeps}: ${inWords(key)}`}
                  onClick={() => act({ type: "decide", server, key, takes: false })}
                >
                  {keeps}
                </Button>
                <Button
                  data-name="take-shipped"
                  variant="outline"
                  size="sm"
                  aria-label={`Take version ${shipped.version}'s: ${inWords(key)}`}
                  onClick={() => act({ type: "decide", server, key, takes: true })}
                >
                  Take version {shipped.version}'s
                </Button>
              </div>
            </li>
          );
        })}
      </Moves>
    </Panel>
  );
}
