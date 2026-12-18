import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

const checker = resolve("scripts/check-doc-links.mjs");
const roots = [];
// Built in pieces so this file does not itself mention a path the check would reject.
const DOCS = "docs/";
const wrongCase = `${DOCS}readme.md`;
const missing = `${DOCS}missing.md`;

/** A throwaway repository holding `files` ({ path: text }); the checker reads `git ls-files`. */
function repo(files) {
  const root = mkdtempSync(join(tmpdir(), "doc-links-"));
  roots.push(root);
  execFileSync("git", ["init", "-q"], { cwd: root });
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  execFileSync("git", ["add", "-A"], { cwd: root });
  return root;
}

const run = (cwd) => spawnSync("node", [checker], { cwd, encoding: "utf8" });

afterEach(() => {
  while (roots.length > 0) rmSync(roots.pop(), { recursive: true, force: true });
});

describe("check-doc-links", () => {
  /** Given a mention that names the file exactly, then the check passes. */
  it("accepts a path that names the file as it is spelled", () => {
    const result = run(repo({ "docs/README.md": "x", "src/a.rs": `// see ${DOCS}README.md` }));
    expect(result.status).toBe(0);
  });

  /** Given a path naming no file, then the check fails and names it. */
  it("rejects a path that names no file", () => {
    const result = run(repo({ "docs/README.md": "x", "src/a.rs": `// see ${missing}` }));
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`no such document ${missing}`);
  });

  /**
   * Given a mention spelled with another case than the file's,
   * Then the check fails on every host: macOS and Windows would resolve it, Linux would not.
   */
  it("rejects a path whose case differs from the file's, even on a case-insensitive host", () => {
    const result = run(repo({ "docs/README.md": "x", "src/a.rs": `// see ${wrongCase}` }));
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(`no such document ${wrongCase}`);
  });

  /** Given a Markdown link spelled in another case, then it is broken too. */
  it("rejects a relative Markdown link whose case differs", () => {
    const result = run(repo({ [`${DOCS}Guide.md`]: "x", [`${DOCS}index.md`]: "[g](guide.md)" }));
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("broken link guide.md");
  });

  /**
   * Given a Markdown link whose directory segment is mis-cased (the file's own name is right),
   * Then it fails too: the per-segment lookup is what catches it, not just the last name.
   */
  it("rejects a relative link whose directory segment differs in case", () => {
    const result = run(
      repo({ [`${DOCS}guide/Page.md`]: "x", [`${DOCS}index.md`]: "[g](Guide/Page.md)" }),
    );
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("broken link Guide/Page.md");
  });
});
