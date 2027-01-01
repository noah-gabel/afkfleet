// Keeps the new interface out of everything that ships, until number 21 of docs/design/build-plan.md
// turns the switch (ADR-0083). Two halves, since each sees what the other can't:
// - **the modules** a page was built from (`nextModules`): an import that the bundler threw away
//   again, or a stylesheet's `@import`, is in no file's text;
// - **the files** the page became (`nextInFiles`): Tailwind reads every class under packages/ui/src,
//   so without styles.css' `@source not` the new interface's classes would be in today's styles
//   with no import at all. They're found by a mark that the new interface carries in its code and
//   in its styles (packages/ui/src/next/frame/rootRoute.tsx and next/styles.css).
//
// scripts/notices.mjs' `buildPage` asks both. It builds the page that the installer embeds, so an
// installer with anything of the new interface in it isn't made, here, in CI's tauri-build job or at
// a release; and its own test runs the same in `just scripts-test`. scripts/e2e-bundle-guard.mjs asks
// the second one of both shipped bundles in `just e2e`, and proves there that the new interface's own
// build holds the mark, in its code and in its styles.
//
// Tests: scripts/next-guard.test.mjs, which plants each kind of leak in the real build.
import path from "node:path";

/** The mark, which the new interface's own files hold, and nothing else may. */
export const NEXT_MARK = "afkfleet-next-interface";

/** The folders of the new interface, from the repository's root. */
export const NEXT_FOLDERS = [
  "packages/ui/src/next",
  "apps/desktop/next",
  "apps/desktop/e2e/next",
  "apps/desktop/e2e/specs/next",
];

/** `file` from the repository's `root`, with `/`, without a bundler's `\0` and query. */
function fromRoot(root, file) {
  const plain = file.replace(/^\0/, "").replace(/[?#].*$/, "");
  return path.relative(root, path.resolve(root, plain)).replaceAll("\\", "/");
}

/** Whether `file`, from the repository's root with `/`, is the new interface's. */
export function isNext(file) {
  return NEXT_FOLDERS.some((folder) => file.startsWith(`${folder}/`));
}

/** The new interface's files among the `modules` a page was built from, from `root`, in order. */
export function nextModules(root, modules) {
  return [...new Set([...modules].map((file) => fromRoot(root, file)).filter(isNext))].sort();
}

/** The names of the `files`, each `{ path, text }`, that hold the new interface's mark. */
export function nextInFiles(files) {
  return files.filter(({ text }) => text.includes(NEXT_MARK)).map((file) => file.path);
}

/** Throws, naming each, when a page's `modules` or `files` hold anything of the new interface. */
export function refuseNext(root, { modules, files }) {
  const found = [
    ...nextModules(root, modules).map((file) => `it was built from ${file}`),
    ...nextInFiles(files).map((file) => `its file ${file} holds "${NEXT_MARK}"`),
  ];
  if (found.length > 0) {
    throw new Error(
      `the page that ships holds the new interface, which no release may before its switch (ADR-0083):\n- ${found.join("\n- ")}`,
    );
  }
}
