// What opens: whose the keyboard is, what closes it, and what a screen reader hears (docs/design/decisions.md,
// D2-7). Where the focus can go at all, an inert page, is the real engine's to hold
// (apps/desktop/e2e/specs/next/windows.spec.ts).
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { StrictMode, useState } from "react";
import { describe, expect, it, vi } from "vitest";

import { BLUR_KEY } from "../frame/blur";
import { useWindows, WindowsProvider } from "../frame/windows";
import { Button } from "./Button";
import { Confirm } from "./Confirm";
import { Help } from "./Help";
import { Menu } from "./Menu";
import { Sheet } from "./Sheet";

/** Two windows, one opened from the other, and a page whose control can go meanwhile. */
function Page({ isThere = true }: { isThere?: boolean }) {
  const [open, setOpen] = useState(0);
  return (
    <WindowsProvider>
      <h1 tabIndex={-1}>Accounts</h1>
      {isThere ? <Button onClick={() => setOpen(1)}>AfkBot1</Button> : null}
      {open > 0 ? (
        <Sheet title="AfkBot1" mark="Java" onClose={() => setOpen(0)}>
          <Button onClick={() => setOpen(2)}>Who may use it</Button>
          {open > 1 ? (
            <Sheet title="A friend" onClose={() => setOpen(1)}>
              <input aria-label="Name" />
            </Sheet>
          ) : null}
        </Sheet>
      ) : null}
    </WindowsProvider>
  );
}
const strict = (isThere = true) => (
  <StrictMode>
    <Page isThere={isThere} />
  </StrictMode>
);
const focused = () => document.activeElement;

describe("Sheet", () => {
  it("takes the focus, says what it is, and gives the focus back at Escape", async () => {
    render(strict());
    const opener = screen.getByRole("button", { name: "AfkBot1" });
    await userEvent.click(opener);

    const dialog = screen.getByRole("dialog", { name: "AfkBot1" });
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    expect(focused()).toBe(dialog);
    expect(opener.closest("[inert]")).not.toBeNull();

    await userEvent.keyboard("{Escape}");

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(opener.closest("[inert]")).toBeNull();
    expect(focused()).toBe(opener);
  });

  it("closes at its X and at a press beside it, not at one in it", async () => {
    render(strict());
    const opener = screen.getByRole("button", { name: "AfkBot1" });
    await userEvent.click(opener);
    await userEvent.click(screen.getByRole("heading", { name: "AfkBot1" }));
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();

    await userEvent.click(opener);
    await userEvent.click(document.querySelector("[data-slot=shade]") as Element);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(focused()).toBe(opener);
  });

  it("over another one keeps that still, and Escape closes one at a time", async () => {
    render(strict());
    await userEvent.click(screen.getByRole("button", { name: "AfkBot1" }));
    const inner = screen.getByRole("button", { name: "Who may use it" });
    await userEvent.click(inner);
    const over = screen.getByRole("dialog", { name: "A friend" });
    expect(inner.closest("[inert]")).not.toBeNull();
    expect(over.closest("[inert]")).toBeNull();

    await userEvent.type(screen.getByRole("textbox", { name: "Name" }), "Alex{Escape}");

    expect(screen.queryByRole("dialog", { name: "A friend" })).toBeNull();
    expect(inner.closest("[inert]")).toBeNull();
    expect(focused()).toBe(inner);
    await userEvent.keyboard("{Escape}");
    expect(focused()).toBe(screen.getByRole("button", { name: "AfkBot1" }));
  });

  it("gives the focus to the page's title when what opened it is gone", async () => {
    const { rerender } = render(strict());
    await userEvent.click(screen.getByRole("button", { name: "AfkBot1" }));
    rerender(strict(false));

    await userEvent.keyboard("{Escape}");

    expect(focused()).toBe(screen.getByRole("heading", { name: "Accounts" }));
  });

  it("leaves Escape to somebody who's still writing a letter with several keys", async () => {
    render(strict());
    await userEvent.click(screen.getByRole("button", { name: "AfkBot1" }));

    act(() => {
      document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", isComposing: true }));
    });

    expect(screen.queryByRole("dialog")).not.toBeNull();
  });
});

describe("the blur behind a window", () => {
  function Blur() {
    const { isBlurred, setBlurred } = useWindows();
    return <Button onClick={() => setBlurred(!isBlurred)}>{isBlurred ? "On" : "Off"}</Button>;
  }
  const blur = () =>
    render(
      <WindowsProvider>
        <Blur />
      </WindowsProvider>,
    );

  it("is on until it's turned off, which this PC remembers", async () => {
    const first = blur();
    await userEvent.click(screen.getByRole("button", { name: "On" }));
    expect(localStorage.getItem(BLUR_KEY)).toBe("off");
    first.unmount();

    blur();
    await userEvent.click(screen.getByRole("button", { name: "Off" }));
    expect(localStorage.getItem(BLUR_KEY)).toBe("on");
  });

  it("is on with anything else kept, and can be turned off where nothing can be kept", async () => {
    localStorage.setItem(BLUR_KEY, "5");
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    blur();

    await userEvent.click(screen.getByRole("button", { name: "On" }));

    screen.getByRole("button", { name: "Off" });
    vi.restoreAllMocks();
  });
});

describe("Menu", () => {
  const menu = (onChoose = vi.fn()) => {
    render(
      <>
        <Menu
          trigger="Server"
          items={[
            { key: "a", label: "Survival", isCurrent: true, onChoose: () => onChoose("a") },
            { key: "b", label: "Skyblock", onChoose: () => onChoose("b") },
          ]}
        />
        <input aria-label="Elsewhere" />
      </>,
    );
    return { onChoose, button: screen.getByRole("button", { name: "Server" }) };
  };
  const entry = (name: string) => screen.getByRole("button", { name });

  it("goes by the keyboard: down, up, around the end, and Escape leads back", async () => {
    const { button } = menu();
    button.focus();
    await userEvent.keyboard("{Enter}");
    expect(button.getAttribute("aria-expanded")).toBe("true");
    expect(entry("Survival").getAttribute("aria-current")).toBe("true");

    await userEvent.keyboard("{ArrowDown}");
    expect(focused()).toBe(entry("Survival"));
    await userEvent.keyboard("{ArrowUp}");
    expect(focused()).toBe(entry("Skyblock"));
    await userEvent.keyboard("{ArrowDown}");
    expect(focused()).toBe(entry("Survival"));

    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("list")).toBeNull();
    expect(button.getAttribute("aria-expanded")).toBe("false");
    expect(focused()).toBe(button);
  });

  it("closes at a choice, and the focus is back on its button before anything else opens", async () => {
    const { onChoose, button } = menu(vi.fn(() => expect(focused()).toBe(button)));
    await userEvent.click(button);

    await userEvent.click(entry("Skyblock"));

    expect(onChoose).toHaveBeenCalledExactlyOnceWith("b");
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("closes when the focus goes elsewhere, when its page scrolls and when the window changes", async () => {
    const { button } = menu();
    await userEvent.click(button);
    await userEvent.click(screen.getByRole("textbox"));
    expect(screen.queryByRole("list")).toBeNull();

    for (const happens of [
      () => document.dispatchEvent(new Event("scroll")),
      () => window.dispatchEvent(new Event("resize")),
    ]) {
      await userEvent.click(button);
      screen.getByRole("list");
      act(() => void happens());
      expect(screen.queryByRole("list")).toBeNull();
    }
  });

  it("stays open while something else scrolls by itself", async () => {
    const { button } = menu();
    await userEvent.click(button);

    act(() => void screen.getByRole("textbox").dispatchEvent(new Event("scroll")));

    screen.getByRole("list");
  });
});

describe("Help", () => {
  it("says its words into a place that a screen reader already listens to", async () => {
    render(<Help about="Who may use it">People on this list can start the bot.</Help>);
    const listens = screen.getByRole("status");
    expect(listens.textContent).toBe("");

    await userEvent.click(screen.getByRole("button", { name: "About: Who may use it" }));
    within(listens).getByText("People on this list can start the bot.");

    await userEvent.keyboard("{Escape}");
    expect(listens.textContent).toBe("");
    expect(focused()).toBe(screen.getByRole("button"));
  });
});

describe("Confirm", () => {
  function Question({ onYes }: { onYes: () => void }) {
    const [asks, setAsks] = useState(false);
    return (
      <>
        <Button onClick={() => setAsks(true)}>Stop</Button>
        {asks ? (
          <Confirm yes="Stop it" onYes={onYes} onNo={() => setAsks(false)}>
            AfkBot1 leaves the server.
          </Confirm>
        ) : null}
      </>
    );
  }

  it("asks with the focus on Cancel, so a key that's still down doesn't say yes", async () => {
    const onYes = vi.fn();
    render(<Question onYes={onYes} />);
    const stop = screen.getByRole("button", { name: "Stop" });
    await userEvent.click(stop);

    screen.getByRole("group", { name: "AfkBot1 leaves the server." });
    expect(focused()).toBe(screen.getByRole("button", { name: "Cancel" }));
    await userEvent.keyboard("{Enter}");
    expect(screen.queryByRole("group")).toBeNull();
    expect(focused()).toBe(stop);

    await userEvent.click(stop);
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("group")).toBeNull();
    expect(onYes).not.toHaveBeenCalled();

    await userEvent.click(stop);
    await userEvent.click(screen.getByRole("button", { name: "Stop it" }));
    expect(onYes).toHaveBeenCalledOnce();
  });
});
