// A preset's own screen, for everyone: what it brings, what it does on the person's account, its server's
// rules, its version, and which of their bots play there. It names commands and nothing else of a server's
// details; those are an admin's.
import { ChevronRightIcon } from "lucide-react";
import type { ReactNode } from "react";
import { STATE } from "../shared/bot/state";
import { count, money } from "../shared/format";
import { BotTile, ServerMark } from "../shared/icons";
import { Moves } from "../shared/motion/Moves";
import { useShell } from "../shared/shell";
import { Badge, Button, Panel, ScreenHead, StatusLine } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import { allows, hasDetails, readsOf } from "../shared/world/presets";
import { isBehind, serverFor } from "../shared/world/servers";
import type { Bot, ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { OnYourAccount } from "./Account";
import { detailsScreen, jobScreen } from "./screens";
import { usePresetToggle } from "./usePresetToggle";
import { VersionCheck } from "./VersionCheck";
import { ANYWHERE, botsOn, broughtBy, OWN_JOBS, presetsOf, together, versionWords } from "./words";

export function PresetScreen({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { name } = serverOf(server);
  const { option, servers } = presetsOf(world);
  const copy = servers[server];
  const { on, control, question } = usePresetToggle(server);
  const admin = world.persona === "admin";
  const brings = together(broughtBy(copy.details));
  return (
    <div data-name="preset">
      <Moves className="flex flex-col gap-cards">
        <ScreenHead title={`${name} preset`}>
          {admin ? (
            <Button
              data-name="open-details"
              variant="outline"
              onClick={() => openServer?.(detailsScreen(server))}
            >
              The server's details
            </Button>
          ) : null}
        </ScreenHead>
        <section
          data-name="preset-head"
          data-key="preset-head"
          aria-label={`${name} preset`}
          className="flex flex-col gap-3 surface-card pad-card"
        >
          <div className="flex items-start gap-3">
            <ServerMark id={server} size="size-11" />
            <div className="flex min-w-0 flex-1 flex-col gap-0.5">
              <span className="font-semibold">{on ? "On for you" : "Off for you"}</span>
              <span>
                {hasDetails(copy)
                  ? `For your bots on ${name}: ${brings}.`
                  : `${name} has no preset any more.`}
              </span>
              <span className="flex flex-wrap gap-x-3 text-note text-muted-foreground">
                <span data-name="preset-version">
                  {versionWords(copy)}
                  {copy.preset === null ? null : ". It comes with afkfleet"}
                </span>
                <VersionCheck server={server} />
              </span>
            </div>
            {control}
          </div>
          {question}
        </section>
        <Brings server={server} />
        <Panel name="account-panel" title="What it does on your account">
          <OnYourAccount server={server} />
        </Panel>
        <YourBots server={server} />
        {option === "b" && admin ? (
          <Panel name="own-jobs" title="Its own jobs">
            <OwnJobs server={server} />
          </Panel>
        ) : null}
      </Moves>
    </div>
  );
}

/** What works on the server because of it, and what it reads there. */
function Brings({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { option, servers } = presetsOf(world);
  const { details } = servers[server];
  const { name } = serverOf(server);
  const does = OWN_JOBS.filter(({ group }) => allows(details, group));
  const actions = [
    allows(details, "sell") ? "Sell now" : null,
    allows(details, "auction") ? "List now" : null,
    allows(details, "payout") ? "Pay out now" : null,
    allows(details, "balance") ? "Check balance" : null,
  ].filter((one) => one !== null);
  const own = option === "b" ? `, by the ${name} preset` : "";
  return (
    <Panel name="brings" title="What it brings">
      <dl className="flex flex-col gap-3">
        <Part label="Jobs" names={does.filter((one) => !one.beside).map((one) => one.name + own)}>
          {together(ANYWHERE)} work on every server.
        </Part>
        <Part
          label="Background tasks"
          names={does.filter((one) => one.beside).map((one) => one.name + own)}
        />
        <Part label="Quick actions" names={actions} />
        <div>
          <dt className="text-note text-muted-foreground">Values</dt>
          <dd className="mt-1">
            <Samples server={server} />
          </dd>
        </div>
        <div>
          <dt className="text-note text-muted-foreground">Chat styles</dt>
          <dd
            data-name="chat-styles"
            className="mt-1 rounded-md border border-dashed border-input px-3 py-2 text-muted-foreground"
          >
            Which lines are a sale or a payment, designed later (D5)
          </dd>
        </div>
      </dl>
    </Panel>
  );
}

function Part({
  label,
  names,
  children,
}: {
  label: string;
  names: readonly string[];
  /** A remark under them. */
  children?: ReactNode;
}) {
  return names.length === 0 ? null : (
    <div>
      <dt className="text-note text-muted-foreground">{label}</dt>
      <dd className="mt-1 flex flex-col gap-1">
        <span className="flex flex-wrap gap-1.5">
          {names.map((one) => (
            <Badge key={one}>{one}</Badge>
          ))}
        </span>
        {children === undefined ? null : (
          <span className="text-note text-muted-foreground">{children}</span>
        )}
      </dd>
    </div>
  );
}

/** What it reads, as one of the person's bots reads it now. */
function Samples({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { details } = presetsOf(world).servers[server];
  const bots = botsOn(world, server);
  const bot = bots.find((one) => one.state === "online") ?? bots[0];
  const values = [
    details.money === "" ? null : { label: "Balance", key: "balance" as const },
    details.starsLine === "" ? null : { label: "Stars", key: "stars" as const },
  ].filter((one) => one !== null);
  if (values.length === 0) {
    return <p>None: it only knows menus and commands.</p>;
  }
  const at = bot === undefined ? null : serverFor(world, bot);
  const reads = at === null ? { balance: false, stars: false } : readsOf(at.known, at.real);
  const shown = (one: Bot, key: "balance" | "stars") =>
    key === "balance" ? money(one.balance) : count(one.stars);
  return (
    <div className="flex flex-wrap items-end gap-x-6 gap-y-1">
      {values.map(({ label, key }) => (
        <span key={key} data-name="sample" className="flex flex-col">
          <span>{label}</span>
          <span className="type-value">
            {bot === undefined || !reads[key] ? "–" : shown(bot, key)}
          </span>
        </span>
      ))}
      <span className="text-note text-muted-foreground">
        {bot === undefined
          ? "A bot of yours there would show them."
          : bot.state === "online"
            ? `As ${bot.name} reads them now`
            : `As ${bot.name} read them last`}
      </span>
    </div>
  );
}

/** Which of the person's bots play there, and what each runs with. */
export function YourBots({ server, fleet = false }: { server: ServerId; fleet?: boolean }) {
  const { world, act } = useWorld();
  const { openBot } = useShell();
  const { runs, servers } = presetsOf(world);
  const { preset } = servers[server];
  const bots = botsOn(world, server);
  return (
    <Panel name="bots-there" title={fleet ? "Bots there" : "Your bots there"}>
      {bots.length === 0 ? (
        <p className="text-muted-foreground">
          None. A bot belongs to this preset by itself, as soon as it plays on{" "}
          {serverOf(server).name}.
        </p>
      ) : (
        <Moves as="ul" className="-my-1.5 rule-y">
          {bots.map((bot) => {
            const { word, tone } = STATE[bot.state];
            const version = runs[bot.name]?.version;
            const behind = isBehind(world, bot);
            return (
              <li
                key={bot.name}
                data-key={bot.name}
                data-name="bot-there"
                className="flex flex-wrap items-center gap-x-3 gap-y-1 py-2"
              >
                <BotTile name={bot.name} colour={bot.tile} size="sm" />
                <button
                  type="button"
                  onClick={() => openBot(bot.name)}
                  className="flex items-center gap-0.5 rounded-sm font-mono font-semibold underline-offset-4 hover:underline"
                >
                  {bot.name}
                  <ChevronRightIcon aria-hidden className="size-4 text-muted-foreground" />
                </button>
                <StatusLine tone={tone} bare>
                  {word}
                </StatusLine>
                <span className="min-w-0 flex-1 basis-40 text-note text-muted-foreground">
                  {version == null
                    ? null
                    : `${bot.state === "online" ? "Runs" : "Ran"} with version ${version}`}
                  {behind
                    ? preset !== null && version !== preset.version
                      ? `, takes version ${preset.version} at its next start`
                      : `${version == null ? "Takes" : ", takes"} the changed values at its next start`
                    : null}
                </span>
                {behind ? (
                  <Button
                    data-name="restart"
                    variant="outline"
                    size="sm"
                    aria-label={`Restart ${bot.name}`}
                    onClick={() => act({ type: "restart", bot: bot.name })}
                  >
                    Restart
                  </Button>
                ) : null}
              </li>
            );
          })}
        </Moves>
      )}
    </Panel>
  );
}

/** B: the jobs that come with the preset, each a screen of its own. */
export function OwnJobs({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { details } = presetsOf(world).servers[server];
  return (
    <ul className="-my-1 rule-y">
      {OWN_JOBS.filter(({ group }) => allows(details, group)).map(({ group, name, beside }) => (
        <li key={group}>
          <button
            type="button"
            data-name="own-job"
            onClick={() => openServer?.(jobScreen(server, group))}
            className="flex w-full items-center gap-3 rounded-md py-2 text-left -outline-offset-2 hover:bg-accent"
          >
            <span className="flex min-w-0 flex-1 flex-col">
              <span className="font-semibold">
                {name}
                <span className="font-normal text-muted-foreground">
                  , by the {serverOf(server).name} preset
                </span>
              </span>
              <span className="text-note text-muted-foreground">
                {beside ? "A background task" : "A job"}, written for this server
              </span>
            </span>
            <ChevronRightIcon aria-hidden className="size-4 shrink-0 text-muted-foreground" />
          </button>
        </li>
      ))}
    </ul>
  );
}
