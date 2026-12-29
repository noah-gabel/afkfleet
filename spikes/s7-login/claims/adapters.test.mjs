// node --test spikes/s7-login/claims/adapters.test.mjs
// Every address in here is made up. No test asks this PC for one of its own.
import assert from "node:assert/strict";
import { test } from "node:test";
import { changed, home, outward, physical, Refused, rules, wsl } from "./adapters.mjs";

const four = (address, more = {}) => ({
  address,
  netmask: "255.255.255.0",
  family: "IPv4",
  internal: false,
  ...more,
});
const six = {
  address: "2001:db8::1",
  netmask: "ffff:ffff:ffff:ffff::",
  family: "IPv6",
  internal: false,
};
const LOOPBACK = [four("127.0.0.1", { netmask: "255.0.0.0", internal: true })];
const HOME = "10.0.0.10";
const WSL = "172.16.0.1";
const PC = {
  "Loopback Pseudo-Interface 1": LOOPBACK,
  Ethernet: [six, four(HOME)],
  "vEthernet (WSL (Hyper-V firewall))": [six, four(WSL, { netmask: "255.255.240.0" })],
};

/** The sentence it stops with, which never has an address in it. */
function refused(run) {
  let sentence;
  assert.throws(run, (error) => {
    sentence = error.message;
    return error instanceof Refused;
  });
  assert.doesNotMatch(sentence, /\d+\.\d+\.\d+\.\d+/);
  return sentence;
}

test("the address of Docker's and WSL's own adapter is found by the adapter's name", () => {
  assert.equal(wsl(PC, HOME), WSL);
  assert.equal(wsl({ "vEthernet (WSL)": [four(WSL)] }, HOME), WSL);
});

test("a switch that only sounds like WSL's isn't taken: it can join WSL to the home network", () => {
  for (const name of [
    "vEthernet (WSL Bridge)",
    "vEthernet (WSL-Bridge)",
    "vEthernet (WSL (Hyper-V firewall)) 2",
    "vEthernet (WSL) 2",
    "vethernet (wsl)",
    "WSL",
  ])
    assert.match(
      refused(() => wsl({ [name]: [four("192.168.0.10")] }, "")),
      /has no address/,
      name,
    );
  assert.equal(
    wsl({ ...PC, "vEthernet (WSL Bridge)": [four("192.168.0.10")] }, HOME),
    WSL,
    "beside the real one it's nobody",
  );
});

test("the address Windows reaches the outside from is never taken for WSL's", () => {
  assert.match(
    refused(() => wsl(PC, WSL)),
    /home network/,
  );
  for (const unknown of ["", undefined, "0.0.0.0"])
    assert.match(
      refused(() => wsl(PC, unknown)),
      /isn't clear/,
    );
});

test("without exactly one such address nothing is taken in its place", () => {
  assert.match(
    refused(() => wsl({ Ethernet: PC.Ethernet }, HOME)),
    /has no address/,
  );
  assert.match(
    refused(() => wsl({}, HOME)),
    /has no address/,
  );
  assert.match(
    refused(() => wsl({ "vEthernet (WSL)": [six] }, HOME)),
    /has no address/,
  );
  assert.match(
    refused(() => wsl({ ...PC, "vEthernet (WSL)": [four("172.16.16.1")] }, HOME)),
    /more than one/,
  );
  assert.match(
    refused(() => wsl({ "vEthernet (WSL)": [four(WSL), four("172.16.0.2")] }, HOME)),
    /more than one/,
  );
  assert.match(
    refused(() =>
      wsl({ "vEthernet (Default Switch)": [four(WSL)], "my vEthernet (WSL)": [four(WSL)] }, HOME),
    ),
    /has no address/,
  );
});

test("without a way out there's no address, and not the one a socket has before it's connected", async () => {
  // An IPv6 address on this IPv4 socket fails on every PC, as any address does on one without a network.
  assert.equal(await outward("2001:db8::1"), "");
});

test("an adapter's address that isn't a private one is refused", () => {
  for (const address of [
    "0.0.0.0",
    "127.0.0.1",
    "169.254.1.1",
    "192.0.2.10",
    "172.15.0.1",
    "172.32.0.1",
    "11.0.0.1",
    "192.169.0.1",
    "255.255.255.255",
  ]) {
    refused(() => wsl({ "vEthernet (WSL)": [four(address)] }, HOME));
    refused(() => home({ Ethernet: [four(address)] }, address, CARDS));
  }
});

test("the home network's address is the one Windows reaches the outside from", () => {
  assert.deepEqual(home(PC, HOME, CARDS), { name: "Ethernet", address: HOME });
  assert.deepEqual(
    home({ WLAN: [four("192.168.0.10")], Ethernet: [four(HOME)] }, "192.168.0.10", CARDS),
    { name: "WLAN", address: "192.168.0.10" },
  );
});

test("where it isn't clear which that is, nothing is taken", () => {
  refused(() => home(PC, "", CARDS));
  refused(() => home(PC, "0.0.0.0", CARDS));
  refused(() => home(PC, "10.0.0.11", CARDS));
  refused(() => home(PC, "2001:db8::1", CARDS));
  refused(() => home({ Ethernet: [four(HOME)], WLAN: [four(HOME)] }, HOME, CARDS));
});

test("a virtual adapter or a VPN isn't the home network", () => {
  assert.match(
    refused(() => home(PC, WSL, [...CARDS, "vEthernet (WSL (Hyper-V firewall))"])),
    /VPN/,
  );
  for (const name of [
    "vEthernet (Default Switch)",
    "VirtualBox Host-Only Network",
    "VMware Network Adapter VMnet8",
    "Tailscale",
    "WireGuard Tunnel",
    "OpenVPN TAP",
    "ZeroTier One",
    "Some VPN",
    "tun0",
  ])
    assert.match(
      refused(() => home({ [name]: [four(HOME)] }, HOME, [name])),
      /VPN/,
      name,
    );
  assert.match(
    refused(() =>
      home({ Company: [four(HOME, { netmask: "255.255.255.255" })] }, HOME, ["Company"]),
    ),
    /VPN/,
  );
});

test("a VPN with an ordinary name isn't the home network either: Windows says what is a real card", () => {
  for (const name of ["Ethernet 4", "LAN-Verbindung 2", "NordLynx"])
    assert.match(
      refused(() => home({ [name]: [four(HOME, { netmask: "255.255.0.0" })] }, HOME, CARDS)),
      /VPN/,
      name,
    );
  assert.match(
    refused(() => home(PC, HOME, [])),
    /VPN/,
  );
  assert.match(
    refused(() => home(PC, HOME, null)),
    /couldn't be asked/,
  );
});

const CARDS = ["Ethernet", "WLAN"];
const answer =
  (...lines) =>
  async () => ({ code: 0, out: lines.join("\r\n") });

test("the firewall's rules for Docker are read by their names", async () => {
  assert.deepEqual(
    await rules({ ask: answer("Allow|True|UDP Query User{1}C:\\x", "Block|False|{2}", "") }),
    [
      { action: "Allow", on: true, name: "UDP Query User{1}C:\\x" },
      { action: "Block", on: false, name: "{2}" },
    ],
  );
  assert.deepEqual(await rules({ ask: answer("") }), []);
});

test("rules that can't be read are no empty list", async () => {
  assert.equal(await rules({ ask: async () => ({ code: 1, out: "" }) }), null);
  assert.equal(await rules({ ask: async () => ({ code: -1, out: "" }) }), null);
  assert.equal(await rules({ ask: answer("Something else") }), null);
});

test("the real cards are read by their names", async () => {
  assert.deepEqual(await physical({ ask: answer("Ethernet", "WLAN 2", "") }), [
    "Ethernet",
    "WLAN 2",
  ]);
  assert.deepEqual(await physical({ ask: answer("") }), []);
  assert.equal(await physical({ ask: async () => ({ code: 1, out: "Ethernet" }) }), null);
});

test("both questions to Windows can be cut short", async () => {
  const { signal } = new AbortController();
  for (const question of [rules, physical]) {
    let given;
    const ask = async (_query, one) => {
      given = one;
      return { code: 0, out: "" };
    };
    await question({ signal, ask });
    assert.equal(given, signal);
  }
});

test("a rule counts as new by its name", () => {
  const [one, other] = [
    { action: "Allow", on: true, name: "one" },
    { action: "Block", on: true, name: "other" },
  ];
  assert.deepEqual(changed([one], [one, other]), [other]);
  assert.deepEqual(changed([one, other], [one]), []);
});
