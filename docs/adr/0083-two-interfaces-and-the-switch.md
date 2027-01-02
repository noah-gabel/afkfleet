# 0083. Two interfaces side by side, and the switch between them

- **Status:** Accepted. The switch stands on today's interface until number 21 of [the build plan](../design/build-plan.md)
- **Date:** 2027-01-01
- **Related:** [The build plan](../design/build-plan.md), number 1; [ADR-0017](0017-fleet-client-and-desktop-conventions-and-phase-8-refinements.md) (the desktop app and its e2e build); [ADR-0020](0020-bot-operations-and-phase-11-refinements.md), S92, S97 and S130 (the theme, the contrast checks, the screenshots)

## Context
The new interface takes about twenty pull requests until it can do what today's does. Until then every release has to be today's app, and the maintainer wants to see the new one grow. A long-lived branch would drift away from `main`; half-built screens behind a setting would ship.

## Decision
**Both interfaces are in `main`, and which one a build has is decided by the page it's built from.** Nothing at run time can change it: no setting, no key, no address.

- **I1. Where it is.** The new interface is `packages/ui/src/next`, with its own root, routes and stylesheet. It uses today's layer under the screens: the client, the queries, the live updates, the session, the checks, the theme's choice. `app/createRuntime.ts` builds that layer for both, and each brings its router. What both share on purpose and would count as a screen stands in one list by its file's name (the live view, ADR-0078).
- **I2. The switch.** The app's page (`apps/desktop/src/main.tsx`) has today's interface, so every build and every release does. `just dev-app next` starts the same app with another dev server's page (`apps/desktop/next`): its configuration changes that one command, so the CSP, the window, its rights and the identifier are the app's own.
- **I3. The check on releases** (`scripts/next-guard.mjs`). The page that the installer embeds is refused when one of its modules is the new interface's, an import the bundler threw away included, or when one of its files holds the new interface's mark, which its code and its styles carry. Without the second, Tailwind would put the new classes into today's styles with no import at all. It runs inside the page's build, so there's no installer with anything of it: on a PC, in CI's `tauri-build` job and at a tag. `just scripts-test` and `just e2e` run it too, and a test plants each kind of leak in the real build.
- **I4. The sources stay apart** (`scripts/next-imports.mjs`): today's interface never imports from the new one, and the new one never shows a screen of today's, however far down the import is.
- **I5. A place is a folder.** `next/places/<place>/` with its route, one line in `places/index.ts`, and its rows in `apps/desktop/e2e/specs/next/<place>.rows.spec.ts`, with their screenshots in a folder of their own. So several places can be built at once.
- **I6. The same gates.** The new interface has an e2e build beside today's, over the same fake server and under the release CSP; its rows hold the same contrast and focus checks, and its stylesheet the same rules of `scripts/theme-guard.mjs`.
- **I7. The look** is the user's, "Soft depth" (D2-1), and stands in two places: `next/styles.css` says what a ground, a corner, a text size and a state look like, and `next/parts/` has the parts that screens are made of. Cards and sheets are rounder than controls and labels have round ends, all as multiples of one `--radius`; `scripts/theme-guard.mjs` holds each interface to its own steps. A window under 960 px is compact by itself, in CSS alone (D2-4). A page of the new build shows every part, and its rows hold what D2-5 asks on top of today's checks: the line around each control at 3:1, and the texts of a control while it has the focus. **What's switched off is at 65 % strength,** buttons, fields, switches and choices alike, where today's interface has 50 % (the maintainer's, 2027-01-02): "They must still look clearly switched off: no hover, no press." One utility, `can-be-off`, holds both, so a press on it goes to what's around it, and a test holds each kind to it in both themes. The standard exempts such texts; the faintest is at 3.06:1 in light and 3.62:1 in dark, and a test holds that it gets no fainter.
- **I8. Windows and motion** (D2-1, D2-2, D2-7, D2-8). A window is a component of ours, since the usual library's adds styles at run time, which the content policy refuses. Under an open one everything else is inert, so the Tab key, a press and a screen reader stay in it; the page and each window remember where the focus was and get it back (`next/frame/windows.tsx`). What moves is moved by `next/motion/`: one loop over the browser's frames that sets position, size and opacity on the user's spring, worked out from the time and not stepped, so a motion turns around in the middle with the speed it has. React takes what's closed off the page at once; what's still seen closing is the same element, inert and unread. One that shows a secret is never put back. Windows' setting for less motion leaves only fades. `data-motion="off"` on `<html>` turns all of it off, for tests and pictures alone. The blur behind a window can be switched off, and this PC keeps that in `localStorage` (`afkfleet.blur`, "on" or "off"), the third key beside the theme (ADR-0020, S92) and the live view's large picture (ADR-0078, V4). None of them is a secret.

**From here on today's interface gets fixes only.** A security fix goes into the shared layer, or into both.

## How number 21 turns it, and the way back
- `apps/desktop/src/main.tsx` and `packages/ui/src/main.tsx` take the new interface. The check on releases then looks for today's instead, and `just dev-app` needs no word.
- The pages with every part (`/parts`) and with the windows (`/windows`) go, with their row files and the way in from the start.
- The colour that Rust gives the window before the page is there has to become the new interface's. Until then `just dev-app next` opens with a short flash of today's grey.
- That release changes nothing on the server or in what the app stores. So going back is installing the version before by hand, which number 21 tries once.
- Number 22 deletes today's screens, once a release with the new ones has proved itself.

## Alternatives considered
- **A flag in one page,** set at build time: both interfaces would be in one module graph, and only the bundler's tree shaking would keep the new one out. A page of its own brings nothing that has to be taken out again.
- **A hidden setting,** so friends could try it: unfinished screens in a release, and a second path through every login.
- **A branch until it's done:** conflicts with every change to the shared layer, and one pull request nobody can read.
