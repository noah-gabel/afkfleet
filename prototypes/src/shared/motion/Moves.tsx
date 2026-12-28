// A list or a grid whose parts travel to their new places, arrive and leave (useMoves.ts). Each part
// that may move carries a `data-key`.
import { type ReactNode, useRef } from "react";
import { cx } from "../ui";
import { useMoves } from "./useMoves";

type Tag = "ul" | "ol" | "div" | "dl" | "fieldset";

export function Moves({
  as: List = "div",
  className,
  children,
  name,
  part,
  disabled,
}: {
  as?: Tag;
  className?: string | undefined;
  children: ReactNode;
  /** What this part of the screen is called (`data-name`). */
  name?: string;
  /** Its own key, where it's itself a part that moves. */
  part?: string;
  /** Of a `fieldset`: no control in it can be pressed. */
  disabled?: boolean;
}) {
  const list = useRef<HTMLElement>(null);
  useMoves(list);
  return (
    <List
      ref={(element: HTMLElement | null) => {
        list.current = element;
      }}
      data-name={name}
      data-key={part}
      className={cx("relative", className)}
      {...(disabled === undefined ? {} : { disabled })}
    >
      {children}
    </List>
  );
}
