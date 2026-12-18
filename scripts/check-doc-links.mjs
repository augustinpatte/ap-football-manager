#!/usr/bin/env node
// Documentation link and path check: every relative link in a tracked Markdown file, and every
// `docs/...` path a tracked text file mentions, must name a file that exists. It exits 1 with a
// list otherwise, so a rename that misses a reference fails here instead of leaving a dead link.
//
// Run: `npm run check:docs` (it only reads `git ls-files`, so untracked scratch is never scanned).
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, normalize, sep } from "node:path";

/**
 * Paths that older reports name and that never existed in this repository (reports written in
 * sibling checkouts, or planned and not written). They are evidence of what a report said, not
 * links to follow, so they are listed here with the reason instead of being rewritten.
 */
const NEVER_EXISTED = new Set([
  "docs/APFM_ECONOMY_TRANSFER_REPORT.md",
  "docs/APFM_FM24_ROSTER_FIXES.md",
  "docs/APFM_REMAINING_GAPS.md",
  "docs/APFM_RUN_F5_4_SQUAD_INTELLIGENCE_AND_DELEGATION.md",
  "docs/FM24_IMPORT_VALIDATION.md",
  "docs/FM24_IMPORT_IMPLEMENTATION.md",
]);

/** The migration table records the old names on purpose, and so does each moved report's banner. */
const RECORDS_OLD_NAMES = "docs/development/path-migration.md";
const BANNER = /^> \*\*Historical report\.\*\* Moved from /;

const TEXT = /\.(md|rs|ts|tsx|toml|sql|py|sh|mjs|cjs|yml|yaml|json|html|rst|txt)$/;
/**
 * Shipped SQL migrations are checksummed and must never be edited, so a document path in one of
 * their comments is frozen at what it was when the migration shipped.
 */
const FROZEN = "src-tauri/crates/db/src/sql/";

const files = execFileSync("git", ["ls-files", "-z"], { encoding: "utf8", maxBuffer: 1 << 28 })
  .split("\0")
  .filter(
    (file) => file && TEXT.test(file) && file !== "package-lock.json" && !file.startsWith(FROZEN),
  );

const problems = [];
/**
 * True when `path` names a file or directory spelled exactly as it is on disk. macOS and Windows
 * resolve a path spelled in the wrong case to the real file; Linux (CI, a contributor's clone) does not, so a
 * mention that only the first two resolve is a broken link. Each segment is looked up in its
 * directory listing instead of trusting the host's case rules.
 */
const exists = (path) => {
  let dir = ".";
  for (const part of normalize(path).split(sep)) {
    if (part === "" || part === ".") continue;
    if (part !== "..") {
      let names;
      try {
        names = readdirSync(dir);
      } catch {
        return false;
      }
      if (!names.includes(part)) return false;
    }
    dir = join(dir, part);
  }
  return existsSync(dir) && (statSync(dir).isFile() || statSync(dir).isDirectory());
};

for (const file of files) {
  let text;
  try {
    text = readFileSync(file, "utf8");
  } catch {
    continue;
  }
  if (file.endsWith(".md")) {
    const links = text.matchAll(/\]\(([^)\s]+)\)|^\[[^\]]+\]:\s*(\S+)/gm);
    for (const match of links) {
      const target = (match[1] ?? match[2]).split("#")[0].split("?")[0];
      if (!target || /^[a-z][a-z0-9+.-]*:/i.test(target) || target.startsWith("/")) continue;
      if (!exists(normalize(join(dirname(file), target)))) {
        problems.push(`${file}: broken link ${target}`);
      }
    }
  }
  if (file === RECORDS_OLD_NAMES) continue;
  const prose = text
    .split("\n")
    .filter((line) => !BANNER.test(line))
    .join("\n");
  for (const match of prose.matchAll(/(?<![\w./-])docs\/[A-Za-z0-9_./-]+\.(?:md|rst)\b/g)) {
    const path = match[0];
    if (path.includes("*") || NEVER_EXISTED.has(path)) continue;
    if (!exists(path)) problems.push(`${file}: no such document ${path}`);
  }
}

if (problems.length > 0) {
  console.error(`${problems.length} documentation path problem(s):`);
  for (const problem of [...new Set(problems)].sort()) console.error(`  ${problem}`);
  process.exit(1);
}
console.log(`documentation paths ok (${files.length} files scanned)`);
