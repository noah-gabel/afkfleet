---
paths:
  - "packages/**"
  - "apps/desktop/**"
  - "crates/fleet-api-types/src/app.rs"
---

# Frontend rules
Moved from `CLAUDE.md` word for word; it points here.

**Structure**
- `packages/ui` doesn't know about the platform: it **never imports `@tauri-apps/*`**.
- `apps/desktop` implements `ApiClient` as `TauriApiClient`, with `invoke` injected, and passes it to `<App apiClient={…} />`. It imports only `@tauri-apps/api/core`: any other Tauri API needs a capability grant and an ADR. Biome's `noRestrictedImports` enforces both rules (ADR-0017).
- A new command changes build.rs's `COMMANDS`, `lib.rs`'s `generate_handler!`, `capabilities/main.json`, `scripts/tauri-hardening.mjs`, `src-tauri/tests/ipc-contract.json`, `ApiClient` with `API_METHODS`, `TauriApiClient`, `FakeApiClient`, `UnavailableApiClient`, `validated.ts`, `app/watched.ts`, the e2e fake's `COMMANDS` and the number of commands `src-tauri/tests/acl.rs` pins, together.
- Organize by feature: `src/features/<feature>/{components,hooks,routes}` with tests alongside. Shared primitives go in `src/components/ui` (shadcn).
- `apps/desktop/e2e` is the e2e build: the app's UI with the real `TauriApiClient` over a fetch-based `invoke`, its fake backend answering through MSW in the Playwright process. It never ships: Biome refuses any import of it in `apps/desktop/src`, and `just e2e`'s bundle guard checks both shipped bundles (ADR-0017).
- **shadcn components are copied from the registry** (`https://ui.shadcn.com/r/styles/radix-nova/<name>.json`), never added with the CLI, which installs packages of its own choosing. The copy gets the CLI's edits (aliases, no `"use client"`), its `radix-ui` import becomes the single `@radix-ui/react-*` package, and a lint finding gets a minimal code fix, never an ignore comment; the file's header lists every edit (ADR-0017).

**Data and state**
- Components use hooks (`useBots()`, …) built on TanStack Query over the injected `ApiClient`. **Never call `fetch` or `invoke` inside a component.**
- TanStack Query holds server state; small `zustand` stores hold UI-only state, one set per `App` (`app/stores.ts`).
- **The one exception is a bot's live facts** (ADR-0063): they are in `stores.facts`, never in the query cache. They come from two places in a fixed order (a watch's answer, then the events' frames), and they hold where a bot stands, which stays in memory only and goes at the session's end. A component reads them only through `useLiveFacts`; nothing else sends a watch, since a watch sets the session's whole watch (`app/factsWatcher.ts`).
- **A call whose request or answer carries a secret** (a password, a TOTP secret or QR code, recovery codes, an invite code, a Microsoft link's user code) **is a direct call** through `useApiClient()`, never a TanStack query or mutation, which would keep it in their caches: `login`, `register`, `loginMfa`, `mfaEnroll`, `mfaConfirm`, `mfaReset`, `stepUp`, `changePassword`, `createInvite`, `startLink`, `relinkAccount`, `sendChat`, `sendCommand` (a typed command can hold a password), `createMode`, `createModeWithCommands`, `updateMode`, `updateModeWithCommands` (a mode's chat step can too, R157), `convertToScript` (it sends a step mode's chat steps and answers them as declared messages; ADR-0046). The secret lives only in the component's state and is dropped when its step ends (ADR-0017, ADR-0018). The chat history (`botChat`) stays a cached query: a command's arguments reach only Manage holders (S6, S9), it lives in memory only, and it's dropped at the session's end and at `bot_removed` (the user's choice, ADR-0020, U34).
- Every call goes through the watched client (`app/watched.ts`): it raises the banner on `unreachable`/`timed_out`/`certificate` and ends a signed-in session on `no_session`. Don't handle those codes again in a screen.
- Forms use react-hook-form with zod schemas that mirror the server's limits (`src/api/schemas.ts`). The server stays authoritative.
- `App` wraps its client in `validated()`, so every input passes its zod schema before any call. `src/api/limits.ts` holds only numeric constants named like the Rust ones; fleet-api-types' `tests/limits.rs` keeps them equal. The bot page's `UNREAD` set (`features/bots/sight.ts`, the screens whose slots a script doesn't read) is held to fleet-core's `ScreenKind::shows_slots` by fleet-api-types' `tests/sight.rs`, which reads that one declaration: keep its name, its type and each kind as a quoted text.
- Every API call rejects with an `ApiError` holding a `CommandError`. A switch on its `code` is exhaustive (it's closed: the Rust side ships with the UI); a switch on `api.code`, or on any other open value, always has a default branch that shows the message and the request ID (`describeError`).
- API types come only from `src/generated/` (ts-rs). **Never edit generated files**; run `just gen`. Biome ignores `src/generated/`.

**Safety**
- Never use `dangerouslySetInnerHTML`, `eval` or `new Function`. Nor may a library at runtime: the release CSP has no 'unsafe-eval'. zod is imported only from `src/api/zod.ts`, which makes it jitless (Biome enforces it; `src/api/zod.test.ts` checks it).
- **No runtime styles.** The release CSP has `style-src 'self'`, so a `<style>` element or a constructed stylesheet added at runtime is blocked in the real build while `just dev-app` shows nothing wrong. Every Vitest test ends with a check that the document holds none (`src/test/styleGuard.ts`). **The one exception:** the script editor's shadow root (host `[data-slot="script-editor"]`) adopts CodeMirror's constructed stylesheet, which Edge's CSP allows there and only there; the guard allows it in that root alone, refuses a `<style>` in any shadow root, and the CSP is unchanged (ADR-0036, D16; ADR-0045). The editor's theme is the app's tokens only (`features/scripts/theme.ts`), and its host draws the focus outline through the one focus rule. sonner is patched for this (`patches/sonner@<version>.patch`); a sonner bump redoes the patch and runs `Toaster.test.tsx` (ADR-0017). Check a new UI dependency in a `just app-build-check` exe too.
- **No hard-coded colour.** Every colour is a theme token in `src/styles.css`, defined in both `:root` and `.dark`; Tailwind's own palette is reset, and `scripts/theme-guard.mjs` (`just scripts-test`) refuses a palette class, a colour literal or a colour value in a component. A new shadcn copy with `bg-black/50` gets a token, listed among the file's edits (ADR-0020, S95). A native select is `components/NativeSelect`, never `<select>`, which the same guard refuses: WebView2 paints its open list from the select's colours, and that list isn't in the DOM (ADR-0020, K's "As built").
- **WCAG AA is enforced.** Every text holds 4.5:1 (3:1 for large) and every focus stop an outline at 3:1, in both themes, in `apps/desktop/e2e/specs/theme-sweep.spec.ts`. Only the one rule in `styles.css` draws a focus outline; the six code boxes alone show their focus in their cells instead, marked `data-focus-indicator="cells"` on the input, which the same sweep reads from the cells (the user's choice, U103, S121). A new screen or state adds a sweep row, and there is no list of known failures (ADR-0020, S97, S107, S108). **Every sweep row is also its screenshot baseline** (the user's choice, ADR-0020, U97, U125, S131), in `apps/desktop/e2e/baselines/`, made only by `just shots-update` in the pinned container and never by the Edge suite: a new screen or state brings its row and its baseline together, and a removed row takes its baselines with it (a compare fails on one no row shoots, PR #92's review). A row that shows a tooltip isn't shot (`skip`), and one taller than its window declares a fixed height, or its top and its end. A tooltip (`components/Tooltip`) goes only on an icon-only control, takes no pointer and closes on leaving it, which gives up WCAG 1.4.13's Hoverable (the user's choice, U102). Every corner comes from the `--radius` scale, which the same guard enforces (U101). Fonts are never inlined as `data:` (S111).
- **One way back** (the user's choice, ADR-0020, U111, S126): the frame's Back, its side-button and Alt+Left go through `features/shell/hooks/useBack.ts`, never past this sign-in's first screen. A screen gets no back link of its own. Leaving something now gone, or a finished or cancelled flow, navigates with `replace`.
- **The content column is the one scroller** (ADR-0020, S123): the root is the window's height, so a screen never sets `min-h-screen` or `100dvh` to fill it. A two-column screen switches on `@min-[53rem]/content`, never a viewport query, as the sidebar takes part of the window (U105, U113).
- `localStorage` holds one key, `afkfleet.theme`, a closed list and no secret; nothing else goes there (ADR-0020, S92).
- Chat is rendered as plain text.
- External links open only through the Rust-side opener command.

**Quality**
- TypeScript strict; no `any`; no non-null `!` without a comment.
- Tests use Testing Library (query by role or label), with a `FakeApiClient` or MSW standing in for the API. Playwright covers flows.

## The live view (ADR-0078)
- **`src/features/live-view/index.ts` is its one entrance:** bytes and a pack in, typed states out. Nothing else of the folder is imported from outside, or the app's start grows by it. Only `eyes/` imports `three`; `core/`, `form/`, `pack/`, `mesh/` and `map/raster.ts` run in a worker and touch no DOM.
- **Missing and hidden are never drawn as air or as a block.** Whatever draws the world asks `mesh/looks.ts`, which answers them as kinds of their own; a code it doesn't know is missing.
- **The reader counts before it takes:** a refused message changes nothing but that the viewer is behind. A bound or a mark is a constant in `form/caps.ts`, named like fleet-core's; a change to the form changes both readers and the golden files together (ADR-0076).
- **Whatever it makes has an end in `close()`:** a buffer, a texture, a listener, a frame that was asked for. A frame is asked for only when something changed.
- **A kind's shape is `shapes.ts`'s to say,** and a colour of the world is a token that `palette.ts` reads.
- **Its page for development and the specs** is `apps/desktop/e2e/app/liveView.tsx` (`/?page=live-view`), with worlds made up in `testing/`: never one of Mojang's pictures, in a test or a screenshot.

## The desktop app's IPC types
- The desktop app's IPC types (`CommandError`, the login step, the logout outcome, the server profile's types, the live events' updates) live in `fleet-api-types::app`: exported by `just gen` with the DTOs, left out of the `OpenAPI` document (ADR-0017).
