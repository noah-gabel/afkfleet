// Which address of this PC takes the connection's own part (WebRTC, over UDP), and what Windows' firewall knows
// of Docker. An address found here goes to Docker and to nobody else: no sentence, no file and no error has it.
import { spawn } from "node:child_process";
import { createSocket } from "node:dgram";

export class Refused extends Error {}

/** 10.0.0.0/8, 172.16.0.0/12 and 192.168.0.0/16: what a network at home and Docker's own have. */
const PRIVATE = /^(10\.\d+|172\.(1[6-9]|2\d|3[01])|192\.168)\.\d+\.\d+$/;
/** Adapters that lead into a program on this PC or through a tunnel, for one that passes for a real card. */
const VIRTUAL =
  /vethernet|virtual|vmware|hyper-v|docker|vpn|tun|tap|wireguard|tailscale|zerotier|hamachi/i;

const addresses = (adapters) =>
  Object.entries(adapters).flatMap(([name, all]) =>
    all
      .filter((one) => one.family === "IPv4" && !one.internal)
      .map(({ address, netmask }) => ({ name, address, netmask })),
  );

/** What WSL calls its own adapter. Any other switch is somebody's own, and can join WSL to the home network. */
const OWN = ["vEthernet (WSL)", "vEthernet (WSL (Hyper-V firewall))"];

/**
 * The one address of Docker's and WSL's own adapter. Only this PC reaches it.
 * @param out what {@link outward} found: that one is never taken, whatever its adapter is called
 */
export function wsl(adapters, out) {
  const found = addresses(adapters).filter(
    (one) => OWN.includes(one.name) && PRIVATE.test(one.address),
  );
  if (found.length === 1) {
    if (!out || out === "0.0.0.0")
      throw new Refused(
        "Nothing was started: it isn't clear from which address this PC reaches the outside. Is it online?",
      );
    if (found[0].address === out)
      throw new Refused(
        "Nothing was started: this PC reaches the outside from the address of WSL's own adapter, so others in your home network reach it there too.",
      );
    return found[0].address;
  }
  throw new Refused(
    found.length
      ? "Nothing was started: Docker's and WSL's own network adapter has more than one address, and the listener takes exactly one."
      : 'Nothing was started: Docker\'s and WSL\'s own network adapter ("vEthernet (WSL)" or "vEthernet (WSL (Hyper-V firewall))") isn\'t there or has no address of its own. Does Docker Desktop run?',
  );
}

/**
 * The home network's address: the one from which Windows reaches everything outside.
 * @param out   what {@link outward} found
 * @param cards what {@link physical} found
 */
export function home(adapters, out, cards) {
  const found = addresses(adapters).filter((one) => one.address === out);
  if (found.length !== 1 || !PRIVATE.test(out))
    throw new Refused(
      "Nothing was started: it isn't clear which of this PC's addresses is the home network's.",
    );
  const [{ name, address, netmask }] = found;
  if (!cards)
    throw new Refused(
      "Nothing was started: Windows couldn't be asked whether that address belongs to a real network card.",
    );
  if (!cards.includes(name) || VIRTUAL.test(name) || netmask === "255.255.255.255")
    throw new Refused(
      "Nothing was started: this PC reaches the outside through a VPN or another virtual adapter, not through the home network. Switch it off first.",
    );
  return { name, address };
}

/**
 * Asks Windows which of its addresses it would send from. A connected UDP socket knows it, and nothing is sent.
 * @param to an address for examples: nobody has it
 * @returns the address, or nothing if there's no way out
 */
export function outward(to = "192.0.2.1") {
  return new Promise((done) => {
    const socket = createSocket("udp4");
    const end = (address) => {
      socket.close();
      done(address);
    };
    socket.on("error", () => end(""));
    // If it can't connect, the callback gets the error, and the socket's own address is still 0.0.0.0.
    socket.connect(9, to, (error) => end(error ? "" : socket.address().address));
  });
}

/** The names of the adapters that are real network cards by Windows' own word, or null if it can't be asked. */
export async function physical({ signal, ask = powershell } = {}) {
  const { code, out } = await ask(CARDS, signal);
  return code === 0 ? out.split(/\r?\n/).filter(Boolean) : null;
}

/** Both of these read and change nothing, and need no administrator. */
const CARDS = `$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
Get-NetAdapter -Physical | ForEach-Object { $_.Name }`;
const RULES = `$ErrorActionPreference = 'Stop'
Get-NetFirewallApplicationFilter | Where-Object { $_.Program -like '*\\com.docker.backend.exe' } | Get-NetFirewallRule |
  ForEach-Object { '{0}|{1}|{2}' -f $_.Action, $_.Enabled, $_.Name }`;

/** @param signal ends it early: then it's as if it couldn't be asked */
function powershell(query, signal) {
  return new Promise((done) => {
    const child = spawn("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", query], {
      windowsHide: true,
      signal,
      timeout: 60_000,
      stdio: ["ignore", "pipe", "ignore"],
    });
    let out = "";
    child.stdout.setEncoding("utf8");
    child.stdout.on("data", (data) => (out += data));
    child.on("error", () => done({ code: -1, out: "" }));
    child.on("close", (code) => done({ code: code ?? -1, out }));
  });
}

/** The firewall's rules for the program that holds Docker's ports, or null if they can't be read. */
export async function rules({ signal, ask = powershell } = {}) {
  const { code, out } = await ask(RULES, signal);
  const lines = out.split(/\r?\n/).filter(Boolean);
  const found = lines.map((line) => line.match(/^(\w+)\|(True|False)\|(.+)$/));
  return code !== 0 || found.includes(null)
    ? null
    : found.map(([, action, on, name]) => ({ action, on: on === "True", name }));
}

/** The rules that weren't there before. */
export const changed = (before, after) =>
  after.filter((rule) => !before.some((one) => one.name === rule.name));
