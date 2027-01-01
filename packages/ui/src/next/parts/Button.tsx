// The new interface's button. A screen has one filled button at most, the thing to do next; what
// else it offers is outlined (docs/design/decisions.md, T-12).
import { Slot } from "@radix-ui/react-slot";
import type { ComponentProps } from "react";

import { cx } from "./cx";

const LOOK =
  "inline-flex shrink-0 items-center justify-center gap-1.5 rounded-lg border border-transparent font-semibold whitespace-nowrap control-size select-none disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg]:shrink-0";

const VARIANT = {
  /** The one thing to do. */
  default: "bg-primary text-primary-foreground hover:bg-primary/90",
  outline: "bg-control hover:bg-control-hover",
  ghost: "hover:bg-control-hover",
  destructive: "bg-destructive/10 text-destructive hover:border-destructive",
  link: "text-primary underline-offset-4 hover:underline",
} as const;

const SIZE = {
  default: "h-8 px-2.5 text-sm [&_svg]:size-4",
  sm: "h-7 px-2.5 text-note [&_svg]:size-3.5",
  lg: "h-9 px-3.5 text-sm [&_svg]:size-4",
  /** An icon alone, which needs an `aria-label`. */
  icon: "size-8 [&_svg]:size-4",
  "icon-sm": "size-7 [&_svg]:size-3.5",
} as const;

/** A button; with `asChild` its one child, a link, takes the look instead. */
export function Button({
  variant = "default",
  size = "default",
  asChild = false,
  className,
  ...props
}: ComponentProps<"button"> & {
  variant?: keyof typeof VARIANT;
  size?: keyof typeof SIZE;
  asChild?: boolean;
}) {
  const Part = asChild ? Slot : "button";
  return (
    <Part
      {...(asChild ? {} : { type: "button" as const })}
      className={cx(LOOK, VARIANT[variant], SIZE[size], className)}
      {...props}
    />
  );
}
