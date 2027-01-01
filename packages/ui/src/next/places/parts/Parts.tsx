// Every part of the new interface on one page (docs/design/build-plan.md, number 2), each as it stands
// in a screen, with made-up names. A new part, or a new state of one, is added here: this page's rows are
// what holds its contrast and its looks in both themes. Number 21 of that plan takes the page out.
import { Link } from "@tanstack/react-router";
import type { ReactNode } from "react";

import { Button } from "../../parts/Button";
import { Title } from "../../parts/Title";
import { Buttons, States, Words } from "./drawn";
import { Choices, Fields, Switches } from "./filled";
import { Lists, NotThere, Table } from "./listed";

/** The page. */
export function Parts() {
  return (
    <main className="mx-auto flex w-full max-w-wide flex-col gap-cards p-4">
      <Title title="Parts">
        <span className="flex gap-2">
          <Button variant="outline" asChild>
            <Link to="/">Back</Link>
          </Button>
          <Button variant="outline" asChild>
            <Link to="/windows">Windows and motion</Link>
          </Button>
        </span>
      </Title>
      <div className="grid items-start gap-cards min-[44rem]:grid-cols-2">
        <Column>
          <Words />
          <Buttons />
          <States />
          <Lists />
        </Column>
        <Column>
          <Fields />
          <Switches />
          <Choices />
          <Table />
        </Column>
      </div>
      <div className="grid gap-cards min-[44rem]:grid-cols-3">
        <NotThere />
      </div>
    </main>
  );
}

function Column({ children }: { children: ReactNode }) {
  return <div className="flex min-w-0 flex-col gap-cards">{children}</div>;
}
