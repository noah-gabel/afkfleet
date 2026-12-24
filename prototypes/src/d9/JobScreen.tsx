// Option B: one of a preset's own jobs, for an admin. What it declares is what the app draws of it (D3-4),
// and its script is there to read. The scripts are made up, as the Workshop's are; what they name of the
// server comes from the preset, so a new version shows in them.
import { type ControlKind, settingsOf } from "../d3/a/declared";
import { Badge, Panel, ScreenHead } from "../shared/ui";
import { serverOf } from "../shared/world/jobs";
import type { Details } from "../shared/world/presets";
import type { ServerId } from "../shared/world/types";
import { useWorld } from "../shared/world/world";
import { OWN_JOBS, presetsOf } from "./words";

const KINDS: Record<ControlKind, string> = {
  switch: "on or off",
  number: "a number",
  amount: "an amount",
  item: "items",
  price: "prices",
  time: "a time",
  duration: "a duration",
  choice: "one of a few",
  player: "a player",
  spot: "a spot",
};

type OwnGroup = (typeof OWN_JOBS)[number]["group"];

const SCRIPTS: Record<OwnGroup, (details: Details) => string> = {
  sell: (details) => `// Sell, made up for the prototype.
fn on_turn(items) {
    let menu = open("${details.sell}");
    if menu.title != "${details.title}" {
        stop("sell menu");
    }
    menu.put(items);
    menu.press("${details.button}");
    expect("${details.reply}");
}`,
  auction: (details) => `// Auction, made up for the prototype.
fn on_turn(prices) {
    for item in carried(prices) {
        hold(item);
        send("${details.auction}", prices[item]);
    }
}`,
  payout: (details) => `// Pay out, made up for the prototype.
fn on_turn(to) {
    let all = ask("${details.balance}");
    if all > 0 {
        send("${details.pay}", to, all);
    }
}`,
  stars: (details) => `// Stars to spawners, made up for the prototype.
fn on_turn() {
    let menu = open("${details.stars}");
    menu.press("Spawner");
}`,
};

export function JobScreen({ server, group }: { server: ServerId; group: string }) {
  const { world } = useWorld();
  const { servers } = presetsOf(world);
  const { details, preset } = servers[server];
  const own = OWN_JOBS.find((one) => one.group === group);
  const { name: at } = serverOf(server);
  if (own === undefined) {
    return <ScreenHead title="No such job" />;
  }
  return (
    <div data-name="own-job-screen" className="flex flex-col gap-cards">
      <ScreenHead title={own.name}>
        <Badge>
          By the {at} preset, version {preset?.version ?? 1}
        </Badge>
      </ScreenHead>
      <p className="text-muted-foreground">
        Written for {at} alone. Under “Change job” it stands beside the jobs that work anywhere, and
        nobody can change it here.
      </p>
      <Panel name="script-declares" title="What it declares">
        <ul className="rule-y surface-nest">
          {settingsOf(own.group).map((one) => (
            <li key={one.key} className="flex flex-wrap items-baseline gap-x-3 px-2.5 py-1.5">
              <span className="flex-1 font-semibold">{one.label}</span>
              <span className="text-muted-foreground">{KINDS[one.kind]}</span>
            </li>
          ))}
        </ul>
      </Panel>
      <Panel
        name="script-text"
        title="Its script"
        aside={<span className="text-note text-muted-foreground">Read-only</span>}
      >
        <pre className="rounded-md bg-console-bg p-3 font-mono text-xs leading-5 whitespace-pre-wrap text-console-fg">
          {SCRIPTS[own.group](details)}
        </pre>
      </Panel>
    </div>
  );
}
