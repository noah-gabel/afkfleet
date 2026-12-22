// Which file answers a request of the specs' pages (e2e/served.ts): the e2e build on disk, the
// document for a route of the app, and nothing outside the build.
import { join, resolve } from "node:path";

import { expect, test } from "@playwright/test";

import config from "../../playwright.config";
import { answer, DOCUMENT } from "../served";

const ROOT = resolve("some", "dist-e2e");
const ORIGIN = "http://127.0.0.1:4173";

/** The build's files, by their paths under `ROOT`. */
const FILES = new Set(
  [
    [DOCUMENT],
    ["assets", "index-abc123.css"],
    ["assets", "index-abc123.js"],
    ["assets", "a font.woff2"],
  ].map((parts) => join(ROOT, ...parts)),
);
const isFile = (path: string) => FILES.has(path);
const get = (path: string) => answer(ROOT, "GET", `${ORIGIN}${path}`, isFile);
const document = { status: 200, file: join(ROOT, DOCUMENT) };
const missing = { status: 404 };

test("a file of the build answers its path, whatever the query", () => {
  expect(get("/assets/index-abc123.css")).toEqual({
    status: 200,
    file: join(ROOT, "assets", "index-abc123.css"),
  });
  expect(get("/assets/index-abc123.js?v=1#top")).toEqual({
    status: 200,
    file: join(ROOT, "assets", "index-abc123.js"),
  });
  expect(get("/assets/a%20font.woff2")).toEqual({
    status: 200,
    file: join(ROOT, "assets", "a font.woff2"),
  });
  expect(answer(ROOT, "HEAD", `${ORIGIN}/index.html`, isFile)).toEqual(document);
});

test("the document answers the root and every route of the app", () => {
  expect(get("/")).toEqual(document);
  expect(get("/bots/0198c0de")).toEqual(document);
  expect(get("/modes/new?from=afk")).toEqual(document);
});

test("a file the build doesn't hold is missing, never the document", () => {
  expect(get("/assets/index-old.css")).toEqual(missing);
  expect(get("/favicon.ico")).toEqual(missing);
});

test("no path leaves the build's folder", () => {
  const outside = new Set([...FILES, resolve(ROOT, "..", "secret.txt"), resolve(ROOT, "..", "up")]);
  const leaky = (path: string) => outside.has(path);

  for (const path of [
    "/../secret.txt",
    "/%2e%2e/secret.txt",
    "/assets/..%2f..%2fsecret.txt",
    "/assets/..%5c..%5csecret.txt",
    "/..%2fup",
    "/%00",
  ]) {
    expect(answer(ROOT, "GET", `${ORIGIN}${path}`, leaky), path).toEqual(missing);
  }
});

test("only a read is answered, and only a URL that parses", () => {
  expect(answer(ROOT, "POST", `${ORIGIN}/`, isFile)).toEqual(missing);
  expect(answer(ROOT, "PUT", `${ORIGIN}/assets/index-abc123.css`, isFile)).toEqual(missing);
  expect(answer(ROOT, "GET", "not a url", isFile)).toEqual(missing);
  expect(get("/assets/%E0%A4%A.css")).toEqual(missing);
});

test("a build without its document serves no route", () => {
  expect(answer(ROOT, "GET", `${ORIGIN}/bots`, () => false)).toEqual(missing);
});

test("no server is started: nothing of a run goes over a socket", () => {
  expect(config.webServer).toBeUndefined();
});
