// Every package of the spike's Cargo.lock is in the repository's root Cargo.lock, at the same
// version and from the same source: node scripts/lock-check.mjs
import { readFileSync } from "node:fs";

const packages = (file) =>
  readFileSync(new URL(file, import.meta.url), "utf8")
    .split("[[package]]")
    .slice(1)
    .map((entry) => {
      const field = (name) => new RegExp(`^${name} = "([^"]+)"`, "m").exec(entry)?.[1] ?? "";
      return `${field("name")} ${field("version")} ${field("source")}`;
    });

const root = new Set(packages("../../../Cargo.lock"));
const own = packages("../Cargo.lock").filter((entry) => !entry.startsWith("s3-"));
const missing = own.filter((entry) => !root.has(entry));
console.log(`${own.length} packages, ${missing.length} not in the root Cargo.lock`);
for (const entry of missing) {
  console.log(`  ${entry}`);
}
process.exitCode = missing.length === 0 ? 0 : 1;
