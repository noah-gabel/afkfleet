// How the specs' pages are served (ADR-0017's note of 2026-12-22): from the e2e build on disk
// (dist-e2e/), by the browser context's routing (fixtures.ts), never over a socket. The Windows
// runner failed a request to a local server three times with `net::ERR_NO_BUFFER_SPACE`; a
// request answered inside the browser's own routing opens no connection that could fail.
//
// This file only decides which file answers a request. It reads nothing itself: `isFile` is the
// caller's.
import { join, sep } from "node:path";

/** The file every route of the app is served. */
export const DOCUMENT = "index.html";

/** What answers a request of the page's origin: a file of the build, or nothing (404). */
export type Answer = { readonly status: 200; readonly file: string } | { readonly status: 404 };

/**
 * What answers `method` `url` from the build in `root`:
 * - a file of the build, by its path;
 * - the document for a path that names no file and has no extension, a route of the app, as a
 *   server of a single-page app answers it (a reload on any screen);
 * - nothing for anything else: another method, a file the build doesn't hold, and a path that
 *   would leave `root`.
 */
export function answer(
  root: string,
  method: string,
  url: string,
  isFile: (path: string) => boolean,
): Answer {
  const segments = method === "GET" || method === "HEAD" ? pathSegments(url) : undefined;
  if (segments === undefined) {
    return MISSING;
  }
  const file = join(root, ...segments);
  // Belt and braces: no segment left can climb, so the path is `root` or inside it already.
  if (file !== root && !file.startsWith(`${root}${sep}`)) {
    return MISSING;
  }
  if (segments.length > 0 && isFile(file)) {
    return { status: 200, file };
  }
  const document = join(root, DOCUMENT);
  const route = !(segments.at(-1) ?? "").includes(".");
  return route && isFile(document) ? { status: 200, file: document } : MISSING;
}

const MISSING: Answer = { status: 404 };

/**
 * The decoded segments of `url`'s path, without the empty ones; `undefined` for a URL or a path
 * that doesn't parse, and for a segment that holds a slash, a backslash, a colon or a NUL once
 * decoded, which could name something outside a folder. Parsing the URL has resolved every `.`
 * and `..` segment already, written out or encoded.
 */
function pathSegments(url: string): readonly string[] | undefined {
  let encoded: string[];
  try {
    encoded = new URL(url).pathname.split("/");
  } catch {
    return undefined;
  }
  const segments: string[] = [];
  for (const part of encoded) {
    let segment: string;
    try {
      segment = decodeURIComponent(part);
    } catch {
      return undefined;
    }
    if (segment === "") {
      continue;
    }
    if (/[/\\:\0]/.test(segment)) {
      return undefined;
    }
    segments.push(segment);
  }
  return segments;
}
