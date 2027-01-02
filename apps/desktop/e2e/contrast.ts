// The sweep's check of what a page shows (Plan.md P11.11; ADR-0020, S96, S107, S108). `probe` runs
// in the page, so it holds its whole self; theme.ts drives it.
// - Text: every visible text, control value and placeholder, its computed colour against the
//   backgrounds behind it, composited, at WCAG AA: 4.5:1, or 3:1 for large text (24 px, or 18.66 px
//   at weight 700 or more).
// - Focus: a real Tab through the page, each stop's computed outline at 3:1 against what's behind
//   it, and its own texts once more, while it has the focus. Only the outline counts, so a stop whose
//   indicator is a shadow or a border fails: one stylesheet rule draws them all (styles.css).
//   `outline-style: auto` fails too, since its painted colour can't be read.
// - A stop marked `data-focus-indicator="cells"` (the six code boxes, U103, S121) has no outline and
//   shows its focus in the cells beside it: every cell's border on `--ring` at 3:1, exactly one cell
//   stronger, and neither once the focus has gone, which a plain ratio can't see: `--input` holds
//   3:1 too. Cells without the marker fail, as they'd pass on the outline.
//
// - Lines: the line around each field, tick and switch at 3:1 against the ground it stands on. Asked of
//   the new interface alone (docs/design/decisions.md, D2-5), which draws its controls anew.
// - Switched off: WCAG exempts its texts, so they're measured apart, for a report.
//
// - **Shadow roots:** the walk enters every open one (the script editor's, ADR-0045), and a
//   backdrop or an opacity climbs from a shadow root's top to its host.
//
// **Left out, on purpose:** WCAG 1.4.11's other graphics (a status square, an icon, a radio's mark;
// for today's interface an input's border too), hover and pressed colours, generated content, and a
// select's open list, which isn't in the DOM.

/** A text below its floor. */
export interface LowContrast {
  readonly text: string;
  readonly color: string;
  readonly background: string;
  readonly ratio: number;
  /** The floor it missed. */
  readonly floor: number;
}

/** What a walk over the texts found. */
export interface Walked {
  /** How many texts it measured: a row that measures none proves nothing. */
  readonly walked: number;
  readonly low: readonly LowContrast[];
}

/** The floors a text holds: `large` for large text. */
export interface Floors {
  readonly normal: number;
  readonly large: number;
}

/** One Tab's reading: what's wrong with this stop, if anything, and whether the walk ended. */
export interface TabStep {
  readonly done: boolean;
  readonly problem?: string;
}

/** How a Tab walk ended: what it should have reached, and what it disturbed. */
export interface TabEnd {
  readonly missed: readonly string[];
  readonly changed: readonly string[];
  /** Marked stops whose cells look the same without the focus. */
  readonly unchanged: readonly string[];
}

/** One part of the logo, against what's behind it. */
export interface LogoPart {
  readonly color: string;
  readonly ratio: number;
}

/** What the page can be asked. */
export type Probe =
  /** `off`: only the texts of what's switched off, which a walk leaves out otherwise. */
  | { readonly kind: "text"; readonly floors: Floors; readonly off?: boolean }
  | { readonly kind: "lines" }
  | { readonly kind: "logo" }
  | { readonly kind: "tabStart" }
  | { readonly kind: "tabStep"; readonly floors: Floors }
  | { readonly kind: "tabEnd" };

/** Answers `request` in the page; see the module comment. */
export function probe(
  request: Probe,
): Walked | readonly LogoPart[] | number | TabStep | Promise<TabEnd> {
  type Rgba = readonly [number, number, number, number];
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  const context = canvas.getContext("2d", { willReadFrequently: true });
  if (context === null) {
    throw new Error("no 2D context");
  }
  const read = (start: string, color: string) => {
    context.clearRect(0, 0, 1, 1);
    context.fillStyle = start;
    context.fillStyle = color;
    context.fillRect(0, 0, 1, 1);
    return [...context.getImageData(0, 0, 1, 1).data];
  };
  /**
   * `color` as sRGB through the canvas, since computed tokens read as `oklch(...)`. A colour the
   * canvas can't parse leaves its last colour, which would pass as black: two starts show it.
   */
  const rgba = (color: string): Rgba => {
    const [r = 0, g = 0, b = 0, a = 0] = read("#000", color);
    if (read("#fff", color).join() !== [r, g, b, a].join()) {
      throw new Error(`a colour the canvas can't read: ${color}`);
    }
    return [r, g, b, a / 255];
  };
  const over = (top: Rgba, under: Rgba): Rgba => {
    const [r, g, b, a] = top;
    return [r * a + under[0] * (1 - a), g * a + under[1] * (1 - a), b * a + under[2] * (1 - a), 1];
  };
  const linear = (channel: number) => {
    const value = channel / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  const luminance = ([r, g, b]: Rgba) =>
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
  const ratioOf = (a: Rgba, b: Rgba) => {
    const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
    return (high + 0.05) / (low + 0.05);
  };
  const rounded = (ratio: number) => Math.round(ratio * 100) / 100;
  /** The element `element` sits in: its parent, or, at a shadow root's top, the root's host. */
  const up = (element: Element): Element | null => {
    if (element.parentElement !== null) {
      return element.parentElement;
    }
    const root = element.getRootNode();
    return root instanceof ShadowRoot ? root.host : null;
  };
  /** Every open shadow root on the page, nested ones included. */
  const shadowRoots = (): ShadowRoot[] => {
    const found: ShadowRoot[] = [];
    const walk = (root: Document | ShadowRoot) => {
      for (const element of root.querySelectorAll("*")) {
        if (element.shadowRoot !== null) {
          found.push(element.shadowRoot);
          walk(element.shadowRoot);
        }
      }
    };
    walk(document);
    return found;
  };
  /** The backgrounds behind `element`, composited down to the first opaque one. */
  const backdrop = (element: Element): Rgba => {
    const layers: Rgba[] = [];
    for (let at: Element | null = element; at !== null; at = up(at)) {
      const layer = rgba(getComputedStyle(at).backgroundColor);
      if (layer[3] > 0) {
        layers.push(layer);
      }
      if (layer[3] === 1) {
        break;
      }
    }
    return layers.reduceRight<Rgba>((under, top) => over(top, under), [255, 255, 255, 1]);
  };
  /** The opacity `element` and its ancestors multiply to. */
  const opacity = (element: Element): number => {
    let total = 1;
    for (let at: Element | null = element; at !== null; at = up(at)) {
      total *= Number(getComputedStyle(at).opacity);
    }
    return total;
  };
  /**
   * What's painted where `element` is, with `ink` on top: each box over the one behind it, and a box's
   * opacity over all that's in it, its ground too.
   */
  const pixel = (element: Element, ink: Rgba = [0, 0, 0, 0]): Rgba => {
    let [r, g, b, a] = ink;
    for (let at: Element | null = element; at !== null; at = up(at)) {
      const style = getComputedStyle(at);
      const ground = rgba(style.backgroundColor);
      const all = a + ground[3] * (1 - a);
      if (all > 0) {
        const mixed = (top: number, under: number) => (top * a + under * ground[3] * (1 - a)) / all;
        [r, g, b] = [mixed(r, ground[0]), mixed(g, ground[1]), mixed(b, ground[2])];
      }
      a = all * Number(style.opacity);
    }
    return over([r, g, b, a], [255, 255, 255, 1]);
  };
  const shown = (element: Element) => {
    const box = element.getBoundingClientRect();
    return (
      element.checkVisibility({ opacityProperty: true, visibilityProperty: true }) &&
      box.width > 1 &&
      box.height > 1
    );
  };
  const disabled = (element: Element) =>
    element.closest(":disabled, [aria-disabled='true'], [data-disabled]") !== null;

  const TYPED = "input, select, textarea";
  /** The texts of the page, or of `only` and what's in it. */
  const walkTexts = (floors: Floors, off = false, only?: Element): Walked => {
    let walked = 0;
    const low: LowContrast[] = [];
    const measure = (element: Element, text: string, pseudo?: string) => {
      if (text === "" || !shown(element) || disabled(element) !== off) {
        return;
      }
      walked += 1;
      const background = pixel(element);
      const style = getComputedStyle(element);
      const painted = pseudo === undefined ? style : getComputedStyle(element, pseudo);
      const [r, g, b, a] = rgba(painted.color);
      const faded = pseudo === undefined ? 1 : Number(painted.opacity);
      const ratio = ratioOf(pixel(element, [r, g, b, a * faded]), background);
      const size = Number.parseFloat(style.fontSize);
      const large = size >= 24 || (size >= 18.66 && Number(style.fontWeight) >= 700);
      const floor = large ? floors.large : floors.normal;
      if (ratio < floor) {
        low.push({
          text: text.slice(0, 60),
          color: painted.color,
          background: `rgb(${background.slice(0, 3).map(Math.round).join(" ")})`,
          ratio: rounded(ratio),
          floor,
        });
      }
    };

    for (const root of only === undefined ? [document.body, ...shadowRoots()] : [only]) {
      const texts = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
      for (let node = texts.nextNode(); node !== null; node = texts.nextNode()) {
        const parent = node.parentElement;
        if (parent !== null && parent.closest("script, style, option, select, textarea") === null) {
          measure(parent, (node.textContent ?? "").trim());
        }
      }
      const controls = [...root.querySelectorAll<HTMLInputElement | HTMLSelectElement>(TYPED)];
      if (root instanceof HTMLInputElement || root instanceof HTMLSelectElement) {
        controls.push(root);
      }
      for (const control of controls) {
        const type = control.getAttribute("type");
        if (type !== "radio" && type !== "checkbox" && type !== "hidden") {
          measure(control, control.value);
          if (control.value === "") {
            measure(control, control.getAttribute("placeholder") ?? "", "::placeholder");
          }
        }
      }
    }
    return { walked, low };
  };

  /** The line around each field, tick and switch against the ground it stands on. */
  const walkLines = (): Walked => {
    const LINED =
      "input:not([type=hidden], [type=radio]), select, textarea, [role=switch] > [data-slot=track]";
    let walked = 0;
    const low: LowContrast[] = [];
    for (const control of document.querySelectorAll(LINED)) {
      if (shown(control) && !disabled(control)) {
        walked += 1;
        const style = getComputedStyle(control);
        const isDrawn =
          style.borderTopStyle !== "none" && Number.parseFloat(style.borderTopWidth) > 0;
        const under = backdrop(control.parentElement ?? control);
        const [r, g, b, a] = rgba(isDrawn ? style.borderTopColor : "transparent");
        const ratio = ratioOf(over([r, g, b, a * opacity(control)], under), under);
        if (ratio < 3) {
          low.push({
            text: nameOf(control),
            color: isDrawn ? style.borderTopColor : "no line",
            background: `rgb(${under.slice(0, 3).map(Math.round).join(" ")})`,
            ratio: rounded(ratio),
            floor: 3,
          });
        }
      }
    }
    return { walked, low };
  };

  /** How a stop is named in a failure. */
  const nameOf = (element: Element) => {
    const label = element.getAttribute("aria-label") ?? (element.textContent ?? "").trim();
    return `<${element.tagName.toLowerCase()}> ${label.slice(0, 40)}`;
  };

  /** What's wrong with the outline of `element`, the focused one, or undefined. */
  const outlineProblem = (element: Element): string | undefined => {
    const style = getComputedStyle(element);
    const width = Number.parseFloat(style.outlineWidth);
    if (style.outlineStyle === "none" || style.outlineStyle === "auto" || width === 0) {
      return `outline ${style.outlineStyle} ${style.outlineWidth}`;
    }
    const offset = Number.parseFloat(style.outlineOffset);
    const [r, g, b, a] = rgba(style.outlineColor);
    const alpha = a * opacity(element);
    const box = element.getBoundingClientRect();
    const out = offset + width / 2;
    const middle = { x: box.left + box.width / 2, y: box.top + box.height / 2 };
    const sides: readonly (readonly [number, number])[] = [
      [box.left - out, middle.y],
      [box.right + out, middle.y],
      [middle.x, box.top - out],
      [middle.x, box.bottom + out],
    ];
    // Hit-testing can't see a clipped outline, and would read what lies beyond the clip instead. The
    // window's own edge counts as an ancestor's, since the column scrolls right up to it.
    for (const [x, y] of sides) {
      if (x < 0 || y < 0 || x > innerWidth || y > innerHeight) {
        return "outline cut off by the window";
      }
      // What's fixed leaves its ancestors' clips behind, as the sidebar does the screen's scroller.
      for (
        let node = element;
        getComputedStyle(node).position !== "fixed" && node.parentElement !== null;
        node = node.parentElement
      ) {
        const clip = node.parentElement;
        const held = getComputedStyle(clip);
        if (held.overflowX !== "visible" || held.overflowY !== "visible") {
          const rect = clip.getBoundingClientRect();
          if (x < rect.left || x > rect.right || y < rect.top || y > rect.bottom) {
            return `outline cut off by ${nameOf(clip)}`;
          }
        }
      }
    }
    // A toast covers the outline; it isn't what the outline is drawn on. A tip takes no pointer, so
    // it's never among these.
    const FLOATING = "[data-sonner-toaster]";
    let lowest = Number.POSITIVE_INFINITY;
    let lowestOn = element;
    for (const [x, y] of sides) {
      // An inset outline lies on the element's own fill; off the screen, its parent's is behind.
      const behind =
        offset < 0
          ? element
          : (document
              .elementsFromPoint(x, y)
              .find(
                (hit) =>
                  hit !== element && (hit.closest(FLOATING) === null || element.closest(FLOATING)),
              ) ??
            element.parentElement ??
            element);
      const under = backdrop(behind);
      const ratio = ratioOf(over([r, g, b, alpha], under), under);
      if (ratio < lowest) {
        lowest = ratio;
        lowestOn = behind;
      }
    }
    return lowest < 3
      ? `outline ${style.outlineColor} at ${rounded(lowest)}:1 against what's behind it, ${nameOf(lowestOn)}`
      : undefined;
  };

  /** A marked stop's cells, as they were read with the focus. */
  interface FocusedCells {
    readonly name: string;
    readonly cells: readonly Element[];
    readonly strong: Element;
    readonly strongWidth: number;
  }
  const CELLS = 6;
  const MARKED = "[data-focus-indicator=cells]";
  const cellsBeside = (element: Element) => [
    ...(element.closest("[data-slot=code-boxes]")?.querySelectorAll("[data-slot=code-cell]") ?? []),
  ];
  const SIDES = ["top", "right", "bottom", "left"] as const;
  /** The thinnest of a cell's four borders. */
  const borderWidth = (cell: Element) => {
    const style = getComputedStyle(cell);
    return Math.min(
      ...SIDES.map((side) => {
        const kind = style.getPropertyValue(`border-${side}-style`);
        return kind === "none" || kind === "hidden"
          ? 0
          : Number.parseFloat(style.getPropertyValue(`border-${side}-width`));
      }),
    );
  };
  /** Whether every side of `cell` is `--ring`. */
  const onRing = (cell: Element) => {
    const style = getComputedStyle(cell);
    const ring = rgba(style.getPropertyValue("--ring").trim()).join();
    return SIDES.every(
      (side) => rgba(style.getPropertyValue(`border-${side}-color`)).join() === ring,
    );
  };
  /** What's wrong with the cells of `element`, the focused, marked one, or what to check at the end. */
  const cellsReading = (element: Element): string | FocusedCells => {
    const style = getComputedStyle(element);
    if (style.outlineStyle !== "none") {
      return `an outline around the field: ${style.outlineStyle}`;
    }
    if (rgba(style.backgroundColor)[3] > 0) {
      return `a background that hides its cells: ${style.backgroundColor}`;
    }
    const cells = cellsBeside(element);
    if (cells.length !== CELLS) {
      return `${cells.length} cells beside it, not ${CELLS}`;
    }
    for (const cell of cells) {
      if (!shown(cell)) {
        return "a cell that isn't shown";
      }
      if (borderWidth(cell) === 0) {
        return "a cell with no border on some side";
      }
      if (!onRing(cell)) {
        return "a cell whose border isn't on --ring";
      }
      const [r, g, b, a] = rgba(getComputedStyle(cell).borderTopColor);
      for (const under of [backdrop(cell), backdrop(cell.parentElement ?? cell)]) {
        const ratio = ratioOf(over([r, g, b, a * opacity(cell)], under), under);
        if (ratio < 3) {
          return `a cell's border at ${rounded(ratio)}:1 against what's behind it`;
        }
      }
    }
    const thinnest = Math.min(...cells.map(borderWidth));
    const strong = cells.filter((cell) => borderWidth(cell) > thinnest);
    const [only] = strong;
    if (strong.length !== 1 || only === undefined) {
      return `${strong.length} stronger cells, not one`;
    }
    return { name: nameOf(element), cells, strong: only, strongWidth: borderWidth(only) };
  };

  /**
   * The state of a Tab walk, kept on the window between its calls. While it's there, the window's
   * own focus and blur reach none of the page's listeners (fixtures.ts, R260).
   */
  interface Walk {
    readonly returnTo: Element | null;
    readonly scrolls: readonly (readonly [Element, number, number])[];
    readonly counts: string;
    readonly pending: Map<Element | string, string>;
    readonly seen: Set<Element>;
    readonly marked: FocusedCells[];
    anchor: Element | null;
    bodies: number;
  }
  const holder = window as unknown as { __focusWalk?: Walk };
  const keyOf = (element: Element): Element | string =>
    element instanceof HTMLInputElement && element.type === "radio" && element.name !== ""
      ? `radio ${element.name}`
      : element;
  /** What's wrong with the indicator of `element`, the focused one, or undefined. */
  const focusProblem = (element: Element, walk: Walk): string | undefined => {
    if (!element.matches(MARKED)) {
      return cellsBeside(element).length > 0
        ? "cells beside it, and no marker saying they show its focus"
        : outlineProblem(element);
    }
    const reading = cellsReading(element);
    if (typeof reading === "string") {
      return reading;
    }
    walk.marked.push(reading);
    return undefined;
  };
  /** What a row shows that a Tab through it mustn't change. */
  const counts = () =>
    ["[role=alert]", "[aria-invalid=true]", "[data-slot=tooltip]"]
      .map((selector) => `${selector} ${document.querySelectorAll(selector).length}`)
      .join(", ");

  switch (request.kind) {
    case "text":
      return walkTexts(request.floors, request.off);
    case "lines":
      return walkLines();
    case "logo": {
      const logo = document.querySelector("[data-slot=logo]");
      if (logo === null) {
        throw new Error("no logo on the page");
      }
      const under = backdrop(logo);
      return [...logo.querySelectorAll(":scope > path, :scope > circle")].map((part) => {
        const style = getComputedStyle(part);
        const color = style.stroke === "none" ? style.fill : style.stroke;
        return { color, ratio: rounded(ratioOf(rgba(color), under)) };
      });
    }
    case "tabStart": {
      const pending = new Map<Element | string, string>();
      // What's under the topmost window, the last on the page, can't be reached, as it should be. All that's
      // in that window has to be, and with none open all of the page. One that's only seen closing is none.
      const top = [...document.querySelectorAll("[role=dialog][aria-modal=true]")]
        .filter((dialog) => dialog.closest("[data-ghost]") === null)
        .at(-1);
      for (const element of document.querySelectorAll(
        "a[href], button, input, select, textarea, summary, [tabindex]",
      )) {
        const isBehind =
          top !== undefined && !top.contains(element) && element.closest("[inert]") !== null;
        if (
          !element.matches(":disabled, [tabindex='-1'], input[type=hidden]") &&
          !isBehind &&
          shown(element)
        ) {
          pending.set(keyOf(element), nameOf(element));
        }
      }
      holder.__focusWalk = {
        returnTo: document.activeElement,
        scrolls: [...document.querySelectorAll("*")]
          .filter(
            (element) =>
              element.scrollHeight > element.clientHeight ||
              element.scrollWidth > element.clientWidth,
          )
          .map((element) => [element, element.scrollTop, element.scrollLeft] as const),
        counts: counts(),
        pending,
        seen: new Set(),
        marked: [],
        anchor: null,
        bodies: 0,
      };
      return pending.size;
    }
    case "tabStep": {
      const walk = holder.__focusWalk;
      if (walk === undefined) {
        throw new Error("no Tab walk started");
      }
      const active = document.activeElement;
      if (active === null || active === document.body || active === document.documentElement) {
        walk.bodies += 1;
        return { done: walk.bodies >= 3 };
      }
      walk.bodies = 0;
      if (walk.anchor !== null && !walk.anchor.isConnected) {
        walk.anchor = null;
      }
      if (active === walk.anchor) {
        return { done: true };
      }
      walk.anchor ??= active;
      if (walk.seen.has(active)) {
        return { done: true, problem: `focus is trapped at ${nameOf(active)}` };
      }
      walk.seen.add(active);
      walk.pending.delete(keyOf(active));
      // Read each stop as it ends up: mid-transition, a colour or a toast's opacity is on its way.
      for (const animation of document.getAnimations()) {
        if (animation.effect?.getComputedTiming().endTime !== Number.POSITIVE_INFINITY) {
          animation.finish();
        }
      }
      if (!shown(active)) {
        // A toast on its way out, or behind the stack: sonner keeps it in the tab order.
        return active.closest("[data-sonner-toast]") === null
          ? { done: false, problem: `a stop that isn't shown: ${nameOf(active)}` }
          : { done: false };
      }
      const faint = walkTexts(request.floors, false, active).low.map(
        ({ text, ratio }) => `"${text}" at ${ratio}:1 while it has the focus`,
      );
      const problem = focusProblem(active, walk) ?? faint[0];
      return problem === undefined
        ? { done: false }
        : { done: false, problem: `${nameOf(active)}: ${problem}` };
    }
    case "tabEnd": {
      const walk = holder.__focusWalk;
      if (walk === undefined) {
        throw new Error("no Tab walk started");
      }
      delete holder.__focusWalk;
      if (document.activeElement instanceof HTMLElement) {
        document.activeElement.blur();
      }
      // Read with nothing focused, before the focus goes back: the code step takes it on arrival.
      const unchanged = walk.marked.flatMap(({ name, cells, strong, strongWidth }) =>
        cells.some((cell) => cell.isConnected && onRing(cell)) ||
        (strong.isConnected && borderWidth(strong) >= strongWidth)
          ? [`${name}: its cells look the same without the focus`]
          : [],
      );
      if (walk.returnTo instanceof HTMLElement && walk.returnTo.isConnected) {
        walk.returnTo.focus({ preventScroll: true });
      }
      for (const [element, top, left] of walk.scrolls) {
        element.scrollTop = top;
        element.scrollLeft = left;
      }
      const missed = [...walk.pending]
        .filter(([key]) => typeof key === "string" || key.isConnected)
        .map(([, name]) => `Tab never reached ${name}`);
      // A control let go of just now only renders its change once this task ends.
      return new Promise((resolve) => {
        setTimeout(() => {
          const now = counts();
          resolve({
            missed,
            changed:
              now === walk.counts ? [] : [`the Tab changed the row: ${walk.counts} → ${now}`],
            unchanged,
          });
        });
      });
    }
  }
}
