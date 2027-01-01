// D8: the servers a Bedrock account's examples are about. Every one of them is made up, name and address: no
// Bedrock example in the prototype is about a real server.
export interface KnownServer {
  name: string;
  address: string;
  /** What's known for Bedrock players: from its preset, from the list of servers that ban, or from a join. */
  bedrock: "joins" | "no-door" | "listed" | "newer";
}

/** The one with a preset that has everything set up: where the prototype's Bedrock bots play. */
export const LANTERN: KnownServer = {
  name: "Lantern Vale",
  address: "lantern.example.net",
  bedrock: "joins",
};

/** The others the fleet knows of. */
export const KNOWN: readonly KnownServer[] = [
  LANTERN,
  { name: "Amber Hollow", address: "amber.example.org", bedrock: "joins" },
  { name: "Pebble Realm", address: "pebble.example.org", bedrock: "no-door" },
  { name: "Gravel Kingdom", address: "gravel.example.net", bedrock: "listed" },
  { name: "Northwind", address: "northwind.example.org", bedrock: "newer" },
];

/** The made-up server at `address`, if it's one of them. */
export const knownAt = (address: string | null | undefined): KnownServer | undefined =>
  KNOWN.find((one) => one.address === address);

/** The preset somebody in the fleet made for the made-up server at `address`. */
export const presetIdOf = (address: string): string => `${MADE_UP}${address}`;
const MADE_UP = "own-made-up-";

/** The made-up server the preset `id` is for. */
export const madeUpOf = (id: string): KnownServer | undefined =>
  id.startsWith(MADE_UP) ? knownAt(id.slice(MADE_UP.length)) : undefined;
