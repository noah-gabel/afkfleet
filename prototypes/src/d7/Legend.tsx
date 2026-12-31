// What the signs on the map mean, behind its "?".
import type { ReactNode } from "react";
import { DOTS, SPOT } from "./land/LandMap";

const DARK = "#1c1e21";

function Sign({ children, means }: { children: ReactNode; means: string }) {
  return (
    <li className="flex items-center gap-1.5">
      <svg aria-hidden viewBox="0 0 18 18" className="size-4.5 shrink-0 rounded-xs bg-[#7c8f6a]">
        {children}
      </svg>
      {means}
    </li>
  );
}

const Dot = ({ colour }: { colour: string }) => (
  <>
    <circle cx="9" cy="9" r="6" fill="#ffffff" stroke={DARK} strokeWidth="1" />
    <circle cx="9" cy="9" r="4" fill={colour} />
  </>
);

export function Legend({ hasSpot }: { hasSpot: boolean }) {
  return (
    <ul data-name="map-legend" className="grid grid-cols-2 gap-x-3 gap-y-1">
      <Sign means="The bot, and where it looks">
        <path d="M9 2 L15 15 L9 12 L3 15 Z" fill={DOTS.bot} stroke={DARK} />
      </Sign>
      <Sign means="A player">
        <Dot colour={DOTS.player} />
      </Sign>
      <Sign means="A mob that hurts">
        <Dot colour={DOTS.zombie} />
      </Sign>
      <Sign means="An animal">
        <Dot colour={DOTS.cow} />
      </Sign>
      <Sign means="An armour stand">
        <Dot colour={DOTS.stand} />
      </Sign>
      {hasSpot ? (
        <Sign means="Its spot, where its job goes on">
          <rect x="3" y="3" width="12" height="12" fill="none" stroke={DARK} strokeWidth="4" />
          <rect x="3" y="3" width="12" height="12" fill="none" stroke={SPOT} strokeWidth="2" />
        </Sign>
      ) : null}
      <Sign means="The edge of the roof over it">
        <path d="M2 9 H16" stroke={DARK} strokeWidth="4" />
        <path d="M2 9 H16" stroke="#ffffff" strokeWidth="2" strokeDasharray="4 3" />
      </Sign>
    </ul>
  );
}
