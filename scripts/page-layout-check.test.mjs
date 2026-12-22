// @vitest-environment node
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
  ALL_PAGES,
  CASES,
  WINDOWS,
  chromeCommand,
  judge,
  nodeProblem,
} from "./page-layout-check.mjs";

describe("the Node check", () => {
  /** Given a Node without the built-in WebSocket (before 22), then the check says why it can't run. */
  it("names the Node version it needs", () => {
    expect(nodeProblem(undefined, "v18.19.0")).toBe(
      "the browser checks need Node 22 or later for the built-in WebSocket; you have v18.19.0",
    );
  });

  /** Given Node 22 or later, then there is nothing to say. */
  it("accepts a Node with the built-in WebSocket", () => {
    expect(nodeProblem(class {}, "v22.22.2")).toBeNull();
  });
});

const clean = { scrollWidth: 960, innerWidth: 960, unanswered: [], pastEdge: [], rendered: true };

describe("page layout check", () => {
  /** Given a page that fits, answered every command and rendered, then it passes with no problems. */
  it("passes a page that fits", () => {
    expect(judge(clean)).toEqual([]);
  });

  /** Given hidden text that stretches the window behind a framed page, then it fails. */
  it("fails a framed page whose window scrolls behind it", () => {
    expect(judge({ ...clean, spillsBelow: 477 })).toEqual([
      "the window scrolls behind the page (477 px)",
    ]);
  });

  /** Given a page wider than the window, then it fails: the page scrolls sideways. */
  it("fails a page that scrolls sideways", () => {
    expect(judge({ ...clean, scrollWidth: 1003 })).toEqual([
      "the page scrolls sideways (1003 > 960)",
    ]);
  });

  /** Given elements past the right edge, then each is named. */
  it("names what reaches past the edge", () => {
    expect(judge({ ...clean, pastEdge: ["table", "button"] })).toEqual([
      "past the right edge: table, button",
    ]);
  });

  /** Given a command the fixture didn't answer, or a page that never rendered, then it fails. */
  it("fails an unanswered command or a blank page", () => {
    expect(judge({ ...clean, unanswered: ["get_inbox"], rendered: false })).toEqual([
      "unanswered commands: get_inbox",
      "nothing rendered",
    ]);
  });

  /** Given a replay whose sides are misread (14 home, 8 away), then it fails whatever it looks like. */
  it("fails a pitch that does not show eleven a side", () => {
    expect(
      judge({ ...clean, pitchCounts: "Players on the pitch: 14 home · 8 away (22 in total)" }),
    ).toEqual([
      'the pitch does not show eleven a side at kick-off: "Players on the pitch: 14 home · 8 away (22 in total)"',
    ]);
    expect(
      judge({ ...clean, pitchCounts: "Players on the pitch: 11 home · 11 away (22 in total)" }),
    ).toEqual([]);
  });

  /** Given the live match page showing no pitch line at all, then it fails: nothing was checked. */
  it("fails a live match that shows no pitch line", () => {
    expect(judge({ ...clean, expectsPitch: true, pitchCounts: null })).toEqual([
      "the live match shows no pitch line",
    ]);
    expect(judge({ ...clean, pitchCounts: null })).toEqual([]);
  });

  /** Given a page that answers its load with an error alert, then it fails whatever its width. */
  it("fails a page showing an error alert", () => {
    expect(judge({ ...clean, alerts: ["Analysis could not be loaded."] })).toEqual([
      "visible alert: Analysis could not be loaded.",
    ]);
  });

  /**
   * Given the harness's own page lists,
   * Then the gate measures exactly those pages: a page added to the harness cannot be left out,
   * and a page the harness dropped cannot linger as a case that measures nothing.
   */
  it("measures every page the harness can mount", () => {
    const source = readFileSync("src/dev/pageHarness/harnessPage.ts", "utf8");
    const keysOf = (name) => {
      const block = source.match(new RegExp(`export const ${name} = \\{([\\s\\S]*?)\\} as const`));
      return [...block[1].matchAll(/^\s{2}(\w+):/gm)].map((match) => match[1]);
    };
    expect([...ALL_PAGES].sort()).toEqual(
      [...keysOf("HARNESS_PAGES"), ...keysOf("ROUTE_PAGES")].sort(),
    );
    expect(ALL_PAGES).toHaveLength(23);
  });

  /**
   * Given the reviewer's worst case for #956 (German, extra large, 960×640),
   * Then it is measured on every page, and the matrix spans the three review sizes, both scales,
   * three languages and both themes.
   */
  it("measures every page in German at extra large in the minimum window, and across the matrix", () => {
    const worst = CASES.filter(
      (c) => c.lang === "de" && c.scale === "xlarge" && c.width === 960 && c.height === 640,
    );
    expect(
      worst
        .map((c) => c.page)
        .filter(Boolean)
        .sort(),
    ).toEqual(expect.arrayContaining([...ALL_PAGES].sort()));
    const has = (key) => new Set(WINDOWS.map((window) => window[key]));
    expect(has("scale")).toEqual(new Set(["normal", "xlarge"]));
    expect(has("lang")).toEqual(new Set(["en", "fr", "de"]));
    expect(has("theme")).toEqual(new Set(["light", "dark"]));
    expect([...has("width")].sort((a, b) => a - b)).toEqual([960, 1280, 1440]);
  });

  /** Given the Global Market, then the review windows and a narrow column are all measured. */
  it("measures the Global Market at the review widths", () => {
    const market = CASES.filter((c) => c.page === "globalMarket");
    expect(new Set(market.map((c) => c.width))).toEqual(new Set([640, 900, 960, 1024, 1280, 1440]));
  });
});

describe("the Chrome to launch", () => {
  /** Given CHROME_PATH, then that binary is used, whatever is installed. */
  it("honours CHROME_PATH", () => {
    expect(chromeCommand({ CHROME_PATH: "/opt/chrome" }, () => false)).toBe("/opt/chrome");
  });

  /** Given no override, then the first installed candidate is used, including on macOS. */
  it("finds an installed Chrome", () => {
    const mac = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
    expect(chromeCommand({}, (path) => path === mac)).toBe(mac);
  });
});
