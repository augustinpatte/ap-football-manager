import config from "../src-tauri/tauri.conf.json";
import { describe, expect, it } from "vitest";

/** The directives of a policy, by name. */
function directives(policy: string): Map<string, string[]> {
  return new Map(
    policy
      .split(";")
      .map((part) => part.trim().split(/\s+/))
      .filter((tokens) => tokens[0])
      .map(([name, ...sources]) => [name, sources]),
  );
}

const { security } = config.app;

describe("the release content security policy", () => {
  /** Given the shipped config, then a policy exists: the WebView is not left to load whatever it is told. */
  it("is set, not null", () => {
    expect(typeof security.csp).toBe("string");
  });

  /** Given the shipped policy, then script is only ever the app's own files and nothing evaluates strings. */
  it("allows script only from the app itself", () => {
    const policy = directives(security.csp as string);
    expect(policy.get("script-src")).toEqual(["'self'"]);
    expect(security.csp).not.toContain("unsafe-eval");
  });

  /** Given the shipped policy, then plugins, frames and foreign base URLs are closed. */
  it("closes object, frame and base-uri", () => {
    const policy = directives(security.csp as string);
    expect(policy.get("object-src")).toEqual(["'none'"]);
    expect(policy.get("frame-src")).toEqual(["'none'"]);
    expect(policy.get("base-uri")).toEqual(["'self'"]);
    expect(policy.get("default-src")).toEqual(["'self'"]);
  });

  /** Given the app talks to its backend only over Tauri's IPC, then no remote origin is allowed to connect. */
  it("allows connections only to the IPC channel", () => {
    const connect = directives(security.csp as string).get("connect-src") ?? [];
    expect(connect.filter((source) => /^https?:\/\/(?!ipc\.localhost)/.test(source))).toEqual([]);
    expect(connect).toContain("ipc:");
  });

  /** Given portraits are served by the asset protocol, then images may come from it and from data URLs, not from the web. */
  it("allows images from the app, data URLs and the scoped asset protocol only", () => {
    const images = directives(security.csp as string).get("img-src") ?? [];
    expect(images).toEqual(["'self'", "data:", "blob:", "asset:", "http://asset.localhost"]);
  });

  /** Given the development policy exists apart from the release one, then it is the one that may differ. */
  it("keeps a separate development policy", () => {
    expect(typeof security.devCsp).toBe("string");
    expect(security.devCsp).not.toBe(security.csp);
    // Style attributes the app sets inline need this; scripts must not.
    expect(directives(security.csp as string).get("style-src")).toContain("'unsafe-inline'");
  });

  /** Given a development server needs a socket, then only the dev policy may open one. */
  it("keeps development allowances out of the release policy", () => {
    expect(security.csp).not.toContain("ws://");
    expect(security.csp).not.toContain("localhost:1420");
  });

  /** Given the asset protocol is on, then its scope stays the two app-data folders it was granted. */
  it("keeps the asset protocol scoped to the portrait and package folders", () => {
    expect(security.assetProtocol.scope).toEqual([
      "$APPDATA/generated-player-portraits/**",
      "$APPDATA/package-assets/**",
    ]);
  });
});
