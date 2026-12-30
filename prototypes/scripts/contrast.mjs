// Measures D2's contrast, on the screen's own pixels: every text, field, icon, state and control of the
// app against what's really behind it, and the outline of every kind of control that has the focus.
//
// Run `pnpm single` first (and `pnpm mine` for the user's own file), then from this folder:
// `node scripts/contrast.mjs`. With a word, only the screens with it in their name: `… contrast.mjs payout`;
// with `--one`, only look 2 in the dark at 1100; with `--decided`, only look 2 without the tuning panel's
// alternatives, in both files, both themes and both sizes: that one opens a single browser and works through
// everything in it, since several at once took more memory than a PC may have left, so it takes far longer.
// None of them writes the report.
// It writes target/shots/d2/contrast.md and, for everything below its limit, a picture into
// target/shots/d2/contrast/ (git ignores target/). About five minutes. Exit code 1 if something that
// has a limit is below it.
//
// How a text is measured: the page stands still and is pictured twice. Once without the text, which is
// what's really behind it, whatever lies there: a card, a progress bar, an item's texture. Once with a
// block of the text's own colour in the text's place, which is what the text really looks like, faded
// things included. Then the two are compared pixel by pixel where the letters stand, and the worst pixel
// counts.
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";
import { app, chromium, FILE, load, MINE, OUT, walkTo } from "./edge.mjs";
import { SCREENS } from "./screens.mjs";

const PICTURES = join(OUT, "contrast");
const MOJANG = join(dirname(fileURLToPath(import.meta.url)), "../target/mojang");
mkdirSync(PICTURES, { recursive: true });

const isOne = process.argv.includes("--one");
const isDecided = process.argv.includes("--decided");
const asked = process.argv.slice(2).filter((word) => !word.startsWith("--"));
const wrong = asked.filter((word) => !SCREENS.some(([name]) => name.includes(word)));
if (wrong.length > 0) {
  throw new Error(
    `no screen with ${wrong.join(", ")}: ${SCREENS.map(([name]) => name).join("; ")}`,
  );
}
const screens =
  asked.length === 0
    ? SCREENS
    : SCREENS.filter(([name]) => asked.some((word) => name.includes(word)));

// ---- what's measured, and the least it may be

/** Each kind with its limit in WCAG 2.2 AA; null is exempt or has none, and is told all the same. */
const KINDS = {
  text: { says: "A text", limit: 4.5 },
  large: { says: "A large text (24 px, or 19 px bold)", limit: 3 },
  state: { says: "A state's word", limit: 4.5 },
  accent: { says: "A text in the accent", limit: 4.5 },
  "on the accent": { says: "A text on the accent", limit: 4.5 },
  placeholder: { says: "A field's placeholder", limit: 4.5 },
  typed: { says: "What's in a field", limit: 4.5 },
  bar: { says: "A text over a progress bar", limit: 4.5 },
  count: { says: "A count over an item", limit: 4.5 },
  faded: { says: "A faded text that isn't disabled", limit: 4.5 },
  mark: { says: "A state's mark", limit: 3 },
  icon: { says: "An icon", limit: 3 },
  line: { says: "A field's line", limit: 3 },
  switch: { says: "A switch: its line and its knob", limit: 3 },
  held: { says: "The frame of the held slot", limit: 3 },
  focus: { says: "The outline of what has the focus", limit: 3 },
  disabled: { says: "A disabled control's text (exempt)", limit: null },
  "disabled icon": { says: "A disabled control's icon (exempt)", limit: null },
  wheel: { says: "A wheel's numbers beside the chosen one (they fade on purpose)", limit: null },
};

// ---- in the page

/** Finds what's to be measured and marks it. Runs in the page, once per picture. */
function probe({ typed }) {
  const root = document.querySelector('[data-slot="app-window"]');
  const dialog = [...root.querySelectorAll('[role="dialog"][aria-modal]')].at(-1);
  const scope = dialog ?? root;
  const pen = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext(
    "2d",
    { willReadFrequently: true },
  );
  const rgb = (colour) => {
    pen.clearRect(0, 0, 1, 1);
    pen.fillStyle = colour;
    pen.fillRect(0, 0, 1, 1);
    return [...pen.getImageData(0, 0, 1, 1).data].join(",");
  };
  const token = (name) => {
    const probe = Object.assign(document.createElement("i"), { style: `color: var(${name})` });
    root.append(probe);
    const found = rgb(getComputedStyle(probe).color);
    probe.remove();
    return found;
  };
  const accents = [token("--primary")];
  const plain = token("--foreground");
  const about = (element) => {
    let seen = 1;
    let off = false;
    for (let one = element; one !== null && one !== document.body; one = one.parentElement) {
      seen *= Number(getComputedStyle(one).opacity);
      off ||= one.matches(":disabled, [aria-disabled=true]");
    }
    return { seen, off };
  };
  const hidden = (element) =>
    element.closest(
      '[inert], .sr-only, [hidden], option, [data-ghost], [aria-hidden="true"].invisible',
    ) !== null || getComputedStyle(element).visibility === "hidden";
  /** The part of `box` that nothing cuts off. */
  const inSight = (box, element) => {
    let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom];
    for (let up = element; up !== null; up = up.parentElement) {
      const { overflowX, overflowY } = getComputedStyle(up);
      if (overflowX !== "visible" || overflowY !== "visible") {
        const edge = up.getBoundingClientRect();
        [left, top] = [Math.max(left, edge.left), Math.max(top, edge.top)];
        [right, bottom] = [Math.min(right, edge.right), Math.min(bottom, edge.bottom)];
      }
      if (up === root) {
        break;
      }
    }
    return right - left < 2 || bottom - top < 2 ? null : [left, top, right, bottom];
  };
  const where = (element) =>
    element.closest("[data-name]")?.getAttribute("data-name") ?? "app-window";
  const out = [];
  const colours = new Map();
  CSS.highlights.clear();
  if (!typed) {
    const walker = document.createTreeWalker(scope, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
      const text = node.textContent.trim();
      const element = node.parentElement;
      if (
        text === "" ||
        element.closest("svg, select, textarea, style") !== null ||
        hidden(element)
      ) {
        continue;
      }
      const style = getComputedStyle(element);
      const { seen, off } = about(element);
      if (seen < 0.02) {
        continue;
      }
      const range = new Range();
      range.selectNodeContents(node);
      const colour = rgb(style.color);
      const isRimmed = Number.parseFloat(style.webkitTextStrokeWidth) > 0;
      const group = `${colour} ${isRimmed}`;
      if (!colours.has(group)) {
        colours.set(group, { css: style.color, isRimmed, ranges: [] });
      }
      colours.get(group).ranges.push(range);
      const size = Number.parseFloat(style.fontSize);
      const isLarge = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 700);
      const button = element.closest("button");
      const isOverBar = button?.querySelector(".motion-progress") !== null && button !== null;
      const kind =
        element.closest('[role="spinbutton"]') !== null
          ? "wheel"
          : element.closest("[data-stack], [data-name=item-slot]") !== null
            ? "count"
            : isOverBar
              ? "bar"
              : off
                ? "disabled"
                : seen < 0.99
                  ? "faded"
                  : element.closest('[data-name="state"]') !== null
                    ? "state"
                    : accents.includes(colour) && colour !== plain
                      ? "accent"
                      : isLarge
                        ? "large"
                        : "text";
      for (const box of range.getClientRects()) {
        const middle = box.top + box.height / 2;
        const part = inSight(
          {
            left: box.left + 1,
            right: box.right - 1,
            top: middle - size * 0.4,
            bottom: middle + size * 0.4,
          },
          element,
        );
        if (part !== null) {
          out.push({
            kind,
            how: "ink",
            box: part,
            text: text.slice(0, 44),
            where: where(element),
            rim: isRimmed ? rgb(style.webkitTextStrokeColor) : null,
          });
        }
      }
    }
    for (const icon of scope.querySelectorAll("svg.lucide")) {
      const { seen, off } = about(icon);
      if (hidden(icon) || seen < 0.02) {
        continue;
      }
      const box = icon.getBoundingClientRect();
      const part = inSight(
        { left: box.left + 2, right: box.right - 2, top: box.top + 2, bottom: box.bottom - 2 },
        icon,
      );
      if (part !== null) {
        const name = icon.closest("button, a, label, li, p")?.textContent.trim().slice(0, 30) ?? "";
        const label = icon.closest("[aria-label]")?.getAttribute("aria-label") ?? "";
        icon.setAttribute("data-probe", "");
        out.push({
          kind: off ? "disabled icon" : "icon",
          how: "ink",
          box: part,
          text: `${[...icon.classList].find((one) => one.startsWith("lucide-")) ?? "icon"} (${name || label})`,
          where: where(icon),
          rim: null,
        });
      }
    }
    // The user's own file draws the game's letters: the box around them is measured as an icon's is.
    for (const drawn of scope.querySelectorAll("[data-game-text]")) {
      const frame = drawn.parentElement;
      const part = inSight(frame.getBoundingClientRect(), frame);
      if (!hidden(frame) && part !== null) {
        frame.setAttribute("data-probe", "");
        out.push({
          kind: "text",
          how: "ink",
          box: part,
          text: drawn.getAttribute("data-game-text"),
          where: where(frame),
          rim: null,
        });
      }
    }
    // A line or a mark against what's beside it, from the page as it is.
    const beside = (element, kind, inside, outside, text) => {
      const box = element.getBoundingClientRect();
      const part = hidden(element) ? null : inSight(box, element);
      // Its left line has scrolled out of sight: there's nothing of it to measure.
      if (part === null || part[0] > box.left + inside || about(element).seen < 0.02) {
        return;
      }
      // At the middle of what's in sight: a page that scrolls can hide the rest under its title.
      const y = (part[1] + part[3]) / 2;
      // Where only an end of it is left in sight, that's its rounded corner, not its line.
      if (Math.abs(y - (box.top + box.height / 2)) > box.height / 4) {
        return;
      }
      // Something that floats lies over it.
      const top = document.elementFromPoint(box.left + box.width / 2, y);
      if (top !== null && !element.contains(top) && !top.contains(element)) {
        return;
      }
      out.push({
        kind: about(element).off ? "disabled icon" : kind,
        how: "beside",
        at: [box.left + inside, y],
        against: outside.map((x) => [box.left + x, y]),
        box: [box.left - 4, box.top - 4, box.right + 4, box.bottom + 4],
        text,
        where: where(element),
      });
    };
    for (const mark of scope.querySelectorAll(".state-mark")) {
      const isHollow = Number.parseFloat(getComputedStyle(mark).borderLeftWidth) > 0;
      const word = mark.parentElement.textContent.trim();
      beside(mark, "mark", isHollow ? 1 : mark.getBoundingClientRect().width / 2, [-2], word);
    }
    for (const field of scope.querySelectorAll(
      "input:not([type=range], [type=checkbox], [type=radio]), select, textarea",
    )) {
      // One that has the focus is told by its outline, right beside its line.
      const isLined = Number.parseFloat(getComputedStyle(field).borderLeftWidth) > 0;
      if (isLined && field !== document.activeElement) {
        const name = field.getAttribute("aria-label") ?? field.labels?.[0]?.textContent ?? "";
        beside(field, "line", 0.5, [-2], name.trim().slice(0, 40));
      }
    }
    for (const one of scope.querySelectorAll('[role="switch"] > span')) {
      const name = one.parentElement.getAttribute("aria-label");
      const isOn = one.parentElement.getAttribute("aria-checked") === "true";
      beside(one, "switch", 0.5, [-2], `${name}: its line, ${isOn ? "on" : "off"}`);
      const knob = one.firstElementChild;
      const width = knob.getBoundingClientRect().width;
      beside(
        knob,
        "switch",
        width / 2,
        [isOn ? -3 : width + 3],
        `${name}: its knob, ${isOn ? "on" : "off"}`,
      );
    }
    for (const slot of scope.querySelectorAll('[data-name="item-slot"].border-primary')) {
      beside(slot, "held", 1, [-2], slot.getAttribute("aria-label") ?? "an empty slot");
    }
  } else {
    // Every field once more with something in it.
    for (const field of scope.querySelectorAll(
      "input:not([type=range], [type=checkbox], [type=radio])",
    )) {
      if (!field.disabled && !field.readOnly && field.value === "" && !hidden(field)) {
        field.value = "Aa 123";
        field.setAttribute("data-filled", "");
      }
    }
  }
  let fields = "";
  for (const [nth, field] of [
    ...scope.querySelectorAll(
      "input:not([type=range], [type=checkbox], [type=radio]), select, textarea",
    ),
  ].entries()) {
    const isEmpty = field.value === "" && field.tagName !== "SELECT";
    if (
      hidden(field) ||
      (isEmpty && (typed || field.placeholder === "")) ||
      (typed && !field.hasAttribute("data-filled"))
    ) {
      continue;
    }
    const style = getComputedStyle(field, isEmpty ? "::placeholder" : null);
    const own = getComputedStyle(field);
    const { seen, off } = about(field);
    const box = field.getBoundingClientRect();
    const size = Number.parseFloat(own.fontSize);
    const middle = box.top + box.height / 2;
    const left = box.left + Number.parseFloat(own.paddingLeft) + 1;
    const part = inSight(
      {
        left,
        right: Math.min(left + 60, box.right - 8),
        top: middle - size * 0.4,
        bottom: middle + size * 0.4,
      },
      field,
    );
    if (part === null) {
      continue;
    }
    field.setAttribute("data-field", String(nth));
    fields += `[data-field="${nth}"] { background: ${style.color} !important; opacity: ${own.opacity} } `;
    const shows = isEmpty
      ? field.placeholder
      : field.tagName === "SELECT"
        ? field.selectedOptions[0]?.textContent
        : field.value;
    out.push({
      kind: off ? "disabled" : seen < 0.99 ? "faded" : isEmpty ? "placeholder" : "typed",
      how: "ink",
      box: part,
      text: (shows ?? "").slice(0, 44),
      where: where(field),
      rim: null,
    });
  }
  let blocks = "";
  for (const [nth, { css, ranges }] of [...colours.values()].entries()) {
    CSS.highlights.set(`probe-${nth}`, new Highlight(...ranges));
    blocks += `::highlight(probe-${nth}) { background-color: ${css}; color: transparent } `;
  }
  // A number's rim belongs to what's behind it, and a highlight would take it away too.
  const none = [...colours.values()]
    .map(({ isRimmed }, nth) =>
      isRimmed ? "" : `::highlight(probe-${nth}) { color: transparent } `,
    )
    .concat(".text-rimmed { color: transparent !important }")
    .join("");
  const noField = "[data-field], [data-field]::placeholder { color: transparent !important }";
  window.probing = {
    without: `${none} ${noField} [data-probe] > * { visibility: hidden }`,
    blocks: `${blocks} ${fields} ${noField} [data-probe] { background: currentColor } [data-probe] > * { visibility: hidden }`,
    as: "",
  };
  return {
    probes: out,
    accent: accents[0],
    theme: root.closest("[data-theme]")?.getAttribute("data-theme") ?? null,
  };
}

/** Compares the pictures at every probe. Runs in a page of its own. */
async function compare({ probes, accent, shots }) {
  const read = async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = Object.assign(document.createElement("canvas"), {
      width: image.naturalWidth,
      height: image.naturalHeight,
    });
    const pen = canvas.getContext("2d", { willReadFrequently: true });
    pen.drawImage(image, 0, 0);
    const { data: pixels, width, height } = pen.getImageData(0, 0, canvas.width, canvas.height);
    return (x, y) => {
      const at =
        (Math.min(height - 1, Math.max(0, y)) * width + Math.min(width - 1, Math.max(0, x))) * 4;
      return [pixels[at], pixels[at + 1], pixels[at + 2]];
    };
  };
  const light = (colour) => {
    const [r, g, b] = colour.map((v) => {
      const c = v / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (one, other) => {
    const [x, y] = [light(one), light(other)];
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  };
  const same = (one, other) => one.every((v, i) => Math.abs(v - other[i]) < 2);
  const [asIs, without, blocks] = await Promise.all(
    shots.map((shot) => (shot === null ? null : read(shot))),
  );
  return probes.map((one) => {
    if (one.how === "beside") {
      const [x, y] = one.at.map(Math.floor);
      const mine = asIs(x, y);
      const others = one.against.map(([ox, oy]) => asIs(Math.floor(ox), Math.floor(oy)));
      const worst = others.toSorted((p, q) => ratio(mine, p) - ratio(mine, q))[0];
      return { ...one, ratio: ratio(mine, worst), ink: mine, ground: worst };
    }
    const [left, top, right, bottom] = [
      Math.ceil(one.box[0]),
      Math.ceil(one.box[1]),
      Math.floor(one.box[2]),
      Math.floor(one.box[3]),
    ];
    // Where the block hasn't its usual colour, something else lies over it: a badge, a rounded corner.
    const inks = new Map();
    for (let y = top; y < bottom; y += 1) {
      for (let x = left; x < right; x += 1) {
        const ink = blocks(x, y).join(",");
        inks.set(ink, (inks.get(ink) ?? 0) + 1);
      }
    }
    const usual = [...inks]
      .reduce((one, other) => (other[1] > one[1] ? other : one), ["0,0,0", 0])[0]
      .split(",")
      .map(Number);
    const isOwn = (ink) => one.kind === "wheel" || ink.every((v, i) => Math.abs(v - usual[i]) < 6);
    let least = null;
    let painted = 0;
    let all = 0;
    const values = [];
    const rim = one.rim?.split(",").slice(0, 3).map(Number) ?? null;
    for (let y = top; y < bottom; y += 1) {
      for (let x = left; x < right; x += 1) {
        const [ink, ground] = [blocks(x, y), without(x, y)];
        all += 1;
        if (same(ink, ground) || !isOwn(ink)) {
          continue;
        }
        painted += 1;
        const value = ratio(ink, ground);
        values.push({ ratio: value, ink, ground });
        if (least === null || value < least.ratio) {
          least = { ratio: value, ink, ground };
        }
      }
    }
    if (all === 0) {
      return { ...one, ratio: null };
    }
    // Nothing of it was painted: something lies over it, or it has its ground's own colour.
    if (least === null) {
      return { ...one, ratio: null };
    }
    if (one.kind === "icon" || one.kind === "disabled icon") {
      // A badge may lie over its corner: all but its worst tenth has to be seen.
      values.sort((p, q) => p.ratio - q.ratio);
      least = values[Math.floor(values.length / 10)];
    }
    const kind =
      one.kind === "text" && same(least.ground, accent.split(",").slice(0, 3).map(Number))
        ? "on the accent"
        : one.kind;
    if (rim !== null) {
      // A number with a rim stands on its rim, not on the picture. So that's looked at too: whether the
      // pixels right beside the digits' own are the rim's.
      const ink = least.ink;
      let edges = 0;
      let rims = 0;
      for (let y = top; y < bottom; y += 1) {
        for (let x = left; x < right; x += 1) {
          if (!same(asIs(x, y), ink)) {
            continue;
          }
          for (const [bx, by] of [
            [x - 1, y],
            [x + 1, y],
            [x, y - 1],
            [x, y + 1],
          ]) {
            if (!same(asIs(bx, by), ink)) {
              edges += 1;
              rims += without(bx, by).every((v, i) => Math.abs(v - rim[i]) < 12) ? 1 : 0;
            }
          }
        }
      }
      return {
        ...one,
        kind,
        ratio: ratio(ink, rim),
        bare: least.ratio,
        rims: edges === 0 ? null : rims / edges,
        ink,
        ground: rim,
      };
    }
    return {
      ...one,
      kind,
      ratio: least.ratio,
      painted: painted / all,
      ink: least.ink,
      ground: least.ground,
    };
  });
}

/** What has the focus, if it's a kind of control that wasn't measured on this screen yet. */
function focusedNow() {
  const one = document.activeElement;
  const root = document.querySelector('[data-slot="app-window"]');
  if (one === null || one === document.body || !root.contains(one)) {
    return { isOutside: true };
  }
  window.wasFocused ??= new Set();
  if (window.wasFocused.has(one)) {
    return { isDone: true };
  }
  window.wasFocused.add(one);
  const box = one.getBoundingClientRect();
  const style = getComputedStyle(one);
  const role = one.getAttribute("role") ?? one.tagName.toLowerCase();
  const name = one.closest("[data-name]")?.getAttribute("data-name") ?? "";
  let ground = "";
  for (let up = one.parentElement; up !== null && ground === ""; up = up.parentElement) {
    const colour = getComputedStyle(up).backgroundColor;
    ground = colour === "rgba(0, 0, 0, 0)" ? "" : colour;
  }
  const key = [role, name, style.backgroundColor, ground].join("|");
  const isNew = !window.wasFocused.has(key);
  window.wasFocused.add(key);
  return {
    isNew,
    box: [box.left, box.top, box.right, box.bottom],
    width: Number.parseFloat(style.outlineWidth),
    offset: Number.parseFloat(style.outlineOffset),
    style: style.outlineStyle,
    colour: style.outlineColor,
    text: `${role}, ${(one.getAttribute("aria-label") ?? one.textContent ?? "").trim().slice(0, 34)}`,
    where: name,
  };
}

/** The outline in `shot` (whose corner is at `from`) against what's on both its sides. */
async function compareOutline({ shot, from, found }) {
  const image = new Image();
  image.src = `data:image/png;base64,${shot}`;
  await image.decode();
  const canvas = Object.assign(document.createElement("canvas"), {
    width: image.naturalWidth,
    height: image.naturalHeight,
  });
  const pen = canvas.getContext("2d", { willReadFrequently: true });
  pen.drawImage(image, 0, 0);
  const at = (x, y) => {
    const [px, py] = [Math.floor(x - from[0]), Math.floor(y - from[1])];
    return px < 0 || py < 0 || px >= canvas.width || py >= canvas.height
      ? null
      : [...pen.getImageData(px, py, 1, 1).data].slice(0, 3);
  };
  const light = (colour) => {
    const [r, g, b] = colour.map((v) => {
      const c = v / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  const ratio = (one, other) => {
    const [x, y] = [light(one), light(other)];
    return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
  };
  pen.save();
  const probe = document.createElement("canvas").getContext("2d");
  probe.fillStyle = found.colour;
  probe.fillRect(0, 0, 1, 1);
  const wanted = [...probe.getImageData(0, 0, 1, 1).data].slice(0, 3);
  const far = (colour) => Math.max(...colour.map((v, i) => Math.abs(v - wanted[i])));
  const [left, top, right, bottom] = found.box;
  const { width, offset } = found;
  const middle = offset + width / 2;
  const sides = [
    ...[0.3, 0.5, 0.7].flatMap((part) => [
      [left + (right - left) * part, top, 0, -1],
      [left + (right - left) * part, bottom, 0, 1],
    ]),
    [left, (top + bottom) / 2, -1, 0],
    [right, (top + bottom) / 2, 1, 0],
  ];
  const parts = [];
  for (const [x, y, dx, dy] of sides) {
    // A box between two pixels: the outline is on the one that's nearest to its colour.
    let line = null;
    let shift = 0;
    for (const nudge of [0, -0.5, 0.5, -1, 1]) {
      const pixel = at(
        x + dx * (middle + nudge) - (dx > 0 ? 0.01 : 0),
        y + dy * (middle + nudge) - (dy > 0 ? 0.01 : 0),
      );
      if (pixel !== null && (line === null || far(pixel) < far(line))) {
        line = pixel;
        shift = nudge;
      }
    }
    if (line === null || far(line) > 40) {
      continue;
    }
    let least = null;
    // What it stands on, on both sides: a hairline next to it, such as a field's own, isn't that.
    const along = (steps) => {
      const found = new Map();
      for (const step of steps) {
        const pixel = at(x + dx * (middle + shift + step), y + dy * (middle + shift + step));
        if (pixel !== null) {
          found.set(pixel.join(","), [...(found.get(pixel.join(",")) ?? []), pixel]);
        }
      }
      return [...found.values()].toSorted((one, other) => other.length - one.length)[0]?.[0];
    };
    const outer = width / 2 + 0.7;
    for (const ground of [
      along([outer, outer + 1, outer + 2, outer + 3, outer + 4]),
      along(offset > 0 ? [-outer] : [-outer - 1, -outer - 2, -outer - 3]),
    ]) {
      if (ground !== undefined && (least === null || ratio(line, ground) < least.ratio)) {
        least = { ratio: ratio(line, ground), ink: line, ground };
      }
    }
    if (least !== null) {
      parts.push(least);
    }
  }
  // Most of it has to stand out: one side may touch a neighbour that happens to have its colour.
  parts.sort((one, other) => one.ratio - other.ratio);
  const middling = parts[Math.floor(parts.length / 2)];
  return { ...found, touches: (parts[0]?.ratio ?? 9) < 3, ...(middling ?? { ratio: null }) };
}

// ---- one screen

/**
 * One picture after the other is taken in a browser, so there are several; for some screens fewer do. The
 * decided look alone has one: it's what's run beside other work.
 */
const many = isDecided ? 1 : asked.length > 0 ? 3 : 6;
const browsers = await Promise.all(
  Array.from({ length: many }, () => chromium.launch({ channel: "msedge" })),
);
const problems = [];

/** The window's height while it's measured; a screen that's longer, such as D9's form, gets what it needs. */
const WINDOW = 2600;
/** About what the bar over the window takes of the page; how much it really is, is read before measuring. */
const BAR = 220;
const PAGE = WINDOW + BAR;

/** Taller than it is, so that everything on a screen is in sight at once; its width decides the rest. */
const TALL = `
  [data-slot="app-window"] { height: var(--measured, ${WINDOW}px) !important }
  *, *::before, *::after { transition: none !important; animation: none !important; caret-color: transparent !important }
`;

async function measure(judge, { file, look, theme, size }, [name, choices, steps], take) {
  const page = await judge
    .context()
    .browser()
    .newPage({ viewport: { width: 1420, height: PAGE } });
  page.on("pageerror", (error) => problems.push(`${name}: ${error}`));
  const setting = { file, look, theme, size };
  try {
    await page.clock.install();
    await load(page, file === "mine" ? MINE : FILE, {
      who: "user",
      time: "real",
      ...choices,
      ...(file === "changed" ? { alt: "tight,inventory,fix,labels" } : {}),
      m: 3,
      look,
      t: theme,
      w: size,
    });
    await page.addStyleTag({ content: TALL });
    await page.addStyleTag({ content: "/* probing */" }).then((tag) =>
      tag.evaluate((one) => {
        one.id = "probing";
      }),
    );
    await walkTo(page, steps, 400);
    const long = await app(page).evaluate((one) => {
      const main = one.querySelector("main");
      return main === null ? 0 : one.clientHeight - main.clientHeight + main.scrollHeight;
    });
    const tall = Math.max(WINDOW, long);
    // A topic with many switches has a higher bar: without its room the window's end isn't in the picture.
    const over = Math.ceil((await app(page).boundingBox()).y);
    if (tall > WINDOW || over > BAR) {
      await page.setViewportSize({ width: 1420, height: tall + Math.max(BAR, over + 2) });
      await app(page).evaluate((one, px) => one.style.setProperty("--measured", px), `${tall}px`);
    }
    await page.waitForTimeout(500);
    // From here on the page stands still.
    await page.clock.pauseAt(Date.now() + 1_500);
    // But not in the middle of a fade, such as a line's that goes from one place to another.
    for (let i = 0; i < 5 && (await page.locator("[data-ghost]").count()) > 0; i += 1) {
      await page.clock.runFor(400);
    }
    const box = await app(page).boundingBox();
    const clip = {
      x: Math.floor(box.x),
      y: Math.floor(box.y),
      width: Math.ceil(box.width),
      height: tall,
    };
    if (clip.y + clip.height > page.viewportSize().height) {
      throw new Error("the window's end isn't in the picture, so what's there isn't measured");
    }
    const shoot = async (as) => {
      await page.evaluate((as) => {
        document.querySelector("#probing").textContent = window.probing[as];
      }, as);
      return (await page.screenshot({ clip })).toString("base64");
    };
    const within = (one) => {
      const move = (box) => box.map((v, i) => v - (i % 2 === 0 ? clip.x : clip.y));
      return {
        ...one,
        box: move(one.box),
        ...(one.at ? { at: move(one.at), against: one.against.map(move) } : {}),
      };
    };
    for (const typed of [false, true]) {
      const { probes, accent } = await page.evaluate(probe, { typed });
      if (probes.length === 0) {
        continue;
      }
      const shots = [await shoot("as"), await shoot("without"), await shoot("blocks")];
      const found = await judge.evaluate(compare, { probes: probes.map(within), accent, shots });
      await page.evaluate(() => {
        document.querySelector("#probing").textContent = "";
        CSS.highlights.clear();
      });
      for (const one of found) {
        take({ ...setting, screen: name, ...one, shot: isBad(one) ? shots[0] : null });
      }
    }
    // With the keyboard, so that the browser shows the focus as it does for a person.
    for (let stop = 0; stop < 160; stop += 1) {
      await page.keyboard.press("Tab");
      // A menu that closes because the focus left it takes the clock's time to go.
      if ((await page.locator("[data-ghost]").count()) > 0) {
        await page.clock.runFor(400);
      }
      const found = await page.evaluate(focusedNow);
      if (found.isDone) {
        break;
      }
      if (found.isOutside || !found.isNew) {
        continue;
      }
      const from = [Math.floor(found.box[0]) - 12, Math.floor(found.box[1]) - 12];
      const around = {
        x: Math.max(0, from[0]),
        y: Math.max(0, from[1]),
        width: Math.ceil(found.box[2] - found.box[0]) + 26,
        height: Math.ceil(found.box[3] - found.box[1]) + 26,
      };
      const shot = (await page.screenshot({ clip: around })).toString("base64");
      const measured = await judge.evaluate(compareOutline, {
        shot,
        from: [around.x, around.y],
        found,
      });
      const one = { kind: "focus", ...measured };
      take({
        ...setting,
        screen: name,
        ...one,
        shot: isBad(one) || one.ratio === null ? shot : null,
        isWhole: true,
      });
    }
  } catch (error) {
    problems.push(
      `${name}, ${Object.values(setting).join(" ")}: ${String(error.message).split("\n")[0]}`,
    );
  }
  await page.close();
}

const isBad = ({ kind, ratio }) =>
  ratio !== null && KINDS[kind].limit !== null && ratio < KINDS[kind].limit;

/** The number in a slot's corner over each of the user's textures, one after the other. */
async function everyTexture(judge, setting, take) {
  const textures = Object.entries(JSON.parse(readFileSync(join(MOJANG, "textures.json"), "utf8")));
  const page = await judge
    .context()
    .browser()
    .newPage({ viewport: { width: 1420, height: PAGE } });
  await page.clock.install();
  const { look, theme, size } = setting;
  await load(page, MINE, {
    topic: "d3",
    o: "a",
    who: "user",
    time: "real",
    m: 3,
    look,
    t: theme,
    w: size,
  });
  await page.addStyleTag({ content: TALL });
  await page.addStyleTag({ content: "/* probing */" }).then((tag) =>
    tag.evaluate((one) => {
      one.id = "probing";
    }),
  );
  await walkTo(page, [/^BerryBot/], 400);
  await page.clock.pauseAt(Date.now() + 1_500);
  const items = textures.filter(([name]) => !/heart|food|hunger|hud/.test(name));
  for (let first = 0; first < items.length; ) {
    const put = await page.evaluate((some) => {
      const slots = [...document.querySelectorAll('[data-name="inventory"] [data-stack]')].filter(
        (one) => one.querySelector(".text-rimmed") !== null,
      );
      return slots.slice(0, some.length).map((slot, nth) => {
        slot.querySelector("img").src = `data:image/png;base64,${some[nth][1]}`;
        slot.dataset.shows = some[nth][0];
        return some[nth][0];
      }).length;
    }, items.slice(first));
    first += put;
    await page.waitForTimeout(60);
    const { probes, accent } = await page.evaluate(probe, { typed: false });
    const counts = probes.filter((one) => one.kind === "count" && one.rim !== null);
    const box = await app(page).boundingBox();
    const shots = [];
    for (const as of ["as", "without", "blocks"]) {
      await page.evaluate((as) => {
        document.querySelector("#probing").textContent = window.probing[as];
      }, as);
      shots.push(
        (
          await page.screenshot({ clip: { x: 0, y: 0, width: 1420, height: box.y + WINDOW } })
        ).toString("base64"),
      );
    }
    await page.evaluate(() => {
      document.querySelector("#probing").textContent = "";
    });
    const found = await judge.evaluate(compare, { probes: counts, accent, shots });
    const names = items.slice(first - put, first).map(([name]) => name);
    for (const [nth, one] of found.slice(0, put).entries()) {
      take({ ...setting, screen: "every texture", ...one, text: names[nth], shot: null });
    }
  }
  await page.close();
}

// ---- all of it

const settings = [];
for (const [file, look] of [
  ["friends'", 2],
  ["mine", 2],
  // The friends' file with every alternative of the tuning panel on.
  ["changed", 2],
  ["friends'", 1],
  ["friends'", 3],
]) {
  if (file === "mine" && !existsSync(MINE)) {
    continue;
  }
  for (const theme of ["dark", "light"]) {
    for (const size of [800, 1100]) {
      settings.push({ file, look, theme, size });
    }
  }
}
if (isDecided) {
  settings.splice(
    0,
    settings.length,
    ...settings.filter(({ file, look }) => look === 2 && file !== "changed"),
  );
}
if (isOne) {
  settings.splice(0, settings.length, { file: "friends'", look: 2, theme: "dark", size: 1100 });
}
const all = [];
const textured = [];
const jobs = [
  ...settings.flatMap((setting) =>
    screens.map((screen) => (judge) => measure(judge, setting, screen, (one) => all.push(one))),
  ),
  ...(asked.length === 0 && !isOne
    ? settings
        .filter(({ file }) => file === "mine")
        .map((setting) => (judge) => everyTexture(judge, setting, (one) => textured.push(one)))
    : []),
];
const began = Date.now();
await Promise.all(
  browsers.map(async (browser) => {
    const judge = await browser.newPage();
    for (let job = jobs.shift(); job !== undefined; job = jobs.shift()) {
      await job(judge);
    }
    await judge.close();
  }),
);

// ---- the pictures of what's below its limit

for (const name of readdirSync(PICTURES)) {
  if (name.endsWith(".png")) {
    rmSync(join(PICTURES, name));
  }
}
const hex = (colour) =>
  `#${colour.map((v) => Math.round(v).toString(16).padStart(2, "0")).join("")}`;
/** The same thing on several screens is one finding. */
const findings = new Map();
for (const one of all.filter(isBad)) {
  const key = [
    one.file === "changed",
    one.look,
    one.theme,
    one.kind,
    one.where,
    one.text.replace(/\d+/g, "0"),
  ].join("|");
  const known = findings.get(key);
  if (known === undefined) {
    findings.set(key, { ...one, on: new Set([`${one.screen} ${one.size}`]) });
  } else {
    known.on.add(`${one.screen} ${one.size}`);
    if (one.ratio < known.ratio) {
      Object.assign(known, { ...one, on: known.on });
    }
  }
}
const cutter = await browsers[0].newPage();
let nth = 0;
for (const one of findings.values()) {
  nth += 1;
  one.picture = `${String(nth).padStart(2, "0")}-look${one.look}-${one.theme}-${one.kind.replaceAll(" ", "-")}.png`;
  const data = await cutter.evaluate(
    async ({ shot, box, isWhole }) => {
      const image = new Image();
      image.src = `data:image/png;base64,${shot}`;
      await image.decode();
      const [x, y, right, bottom] = isWhole
        ? [0, 0, image.naturalWidth, image.naturalHeight]
        : [box[0] - 90, box[1] - 40, box[2] + 90, box[3] + 40];
      const canvas = Object.assign(document.createElement("canvas"), {
        width: (right - x) * 2,
        height: (bottom - y) * 2,
      });
      const pen = canvas.getContext("2d");
      pen.imageSmoothingEnabled = false;
      pen.drawImage(image, x, y, right - x, bottom - y, 0, 0, canvas.width, canvas.height);
      if (!isWhole) {
        pen.strokeStyle = "#f0f";
        pen.lineWidth = 2;
        pen.strokeRect(180 - 6, 80 - 6, (box[2] - box[0]) * 2 + 12, (box[3] - box[1]) * 2 + 12);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    },
    { shot: one.shot, box: one.box, isWhole: one.isWhole === true },
  );
  writeFileSync(join(PICTURES, one.picture), Buffer.from(data, "base64"));
}
await Promise.all(browsers.map((browser) => browser.close()));

// ---- the report

const lines = [];
const say = (...more) => lines.push(...more);
const measured = all.filter((one) => one.ratio !== null);
const unseen = all.length - measured.length;
say(
  "# The contrast, measured",
  "",
  `Written by \`scripts/contrast.mjs\` on ${new Date().toISOString().slice(0, 10)}, in ${Math.round((Date.now() - began) / 1000)} s: ${measured.length} things on ${screens.length} screens, with the user's values (hue 262, cool, type 1.07, state 1, blur 5; looks 1 and 3 with their own type size), each in dark and light, at the widths of 800×600 and 1100×720. "mine" is the user's own file with Mojang's textures, and "changed" has every alternative of the tuning panel on.`,
  "",
  "Every value comes from the screen's own pixels: what a thing looks like against what's really behind it, its worst pixel. The window was made taller for it, so that everything on a screen is in sight at once; its width decides how dense it is. A window that covers something while it's scrolled isn't in here.",
  "",
  `${unseen} more were found but not painted on the screen (something lay over them); ${problems.length === 0 ? "every screen opened" : `**${problems.length} screens didn't open or gave an error**, below`}.`,
  "",
  "## The least of each kind",
  "",
);
const columns = settings.map(({ file, look, theme, size }) => ({
  label: `${look} ${theme} ${size}${{ mine: " mine", changed: " changed" }[file] ?? ""}`,
  is: (one) => one.file === file && one.look === look && one.theme === theme && one.size === size,
}));
say(
  `| Kind | Limit | How many | ${columns.map(({ label }) => label).join(" | ")} |`,
  `|---|---|---|${columns.map(() => "---").join("|")}|`,
);
for (const [kind, { says, limit }] of Object.entries(KINDS)) {
  const these = measured.filter((one) => one.kind === kind);
  say(
    `| ${says} | ${limit ?? "none"} | ${these.length} | ${columns
      .map(({ is }) => {
        const least = Math.min(...these.filter(is).map((one) => one.ratio));
        const text = Number.isFinite(least) ? least.toFixed(2) : "–";
        return limit !== null && least < limit ? `**${text}**` : text;
      })
      .join(" | ")} |`,
  );
}
say("", "## Below its limit", "");
if (findings.size === 0) {
  say("Nothing.");
} else {
  say(
    `${findings.size}, the same thing on several screens counted once. The pictures are in \`contrast/\`, at twice their size.`,
    "",
    "| Look | Theme | Kind | What | Measured | Limit | Colours | Where | Picture |",
    "|---|---|---|---|---|---|---|---|---|",
    ...[...findings.values()]
      .toSorted((one, other) => one.look - other.look || one.ratio - other.ratio)
      .map(
        (one) =>
          `| ${one.look}${one.file === "changed" ? " changed" : ""} | ${one.theme} | ${one.kind} | “${one.text.replaceAll("|", "/")}” in \`${one.where}\` | ${one.ratio.toFixed(2)} | ${KINDS[one.kind].limit} | ${hex(one.ink)} on ${hex(one.ground)} | ${[...one.on].slice(0, 5).join(", ")}${one.on.size > 5 ? ` and ${one.on.size - 5} more` : ""} | \`${one.picture}\` |`,
      ),
  );
}
if (textured.length > 0) {
  say(
    "",
    "## A number over each texture",
    "",
    "In the user's own file, on BerryBot's inventory: each texture was put under a slot's number in turn. The number has a rim in the card's colour; that is what it is read against. The last column says what it would be without one.",
    "",
    "| Theme | Size | Textures | On its rim, the least | How much of what's right beside the digits is the rim, the least | On the picture around the rim, the worst textures |",
    "|---|---|---|---|---|---|",
  );
  for (const theme of ["dark", "light"]) {
    for (const size of [800, 1100]) {
      const these = textured
        .filter((one) => one.theme === theme && one.size === size && one.ratio !== null)
        .toSorted((one, other) => one.bare - other.bare);
      const least = Math.min(...these.map((one) => one.ratio));
      const rims = Math.min(...these.map((one) => one.rims ?? 0));
      say(
        `| ${theme} | ${size} | ${these.length} | ${least.toFixed(2)} | ${Math.round(rims * 100)} % | ${these
          .slice(0, 3)
          .map((one) => `${one.text.replace("item/", "")} ${one.bare.toFixed(2)}`)
          .join(", ")} |`,
      );
    }
  }
}
const touching = new Set(
  measured
    .filter((one) => one.kind === "focus" && one.look === 2 && one.touches && one.ratio >= 3)
    .map((one) => `“${one.text}” (${one.screen})`),
);
say(
  "",
  "## The outline of the focus",
  "",
  "It's measured on eight places around the control, on both its sides; the value is the middle one, so at least half of it is that clear. A hairline right beside it, such as a field's own line, isn't its ground.",
  "",
  `In look 2, on ${touching.size} controls some place of it touches a neighbour it doesn't stand out from${touching.size === 0 ? "" : `; the rest of it does: ${[...touching].slice(0, 8).join(", ")}${touching.size > 8 ? " and others" : ""}`}.`,
);
say("", "## The colours of what's exempt", "");
for (const kind of ["disabled", "wheel"]) {
  const seen = new Map();
  for (const one of measured.filter((one) => one.kind === kind && one.look === 2)) {
    const key = `${one.theme} “${one.text}” in \`${one.where}\``;
    seen.set(key, Math.min(seen.get(key) ?? 99, one.ratio));
  }
  const worst = [...seen].toSorted((one, other) => one[1] - other[1]).slice(0, 8);
  say(
    `- ${KINDS[kind].says}: ${worst.length === 0 ? "none seen" : worst.map(([what, value]) => `${what} ${value.toFixed(2)}`).join("; ")}.`,
  );
}
if (problems.length > 0) {
  say("", "## What didn't work", "", ...problems.map((one) => `- ${one}`));
}
if (asked.length === 0 && !isOne) {
  writeFileSync(join(OUT, "contrast.md"), `${lines.join("\n")}\n`);
}
process.stdout.write(`${lines.join("\n")}\n`);
process.exit(problems.length > 0 || findings.size > 0 ? 1 : 0);
