// The e2e specs' fixtures (Plan.md P8.9, ADR-0017).
// - `fakeBackend(context)`: a fresh FakeBackend, answering the page's commands through MSW
//   on Playwright's routing (@msw/playwright). Assets and the page itself pass on to the
//   context's own route.
// - Every context answers its origin's requests from the e2e build on disk (`build`: dist-e2e/ for
//   `test`, the new interface's dist-e2e-next/ for `nextTest`, ADR-0083; e2e/served.ts), with the release CSP (e2e/csp.ts), inside the browser's routing: no server
//   runs and no request of a spec opens a connection, so none can fail as the Windows runner's
//   did three times (`net::ERR_NO_BUFFER_SPACE`). A request the build doesn't answer is a 404.
// - The guards, on every browser spec: an init script records every CSP violation, then
//   freezes `Object.prototype` as Tauri's `freezePrototype` does. At the end the page must
//   hold no `<style>` element, no adopted stylesheet and no stylesheet from another origin,
//   and there must have been no violation, no console error and no uncaught error (a resource
//   that failed to load is reported with its URL, e2e/errors.ts). No shadow root
//   holds a `<style>` either, and only the script editor's adopts a stylesheet: frontend.md's one
//   exception, CodeMirror's constructed sheet (ADR-0036, D16; ADR-0045). The page
//   is served with the release CSP (e2e/csp.ts), so a library that injects a style or
//   evaluates code fails here, as it would in the app.
// - While the theme sweep's Tab walk runs, the window's own focus and blur reach none of the
//   page's listeners (ADR-0020, R260).
// - In the screenshots' project, the page's clock and the fake's are fixed at `NOW`, so no shot
//   depends on when it ran (ADR-0020, S131).
// - `unanswered(page)`: the commands the page sent that have no answer yet, but those the fake
//   keeps open on purpose. A shot and a change to the fake behind the app's back wait until
//   there is none (specs/steps.ts's `idle`), so neither depends on how fast a read was answered.
import { readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { defineNetworkFixture } from "@msw/playwright";
import {
  type BrowserContext,
  test as base,
  expect,
  type Page,
  type Request,
} from "@playwright/test";

import { IPC_PATH } from "./app/fetchInvoke";
import { BASE_URL } from "./base";
import { e2eCsp } from "./csp";
import { consoleError } from "./errors";
import { callName, FakeBackend } from "./fake/backend";
import { handlers } from "./fake/handlers";
import { answer, DOCUMENT } from "./served";
import { NOW, SHOTS_PROJECT } from "./shots";

/** Whether this test runs in the screenshots' project, which shoots rather than measures. */
export function shooting(): boolean {
  return base.info().project.name === SHOTS_PROJECT;
}

/** Where every command goes: `fetchInvoke`'s URL up to the command's name. */
const COMMANDS_URL = `${BASE_URL}${IPC_PATH}`;

/** A context's fake backend, and the commands its pages sent that have no answer yet. */
interface Traffic {
  readonly backend: FakeBackend;
  readonly open: Set<Request>;
}

const TRAFFIC = new WeakMap<BrowserContext, Traffic>();

/**
 * The commands `page` sent that have no answer yet, by name, but those its fake keeps open on
 * purpose (`FakeBackend.keepsOpen`: a held read, the live events watch). None for a page without
 * a fake backend.
 */
export function unanswered(page: Page): readonly string[] {
  const traffic = TRAFFIC.get(page.context());
  if (traffic === undefined) {
    return [];
  }
  return [...traffic.open]
    .map((request) =>
      callName(request.url().slice(COMMANDS_URL.length), request.postDataJSON() ?? {}),
    )
    .filter((name) => !traffic.backend.keepsOpen(name));
}

/** A fresh fake backend that answers the commands of `context`'s pages. */
export async function fakeBackend(context: BrowserContext): Promise<FakeBackend> {
  const backend = new FakeBackend(shooting() ? { now: () => new Date(NOW) } : {});
  const open = new Set<Request>();
  context.on("request", (request) => {
    if (request.url().startsWith(COMMANDS_URL)) {
      open.add(request);
    }
  });
  const over = (request: Request) => {
    open.delete(request);
  };
  context.on("requestfinished", over);
  context.on("requestfailed", over);
  // A command cut off by a new document (a reload, a `goto` right after "Log out") reports no end:
  // its page's open commands end with the document that sent them.
  const endsWithItsDocument = (page: Page) => {
    page.on("framenavigated", (frame) => {
      if (frame === page.mainFrame()) {
        for (const request of open) {
          if (request.frame().page() === page) {
            open.delete(request);
          }
        }
      }
    });
  };
  context.pages().forEach(endsWithItsDocument);
  context.on("page", endsWithItsDocument);
  TRAFFIC.set(context, { backend, open });
  const network = defineNetworkFixture({
    context,
    handlers: handlers(backend),
    onUnhandledFrame: "bypass",
  });
  await network.enable();
  return backend;
}

/** The two interfaces' e2e builds (ADR-0083), which `just e2e` makes before the specs run. */
export type Build = "dist-e2e" | "dist-e2e-next";

/** The header every answer carries, as the app's own pages carry the release CSP. */
const CSP: string = e2eCsp(
  (
    JSON.parse(readFileSync(new URL("../src-tauri/tauri.conf.json", import.meta.url), "utf8")) as {
      app: { security: { csp: string } };
    }
  ).app.security.csp,
);

function isFile(path: string): boolean {
  return statSync(path, { throwIfNoEntry: false })?.isFile() ?? false;
}

/**
 * Answers every request of `context`'s pages to their own origin from the e2e `build` on disk;
 * see the file's header. A route added later (the fake backend's) is asked first.
 */
export async function serveTheBuild(context: BrowserContext, build: Build): Promise<void> {
  const root = fileURLToPath(new URL(`../${build}`, import.meta.url));
  if (!isFile(join(root, DOCUMENT))) {
    throw new Error(`${root} holds no ${DOCUMENT}: build the e2e bundle first (just e2e)`);
  }
  await context.route(
    (url) => url.origin === BASE_URL,
    async (route) => {
      const request = route.request();
      const found = answer(root, request.method(), request.url(), isFile);
      const headers = { "content-security-policy": CSP };
      if (found.status === 200) {
        await route.fulfill({ path: found.file, headers });
      } else {
        await route.fulfill({ status: 404, headers, contentType: "text/plain", body: "" });
      }
    },
  );
}

/** What the guards find on the page at the end. */
interface Found {
  readonly violations: readonly string[];
  readonly styles: number;
  readonly adopted: number;
  readonly foreignSheets: number;
  /** `<style>` elements in any shadow root. */
  readonly shadowStyles: number;
  /** Shadow roots that adopted a stylesheet but aren't the script editor's. */
  readonly strayAdopted: number;
}

/** The specs' `test`: every context serves the build, with the guards on every page. */
export const test = base.extend<{ build: Build; guards: undefined }>({
  build: ["dist-e2e", { option: true }],
  context: async ({ context, build }, use) => {
    await serveTheBuild(context, build);
    await use(context);
  },
  guards: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("console", (message) => {
        if (message.type() === "error") {
          errors.push(consoleError(message.text(), message.location().url));
        }
      });
      page.on("pageerror", (error) => errors.push(error.message));
      if (shooting()) {
        // Before the guards freeze `Object.prototype`, which the clock's own script runs beside.
        await page.clock.setFixedTime(new Date(NOW));
      }
      await page.addInitScript(() => {
        const seen: string[] = [];
        Object.defineProperty(window, "__cspViolations", { value: seen });
        document.addEventListener("securitypolicyviolation", (event) => {
          seen.push(`${event.violatedDirective} ${event.blockedURI}`);
        });
        Object.freeze(Object.prototype);
      });
      // The Tab walk leaves the page at its end and comes back, which the window hears as losing
      // its focus and getting it back. A query read again on focus (the agents', R177) would then
      // change the row after the walk's last stop: the walk's doing, not a Tab's in the row. So
      // while a walk runs (contrast.ts's `__focusWalk`), the window's own focus and blur stop
      // here. A window's own event reaches its listeners in the order they were added, capture
      // or not (Edge, measured), and these come before any of the app's (R260).
      await page.addInitScript(() => {
        const quiet = (event: Event) => {
          if (event.target === window && "__focusWalk" in window) {
            event.stopImmediatePropagation();
          }
        };
        addEventListener("focus", quiet, true);
        addEventListener("blur", quiet, true);
      });

      await use(undefined);

      const found: Found = await page.evaluate(() => {
        const roots: ShadowRoot[] = [];
        const walk = (root: Document | ShadowRoot) => {
          for (const element of root.querySelectorAll("*")) {
            if (element.shadowRoot !== null) {
              roots.push(element.shadowRoot);
              walk(element.shadowRoot);
            }
          }
        };
        walk(document);
        return {
          violations: (window as unknown as { __cspViolations?: string[] }).__cspViolations ?? [],
          styles: document.querySelectorAll("style").length,
          adopted: document.adoptedStyleSheets.length,
          foreignSheets: [...document.styleSheets].filter(
            (sheet) => sheet.href === null || new URL(sheet.href).origin !== location.origin,
          ).length,
          shadowStyles: roots.reduce((sum, root) => sum + root.querySelectorAll("style").length, 0),
          strayAdopted: roots.filter(
            (root) =>
              root.adoptedStyleSheets.length > 0 &&
              !root.host.matches('[data-slot="script-editor"]'),
          ).length,
        };
      });
      expect(found).toEqual({
        violations: [],
        styles: 0,
        adopted: 0,
        foreignSheets: 0,
        shadowStyles: 0,
        strayAdopted: 0,
      });
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

/** The same over the new interface's build (ADR-0083). */
export const nextTest = test.extend({ build: "dist-e2e-next" });

export { expect };
