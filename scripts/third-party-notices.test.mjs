// @vitest-environment node
import { expect, it } from "vitest";

import { renderNotices, shippedCrates, shippedNpmPackages } from "./third-party-notices.mjs";

/** Given a lock file with a development tool, when the shipped packages are listed, then the tool is not one. */
it("lists production npm packages only, by their own name when nested", () => {
  const names = shippedNpmPackages({
    packages: {
      "": {},
      "node_modules/react": { version: "19.0.0", license: "MIT" },
      "node_modules/a/node_modules/@scope/b": { version: "1.0.0", license: "ISC" },
      "node_modules/vite": { version: "7.0.0", license: "MIT", dev: true },
    },
  }).map((entry) => entry.name);

  expect(names).toEqual(["react", "@scope/b"]);
});

/** Given build-only and private crates, when the linked crates are listed, then neither is a third-party notice. */
it("follows normal dependencies through private crates and leaves build tools out", () => {
  const crate = (name, source) => ({
    id: name,
    name,
    version: "1.0.0",
    license: "MIT",
    source,
    manifest_path: `/r/${name}/Cargo.toml`,
  });
  const dep = (pkg, kind) => ({ pkg, dep_kinds: [{ kind }] });
  const metadata = {
    packages: [
      crate("app", null),
      crate("engine", "git+https://x"),
      crate("serde", "registry+x"),
      crate("cc", "registry+x"),
    ],
    resolve: {
      nodes: [
        { id: "app", deps: [dep("engine", null), dep("cc", "build")] },
        { id: "engine", deps: [dep("serde", null)] },
        { id: "serde", deps: [] },
        { id: "cc", deps: [] },
      ],
    },
  };

  expect(shippedCrates(metadata, "app").map((entry) => entry.name)).toEqual(["serde"]);
});

/** Given two packages under one text, when the notices are written, then the text appears once naming both. */
it("writes each licence text once with every package that carries it", () => {
  const written = renderNotices(
    [
      { name: "b", version: "2", licence: "MIT" },
      { name: "a", version: "1", licence: "MIT" },
    ],
    () => ["Permission is granted"],
  );

  expect(written.match(/Permission is granted/g)).toHaveLength(1);
  expect(written).toContain("a 1, b 2");
  expect(written).toContain("\na 1 (MIT)\nb 2 (MIT)\n");
});
