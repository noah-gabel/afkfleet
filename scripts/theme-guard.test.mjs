// Tests for theme-guard.mjs. Run with `just scripts-test`, which also checks the real UI here.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

import {
  checkRepository,
  checkSelects,
  checkStylesheet,
  INTERFACES,
  isColourLiteral,
  isScanned,
  lex,
  NEXT,
  scanSource,
  sourceFiles,
  TODAY,
} from "./theme-guard.mjs";

/** What opens a template's expression, in a test's source text. */
const HOLE = "\u0024{";

/** The rules `source` breaks. */
function rulesOf(source) {
  return scanSource(source).map((finding) => finding.rule);
}

describe("a hard-coded colour in a source", () => {
  for (const [name, source] of [
    ["a white background", '<img className="size-48 bg-white p-2" />'],
    ["black text", '<p className="text-black" />'],
    ["a palette shade", 'const a = "text-red-500";'],
    ["a shade with a variant", 'const a = "dark:hover:bg-emerald-900";'],
    ["a shade with an opacity", 'const a = "bg-black/50";'],
    ["an important one", 'const a = "!border-slate-200";'],
    ["a group variant", 'const a = "[&>svg]:fill-blue-400";'],
    ["a ring's", 'const a = "focus-visible:ring-offset-white";'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.deepEqual(rulesOf(source), ["palette utility"]);
    });
  }

  for (const [name, source] of [
    ["a hex class", 'const a = "bg-[#fff]";'],
    ["a function class", 'const a = "text-[rgb(0,0,0)]";'],
    ["an oklch class", 'const a = "border-[oklch(0.5_0_0)]";'],
    ["an arbitrary property's hex", 'const a = "[color:#123456]";'],
    ["a named colour in a utility", 'const a = "bg-[red]";'],
    ["a named colour with its type", 'const a = "text-[color:Tomato]";'],
    ["a named colour in a property", 'const a = "[background-color:navy]";'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.ok(rulesOf(source).includes("arbitrary colour"), source);
    });
  }

  for (const [name, source] of [
    ["rgb in a string", 'const shade = "rgb(1, 2, 3)";'],
    ["oklch in a template", `const shade = \`oklch(0.5 0 ${HOLE}hue})\`;`],
    ["hsla in a string", "const shade = 'hsla(1, 2%, 3%, 0.5)';"],
  ]) {
    it(`refuses ${name}`, () => {
      assert.ok(rulesOf(source).includes("colour function in a string"), source);
    });
  }

  it("refuses a string that is a whole hex value", () => {
    assert.deepEqual(rulesOf('const shade = "#a1b2c3";'), ["hex string"]);
  });

  for (const [name, source] of [
    ["a style's colour", 'const s = <p style={{ color: "red" }} />;'],
    ["a style's background hex", 'const s = <p style={{ backgroundColor: "#fff" }} />;'],
    ["an SVG's fill", '<path fill="#000" />'],
    ["an SVG's stroke by name", '<path stroke="black" />'],
    ["a stop's colour", '<stop stopColor="rebeccapurple" />'],
    ["a variable's value", 'const s = { "--normal-bg": "white" };'],
    ["a variable's hex", 'const s = { "--normal-bg": "#123" };'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.ok(rulesOf(source).includes("literal colour value"), source);
    });
  }

  for (const [name, source] of [
    ["a style's border", 'const s = <p style={{ border: "1px solid #e5e5e5" }} />;'],
    ["a style's outline by name", 'const s = <p style={{ outline: "2px solid black" }} />;'],
    ["a style's top border", 'const s = { borderTop: "1px solid red" };'],
    ["a style's right border", 'const s = { borderRight: "1px solid red" };'],
    ["a style's bottom border", 'const s = { borderBottom: "1px solid red" };'],
    ["a style's left border", 'const s = { borderLeft: "1px solid red" };'],
    ["a style's text decoration", 'const s = { textDecoration: "underline red" };'],
    ["a style's column rule", 'const s = { columnRule: "1px solid red" };'],
    ["a style's background image", 'const s = { backgroundImage: "linear-gradient(red, blue)" };'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.ok(rulesOf(source).includes("literal colour value"), source);
    });
  }

  for (const [name, source] of [
    ["a shadow's named colour", 'const a = "shadow-[0_0_0_1px_black]";'],
    ["a shorthand property's named colour", 'const a = "[border:1px_solid_red]";'],
    ["a named colour inside color-mix", 'const a = "bg-[color-mix(in_oklch,var(--a),white_5%)]";'],
    ["a filter property's named colour", 'const a = "[filter:drop-shadow(0_0_1px_black)]";'],
    ["a variable set to a named colour", 'const a = "[--glow:white]";'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.deepEqual(rulesOf(source), ["arbitrary colour"]);
    });
  }

  for (const [name, source] of [
    ["a ternary under an attribute", '<path fill={active ? "white" : "none"} />'],
    ["its other side", '<path stroke={active ? "none" : "Tomato"} />'],
    ["a ternary under a style's key", 'const s = { color: active ? "red" : "inherit" };'],
    [
      "a ternary over lines",
      'const s = {\n  background: active\n    ? "white"\n    : "inherit",\n};',
    ],
    ["a string in a call", '<path fill={pick(active, "white")} />'],
    ["a colour word inside a longer string", '<path fill={on ? "none" : "a white one"} />'],
    [
      "a shorthand in a border's ternary, by hex",
      'const s = { border: on ? "1px solid #fff" : "none" };',
    ],
    [
      "a shorthand in a shadow's ternary",
      'const s = { boxShadow: on ? "0 0 0 1px black" : undefined };',
    ],
    [
      "a shorthand in a text decoration's ternary",
      'const s = { textDecoration: on ? "underline red" : "none" };',
    ],
    ["a shorthand under an attribute", '<path stroke={on ? "1px solid red" : "none"} />'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.ok(rulesOf(source).includes("literal colour value"), source);
    });
  }

  for (const [name, source] of [
    ["a hex before an underscore in a shadow", 'const a = "shadow-[0_0_0_1px_#000_inset]";'],
    [
      "a hex before an underscore in a gradient",
      'const a = "bg-[linear-gradient(#fff_0%,transparent)]";',
    ],
    ["a hex before an underscore in a property", 'const a = "[border:#e5e5e5_1px_solid]";'],
    ["the fade idiom", 'const a = "[mask-image:linear-gradient(to_bottom,black,transparent)]";'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.deepEqual(rulesOf(source), ["arbitrary colour"]);
    });
  }

  it("says which line", () => {
    assert.equal(scanSource('\n\n<p className="bg-white" />')[0]?.line, 3);
  });
});

describe("what's fine in a source", () => {
  for (const [name, source] of [
    ["a token's class", 'const a = "bg-background text-muted-foreground border-border";'],
    ["a token with an opacity", 'const a = "hover:bg-destructive/20";'],
    ["transparent and the current colour", 'const a = "bg-transparent text-current";'],
    ["fill none and current", '<path fill="none" stroke="currentColor" />'],
    ["inherit", 'const s = { color: "inherit" };'],
    ["a variable's var", 'const s = { "--normal-bg": "var(--popover)" };'],
    ["color-mix over var", 'const a = "hover:bg-[color-mix(in_oklch,var(--a),var(--b)_5%)]";'],
    ["a data attribute's word", 'const a = "data-[color=red]:hidden";'],
    ["a word in a text", "<p>The red team wins, and black is a word.</p>"],
    ["a colour word in a string", 'const text = "Pick red or blue";'],
    ["a number after a hash in a text", 'const text = "Bot #123 is up";'],
    ["an href to an anchor", '<a href="#abc" />'],
    ["a key that only looks like one", 'const a = { background: "muted" };'],
    ["a private field in brackets", "const a = list[this.#fade];"],
    ["a function named color", "const a = color(1);"],
    ["an arrow's to", 'const a = "go-to-white";'],
    ["a line comment", '// bg-white and rgb(0, 0, 0) were here\nconst a = "b";'],
    ["a block comment", '/* text-red-500 */ const a = "b";'],
    ["a JSX comment", '<p>{/* fill="#000" */}</p>'],
    ["a border from a token", 'const s = { border: "1px solid var(--border)" };'],
    ["no outline", 'const s = { outline: "none" };'],
    ["a select's option variant", 'const a = "[&_option]:bg-background";'],
    ["a child selector's word", 'const a = "[&_svg]:size-4";'],
    ["a data variant's whole value", 'const a = "data-[kind=white]:hidden";'],
    ["a grid's arbitrary value", 'const a = "[grid-template-columns:repeat(2,minmax(0,1fr))]";'],
    ["a shadow from a token", 'const a = "shadow-[0_0_0_1px_var(--ring)]";'],
    ["a token in a ternary", '<path fill={active ? "currentColor" : "none"} />'],
    ["a style's ternary of keywords", 'const s = { color: active ? "inherit" : "transparent" };'],
    ["a colour word after the key's value", 'const s = { color: "inherit", label: "white" };'],
    ["a colour word after the attribute", '<path fill={on ? "none" : "none"} title="white" />'],
    ["a key's type", "interface Style { color: string; label: string }"],
    [
      "a colour word that only names a tone",
      '<path fill={tone === "green" ? "var(--success)" : "currentColor"} />',
    ],
    ["a tone compared the other way", '<path fill={"red" !== tone ? "none" : "currentColor"} />'],
    ["a tone in a style's key", 'const s = { color: tone == "red" ? "inherit" : "transparent" };'],
    ["a tone with spaces", '<path fill={tone != "green" ? "none" : "currentColor"} />'],
    ["Tailwind's mask utility", 'const a = "mask-b-from-50% mask-b-to-100%";'],
    ["a value from a constant, the guard's recorded limit", "<path fill={SHADE} />"],
  ]) {
    it(`takes ${name}`, () => {
      assert.deepEqual(scanSource(source), []);
    });
  }
});

describe("a corner outside the --radius scale (ADR-0020, U101)", () => {
  for (const [name, source] of [
    ["an arbitrary value", 'const a = "rounded-[3px]";'],
    ["an arbitrary value over a token", 'const a = "rounded-[min(var(--radius-md),10px)]";'],
    ["an arbitrary side", 'const a = "rounded-t-[4px]";'],
    ["a variable's shorthand", 'const a = "rounded-(--radius-lg)";'],
    ["a step off the scale", 'const a = "p-2 rounded-2xl";'],
    ["a side's step off the scale", 'const a = "rounded-t-3xl";'],
    ["a corner's step off the scale", 'const a = "rounded-tl-xs";'],
    ["a variant's step off the scale", 'const a = "hover:data-[on=true]:rounded-4xl";'],
    ["the bare utility", 'const a = "border rounded";'],
    ["a template's step", `const a = \`rounded-${HOLE}size}\`;`],
    ["an arbitrary property", 'const a = "[border-radius:3px]";'],
    ["an arbitrary corner property", 'const a = "[border-top-left-radius:3px]";'],
    ["a style's literal", 'const s = { borderRadius: "4px" };'],
    ["a style's corner", 'const s = { borderTopLeftRadius: "4px" };'],
    ["a style's number", "const s = { borderRadius: 4 };"],
    ["sonner's variable", 'const s = { "--border-radius": "4px" };'],
    ["a style's ternary", 'const s = { borderRadius: on ? "4px" : "0" };'],
    ["one literal in a ternary", 'const s = { borderRadius: on ? "var(--radius)" : "0" };'],
    ["a ternary's numbers", "const s = { borderRadius: on ? 4 : 0 };"],
    ["a ternary on sonner's variable", 'const s = { "--border-radius": on ? "4px" : "0" };'],
    ["a template's unit", `const s = { borderRadius: \`${HOLE}size}px\` };`],
    ["a subtree's token", 'const a = "[--radius:4px]";'],
    ["a subtree's token behind a variant", 'const a = "hover:[--radius:4px]";'],
    ["a subtree's step", 'const a = "[--radius-lg:4px]";'],
    ["sonner's variable in a class", 'const a = "[--border-radius:8px]";'],
    ["the token in a style", 'const s = { "--radius": "4px" };'],
    ["the token from a step in a style", 'const s = { "--radius": "var(--radius-md)" };'],
    ["a step in a style", 'const s = { "--radius-lg": "4px" };'],
  ]) {
    it(`refuses ${name}`, () => {
      assert.deepEqual(rulesOf(source), ["corner off the scale"], source);
    });
  }

  for (const [name, source] of [
    ["each step", 'const a = "rounded-sm rounded-md rounded-lg rounded-xl";'],
    ["sides and corners", 'const a = "rounded-t-xl rounded-r-lg rounded-tl-sm rounded-ee-md";'],
    ["a real circle", 'const a = "rounded-full";'],
    ["no corner", 'const a = "rounded-t-none rounded-none";'],
    ["a variant", 'const a = "hover:rounded-lg data-[on=true]:rounded-md";'],
    ["a word in a sentence", 'const text = "The wait is rounded, so it never ends early.";'],
    ["a style from the token", 'const s = { "--border-radius": "var(--radius)" };'],
    ["a style's radius from a step", 'const s = { borderRadius: "var(--radius-md)" };'],
    [
      "a ternary between steps",
      'const s = { borderRadius: on ? "var(--radius)" : "var(--radius-md)" };',
    ],
    [
      "a comparison in a ternary",
      'const s = { borderRadius: on === "4px" ? "var(--radius)" : "var(--radius-md)" };',
    ],
    ["a variable named for it", "const rounded = Math.round(1);"],
  ]) {
    it(`takes ${name}`, () => {
      assert.deepEqual(scanSource(source), [], source);
    });
  }
});

describe("lex", () => {
  it("finds strings, template chunks and strings inside a template's expressions", () => {
    const { strings } = lex(`const a = "one"; const b = \`two ${HOLE}f("three")} four\`;`);
    assert.deepEqual(
      strings.map((found) => found.text),
      ["one", "two ", "three", " four"],
    );
  });

  it("treats an apostrophe in JSX text as no string", () => {
    const { strings } = lex('<p>Couldn\'t load</p>\nconst a = "one";');
    assert.deepEqual(
      strings.map((found) => found.text),
      ["one"],
    );
  });

  it("keeps a comment's offsets, and a // inside a string", () => {
    const source = '// gone\nconst a = "https://example.com";';
    const { code, strings } = lex(source);
    assert.equal(code.length, source.length);
    assert.ok(!code.includes("gone"));
    assert.deepEqual(
      strings.map((found) => found.text),
      ["https://example.com"],
    );
  });
});

describe("isColourLiteral", () => {
  for (const value of ["#fff", "rgb(0 0 0)", "Red", "1px solid black", "oklch(0.5 0 0)"]) {
    it(`says yes to ${value}`, () => assert.equal(isColourLiteral(value), true));
  }
  for (const value of ["var(--x)", "currentColor", "transparent", "inherit", "none", "muted"]) {
    it(`says no to ${value}`, () => assert.equal(isColourLiteral(value), false));
  }
});

describe("isScanned", () => {
  for (const path of [
    "packages/ui/src/App.tsx",
    "apps/desktop/src/main.tsx",
    "packages/ui/src/a.ts",
  ]) {
    it(`reads ${path}`, () => assert.equal(isScanned(path), true));
  }
  for (const path of [
    "packages/ui/src/App.test.tsx",
    "packages/ui/src/a.test.ts",
    "packages/ui/src/test/fixtures.ts",
    "packages/ui/src/generated/Bot.ts",
    "packages/ui/src/styles.css",
  ]) {
    it(`skips ${path}`, () => assert.equal(isScanned(path), false));
  }
});

/** A stylesheet that passes, with `changes` applied to its text. */
function stylesheet(changes = (css) => css) {
  return changes(`@import "tailwindcss" source(".");
@theme { --color-*: initial; --radius-*: initial; }
@theme inline {
  --radius-sm: calc(var(--radius) * 0.5);
  --radius-md: calc(var(--radius) * 0.75);
  --radius-lg: var(--radius);
  --radius-xl: calc(var(--radius) * 1.5);
  --color-background: var(--background);
  --color-qr-background: var(--qr-background);
}
:root {
  color-scheme: light;
  --radius: 0.625rem;
  --background: #ffffff;
  --qr-background: #fff;
}
.dark {
  color-scheme: dark;
  --background: #0a0a0a;
  --qr-background: #fff;
}
@media (prefers-color-scheme: dark) {
  :root:not(.light) {
    color-scheme: dark;
    --background: #0a0a0a;
  }
}
@layer base {
  body {
    @apply bg-background text-foreground;
  }
}
`);
}

/** The problems' rules for a stylesheet changed by `changes`. */
function cssRules(changes) {
  return checkStylesheet(stylesheet(changes)).map((problem) => problem.rule);
}

describe("the stylesheet", () => {
  it("takes the one above", () => {
    assert.deepEqual(checkStylesheet(stylesheet()), []);
  });

  it("refuses a theme that keeps Tailwind's radius steps", () => {
    assert.deepEqual(
      cssRules((css) => css.replace(" --radius-*: initial;", "")),
      ["radius scale"],
    );
  });

  it("refuses a step that isn't derived from --radius", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("--radius-md: calc(var(--radius) * 0.75);", "--radius-md: 3px;"),
      ),
      ["radius scale"],
    );
  });

  it("refuses a step redefined in another @theme block (PR #90's review)", () => {
    for (const block of ["@theme", "@theme inline"]) {
      assert.deepEqual(
        cssRules((css) => `${css}${block} { --radius-md: 3px; }\n`),
        ["radius scale"],
        block,
      );
      assert.deepEqual(
        cssRules((css) => `${css}${block} { --radius-2xl: var(--radius); }\n`),
        ["radius scale"],
        block,
      );
    }
  });

  it("takes a step derived from --radius in another @theme block", () => {
    assert.deepEqual(
      cssRules((css) => `${css}@theme { --radius-md: calc(var(--radius) * 0.5); }\n`),
      [],
    );
  });

  it("refuses a step off the scale, and a scale without a step", () => {
    assert.deepEqual(
      cssRules((css) => css.replace("--radius-lg: var(--radius);", "--radius-2xl: var(--radius);")),
      ["radius scale", "radius scale"],
    );
  });

  it("refuses a hard-coded corner in a rule", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("@apply bg-background text-foreground;", "border-radius: 3px;"),
      ),
      ["radius scale"],
    );
  });

  it("refuses a corner off the scale through @apply", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("@apply bg-background text-foreground;", "@apply bg-background rounded-[3px];"),
      ),
      ["radius scale"],
    );
  });

  it("takes a corner on the scale through @apply", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("@apply bg-background text-foreground;", "@apply bg-background rounded-lg;"),
      ),
      [],
    );
  });

  it("refuses sonner's variable hard-coded in a rule", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("@apply bg-background text-foreground;", "--border-radius: 8px;"),
      ),
      ["radius scale"],
    );
  });

  it("refuses sonner's variable hard-coded among the tokens", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("--radius: 0.625rem;", "--radius: 0.625rem;\n  --border-radius: 8px;"),
      ),
      ["radius scale"],
    );
  });

  it("refuses --radius set anywhere but :root", () => {
    assert.deepEqual(
      cssRules((css) => css.replace("@apply bg-background text-foreground;", "--radius: 0;")),
      ["radius scale"],
    );
  });

  it("takes a variable that reads the scale", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("@apply bg-background text-foreground;", "--border-radius: var(--radius);"),
      ),
      [],
    );
  });

  it("takes a corner from the scale in a rule", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("@apply bg-background text-foreground;", "border-radius: var(--radius);"),
      ),
      [],
    );
  });

  it("refuses a colour in a rule, outside the token blocks", () => {
    assert.deepEqual(
      cssRules((css) => css.replace("@apply bg-background text-foreground;", "color: #fff;")),
      ["colour outside the token blocks"],
    );
  });

  it("refuses a named colour in a rule", () => {
    assert.deepEqual(
      cssRules((css) => css.replace("@apply bg-background text-foreground;", "color: red;")),
      ["colour outside the token blocks"],
    );
  });

  it("refuses a palette utility through @apply", () => {
    assert.deepEqual(
      cssRules((css) => css.replace("@apply bg-background", "@apply bg-white")),
      ["palette utility"],
    );
  });

  it("refuses a literal in @theme inline", () => {
    const rules = cssRules((css) =>
      css.replace("--color-background: var(--background);", "--color-background: #fff;"),
    );
    assert.ok(rules.includes("colour outside the token blocks"), String(rules));
    assert.ok(rules.includes("tokens"), String(rules));
  });

  it("refuses a token only .dark holds", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace(
          "--background: #0a0a0a;\n  --qr",
          "--background: #0a0a0a;\n  --x: #000;\n  --qr",
        ),
      ),
      ["tokens"],
    );
  });

  it("refuses a colour token only :root holds, but not --radius", () => {
    assert.deepEqual(
      cssRules((css) => css.replace("--radius: 0.625rem;", "--radius: 0.625rem;\n  --x: #000;")),
      ["tokens"],
    );
  });

  it("refuses a --color-* that maps to no token", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("--color-background: var(--background);", "--color-x: var(--y);"),
      ),
      ["tokens"],
    );
  });

  it("refuses a media block that differs from .dark", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("color-scheme: dark;\n    --background: #0a0a0a;", "--background: #111111;"),
      ),
      ["media block"],
    );
  });

  it("refuses losing the palette's reset", () => {
    assert.deepEqual(
      cssRules((css) => css.replace(" --color-*: initial;", "")),
      ["palette reset"],
    );
  });

  it("refuses a QR background that differs between the themes", () => {
    assert.deepEqual(
      cssRules((css) =>
        css.replace("--qr-background: #fff;\n}\n@media", "--qr-background: #000;\n}\n@media"),
      ),
      ["tokens"],
    );
  });

  it("ignores comments", () => {
    assert.deepEqual(checkStylesheet(stylesheet((css) => `/* color: red; #fff */\n${css}`)), []);
  });
});

describe("native selects", () => {
  const LOOK =
    'const LOOK = "bg-background text-foreground [&_option]:bg-background [&_option]:text-foreground";';
  const shared = (
    source = `${LOOK}\nexport const S = (p) => <select {...p} className={LOOK} />;`,
  ) => ({
    path: TODAY.select.file,
    source,
  });
  const other = (source) => ({ path: "packages/ui/src/features/a/A.tsx", source });
  const matches = (files) => checkSelects(files).map((problem) => problem.match);

  it("takes the shared component alone", () => {
    assert.deepEqual(checkSelects([shared(), other("<NativeSelect id={id} />")]), []);
  });

  it("refuses a select anywhere else, saying where", () => {
    assert.deepEqual(checkSelects([shared(), other('\n<select className="a" />')]), [
      {
        file: "packages/ui/src/features/a/A.tsx",
        line: 2,
        rule: "native select",
        match: "<select: use NativeSelect",
      },
    ]);
  });

  it("refuses one written with createElement", () => {
    assert.equal(checkSelects([shared(), other('createElement("select", {});')]).length, 1);
  });

  for (const [name, source] of [
    ["a line comment", "// a <select here\nconst a = 1;"],
    ["a block comment", "/* <select> */ const a = 1;"],
    ["a string", 'const a = "<select>";'],
    ["a template", "const a = `<select>`;"],
    ["another tag that starts the same", "<selection /> ; <select-all />"],
  ]) {
    it(`doesn't take ${name} for a select`, () => {
      assert.deepEqual(checkSelects([shared(), other(source)]), []);
    });
  }

  it("refuses a shared file that's gone", () => {
    assert.deepEqual(matches([other("const a = 1;")]), ["the file is missing"]);
  });

  it("refuses a shared file with no select, or two", () => {
    assert.deepEqual(matches([shared(LOOK)]), ["it must render exactly one <select"]);
    assert.deepEqual(matches([shared(`${LOOK}\n<select /> ; <select />`)]), [
      "it must render exactly one <select",
    ]);
  });

  for (const token of [
    "bg-background",
    "text-foreground",
    "[&_option]:bg-background",
    "[&_option]:text-foreground",
  ]) {
    it(`refuses a shared look without ${token}`, () => {
      const source = shared().source.replace(`"${token} `, '"').replace(` ${token}`, "");
      assert.ok(matches([shared(source)]).includes(`it must hold ${token}`), source);
    });
  }

  for (const see of ["bg-transparent", "bg-background/50", "bg-input/30"]) {
    it(`refuses ${see} on the shared look`, () => {
      const source = shared().source.replace('"bg-background ', `"bg-background ${see} `);
      assert.equal(checkSelects([shared(source)])[0]?.match.split(":")[0], see);
    });
  }
});

// The new interface's own steps and select (ADR-0083, D2-1), under the same rules as today's above.
describe("the new interface", () => {
  const styles = (changes = (css) => css) =>
    stylesheet((css) =>
      changes(
        css.replace(
          "--radius-xl: calc(var(--radius) * 1.5);",
          "--radius-xl: calc(var(--radius) * 1.5);\n  --radius-2xl: calc(var(--radius) * 2);\n  --radius-pill: calc(var(--radius) * 99);",
        ),
      ),
    );
  const stylesRules = (changes) =>
    checkStylesheet(styles(changes), NEXT).map((problem) => problem.rule);

  it("has a step for sheets and one for round ends, which today's refuses", () => {
    const source = '<p className="rounded-2xl rounded-pill rounded-t-2xl" />';
    assert.deepEqual(scanSource(source, NEXT), []);
    assert.deepEqual(rulesOf(source), Array(3).fill("corner off the scale"));
    assert.deepEqual(stylesRules(), []);
    assert.deepEqual(
      checkStylesheet(styles()).map((problem) => problem.match),
      ["--radius-2xl is off the scale", "--radius-pill is off the scale"],
    );
  });

  for (const corner of ["rounded-3xl", "rounded-[9px]", "rounded", "rounded-sheet"]) {
    it(`refuses ${corner}, which is none of its steps`, () => {
      assert.deepEqual(
        scanSource(`<p className="${corner}" />`, NEXT).map((finding) => finding.rule),
        ["corner off the scale"],
      );
    });
  }

  it("refuses a step that's fixed, gone, or more than its own", () => {
    for (const [from, to] of [
      ["--radius-pill: calc(var(--radius) * 99);", "--radius-pill: 999px;"],
      ["--radius-pill: calc(var(--radius) * 99);", ""],
      ["--radius-pill:", "--radius-3xl: var(--radius);\n  --radius-pill:"],
    ]) {
      assert.deepEqual(
        stylesRules((css) => css.replace(from, to)),
        ["radius scale"],
        to,
      );
    }
  });

  it("writes its select in a file of its own, with its own tokens", () => {
    const source = `const LOOK = "${NEXT.select.look.join(" ")}";\nconst S = () => <select className={LOOK} />;`;
    const own = { path: NEXT.select.file, source };
    assert.deepEqual(checkSelects([own], NEXT), []);
    assert.deepEqual(
      checkSelects(
        [own, { path: "packages/ui/src/next/places/a/A.tsx", source: "<select />" }],
        NEXT,
      ),
      [
        {
          file: "packages/ui/src/next/places/a/A.tsx",
          line: 1,
          rule: "native select",
          match: "<select: use Select",
        },
      ],
    );
    for (const token of NEXT.select.look) {
      assert.deepEqual(
        checkSelects([{ ...own, source: source.replace(`${token}`, "") }], NEXT).map(
          (problem) => problem.match,
        ),
        [`it must hold ${token}`],
      );
    }
  });
});

describe("the real tree", () => {
  const root = fileURLToPath(new URL("..", import.meta.url));

  it("reads the UI's sources, the QR code's among them", () => {
    const files = sourceFiles(root);
    assert.ok(files.includes("packages/ui/src/features/auth/components/SetupStep.tsx"));
    assert.ok(files.includes("apps/desktop/src/main.tsx"));
    assert.ok(files.includes("apps/desktop/next/main.tsx"));
    assert.ok(files.includes("packages/ui/src/next/App.tsx"));
    assert.ok(!files.some((file) => file.includes(".test.")));
  });

  it("finds all of the token blocks, in both interfaces' stylesheets", () => {
    assert.deepEqual(
      INTERFACES.map((one) => one.styles),
      ["packages/ui/src/styles.css", "packages/ui/src/next/styles.css"],
    );
    for (const { styles } of INTERFACES) {
      const css = readFileSync(`${root}${styles}`, "utf8");
      for (const block of [":root {", ".dark {", "@theme inline {", "--color-*: initial"]) {
        assert.ok(css.includes(block), `${styles}: ${block}`);
      }
    }
  });

  it("holds no hard-coded colour", () => {
    assert.deepEqual(checkRepository(root), []);
  });
});
