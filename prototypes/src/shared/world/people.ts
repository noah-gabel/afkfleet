// The people of the fleet: which bots each has, what an admin changes about a person, and who else may use a bot.
// Whose a bot is and who it's shared with stands on the account, and everything said of a person is read there.
import { happened } from "./change";
import { dateOf } from "./events";
import type { Account, Person, Right, World } from "./types";

export type PeopleAction =
  | { do: "role"; who: string; role: "Admin" | "Member" }
  /** The prototype's bar alone: somebody else owns the fleet, and the person is an Admin; or back again. */
  | { do: "own"; is: boolean; other: string }
  /** Whether the person can sign in. */
  | { do: "access"; who: string; isOff: boolean }
  /** `account`'s bot with `who`, or what they may do with it changed. */
  | { do: "share"; account: string; who: string; may: Right }
  | { do: "unshare"; account: string; who: string }
  /** The person gives back what somebody shared with them. */
  | { do: "leave"; account: string };

/** What `right` is called after "may". */
export const MAY: Readonly<Record<Right, string>> = {
  view: "see it",
  control: "control it",
  manage: "manage it",
};

/** What `person` has: the bots on accounts they linked, accounts that wait, and the bots others let them use. */
export function holdingsOf(world: World, { name }: Pick<Person, "name">) {
  const owner = name === world.me ? null : name;
  return {
    owns: world.bots.filter(({ sharedBy }) => sharedBy === owner),
    waiting: world.approvals.filter(({ by }) => by === name),
    uses: world.accounts.flatMap((account) => {
      const grant = account.sharedWith.find(({ who }) => who === name);
      return grant === undefined
        ? []
        : [{ bot: account.name, of: account.sharedBy ?? world.me, may: grant.may }];
    }),
  };
}

const withPerson = (world: World, who: string, change: Partial<Person>): World => ({
  ...world,
  people: world.people.map((one) => (one.name === who ? { ...one, ...change } : one)),
});

const withAccount = (world: World, name: string, sharedWith: Account["sharedWith"]): World => ({
  ...world,
  accounts: world.accounts.map((one) => (one.name === name ? { ...one, sharedWith } : one)),
});

/** Who can't invite any more has no open invites: what they made ends with it. */
const withoutInvites = (world: World, who: string, ends: boolean): World =>
  ends ? { ...world, invites: world.invites.filter(({ by }) => by !== who) } : world;

export function peopleDone(world: World, action: PeopleAction): World {
  switch (action.do) {
    case "own":
      return {
        ...world,
        setup:
          world.setup === null ? null : { ...world.setup, role: action.is ? "Owner" : "Admin" },
        people: world.people.map((one) =>
          one.name === world.me || one.name === action.other
            ? { ...one, role: (one.name === world.me) === action.is ? "Owner" : "Admin" }
            : one,
        ),
      };
    case "role":
      return happened(
        withPerson(withoutInvites(world, action.who, action.role === "Member"), action.who, {
          role: action.role,
        }),
        {
          kind: "people",
          phrase: `made ${action.who} ${action.role === "Admin" ? "an Admin" : "a Member"}`,
          bot: null,
        },
      );
    case "access":
      return happened(
        withPerson(withoutInvites(world, action.who, action.isOff), action.who, {
          isOff: action.isOff,
        }),
        {
          kind: "people",
          phrase: `switched ${action.who}'s access ${action.isOff ? "off" : "on again"}`,
          bot: null,
        },
      );
    case "share": {
      const before = world.accounts.find(({ name }) => name === action.account)?.sharedWith ?? [];
      const isNew = !before.some(({ who }) => who === action.who);
      const old = before.find(({ who }) => who === action.who);
      const grant = {
        by: world.me,
        on: dateOf(world.clock),
        ...old,
        who: action.who,
        may: action.may,
      };
      return happened(
        withAccount(
          world,
          action.account,
          isNew ? [...before, grant] : before.map((one) => (one.who === action.who ? grant : one)),
        ),
        {
          kind: "people",
          phrase: isNew
            ? `shared ${action.account} with ${action.who}, who may ${MAY[action.may]}`
            : `changed what ${action.who} may do with ${action.account}: ${MAY[action.may]}`,
          bot: action.account,
        },
      );
    }
    case "unshare": {
      const before = world.accounts.find(({ name }) => name === action.account)?.sharedWith ?? [];
      return happened(
        withAccount(
          world,
          action.account,
          before.filter(({ who }) => who !== action.who),
        ),
        {
          kind: "people",
          phrase: `stopped sharing ${action.account} with ${action.who}`,
          bot: action.account,
        },
      );
    }
    case "leave":
      return happened(
        {
          ...world,
          bots: world.bots.filter(({ name }) => name !== action.account),
          accounts: world.accounts.filter(({ name }) => name !== action.account),
        },
        { kind: "people", phrase: `gave ${action.account} back`, bot: null },
      );
  }
}
