// A picture for each job, drawn here: a small scene in flat shapes, of our own making.
import type { ReactNode } from "react";
import { cx } from "../../shared/ui";
import type { JobId } from "../../shared/world/types";

/** The bot, seen from the side: a head and a body. */
const figure = (x: number, y = 0): ReactNode => (
  <>
    <rect x={x} y={12 + y} width="8" height="8" rx="1" className="fill-head-skin-1" />
    <rect x={x} y={12 + y} width="8" height="3" rx="1" className="fill-head-hair-1" />
    <rect x={x + 1} y={21 + y} width="6" height="11" rx="1" className="fill-primary" />
  </>
);
const GROUND = <path d="M4 38H60" className="stroke-input" strokeWidth="2" />;

const SCENES: Record<JobId, ReactNode> = {
  afk: (
    <>
      {GROUND}
      {figure(28, 5)}
      <path
        d="M42 14H48L42 21H48M50 7H54L50 12H54"
        className="stroke-muted-foreground"
        strokeWidth="1.8"
        fill="none"
      />
    </>
  ),
  sell: (
    <>
      {GROUND}
      {figure(10, 5)}
      <circle cx="27" cy="29" r="3" className="fill-item-red" />
      <circle cx="33" cy="29" r="3" className="fill-item-red" />
      <circle cx="30" cy="24" r="3" className="fill-item-red" />
      <path
        d="M38 27H44M42 24L45 27L42 30"
        className="stroke-foreground"
        strokeWidth="1.8"
        fill="none"
      />
      <circle cx="53" cy="27" r="5.5" className="fill-item-gold" />
      <path d="M53 24V30" className="stroke-item-brown" strokeWidth="1.8" />
    </>
  ),
  auction: (
    <>
      <path d="M22 32H44V37H22Z" className="fill-item-brown" />
      <path d="M26 16L36 10L41 18L31 24Z" className="fill-item-metal" />
      <path d="M36 21L50 31" className="stroke-item-brown" strokeWidth="3.4" />
      <path d="M12 12V20M8 16H16" className="stroke-item-gold" strokeWidth="2" />
      <path d="M54 10V16M51 13H57" className="stroke-item-gold" strokeWidth="2" />
    </>
  ),
  click: (
    <>
      {GROUND}
      {figure(10, 5)}
      <rect
        x="33"
        y="9"
        width="17"
        height="25"
        rx="8.5"
        className="fill-card stroke-foreground"
        strokeWidth="2"
      />
      <path d="M41.5 9V20H50V17.5C50 12.8 46.2 9 41.5 9Z" className="fill-primary" />
      <path d="M33 20H50" className="stroke-foreground" strokeWidth="2" />
    </>
  ),
  mine: (
    <>
      {GROUND}
      {figure(10, 5)}
      <rect x="36" y="16" width="20" height="21" rx="3" className="fill-item-stone" />
      <circle cx="43" cy="24" r="2.4" className="fill-item-dark" />
      <circle cx="50" cy="29" r="2.4" className="fill-item-dark" />
      <path d="M20 28L31 19" className="stroke-item-brown" strokeWidth="2.6" />
      <path
        d="M24 14C30 13 34 17 35 23"
        className="stroke-item-metal"
        strokeWidth="3"
        fill="none"
      />
    </>
  ),
  place: (
    <>
      {GROUND}
      {figure(10, 5)}
      <rect x="28" y="26" width="11" height="11" rx="2" className="fill-item-stone" />
      <rect x="40" y="26" width="11" height="11" rx="2" className="fill-item-stone" />
      <rect
        x="40"
        y="13"
        width="11"
        height="11"
        rx="2"
        className="fill-none stroke-item-stone"
        strokeWidth="1.8"
        strokeDasharray="3 2.4"
      />
    </>
  ),
};

/** The picture of `job`. Decorative: its name always stands beside it. */
export function JobPicture({ job, size = "md" }: { job: JobId; size?: "sm" | "md" }) {
  return (
    <span
      data-name="job-picture"
      className={cx(
        "inline-flex shrink-0 items-center justify-center rounded-lg border bg-secondary",
        size === "sm" ? "h-10 w-14" : "h-14 w-20",
      )}
    >
      <svg
        viewBox="0 0 64 44"
        aria-hidden="true"
        strokeLinecap="round"
        strokeLinejoin="round"
        className="h-full"
      >
        {SCENES[job]}
      </svg>
    </span>
  );
}
