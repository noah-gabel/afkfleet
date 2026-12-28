// Which address of this PC takes the connection's own part (WebRTC, over UDP), and what Windows' firewall knows
// of Docker. An address found here goes to Docker and to nobody else: no sentence, no file and no error has it.
import { spawn } from "node:child_process";
import { createSocket } from "node:dgram";

export class Refused extends Error {}

/** 10.0.0.0/8, 172.16.0.0/12 and 192.168.0.0/16: what a network at home and Docker's own have. */
const PRIVATE = /^(10\.\d+|172\.(1[6-9]|2\d|3[01])|192\.168)\.\d+\.\d+$/;
/** Adapters that lead into a program on this PC or through a tunnel. */
const VIRTUAL = /vethernet|virtual|vmware|hyper-v|docker|vpn|tun|tap|wireguard|tailscale|zerotier|hamachi/i;

const addresses = (adapters) =>
  Object.entries(adapters).flatMap(([name, all]) =>
    all.filter((one) => one.family === "IPv4" && !one.internal).map(({ address, netmask }) => ({ name, address, netmask })),
  );

/** The one address of Docker's and WSL's own adapter. Only this PC reaches it. */
export function wsl(adapters) {
  const found = addresses(adapters).filter((one) => /^vEthernet \(WSL\b/.test(one.name) && PRIVATE.test(one.address));
  if (found.length === 1) return found[0].address;
  throw new Refused(
    found.length
      ? "Nothing was started: Docker's and WSL's own network adapter has more than one address, and the listener takes exactly one."
      : "Nothing was started: Docker's and WSL's own network adapter (\"vEthernet (WSL …)\") isn't there or has no address of its own. Does Docker Desktop run?",
  );
}

/**
 * The home network's address: the one from which Windows reaches everything outside.
 * @param out what {@link outward} found
 */
export function home(adapters, out) {
  const found = addresses(adapters).filter((one) => one.address === out);
  if (found.length !== 1 || !PRIVATE.test(out)) throw new Refused("Nothing was started: it isn't clear which of this PC's addresses is the home network's.");
  const [{ name, address, netmask }] = found;
  if (VIRTUAL.test(name) || netmask === "255.255.255.255")
    throw new Refused("Nothing was started: this PC reaches the outside through a VPN or another virtual adapter, not through the home network. Switch it off first.");
  return { name, address };
}

/** Asks Windows which of its addresses it would send from. A connected UDP socket knows it, and nothing is sent. */
export function outward() {
  return new Promise((done) => {
    const socket = createSocket("udp4");
    const end = (address) => {
      socket.close();
      done(address);
    };
    socket.on("error", () => end(""));
    socket.connect(9, "192.0.2.1", () => end(socket.address().address)); // an address for examples: nobody has it
  });
}

/** Reads and changes nothing. It needs no administrator. */
const QUERY = `$ErrorActionPreference = 'Stop'
Get-NetFirewallApplicationFilter | Where-Object { $_.Program -like '*\\com.docker.backend.exe' } | Get-NetFirewallRule |
  ForEach-Object { '{0}|{1}|{2}' -f $_.Action, $_.Enabled, $_.Name }`;

function powershell() {
  return new Promise((done) => {
    const child = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", QUERY], { windowsHide: true, timeout: 60_000, stdio: ["ignore", "pipe", "ignore"] });
    let out = "";
    child.stdout.on("data", (data) => (out += data));
    child.on("error", () => done({ code: -1, out: "" }));
    child.on("close", (code) => done({ code: code ?? -1, out }));
  });
}

/** The firewall's rules for the program that holds Docker's ports, or null if they can't be read. */
export async function rules(ask = powershell) {
  const { code, out } = await ask();
  const lines = out.split(/\r?\n/).filter(Boolean);
  const found = lines.map((line) => line.match(/^(\w+)\|(True|False)\|(.+)$/));
  return code !== 0 || found.includes(null) ? null : found.map(([, action, on, name]) => ({ action, on: on === "True", name }));
}

/** The rules that weren't there before. */
export const changed = (before, after) => after.filter((rule) => !before.some((one) => one.name === rule.name));
