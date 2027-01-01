// A part of an admin's screen: its title, what stands beside that, and a list under it.
import type { ReactNode } from "react";

export function Block({
  name,
  title,
  aside,
  children,
}: {
  name: string;
  title: string;
  aside?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section data-name={name} aria-label={title} className="flex flex-col gap-2">
      <div className="flex min-h-7 items-center justify-between gap-2">
        <h2 className="type-section">{title}</h2>
        {aside}
      </div>
      {children}
    </section>
  );
}
