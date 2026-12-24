// A server's details for an admin. In A and B they're the preset's, to read and nothing more; in C they're
// a form (Form.tsx). A server nobody knows anything of says which jobs work there all the same, and why
// the others aren't there.
import { useShell } from "../shared/shell";
import { Badge, Button, Panel, ScreenHead } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import {
  DETAILS,
  type DetailGroup,
  type DetailKey,
  GROUPS,
  hasDetails,
  shownValue,
} from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { Form } from "./Form";
import { Outdated } from "./Outdated";
import { OwnJobs, YourBots } from "./PresetScreen";
import { presetScreen } from "./screens";
import { VersionCheck } from "./VersionCheck";
import { ANYWHERE, OWN_JOBS, presetsOf, together, versionWords } from "./words";

export const GROUP_IDS: readonly DetailGroup[] = ["selling", "commands", "sidebar", "elsewhere"];

export function DetailsScreen({ server, focus }: { server: ServerId; focus: DetailKey | null }) {
  const { world } = useWorld();
  const { openServer } = useShell();
  const { name, address } = serverOf(server);
  const { option, servers } = presetsOf(world);
  const copy = servers[server];
  const has = hasDetails(copy);
  return (
    <div data-name="server-details" className="flex flex-col gap-cards">
      <ScreenHead title={`${name}: details`}>
        {has ? (
          <Button
            data-name="open-preset"
            variant="outline"
            onClick={() => openServer?.(presetScreen(server))}
          >
            What everyone sees
          </Button>
        ) : null}
      </ScreenHead>
      <p className="flex flex-wrap items-center gap-x-3 gap-y-1 text-muted-foreground">
        <Badge strong={has}>{versionWords(copy)}</Badge>
        <span>{address ?? "Its address comes with the preset"}</span>
        <VersionCheck server={server} />
      </p>
      <Outdated server={server} here />
      {option === "c" ? (
        <Form server={server} focus={focus} />
      ) : has ? (
        <>
          <ReadOnly server={server} />
          {option === "b" ? (
            <Panel name="own-jobs" title="Its own jobs">
              <OwnJobs server={server} />
            </Panel>
          ) : null}
        </>
      ) : (
        <Unknown server={server} />
      )}
      <YourBots server={server} fleet />
    </div>
  );
}

/** A and B: every value the preset holds, as a list. */
function ReadOnly({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { details, preset } = presetsOf(world).servers[server];
  return (
    <Panel
      name="details-list"
      title="What the bots know of it"
      aside={<span className="text-note text-muted-foreground">Read-only</span>}
    >
      <p className="mb-3">
        From the preset, version {preset?.version}. It comes with afkfleet, and changes with a new
        version of afkfleet.
      </p>
      <div className="flex flex-col gap-3">
        {GROUP_IDS.map((group) => (
          <section key={group} aria-label={GROUPS[group].title}>
            <h3 className="mb-1 text-note font-semibold">{GROUPS[group].title}</h3>
            <dl className="rule-y surface-nest">
              {DETAILS.filter((one) => one.group === group).map(({ key, label, kind }) => (
                <div
                  key={key}
                  data-name="detail"
                  className="flex flex-wrap items-baseline justify-between gap-x-4 px-2.5 py-1.5"
                >
                  <dt className="text-muted-foreground">{label}</dt>
                  <dd className={kind === "reading" ? undefined : "font-mono text-xs leading-5"}>
                    {shownValue(key, details[key])}
                  </dd>
                </div>
              ))}
            </dl>
          </section>
        ))}
      </div>
    </Panel>
  );
}

/** A and B: a server without a preset. */
function Unknown({ server }: { server: ServerId }) {
  const { world } = useWorld();
  const { openPlace } = useShell();
  const { name } = serverOf(server);
  const { option } = presetsOf(world);
  return (
    <Panel name="no-details" title={`${name} has no preset`}>
      <div className="flex flex-col items-start gap-3">
        <p>
          <span className="font-semibold">{together(ANYWHERE)}</span> work there: they need nothing
          of a server.
        </p>
        <p>
          <span className="font-semibold">{together(OWN_JOBS.map((one) => one.name))}</span>{" "}
          {"aren't there: they need the server's commands and menus, which only a preset knows."}
        </p>
        <p className="text-muted-foreground">
          One can only come with a new version of afkfleet
          {option === "b" ? ", or write a job in the Workshop" : ""}.
        </p>
        {option === "b" ? (
          <Button variant="outline" onClick={() => openPlace("workshop")}>
            Open the Workshop
          </Button>
        ) : null}
      </div>
    </Panel>
  );
}
