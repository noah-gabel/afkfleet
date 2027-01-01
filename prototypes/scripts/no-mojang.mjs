// Whether a built page is free of Mojang's textures. The friends' file must be, and its build fails if it
// isn't (single-file.mjs).
//
//   node scripts/no-mojang.mjs <file.html>      (exits with 1 if it finds something)
//
// It doesn't trust the build's switch. What may be in the page as data is a closed list: the prototype's
// own three font files, and the two line drawings the script editor's library (CodeMirror) brings, each
// letter for letter. Any other `data:` address fails, any text that decodes to a picture fails, and if the
// textures lie in target/mojang/, any piece of one of them fails too, in base64 (at each of its three
// shifts), in hex, or as plain bytes.
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const FONTS = [
  "@fontsource-variable/geist/files/geist-latin-wght-normal.woff2",
  "@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-400-normal.woff2",
  "@fontsource/ibm-plex-mono/files/ibm-plex-mono-latin-600-normal.woff2",
];
const SVG = 'data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" ';
/** CodeMirror's own: the arrow that marks a tab, and the frame its wavy line under a mistake is put into. */
const DRAWINGS = [
  `${SVG}width="200" height="20"><path stroke="%23888" stroke-width="1" fill="none" d="M1 10H196L190 5M190 15L196 10M197 4L197 16"/></svg>`,
  /data:image\/svg\+xml,<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" \$\{[\w$]{1,8}\}>\$\{encodeURIComponent\([\w$]{1,8}\)\}<\/svg>/,
];
const TEXTURES = join(ROOT, "target", "mojang", "textures.json");

/** How each kind of picture begins. */
const PICTURES = {
  PNG: "89504e47",
  JPEG: "ffd8ff",
  GIF: "47494638",
  WebP: "52494646",
};
/** Shorter runs of letters are words and names of the code. */
const SHORTEST = 60;
/** So many bytes of a texture in a row are no chance. */
const PIECE = 18;

/** `bytes` as they'd stand inside a longer base64 text, at each of the three shifts. */
function shifts(bytes) {
  return [0, 1, 2].map((shift) => {
    const text = Buffer.concat([Buffer.alloc(shift), bytes])
      .toString("base64")
      .replace(/=+$/, "");
    // The first and the last signs depend on what stands beside.
    return text.slice(shift === 0 ? 0 : 4, -4);
  });
}

/** What of `page` is a picture or Mojang's, and what was checked. */
export function foundIn(page) {
  const problems = [];
  const fonts = new Set(
    FONTS.map((path) => readFileSync(join(ROOT, "node_modules", path)).toString("base64")),
  );
  // Once each: a second one would be somebody else's.
  const bare = DRAWINGS.reduce((text, drawing) => text.replace(drawing, () => ""), page);
  let clean = bare;
  let known = 0;
  // An address has a type (`data:font/woff2;base64,…`); a script's own field called `data:` has none.
  for (const [address, data = ""] of bare.matchAll(
    /data:[a-z]+\/[\w.+-]+(?:;[\w=-]+)*,([^"'`)\s]*)/gi,
  )) {
    if (fonts.has(data)) {
      known += 1;
      clean = clean.replace(address, () => "");
    } else if (data !== "") {
      // With nothing in it, it's the unused code that would show a texture.
      problems.push(`an address that isn't one of the fonts: ${address.slice(0, 60)}`);
    }
  }
  const runs = clean.match(new RegExp(`[A-Za-z0-9+/]{${SHORTEST},}`, "g")) ?? [];
  for (const run of runs) {
    for (let shift = 0; shift < 4; shift += 1) {
      const start = Buffer.from(run.slice(shift), "base64").toString("hex", 0, 4);
      const kind = Object.keys(PICTURES).find((one) => start.startsWith(PICTURES[one]));
      if (kind !== undefined) {
        problems.push(`a ${kind} as text: ${run.slice(0, 60)}`);
      }
    }
  }
  let compared = "no textures here to compare with";
  if (existsSync(TEXTURES)) {
    const textures = Object.entries(JSON.parse(readFileSync(TEXTURES, "utf8")));
    const plain = Buffer.from(page, "utf8");
    let pieces = 0;
    for (const [name, text] of textures) {
      const bytes = Buffer.from(text, "base64");
      // From behind what every small PNG begins with: the texture's own colours and pixels.
      for (let at = 33; at + PIECE <= bytes.length - 12; at += PIECE) {
        const piece = bytes.subarray(at, at + PIECE);
        pieces += 1;
        const texts = [...shifts(piece), piece.toString("hex")];
        if (plain.includes(piece) || texts.some((one) => page.includes(one))) {
          problems.push(`a piece of ${name}`);
          break;
        }
      }
    }
    compared = `${pieces} pieces of ${textures.length} textures compared`;
  }
  return {
    problems,
    checked: `${known} addresses, all of them the fonts; ${runs.length} long texts, none a picture; ${compared}.`,
  };
}

if (process.argv[1] !== undefined && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [, , file] = process.argv;
  if (file === undefined) {
    process.stderr.write("Which file?\n");
    process.exit(2);
  }
  const { problems, checked } = foundIn(readFileSync(file, "utf8"));
  process.stdout.write(
    problems.length === 0
      ? `Clean: ${checked}\n`
      : `${problems.length} found, among them:\n${problems.slice(0, 5).join("\n")}\n`,
  );
  process.exit(problems.length === 0 ? 0 : 1);
}
