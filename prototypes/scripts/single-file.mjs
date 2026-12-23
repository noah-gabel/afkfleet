// Writes the prototype as one HTML file that opens from the disk, with no server and no network.
//
//   node scripts/single-file.mjs      (after `vite build`; `pnpm single` does both): the friends' file
//   node scripts/single-file.mjs --mine      (`pnpm mine`): the user's own, with Mojang's textures
//
// It takes the build in target/dist/, puts the script and the styles into the page (the fonts are
// already `data:` URLs in the styles) and adds a CSP that allows only what's inline, so the browser
// itself refuses any request. It fails, and writes nothing, if anything in the result still points
// outside the file, or if the friends' file holds any picture or any byte of Mojang's (no-mojang.mjs).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { foundIn } from "./no-mojang.mjs";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const IS_MINE = process.argv.includes("--mine");
const DIST = join(ROOT, "target", IS_MINE ? "dist-mine" : "dist");
const OUT = join(ROOT, "target", `afkfleet-prototype${IS_MINE ? "-mine" : ""}.html`);

const CSP =
  "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; font-src data:; img-src data:";

/** What of `url` is outside the file: everything but `data:` and a fragment. */
const isOutside = (url) => !/^(?:data:|#)/i.test(url);

/** Every reference in `page` (markup, `scripts` and `styles`) that leaves the file. */
function outsideReferences(markup, scripts, styles) {
  const found = [];
  // The page's own markup: no attribute may load or link anything.
  for (const [, url] of markup.matchAll(/\b(?:src|href)\s*=\s*["']?([^"'\s>]*)/gi)) {
    if (isOutside(url)) {
      found.push(`the page: ${url}`);
    }
  }
  for (const [, url] of styles.matchAll(/url\(\s*["']?([^"')]*)/gi)) {
    if (isOutside(url)) {
      found.push(`the styles: url(${url.slice(0, 80)})`);
    }
  }
  if (/@import\b/i.test(styles)) {
    found.push("the styles: an @import");
  }
  // The script's own texts name attributes too (React's selectors), so there only a real address counts.
  const inScript =
    /(?:\b(?:src|href)\s*=\s*\\?["']?|url\(\s*\\?["']?)((?:https?:|file:|\/\/)[^"'`\s)]*)/gi;
  for (const [, url] of scripts.matchAll(inScript)) {
    found.push(`the script: ${url.slice(0, 80)}`);
  }
  // A module that imports another one would need a file beside it.
  if (/\bimport\s*\(|^\s*import\b|[;}]import\s*["'{*]/m.test(scripts)) {
    found.push("the script: an import");
  }
  return found;
}

const read = (path) => readFileSync(join(DIST, path), "utf8");

const scripts = [];
const styles = [];
let markup = read("index.html");
// Each tag is replaced by a mark first, so the checks see the page without what goes into it.
markup = markup.replace(/<script\b[^>]*\bsrc="([^"]+)"[^>]*><\/script>/g, (_tag, path) => {
  scripts.push(read(path));
  return `<!--script ${scripts.length - 1}-->`;
});
markup = markup.replace(/<link\b[^>]*\brel="stylesheet"[^>]*>/g, (tag) => {
  const path = /\bhref="([^"]+)"/.exec(tag)?.[1];
  if (path === undefined) {
    throw new Error(`a stylesheet without an address: ${tag}`);
  }
  styles.push(read(path));
  return `<!--style ${styles.length - 1}-->`;
});

const problems = outsideReferences(markup, scripts.join("\n"), styles.join("\n"));
if (scripts.length === 0 || styles.length === 0) {
  problems.push("the build has no script or no stylesheet to put in");
}
if (styles.some((style) => /<\/style/i.test(style))) {
  problems.push("the styles hold a closing style tag");
}
if (problems.length > 0) {
  process.stderr.write(`Not written: it still points outside the file.\n${problems.join("\n")}\n`);
  process.exit(1);
}

// Replacer functions, so a `$` in the code stays a `$`. Inside a script element the parser ends at
// `</script` and changes its mode at `<!--`, whatever the script means by them.
const page = markup
  .replace(
    "<head>",
    () => `<head>\n    <meta http-equiv="Content-Security-Policy" content="${CSP}" />`,
  )
  .replace(/<!--style (\d+)-->/g, (_mark, at) => `<style>${styles[Number(at)]}</style>`)
  .replace(/<!--script (\d+)-->/g, (_mark, at) => {
    const code = scripts[Number(at)].replace(/<(\/script|!--)/gi, (_all, rest) => `<\\${rest}`);
    return `<script type="module">${code}</script>`;
  });

const { problems: mojangs, checked } = foundIn(page);
if (!IS_MINE && mojangs.length > 0) {
  process.stderr.write(`Not written: the friends' file isn't clean.\n${mojangs.join("\n")}\n`);
  process.exit(1);
}
writeFileSync(OUT, page);
process.stdout.write(
  `${OUT}\n${Math.round(Buffer.byteLength(page) / 1024)} KB, all of it inline\n` +
    (IS_MINE
      ? "It holds Mojang's textures: it's yours alone, don't pass it on.\n"
      : `Nothing of Mojang's in it: ${checked}\n`),
);
