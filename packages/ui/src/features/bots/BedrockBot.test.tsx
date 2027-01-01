// A Bedrock account's bot on its page (P18.56, ADR-0074): what it waits for, and where it may play.
import { cleanup, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { ApiClient } from "../../api/ApiClient";
import type { MeResponse } from "../../generated/MeResponse";
import type { UnplacedReason } from "../../generated/UnplacedReason";
import { account, BEDROCK_NAME, bedrockAccount, LINKS_BEDROCK } from "../../test/accounts";
import { me } from "../../test/fixtures";
import { bot } from "../../test/live";
import { atBot } from "../../test/signedIn";
import { refusal } from "../../test/signIn";

/** What only an Admin or the Owner can act on. */
const SET_UP =
  "A Bedrock bot needs an agent online with the translator beside it. Turn the translator on, or check that it runs. The runbook says how, under “The translator to Bedrock Edition”.";

/** A Bedrock bot that should run and waits for `why`. */
function waiting(why: UnplacedReason) {
  return bot(1, {
    account: bedrockAccount(1),
    desired_state: "running",
    server_address: "play.example.com",
    status: { kind: "unplaced", why },
  });
}

/** `shown`'s page, as `user`. */
async function botScreen(
  shown: ReturnType<typeof bot>,
  user: MeResponse = LINKS_BEDROCK,
  handlers: Partial<ApiClient> = {},
) {
  const app = await atBot(shown.id, { bot: async () => shown, ...handlers }, { user });
  await screen.findByRole("heading", { name: shown.account.name, level: 1 });
  return app;
}

describe("a Bedrock bot's page", () => {
  it.each<[string, MeResponse]>([
    ["an Admin", LINKS_BEDROCK],
    ["the Owner", me("owner")],
  ])("tells %s what to do while no agent has a translator", async (_who, user) => {
    await botScreen(waiting("no_translator"), user);

    expect(screen.getByText("No agent with a Bedrock translator")).toBeDefined();
    expect(screen.getByText(SET_UP)).toBeDefined();
  });

  it("tells a Member the reason alone", async () => {
    await botScreen(waiting("no_translator"), me("member"));

    expect(screen.getByText("No agent with a Bedrock translator")).toBeDefined();
    expect(screen.queryByText(SET_UP)).toBeNull();
  });

  it("says nothing of a translator while it waits for something else", async () => {
    await botScreen(waiting("server_not_listed"));

    expect(screen.getByText("Server not on the host's Bedrock list")).toBeDefined();
    expect(screen.queryByText(SET_UP)).toBeNull();
  });

  it("shows a server that isn't on the host's list at its field, and keeps what was typed", async () => {
    const text = "This host allows Bedrock bots only on the servers in its configuration.";
    const app = await botScreen(waiting("no_translator"), LINKS_BEDROCK, {
      patchBot: async () => {
        throw refusal(422, "validation_failed", {
          fields: [{ path: "server_address", message: text }],
        });
      },
    });
    const settings = within(screen.getByRole("region", { name: "Settings" }));
    await app.user.click(settings.getByRole("button", { name: "Change" }));
    const field = settings.getByLabelText("Server address") as HTMLInputElement;
    await app.user.clear(field);
    await app.user.type(field, "mc.example.com");

    await app.user.click(settings.getByRole("button", { name: "Save" }));

    expect(await settings.findByText(text)).toBeDefined();
    expect(field.getAttribute("aria-invalid")).toBe("true");
    expect(field.value).toBe("mc.example.com");
  });

  it("says where its server is set which servers it's for; a Java bot's says nothing of it", async () => {
    const sentence = /A Bedrock account is only for servers that allow bots\./;
    for (const [shown, says] of [
      [waiting("no_translator"), 1],
      [bot(1, { account: account(1), server_address: "play.example.com" }), 0],
    ] as const) {
      const app = await botScreen(shown);
      await app.user.click(screen.getByRole("button", { name: "Change" }));

      expect(screen.getByLabelText("Server address")).toBeDefined();
      expect(screen.queryAllByText(sentence)).toHaveLength(says);
      cleanup();
    }
  });

  it("names it in full, spaces and all", async () => {
    const name = `${BEDROCK_NAME} And Its Long Gamertag`.slice(0, 32);
    await botScreen(bot(1, { account: bedrockAccount(1, { name }) }));

    expect(screen.getByRole("heading", { level: 1 }).textContent).toBe(name);
  });
});
