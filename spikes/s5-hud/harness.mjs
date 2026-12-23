// Spike S5's test on the Paper harness: sets up a sidebar with every way 26.4.1 can build a
// line, an action bar and a boss bar, runs the tool against it with an offline account, and
// writes what was set and when, so the tool's two files can be held against it.
//
//   just paper-up
//   cargo build --locked --manifest-path spikes/s5-hud/Cargo.toml
//   node spikes/s5-hud/harness.mjs [team]     # `team`: the sidebar of the account's team colour
//   just paper-down
//
// It speaks RCON itself, through a shell in the container: the harness publishes no RCON port,
// and one connection keeps a command's time to a few milliseconds.
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";

const COMPOSE = ["compose", "--file", "deploy/compose.paper.yaml", "exec", "-T", "paper"];
const OUT = "target/s5-hud";
const TOOL = `spikes/s5-hud/target/debug/s5-hud${process.platform === "win32" ? ".exe" : ""}`;
const team = process.argv[2] === "team";
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

// The container's own password, new at each of its starts; never printed.
const password = execFileSync("docker", [
  ...COMPOSE,
  "sed",
  "-n",
  "s/^rcon.password=//p",
  "server.properties",
])
  .toString()
  .trim();
const tunnel = spawn(
  "docker",
  [...COMPOSE, "bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/25575; cat <&3 & exec cat >&3"],
  { stdio: ["pipe", "pipe", "inherit"] },
);
let received = Buffer.alloc(0);
let answered = () => {};
tunnel.stdout.on("data", (data) => {
  received = Buffer.concat([received, data]);
  while (received.length >= 4 && received.length >= 4 + received.readInt32LE(0)) {
    const end = 4 + received.readInt32LE(0);
    answered({ id: received.readInt32LE(4), body: received.toString("utf8", 12, end - 2) });
    received = received.subarray(end);
  }
});
let next = 1;
function send(type, body) {
  const text = Buffer.from(body, "utf8");
  const packet = Buffer.alloc(14 + text.length);
  packet.writeInt32LE(10 + text.length, 0);
  packet.writeInt32LE(next++, 4);
  packet.writeInt32LE(type, 8);
  text.copy(packet, 12);
  return new Promise((done, failed) => {
    const timer = setTimeout(
      () => failed(new Error(`no answer to: ${type === 2 ? body : "the password"}`)),
      10_000,
    );
    answered = (answer) => {
      clearTimeout(timer);
      done(answer);
    };
    tunnel.stdin.write(packet);
  });
}

/** Every command, the server's answer, and the times around it. */
const done = [];
async function run(command) {
  const before = Date.now();
  const { body } = await send(2, command);
  done.push({ before, after: Date.now(), command, answer: body });
  if (/Unknown|Incorrect|Expected|Invalid|error|<--/i.test(body))
    console.log(`? ${command}\n  ${body}`);
  return body;
}
const text = (component) => JSON.stringify(component);

if ((await send(3, password)).id === -1) throw new Error("RCON refused the password");

const line = async (owner, score, name, format) => {
  await run(`scoreboard players set ${owner} hud ${score}`);
  if (name) await run(`scoreboard players display name ${owner} hud ${text(name)}`);
  if (format) await run(`scoreboard players display numberformat ${owner} hud ${format}`);
};
for (const objective of ["hud", "red", "ticks"])
  await run(`scoreboard objectives remove ${objective}`);
await run("bossbar remove s5:bar");
for (const name of ["line", "red"]) await run(`team remove ${name}`);

await run(
  `scoreboard objectives add hud dummy ${text(["", { text: "\ue000", font: "example:hud" }, " Title 1"])}`,
);
await run("scoreboard objectives setdisplay sidebar hud");
await line("Plain_Entry", 15);
await line("shown", 14, { text: "Label 123,45M", color: "gold" });
await line("fixed", 13, "Fixed", `fixed ${text({ text: "67,8K", color: "aqua" })}`);
await line("blank", 12, "Blank label", "blank");
await line(
  "styled",
  11,
  "Styled",
  `styled ${text({ color: "red", bold: true, font: "example:digits" })}`,
);
await run("team add line");
await run(`team modify line prefix ${text({ text: "Team label ", color: "gray" })}`);
await run(`team modify line suffix ${text({ text: "9,87M", color: "green" })}`);
await run("team join line §a§r");
await line("§a§r", 10, null, "blank");
await line(
  "glyph",
  9,
  [{ text: "\ue001\uf801", font: "example:hud" }, " Glyph label 12,34B"],
  "blank",
);
await line("changing", 8, "Changing 0,00M", "blank");
await line("names", 7, "S5Probe and S5Other: 42", "blank");
await line(
  "translated",
  6,
  { translate: "hud.example.money", fallback: "Money %s", with: ["1,2M"] },
  "blank",
);
// Three kinds of icons that need no font. Each line's packet is one azalea has to read.
await line(
  "sprite",
  5,
  ["", { object: "atlas", atlas: "minecraft:blocks", sprite: "block/stone" }, " Sprite 3"],
  "blank",
);
await line(
  "item",
  5,
  ["", { object: "atlas", atlas: "minecraft:items", sprite: "item/diamond" }, " Item 3"],
  "blank",
);
await line("head", 5, ["", { object: "player", player: { name: "S5Other" } }, " Head 3"], "blank");
await line("legacy", 4, "§6Legacy §l7,5K", "blank");
await line("Owner_0,1M", 3, null, "blank");
await line("negative", -2, "Negative score");
await line("#hidden", 20, "Hidden");
await run(`bossbar add s5:bar ${text(["Event ", { text: "3", color: "red" }])}`);
await run("bossbar set s5:bar max 100");
await run("scoreboard objectives add ticks minecraft.custom:minecraft.play_time");
if (team) {
  await run(`scoreboard objectives add red dummy ${text("Red title")}`);
  await run("scoreboard objectives modify red numberformat blank");
  await run("scoreboard players set Red_Line red 1");
  await run("scoreboard objectives setdisplay sidebar.team.red red");
  await run("team add red");
  await run("team modify red color red");
}

mkdirSync(OUT, { recursive: true });
const tool = (name, seconds, out) =>
  new Promise((ended) => {
    const args = [
      "--server",
      "127.0.0.1:25567",
      "--offline",
      name,
      "--seconds",
      `${seconds}`,
      "--out",
      out,
    ];
    const child = spawn(TOOL, args, {
      stdio: ["ignore", name === "S5Probe" ? "inherit" : "ignore", "inherit"],
    });
    child.on("exit", ended);
  });
// A second player, so that the tab list holds another name.
const other = tool("S5Other", 45, `${OUT}/other`);
while (!(await run("list")).includes("S5Other")) await sleep(200);
const probe = tool("S5Probe", 30, OUT);
while (!(await run("list")).includes("S5Probe")) await sleep(50);
const start = Date.now();
await run("bossbar set s5:bar players S5Probe");
if (team) {
  await sleep(2_000);
  await run("team join red S5Probe");
}

let owner = "Owner_0,1M";
for (let second = 1; second <= 27; second++) {
  await sleep(Math.max(0, start + second * 1_000 - Date.now()));
  const value = `${second},${String((second * 37) % 100).padStart(2, "0")}M`;
  await run(`scoreboard players display name changing hud ${text(`Changing ${value}`)}`);
  if (second % 5 === 0)
    await run(`title S5Probe actionbar ${text({ text: `Bar ${second}/100`, color: "yellow" })}`);
  if (second % 3 === 0) await run(`bossbar set s5:bar value ${second}`);
  if (second === 9)
    await run(`bossbar set s5:bar name ${text(["Event ", { text: "44", color: "red" }])}`);
  if (second % 4 === 0) {
    await run(`team modify line suffix ${text({ text: `${second},5M`, color: "green" })}`);
    // The classic way to change a line whose text is its owner: a new owner at the same score.
    const changed = `Owner_${second},1M`;
    await line(changed, 3, null, "blank");
    await run(`scoreboard players reset ${owner} hud`);
    owner = changed;
  }
  // For five seconds, a score that changes on every tick.
  if (second === 12) await run("scoreboard objectives setdisplay list ticks");
  if (second === 17) await run("scoreboard objectives setdisplay list");
  if (second === 20) await run("scoreboard players reset shown hud");
  if (second === 22) await run("scoreboard objectives modify hud numberformat blank");
}
console.log(`the tool ended with ${await probe}, the other player with ${await other}`);
writeFileSync(`${OUT}/commands${team ? "-team" : ""}.json`, JSON.stringify(done, null, 1));
tunnel.kill();
