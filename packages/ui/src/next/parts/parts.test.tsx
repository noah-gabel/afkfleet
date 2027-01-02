// What the parts say and do (docs/design/build-plan.md, number 2). How they look is the e2e suite's to
// hold (apps/desktop/e2e/specs/next), since a Vitest has no stylesheet.
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { describe, expect, it, vi } from "vitest";

import { StoresProvider } from "../../app/context";
import { createAppStores } from "../../app/stores";
import { THEME_KEY } from "../../app/theme";
import { Count } from "./Badge";
import { Button } from "./Button";
import { Choice, Segments, Switch, Tick } from "./choices";
import { Field } from "./Field";
import { PasswordInput, TextInput } from "./inputs";
import { Row, Rows } from "./lists";
import { ThemeChoice } from "./ThemeChoice";
import { Title } from "./Title";
import { Failed, Loading, Shape } from "./Waits";

describe("Button", () => {
  it("never sends a form unless it's told to", () => {
    const sent = vi.fn((event: React.FormEvent) => event.preventDefault());
    render(
      <form onSubmit={sent}>
        <Button>Later</Button>
        <Button type="submit">Save</Button>
      </form>,
    );

    screen.getByRole("button", { name: "Later" }).click();
    expect(sent).not.toHaveBeenCalled();
    screen.getByRole("button", { name: "Save" }).click();
    expect(sent).toHaveBeenCalledOnce();
  });

  it("gives a link its look and leaves it a link", () => {
    render(
      <Button asChild>
        <a href="/parts">Show the parts</a>
      </Button>,
    );

    const link = screen.getByRole("link", { name: "Show the parts" });
    expect(link.className).toContain("bg-primary");
    expect(link.getAttribute("type")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("Title", () => {
  it("takes the focus when nothing has it, and leaves it where it is otherwise", () => {
    const { unmount } = render(<Title title="Bots" />);
    expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Bots" }));
    unmount();

    render(<input aria-label="Search" />);
    screen.getByRole("textbox").focus();
    render(<Title title="Servers" />);
    expect(document.activeElement).toBe(screen.getByRole("textbox"));
  });
});

describe("Field", () => {
  const field = (error?: string) => (
    <Field label="Name" hint="What your friends see." error={error}>
      {(props) => <TextInput {...props} />}
    </Field>
  );
  const described = () => {
    const id = screen.getByRole("textbox", { name: "Name" }).getAttribute("aria-describedby");
    return document.getElementById(id ?? "");
  };

  it("names its control, and its line says what it's for or what's wrong, aloud", () => {
    const { rerender } = render(field());
    const input = screen.getByRole("textbox", { name: "Name" });
    expect(described()?.textContent).toBe("What your friends see.");
    expect(input.getAttribute("aria-invalid")).toBe("false");

    rerender(field("A name has 3 to 16 letters, digits or _."));

    expect(described()?.textContent).toBe("A name has 3 to 16 letters, digits or _.");
    expect(described()?.getAttribute("aria-live")).toBe("polite");
    expect(input.getAttribute("aria-invalid")).toBe("true");
  });

  it("describes its control by nothing when it has no line", () => {
    render(<Field label="Name">{(props) => <TextInput {...props} />}</Field>);

    expect(screen.getByRole("textbox").getAttribute("aria-describedby")).toBeNull();
  });
});

it("PasswordInput shows what's typed only while its button is pressed", async () => {
  render(
    <Field label="Password">
      {(props) => <PasswordInput {...props} toggleLabel="Show password" />}
    </Field>,
  );
  const input = screen.getByLabelText("Password");
  const toggle = screen.getByRole("button", { name: "Show password", pressed: false });
  expect(input.getAttribute("type")).toBe("password");

  await userEvent.click(toggle);
  expect(input.getAttribute("type")).toBe("text");
  expect(toggle.getAttribute("aria-pressed")).toBe("true");

  await userEvent.click(toggle);
  expect(input.getAttribute("type")).toBe("password");
});

it("a password that's switched off can't be shown either", () => {
  render(
    <Field label="Password">
      {(props) => <PasswordInput {...props} toggleLabel="Show password" disabled />}
    </Field>,
  );

  expect(screen.getByLabelText("Password").matches(":disabled")).toBe(true);
  expect(screen.getByRole("button", { name: "Show password" }).matches(":disabled")).toBe(true);
});

describe("what's switched or picked", () => {
  it("a switch says what it's at and hands on the other, with the keyboard too", async () => {
    const changed = vi.fn();
    const { rerender } = render(<Switch label="Eat by itself" on onChange={changed} />);

    screen.getByRole("switch", { name: "Eat by itself", checked: true }).focus();
    await userEvent.keyboard(" ");
    expect(changed).toHaveBeenLastCalledWith(false);

    rerender(<Switch label="Eat by itself" on={false} onChange={changed} disabled />);
    await userEvent.click(screen.getByRole("switch", { checked: false }));
    expect(changed).toHaveBeenCalledOnce();
  });

  it("a tick is ticked by its sentence, and not while it's switched off", async () => {
    render(
      <>
        <Tick>I've saved the codes</Tick>
        <Tick disabled>Not now</Tick>
      </>,
    );

    await userEvent.click(screen.getByText("I've saved the codes"));
    await userEvent.click(screen.getByText("Not now"));

    screen.getByRole("checkbox", { name: "I've saved the codes", checked: true });
    screen.getByRole("checkbox", { name: "Not now", checked: false });
  });

  it("a tick's sentence looks switched off only while the tick is", () => {
    const { rerender } = render(<Tick disabled={false}>Not now</Tick>);
    const label = screen.getByText("Not now");
    expect(label.matches("[data-disabled]")).toBe(false);

    rerender(<Tick disabled>Not now</Tick>);
    expect(label.matches("[data-disabled]")).toBe(true);
  });

  it("one of a few values is pressed, or none while nobody chose", async () => {
    function Often() {
      const [often, setOften] = useState<"hours" | "days" | null>(null);
      const values = [
        { value: "hours", label: "Hours" },
        { value: "days", label: "Days" },
      ] as const;
      return <Segments label="How often" values={values} value={often} onChange={setOften} />;
    }
    render(<Often />);
    screen.getByRole("group", { name: "How often" });
    expect(screen.queryByRole("button", { pressed: true })).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Days" }));

    screen.getByRole("button", { name: "Days", pressed: true });
    screen.getByRole("button", { name: "Hours", pressed: false });
  });

  it("a large choice says whether it's the one, and what it means", async () => {
    const chosen = vi.fn();
    render(
      <Choice title="Only me" about="Nobody else sees it." chosen={false} onChoose={chosen} />,
    );

    await userEvent.click(
      screen.getByRole("button", { name: /^Only me\s*Nobody else sees it\.$/, pressed: false }),
    );

    expect(chosen).toHaveBeenCalledOnce();
  });
});

it("a row is one button that says all of it, and opens what it's about", async () => {
  const opened = vi.fn();
  render(
    <Rows label="Accounts">
      <Row
        picture={<svg aria-hidden />}
        name="AfkBot1"
        fact="Plays on Survival"
        state="Signed in"
        onOpen={opened}
      />
    </Rows>,
  );
  screen.getByRole("list", { name: "Accounts" });

  screen.getByRole("button", { name: /^AfkBot1.*Plays on Survival.*Signed in$/ }).focus();
  await userEvent.keyboard("{Enter}");

  expect(opened).toHaveBeenCalledOnce();
});

it("a count says in words what waits, stops at 99, and isn't there for none", () => {
  const { container, rerender } = render(<Count count={120} what="120 people wait" />);
  expect(container.textContent).toBe("99+120 people wait");

  rerender(<Count count={0} what="Nobody waits" />);
  expect(container.textContent).toBe("");
});

describe("what stands where the content isn't", () => {
  it("says what loads, and nothing of its grey shapes", () => {
    render(
      <Loading what="your bots">
        <Shape className="h-3" />
      </Loading>,
    );

    expect(screen.getByRole("status").textContent).toBe("Loading your bots");
  });

  it("says that it didn't come and why, and asks again", async () => {
    const again = vi.fn();
    render(<Failed onAgain={again}>The fleet's server didn't answer.</Failed>);
    expect(screen.getByRole("alert").textContent).toContain(
      "This didn't loadThe fleet's server didn't answer.",
    );

    await userEvent.click(screen.getByRole("button", { name: "Try again" }));

    expect(again).toHaveBeenCalledOnce();
  });
});

it("the theme starts like Windows, and a choice is kept on the PC", async () => {
  const stores = createAppStores();
  render(
    <StoresProvider stores={stores}>
      <ThemeChoice />
    </StoresProvider>,
  );
  screen.getByRole("button", { name: "Like Windows", pressed: true });
  expect(localStorage.getItem(THEME_KEY)).toBeNull();

  await userEvent.click(screen.getByRole("button", { name: "Dark" }));

  screen.getByRole("button", { name: "Dark", pressed: true });
  expect(stores.theme.getState().theme).toBe("dark");
  expect(localStorage.getItem(THEME_KEY)).toBe("dark");
});
