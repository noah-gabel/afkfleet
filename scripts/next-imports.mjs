// Keeps the two interfaces apart in the sources (ADR-0083).
//
//   node scripts/next-imports.mjs
//
// - Nothing outside the new interface's folders (scripts/next-guard.mjs' NEXT_FOLDERS) imports
//   anything of it, so a fix in today's app can never bring it along.
// - Nothing the new interface imports, however far down, is a screen of today's: what it shares is the
//   layer under the screens. Today's screens are every `.tsx` of packages/ui/src's `features/` and
//   `components/`, App, the routers, the entries and the stylesheet. What's shared on purpose stands in
//   SHARED by its name, so a new file there is refused until somebody adds it.
//
// Imports are followed through the sources as written: types, tests, `import()`, a worker's file in
// `new URL(…, import.meta.url)` and a stylesheet's `@import` count too. What Vite built is
// scripts/next-guard.mjs' to check. Exits with 1, naming each problem.
// Tests: scripts/next-imports.test.mjs, which also runs it on the repository.
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

import { isNext } from "./next-guard.mjs";
import { imports as styleImports } from "./notices.mjs";
import { lex } from "./theme-guard.mjs";

const UI = "packages/ui";

/**
 * Files that would count as today's screens and that both interfaces show, each by its name: the
 * live view, which was built for the new one (ADR-0078) and comes in through its `index.ts`.
 */
export const SHARED = [
  `${UI}/src/features/live-view/LiveView.tsx`,
  `${UI}/src/features/live-view/MapSigns.tsx`,
];

/** Today's interface outside `features/` and `components/`. */
const TODAY = [
  "App.tsx",
  "app/rootRoute.tsx",
  "app/router.tsx",
  "index.ts",
  "main.tsx",
  "styles.css",
].map((file) => `${UI}/src/${file}`);

/** Whether `file`, from the repository's root with `/`, is a screen of today's interface. */
export function isTodays(file) {
  return (
    TODAY.includes(file) ||
    (/^packages\/ui\/src\/(?:features|components)\/.*\.tsx$/.test(file) && !SHARED.includes(file))
  );
}

/** What `source` imports, as it's written there: of a stylesheet, its `@import`s. */
export function specifiers(file, source) {
  if (file.endsWith(".css")) {
    return styleImports(source);
  }
  const { code } = lex(source);
  const found = [];
  for (const pattern of [
    /\bfrom\s*(["'])([^"'\n]+)\1/g,
    /\bimport\s*(["'])([^"'\n]+)\1/g,
    /\bimport\s*\(\s*(["'`])([^"'`\n]+)\1/g,
    /\bnew\s+URL\s*\(\s*(["'`])([^"'`\n]+\.(?:tsx?|css))\1\s*,\s*import\.meta\.url/g,
  ]) {
    found.push(...[...code.matchAll(pattern)].map((match) => match[2]));
  }
  return found;
}

/** The targets of a package.json's `exports` or `imports` `map` for `name`, its one `*` filled in. */
function mapped(map, name) {
  for (const [key, target] of Object.entries(map)) {
    const [before, after] = key.split("*");
    if (after === undefined ? key === name : name.startsWith(before) && name.endsWith(after)) {
      return target.replace("*", name.slice(before.length, name.length - (after ?? "").length));
    }
  }
  return null;
}

/**
 * The file `specifier` in `from` names, from `root` with `/`; null for a package of others. Throws for
 * one of ours that isn't there, so that nothing goes unread.
 */
export function resolved(root, from, specifier) {
  const plain = specifier.replace(/\?.*$/, "");
  let target = null;
  if (plain.startsWith(".")) {
    target = path.posix.join(path.posix.dirname(from), plain);
  } else if (plain.startsWith("#") || /^@afkfleet\/ui(?:\/|$)/.test(plain)) {
    const manifest = JSON.parse(readFileSync(path.join(root, UI, "package.json"), "utf8"));
    const inside = plain.startsWith("#")
      ? mapped(manifest.imports, plain)
      : mapped(manifest.exports, plain.replace("@afkfleet/ui", "."));
    if (inside === null) {
      throw new Error(`${from} imports ${specifier}, which ${UI}/package.json doesn't name`);
    }
    target = path.posix.join(UI, inside);
  }
  if (target === null) {
    return null;
  }
  for (const end of ["", ".ts", ".tsx", "/index.ts", "/index.tsx"]) {
    const file = path.join(root, `${target}${end}`);
    if (existsSync(file) && statSync(file).isFile()) {
      return `${target}${end}`;
    }
  }
  throw new Error(`${from} imports ${specifier}, which isn't there`);
}

/** Every source of the frontend, from `root` with `/`. */
export function sources(root) {
  return ["packages/ui/src", "apps/desktop/src", "apps/desktop/next", "apps/desktop/e2e"]
    .flatMap((folder) =>
      readdirSync(path.join(root, folder), { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile() && /\.(?:tsx?|css)$/.test(entry.name))
        .map((entry) => path.relative(root, path.join(entry.parentPath, entry.name))),
    )
    .map((file) => file.replaceAll("\\", "/"))
    .filter((file) => !file.startsWith(`${UI}/src/generated/`))
    .sort();
}

/** Every import that joins the two interfaces, in the repository at `root`; see the module comment. */
export function problems(root) {
  const read = new Map();
  const importsOf = (file) => {
    if (!read.has(file)) {
      const source = /\.(?:tsx?|css)$/.test(file)
        ? readFileSync(path.join(root, file), "utf8")
        : "";
      const targets = specifiers(file, source).map((one) => resolved(root, file, one));
      read.set(
        file,
        targets.filter((target) => target !== null),
      );
    }
    return read.get(file);
  };
  const found = [];
  const all = sources(root);
  for (const file of all.filter((one) => !isNext(one))) {
    for (const target of importsOf(file).filter(isNext)) {
      found.push(`${file} imports ${target}: today's interface never takes from the new one`);
    }
  }
  // From every file of the new interface, each of today's screens once, with the way there.
  const way = new Map(all.filter(isNext).map((file) => [file, [file]]));
  const open = [...way.keys()];
  for (let file = open.shift(); file !== undefined; file = open.shift()) {
    for (const target of importsOf(file)) {
      if (!way.has(target)) {
        way.set(target, [...way.get(file), target]);
        if (isTodays(target)) {
          found.push(
            `${way.get(target).join(" → ")}: the new interface never shows a screen of today's`,
          );
        } else {
          open.push(target);
        }
      }
    }
  }
  return found;
}

if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = problems(fileURLToPath(new URL("..", import.meta.url)));
  for (const problem of found) {
    process.stderr.write(`${problem}\n`);
  }
  process.exit(found.length === 0 ? 0 : 1);
}
