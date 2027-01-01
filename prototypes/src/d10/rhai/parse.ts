// A reader for the part of Rhai that jobs use, for the prototype alone: it finds the mistakes the app's real
// check would (that one is the server's own compiler), at their line and column, and gives what run.ts plays.
// It knows less than Rhai: what it doesn't know it says, and never that it's fine.

/** Where something stands in the text, from 1. */
export interface Place {
  line: number;
  column: number;
}
export interface Mistake extends Place {
  message: string;
}

export type Expr = Place &
  (
    | { is: "value"; value: string | number | boolean | null }
    | { is: "text"; parts: readonly (string | Expr)[] }
    | { is: "name"; name: string }
    | { is: "list"; items: readonly Expr[] }
    | { is: "map"; entries: readonly (readonly [string, Expr])[] }
    | { is: "member"; of: Expr; name: string }
    | { is: "index"; of: Expr; at: Expr }
    | { is: "call"; of: Expr; args: readonly Expr[] }
    | { is: "not" | "minus"; of: Expr }
    | { is: "both"; op: string; left: Expr; right: Expr }
    | { is: "if"; test: Expr; then: Block; other: Block | null }
    | { is: "switch"; of: Expr; cases: readonly { when: readonly Expr[] | null; does: Expr }[] }
    | { is: "block"; body: Block }
  );
export type Statement = Place &
  (
    | { is: "let"; name: string; value: Expr | null }
    | { is: "set"; to: Expr; op: string; value: Expr }
    | { is: "do"; what: Expr }
    | { is: "while"; test: Expr | null; body: Block }
    | { is: "for"; name: string; of: Expr; body: Block }
    | { is: "return"; value: Expr | null }
    | { is: "break" | "continue" }
  );
export type Block = readonly Statement[];
export interface Part extends Place {
  name: string;
  takes: readonly string[];
  body: Block;
}
/** The parts of a script, by name. */
export type Program = ReadonlyMap<string, Part>;

interface Token extends Place {
  is: "name" | "number" | "string" | "template" | "sign" | "end";
  text: string;
  /** A string's content, or a template's parts. */
  value?: string | number;
  parts?: readonly (string | Expr)[];
}

class Wrong extends Error {
  readonly at: Place;
  constructor(message: string, at: Place) {
    super(message);
    this.at = { line: at.line, column: at.column };
  }
}

const SIGNS = [
  "..=",
  "**=",
  "...",
  "&&",
  "||",
  "==",
  "!=",
  "<=",
  ">=",
  "+=",
  "-=",
  "*=",
  "/=",
  "%=",
  "=>",
  "??",
  "?.",
  "..",
  "**",
  "#{",
  "+",
  "-",
  "*",
  "/",
  "%",
  "=",
  "<",
  ">",
  "!",
  ".",
  ",",
  ";",
  ":",
  "(",
  ")",
  "[",
  "]",
  "{",
  "}",
  "|",
  "&",
];
const WORDS = new Set([
  "let",
  "const",
  "if",
  "else",
  "switch",
  "while",
  "loop",
  "for",
  "in",
  "break",
  "continue",
  "return",
  "fn",
  "true",
  "false",
  "do",
  "until",
  "throw",
  "try",
  "catch",
  "private",
]);
const ESCAPED: Readonly<Record<string, string>> = {
  n: "\n",
  t: "\t",
  r: "\r",
  '"': '"',
  "\\": "\\",
  "`": "`",
};

/** `text` in tokens; `from` is where it begins in the whole script. */
function tokensOf(text: string, from: Place): Token[] {
  const all: Token[] = [];
  let at = 0;
  let { line, column } = from;
  const step = (many: number) => {
    for (let n = 0; n < many; n += 1) {
      if (text[at] === "\n") {
        line += 1;
        column = 1;
      } else {
        column += 1;
      }
      at += 1;
    }
  };
  while (at < text.length) {
    const here = { line, column };
    const rest = text.slice(at);
    const space = /^(?:\s+|\/\/[^\n]*)+/.exec(rest)?.[0];
    if (space !== undefined) {
      step(space.length);
      continue;
    }
    if (rest.startsWith("/*")) {
      const ends = rest.indexOf("*/");
      if (ends < 0) {
        throw new Wrong("This comment is never closed: */ is missing", here);
      }
      step(ends + 2);
      continue;
    }
    const number = /^(?:0x[\da-fA-F_]+|\d[\d_]*(?:\.\d[\d_]*)?(?:e[+-]?\d+)?)/.exec(rest)?.[0];
    if (number !== undefined) {
      all.push({ is: "number", text: number, value: Number(number.replaceAll("_", "")), ...here });
      step(number.length);
      continue;
    }
    const name = /^[A-Za-z_]\w*/.exec(rest)?.[0];
    if (name !== undefined) {
      all.push({ is: "name", text: name, ...here });
      step(name.length);
      continue;
    }
    if (rest[0] === '"') {
      step(1);
      let value = "";
      while (text[at] !== '"') {
        if (at >= text.length || text[at] === "\n") {
          throw new Wrong('This text is never closed: " is missing', here);
        }
        if (text[at] === "\\") {
          step(1);
          value += ESCAPED[text[at] ?? ""] ?? text[at] ?? "";
        } else {
          value += text[at];
        }
        step(1);
      }
      step(1);
      all.push({ is: "string", text: value, value, ...here });
      continue;
    }
    if (rest[0] === "`") {
      step(1);
      const parts: (string | Expr)[] = [];
      let plain = "";
      while (text[at] !== "`") {
        if (at >= text.length) {
          throw new Wrong("This text is never closed: ` is missing", here);
        }
        if (text.startsWith("${", at)) {
          step(2);
          const begins = { line, column };
          const start = at;
          for (let open = 1; open > 0; step(1)) {
            if (at >= text.length) {
              throw new Wrong("This text is never closed: } is missing", here);
            }
            open += text[at] === "{" ? 1 : text[at] === "}" ? -1 : 0;
          }
          parts.push(plain, new Reader(tokensOf(text.slice(start, at - 1), begins)).whole());
          plain = "";
        } else {
          plain += text[at];
          step(1);
        }
      }
      step(1);
      all.push({ is: "template", text: "`", parts: [...parts, plain], ...here });
      continue;
    }
    const sign = SIGNS.find((one) => rest.startsWith(one));
    if (sign === undefined) {
      throw new Wrong(`“${rest[0]}” means nothing here`, here);
    }
    all.push({ is: "sign", text: sign, ...here });
    step(sign.length);
  }
  all.push({ is: "end", text: "the end of the script", line, column });
  return all;
}

const BINDS: Readonly<Record<string, number>> = {
  "||": 1,
  "??": 1,
  "&&": 2,
  "==": 3,
  "!=": 3,
  in: 4,
  "<": 5,
  "<=": 5,
  ">": 5,
  ">=": 5,
  "..": 6,
  "..=": 6,
  "+": 7,
  "-": 7,
  "*": 8,
  "/": 8,
  "%": 8,
  "**": 9,
};
const SETS = new Set(["=", "+=", "-=", "*=", "/=", "%="]);

class Reader {
  readonly #all: readonly Token[];
  #at = 0;
  constructor(all: readonly Token[]) {
    this.#all = all;
  }
  get #now(): Token {
    return this.#all[this.#at] as Token;
  }
  #take(): Token {
    const now = this.#now;
    if (now.is !== "end") {
      this.#at += 1;
    }
    return now;
  }
  #is(text: string): boolean {
    return (this.#now.is === "sign" || this.#now.is === "name") && this.#now.text === text;
  }
  #maybe(text: string): boolean {
    if (this.#is(text)) {
      this.#at += 1;
      return true;
    }
    return false;
  }
  #need(text: string, why: string): Token {
    if (!this.#is(text)) {
      throw new Wrong(`“${text}” is missing ${why}`, this.#missingAt(text));
    }
    return this.#take();
  }
  /** What's missing is missing after the last thing that's there, and not where the next one begins. */
  #missingAt(text: string): Place {
    const last = this.#all[this.#at - 1];
    return text === ";" && last !== undefined && last.line < this.#now.line
      ? {
          line: last.line,
          column: last.column + (last.is === "string" ? last.text.length + 2 : last.text.length),
        }
      : this.#now;
  }
  #name(what: string): Token {
    const now = this.#now;
    if (now.is !== "name" || WORDS.has(now.text)) {
      throw new Wrong(`${what} needs a name here, and not “${now.text}”`, now);
    }
    return this.#take();
  }
  /** One expression and nothing after it. */
  whole(): Expr {
    const one = this.#expr(0);
    if (this.#now.is !== "end") {
      throw new Wrong(`“${this.#now.text}” doesn't belong here`, this.#now);
    }
    return one;
  }
  program(): Program {
    const parts = new Map<string, Part>();
    while (this.#now.is !== "end") {
      this.#maybe("private");
      const at = this.#now;
      if (!this.#is("fn")) {
        throw new Wrong(
          `A script is made of parts: this has to be inside one, such as fn on_join(first) { … }`,
          at,
        );
      }
      this.#take();
      const name = this.#name("A part");
      if (parts.has(name.text)) {
        throw new Wrong(`There are two parts called ${name.text}`, name);
      }
      this.#need("(", `after ${name.text}`);
      const takes: string[] = [];
      while (!this.#is(")")) {
        takes.push(this.#name("What it takes").text);
        if (!this.#maybe(",")) {
          break;
        }
      }
      this.#need(")", `after what ${name.text} takes`);
      const body = this.#block(`for ${name.text}`);
      parts.set(name.text, { name: name.text, takes, body, line: name.line, column: name.column });
    }
    return parts;
  }
  #block(why: string): Block {
    const opens = this.#need("{", why);
    const all: Statement[] = [];
    while (!this.#is("}")) {
      if (this.#now.is === "end") {
        throw new Wrong("This { is never closed: } is missing", opens);
      }
      if (this.#maybe(";")) {
        continue;
      }
      if (this.#is("fn")) {
        throw new Wrong(
          `This { is never closed: a new part begins at line ${this.#now.line}`,
          opens,
        );
      }
      const one = this.#statement();
      all.push(one);
      const closesItself =
        one.is === "while" ||
        one.is === "for" ||
        (one.is === "do" && ["if", "switch", "block"].includes(one.what.is));
      if (!this.#is("}") && !closesItself) {
        this.#need(";", "at the end of this line");
      }
    }
    this.#take();
    return all;
  }
  #statement(): Statement {
    const at = { line: this.#now.line, column: this.#now.column };
    if (this.#maybe("let") || this.#maybe("const")) {
      const { text: name } = this.#name("let");
      return { is: "let", name, value: this.#maybe("=") ? this.#expr(0) : null, ...at };
    }
    if (this.#maybe("while")) {
      return { is: "while", test: this.#expr(0), body: this.#block("for while"), ...at };
    }
    if (this.#maybe("loop")) {
      return { is: "while", test: null, body: this.#block("for loop"), ...at };
    }
    if (this.#maybe("for")) {
      const { text: name } = this.#name("for");
      this.#need("in", "in for … in …");
      return { is: "for", name, of: this.#expr(0), body: this.#block("for for"), ...at };
    }
    if (this.#maybe("return")) {
      const ends = this.#is(";") || this.#is("}");
      return { is: "return", value: ends ? null : this.#expr(0), ...at };
    }
    for (const word of ["break", "continue"] as const) {
      if (this.#maybe(word)) {
        return { is: word, ...at };
      }
    }
    for (const word of ["do", "throw", "try"]) {
      if (this.#is(word)) {
        throw new Wrong(`The prototype doesn't know “${word}”. The app does`, this.#now);
      }
    }
    const what = this.#expr(0);
    if (this.#now.is === "sign" && SETS.has(this.#now.text)) {
      if (what.is !== "name" && what.is !== "member" && what.is !== "index") {
        throw new Wrong("Nothing can be put into this", what);
      }
      const op = this.#take().text;
      return { is: "set", to: what, op, value: this.#expr(0), ...at };
    }
    return { is: "do", what, ...at };
  }
  #expr(least: number): Expr {
    let left = this.#one();
    for (;;) {
      const { text, line, column } = this.#now;
      const binds = this.#now.is === "sign" || text === "in" ? BINDS[text] : undefined;
      if (binds === undefined || binds < least) {
        return left;
      }
      this.#take();
      left = { is: "both", op: text, left, right: this.#expr(binds + 1), line, column };
    }
  }
  #one(): Expr {
    const at = { line: this.#now.line, column: this.#now.column };
    if (this.#maybe("!")) {
      return { is: "not", of: this.#one(), ...at };
    }
    if (this.#maybe("-")) {
      return { is: "minus", of: this.#one(), ...at };
    }
    let one = this.#atom();
    for (;;) {
      const here = { line: this.#now.line, column: this.#now.column };
      if (this.#maybe(".") || this.#maybe("?.")) {
        const name = this.#now;
        if (name.is !== "name") {
          throw new Wrong("After a dot comes a name", name);
        }
        this.#take();
        one = { is: "member", of: one, name: name.text, line: name.line, column: name.column };
      } else if (this.#maybe("(")) {
        one = { is: "call", of: one, args: this.#list(")"), line: one.line, column: one.column };
      } else if (this.#maybe("[")) {
        const index = this.#expr(0);
        this.#need("]", "here");
        one = { is: "index", of: one, at: index, ...here };
      } else {
        return one;
      }
    }
  }
  #list(ends: string): Expr[] {
    const all: Expr[] = [];
    while (!this.#is(ends)) {
      all.push(this.#expr(0));
      if (!this.#maybe(",")) {
        break;
      }
    }
    this.#need(ends, "here");
    return all;
  }
  #if(at: Place): Expr {
    const test = this.#expr(0);
    const then = this.#block("for if");
    let other: Block | null = null;
    if (this.#maybe("else")) {
      const here = { line: this.#now.line, column: this.#now.column };
      other = this.#maybe("if")
        ? [{ is: "do", what: this.#if(here), ...here }]
        : this.#block("for else");
    }
    return { is: "if", test, then, other, ...at };
  }
  #switch(at: Place): Expr {
    const of = this.#expr(0);
    this.#need("{", "for switch");
    const cases: { when: readonly Expr[] | null; does: Expr }[] = [];
    while (!this.#is("}")) {
      const isRest = this.#maybe("_");
      const when: Expr[] = isRest ? [] : [this.#expr(0)];
      while (!isRest && this.#maybe("|")) {
        when.push(this.#expr(0));
      }
      this.#need("=>", "after what it's compared with");
      const here = { line: this.#now.line, column: this.#now.column };
      const does: Expr = this.#is("{")
        ? { is: "block", body: this.#block("here"), ...here }
        : this.#expr(0);
      cases.push({ when: isRest ? null : when, does });
      if (!this.#maybe(",") && does.is !== "block") {
        break;
      }
    }
    this.#need("}", "to end switch");
    return { is: "switch", of, cases, ...at };
  }
  #atom(): Expr {
    const now = this.#take();
    const at = { line: now.line, column: now.column };
    switch (now.is) {
      case "number":
      case "string":
        return { is: "value", value: now.value ?? null, ...at };
      case "template":
        return { is: "text", parts: now.parts ?? [], ...at };
      case "name":
        switch (now.text) {
          case "true":
          case "false":
            return { is: "value", value: now.text === "true", ...at };
          case "if":
            return this.#if(at);
          case "switch":
            return this.#switch(at);
          default:
            if (WORDS.has(now.text)) {
              throw new Wrong(`“${now.text}” doesn't belong here`, at);
            }
            return { is: "name", name: now.text, ...at };
        }
      case "sign":
        switch (now.text) {
          case "(": {
            if (this.#maybe(")")) {
              return { is: "value", value: null, ...at };
            }
            const one = this.#expr(0);
            this.#need(")", "here");
            return one;
          }
          case "[":
            return { is: "list", items: this.#list("]"), ...at };
          case "{":
            this.#at -= 1;
            return { is: "block", body: this.#block("here"), ...at };
          case "#{": {
            const entries: [string, Expr][] = [];
            while (!this.#is("}")) {
              const key = this.#take();
              if (key.is !== "name" && key.is !== "string") {
                throw new Wrong("A name is missing here", key);
              }
              this.#need(":", `after ${key.text}`);
              entries.push([key.text, this.#expr(0)]);
              if (!this.#maybe(",")) {
                break;
              }
            }
            this.#need("}", "to end #{ … }");
            return { is: "map", entries, ...at };
          }
        }
    }
    throw new Wrong(
      now.is === "end"
        ? "The script ends in the middle of something"
        : `“${now.text}” doesn't belong here`,
      at,
    );
  }
}

/** What `text` says, or the first thing that's wrong with it. */
export function read(text: string): { program: Program } | { mistake: Mistake } {
  try {
    return { program: new Reader(tokensOf(text, { line: 1, column: 1 })).program() };
  } catch (wrong) {
    if (wrong instanceof Wrong) {
      return { mistake: { message: `${wrong.message}.`, ...wrong.at } };
    }
    throw wrong;
  }
}
