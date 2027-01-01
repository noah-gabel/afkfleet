// A person of the fleet, for an admin (D5-16): their role, their accounts and how many they may have, what others
// let them use, and whether they can sign in. What's pressed here counts at once, and what would surprise
// somebody is asked first, right there.
import { ScrollTextIcon } from "lucide-react";
import { useState } from "react";
import { Raise } from "../../d6/Limit";
import { Confirm } from "../../d9/Confirm";
import { setNow } from "../../today/now";
import { BotTile } from "../icons";
import { Sheet } from "../Sheet";
import { useShell } from "../shell";
import { Badge, Button, EditionMark, Rows, Segmented } from "../ui";
import { holdingsOf, MAY } from "../world/people";
import { FLEET_LIMIT } from "../world/setup";
import type { Person } from "../world/types";
import { useWorld } from "../world/world";
import { Block } from "./Block";
import { seenWords } from "./People";

type Asked = "role" | "limit" | "access" | null;

const ROLE_MEANS = {
  Owner: "Runs the fleet: every bot, everybody in it and every setting.",
  Admin: "Manages every Member's bots, approves accounts, invites people and sets the servers up.",
  Member: "Has their own bots, and those others share with them.",
} as const;

export function PersonSheet({ person, onClose }: { person: Person; onClose: () => void }) {
  const { world, act } = useWorld();
  const { openPlace } = useShell();
  const [asked, setAsked] = useState<Asked>(null);
  const { name, role, isOff = false, joined, invitedBy, hasNoCodes = false } = person;
  const isMe = name === world.me;
  const isOwner = world.setup?.role === "Owner";
  // The Owner changes roles and everybody's access, an Admin a Member's access alone.
  const canSwitch = !isMe && role !== "Owner" && (isOwner || role === "Member");
  const done = () => setAsked(null);
  const invites = world.invites.filter(({ by }) => by === name).length;
  const invitesEnd =
    invites === 0
      ? ""
      : ` ${invites === 1 ? "The open invite they made ends" : `The ${invites} open invites they made end`}.`;
  return (
    <Sheet name="person-sheet" title={name} mark={role} onClose={onClose}>
      <p className="text-note text-muted-foreground">
        {seenWords(person, world.clock)}
        {joined === undefined
          ? ""
          : invitedBy === undefined
            ? ` · Set the fleet up on ${joined}`
            : ` · Joined on ${joined}, invited by ${invitedBy}`}
      </p>
      <Block
        name="person-role"
        title="Role"
        aside={
          isOwner && !isMe && role !== "Owner" ? (
            <Segmented
              label={`${name}'s role`}
              values={[
                { value: "Member", label: "Member" },
                { value: "Admin", label: "Admin" },
              ]}
              value={role}
              onChange={(next) => setAsked(next === role ? null : "role")}
            />
          ) : null
        }
      >
        <p className="text-muted-foreground">
          {ROLE_MEANS[role]}
          {isOwner || isMe ? "" : " Only the fleet's owner changes roles."}
        </p>
        {asked !== "role" ? null : (
          <Confirm
            name="role-confirm"
            yes={role === "Member" ? "Make them an Admin" : "Make them a Member"}
            onNo={done}
            onYes={() => {
              act({
                type: "people",
                step: { do: "role", who: name, role: role === "Member" ? "Admin" : "Member" },
              });
              done();
            }}
          >
            {role === "Member"
              ? `${name} can then start, stop, change and play as every Member's bot. They have to sign in again.`
              : `${name} keeps their own bots and what others share with them, and loses the rest. They have to sign in again.${invitesEnd}`}
          </Confirm>
        )}
      </Block>
      <Accounts person={person} isAsked={asked === "limit"} onAsk={setAsked} />
      <Uses person={person} />
      {canSwitch ? (
        <Block
          name="person-access"
          title="Sign-in"
          aside={
            <Button
              data-name="switch-access"
              variant="outline"
              size="sm"
              onClick={() =>
                isOff
                  ? act({ type: "people", step: { do: "access", who: name, isOff: false } })
                  : setAsked("access")
              }
            >
              {isOff ? "Let them in again" : "Switch off"}
            </Button>
          }
        >
          <p className="text-muted-foreground">
            {isOff
              ? `${name} can't sign in. Their bots go on.`
              : hasNoCodes
                ? `${name} made a password, but hasn't set up the six digits yet. Whoever signs in with that password next sets them up, so remind them, or switch it off.`
                : `${name} signs in with a password and six digits.`}
          </p>
          {asked !== "access" ? null : (
            <Confirm
              name="access-confirm"
              yes="Switch off"
              onNo={done}
              onYes={() => {
                act({ type: "people", step: { do: "access", who: name, isOff: true } });
                done();
              }}
            >
              {name} is signed out everywhere and can't sign in until you let them in again. Their
              bots go on.{invitesEnd}
            </Confirm>
          )}
        </Block>
      ) : null}
      <Button
        data-name="what-they-did"
        variant="ghost"
        size="sm"
        className="mt-auto self-start"
        onClick={() => {
          setNow({ auditOf: { who: name } });
          onClose();
          openPlace("admin", "audit");
        }}
      >
        <ScrollTextIcon aria-hidden />
        {isMe ? "What you did" : `What ${name} did`}
      </Button>
    </Sheet>
  );
}

/** The accounts the person linked, and how many they may have: only a Member has a limit (D6-23). */
function Accounts({
  person: { name, role },
  isAsked,
  onAsk,
}: {
  person: Person;
  isAsked: boolean;
  onAsk: (asked: Asked) => void;
}) {
  const { world, act } = useWorld();
  const { owns, waiting } = holdingsOf(world, { name });
  const many = owns.length + waiting.length;
  const limit = world.setup?.limits[name] ?? FLEET_LIMIT;
  return (
    <Block
      name="person-accounts"
      title="Accounts"
      aside={
        role === "Member" && name !== world.me ? (
          <Button
            data-name="raise-limit"
            variant="outline"
            size="sm"
            aria-expanded={isAsked}
            onClick={() => onAsk(isAsked ? null : "limit")}
          >
            {limit > FLEET_LIMIT ? "Change the limit" : "Raise the limit"}
          </Button>
        ) : null
      }
    >
      <p
        data-name="limit-now"
        className={many >= limit ? "font-semibold" : "text-muted-foreground"}
      >
        {role === "Member"
          ? `${many} of ${limit}. Every bot plays on an account of its own.`
          : `${many}, and as many more as they like.`}
      </p>
      {isAsked ? (
        <Raise
          name={name}
          limit={limit}
          onNo={() => onAsk(null)}
          onYes={(to) => {
            act({ type: "setup", step: { do: "raise-limit", who: name, to } });
            onAsk(null);
          }}
        />
      ) : null}
      {many === 0 ? null : (
        <Rows>
          {owns.map((bot) => (
            <BotRow key={bot.name} bot={bot.name}>
              <BotTile name={bot.name} colour={bot.tile} />
              <span className="min-w-0 flex-1 truncate font-mono font-semibold">{bot.name}</span>
              <EditionMark edition={bot.edition} />
            </BotRow>
          ))}
          {waiting.map((one) => (
            <li
              key={one.name}
              data-key={one.name}
              className="flex min-h-12 items-center gap-3 px-3 py-2"
            >
              <span className="min-w-0 flex-1 truncate font-mono font-semibold">{one.name}</span>
              <Badge>Waiting for approval</Badge>
            </li>
          ))}
        </Rows>
      )}
    </Block>
  );
}

/** What others share with the person. */
function Uses({ person }: { person: Person }) {
  const { world } = useWorld();
  const { uses } = holdingsOf(world, person);
  return uses.length === 0 ? null : (
    <Block name="person-uses" title="May also use">
      <Rows>
        {uses.map(({ bot, of, may }) => (
          <BotRow key={bot} bot={bot}>
            <span className="min-w-0 flex-1 truncate font-mono font-semibold">{bot}</span>
            <span className="text-note text-muted-foreground">
              {of === world.me ? "yours" : `${of}'s`}, may {MAY[may]}
            </span>
          </BotRow>
        ))}
      </Rows>
    </Block>
  );
}

/** A bot in a list that leads to its page. */
export function BotRow({ bot, children }: { bot: string; children: React.ReactNode }) {
  const { openBot } = useShell();
  return (
    <li data-name="bot-row" data-key={bot}>
      <button
        type="button"
        aria-label={`Open ${bot}`}
        onClick={() => openBot(bot)}
        className="flex min-h-12 w-full items-center gap-3 px-3 py-2 text-left -outline-offset-2 hover:bg-accent"
      >
        {children}
      </button>
    </li>
  );
}
