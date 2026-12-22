#!/usr/bin/env node
// Loads the dev style guide and the page harness's pages in headless Chrome at the windows,
// scales and languages that have broken layouts before, and reports any page that scrolls
// sideways, reaches past the window's right edge, asks for a command the fixture can't answer,
// or renders nothing. Round 2's layout rule: no sideways scroll at 960×640, at any UI scale.
//
//   npm run dev                              # in another terminal
//   node scripts/page-layout-check.mjs [http://localhost:1420] [--only a,b] [--shots <dir>]
//                                      [--answers <file>] [--replay <file>] [--query "a=b&c=d"]
//
// `--only` limits the pages and `--shots` writes a screenshot per case. `--answers` and `--replay`
// name the files the analysis, dressing-room, club-choice and live-match pages need (what a real
// disposable career answered, and a real M12 replay of it; the ignored test
// `export_the_answers_of_a_disposable_played_career` writes both): they are served from a local
// port for the run and passed as `answersSrc` and `replaySrc`. Without them those pages fail the
// check by naming what they could not be given. `--query` is appended to every case URL.
//
// Exits 1 when a case fails. Not a CI gate yet: it needs Chrome and a running dev server. It also
// needs Node 22 or later, for the built-in WebSocket (the project otherwise runs on Node 18+); on an
// older Node it says so and exits rather than adding a dependency for a dev-only tool.

import { createServer } from "node:http";
import { createReadStream, mkdirSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import {
  chromeCommand,
  connect,
  devtools,
  launchChrome,
  nodeProblem,
  stopChrome,
} from "./lib/chrome-cdp.mjs";

export { chromeCommand, nodeProblem };

/**
 * Every page the harness can mount: the Dashboard tabs and the routes of their own. Kept in step
 * with `HARNESS_PAGES` and `ROUTE_PAGES` (src/dev/pageHarness/harnessPage.ts) by the test beside
 * this file, so a page added there cannot be left out of the gate.
 */
export const ALL_PAGES = [
  "home",
  "inbox",
  "squad",
  "tactics",
  "training",
  "staff",
  "scouting",
  "youth",
  "finances",
  "transfers",
  "globalMarket",
  "schedule",
  "tournaments",
  "news",
  "manager",
  "analysis",
  "dressingRoom",
  "settings",
  "mainMenu",
  "liveMatch",
  "matchPrep",
  "teamSelection",
  "interactions",
];

/**
 * The windows every page is measured in: the three review sizes, both UI scales that change
 * layout, the three languages with the longest labels, and both themes. The worst case is German
 * at extra-large in the 960×640 minimum (#956).
 */
export const WINDOWS = [
  { width: 960, height: 640, scale: "xlarge", lang: "de", theme: "dark" },
  { width: 960, height: 640, scale: "normal", lang: "en", theme: "light" },
  { width: 1280, height: 800, scale: "normal", lang: "fr", theme: "light" },
  { width: 1280, height: 800, scale: "xlarge", lang: "de", theme: "dark" },
  { width: 1440, height: 900, scale: "normal", lang: "en", theme: "dark" },
  { width: 1440, height: 900, scale: "xlarge", lang: "fr", theme: "light" },
];

/**
 * The Global Market's own review windows: the review sizes, a narrow column where the profile card
 * stacks under the table, and the longest labels (German) at the two narrowest widths.
 */
const GLOBAL_MARKET_WINDOWS = [
  { width: 1024, height: 768, scale: "normal", lang: "en", theme: "light" },
  { width: 900, height: 650, scale: "normal", lang: "en", theme: "light" },
  { width: 640, height: 800, scale: "normal", lang: "en", theme: "light" },
  { width: 1024, height: 768, scale: "normal", lang: "de", theme: "light" },
];

/** Every page at every window, the style guide itself at the old three, and the market's extras. */
export const CASES = [
  ...WINDOWS.slice(0, 2).map((window) => ({ page: undefined, ...window })),
  ...ALL_PAGES.flatMap((page) => WINDOWS.map((window) => ({ page, ...window }))),
  ...GLOBAL_MARKET_WINDOWS.map((window) => ({ page: "globalMarket", ...window })),
];

/** The pages with a frame of their own: only their panels scroll, never the window around them. */
const FRAMED_PAGES = ALL_PAGES.slice(0, ALL_PAGES.indexOf("settings"));

/** What is wrong with one measured case; empty when it passes. */
export function judge({
  scrollWidth,
  innerWidth,
  spillsBelow = 0,
  unanswered,
  pastEdge,
  rendered,
  alerts = [],
  pitchCounts = null,
  expectsPitch = false,
}) {
  const problems = [];
  if (scrollWidth > innerWidth) {
    problems.push(`the page scrolls sideways (${scrollWidth} > ${innerWidth})`);
  }
  if (spillsBelow > 0) problems.push(`the window scrolls behind the page (${spillsBelow} px)`);
  if (pastEdge.length > 0) problems.push(`past the right edge: ${pastEdge.join(", ")}`);
  if (unanswered.length > 0) problems.push(`unanswered commands: ${unanswered.join(", ")}`);
  if (!rendered) problems.push("nothing rendered");
  // A page that answers its load with an error alert is not a page that works, whatever its width.
  if (alerts.length > 0) problems.push(`visible alert: ${alerts.join(" | ")}`);
  // Kick-off has eleven a side. The viewer's line counts them (the digits are the same in every
  // language), so a replay whose sides are misread shows up here whatever the page looks like.
  if (expectsPitch && pitchCounts === null) problems.push("the live match shows no pitch line");
  if (pitchCounts !== null && !/\b11\b[^0-9]+\b11\b/.test(pitchCounts)) {
    problems.push(`the pitch does not show eleven a side at kick-off: "${pitchCounts}"`);
  }
  return problems;
}

const READY = `Boolean(window.__pageHarness) && document.readyState === "complete" &&
  (document.getElementById("root")?.childElementCount ?? 0) > 0`;

const MEASURE = `JSON.stringify({
  scrollWidth: document.documentElement.scrollWidth,
  innerWidth: window.innerWidth,
  spillsBelow: document.documentElement.scrollHeight - window.innerHeight,
  unanswered: window.__pageHarness ? window.__pageHarness.unanswered : [],
  pastEdge: window.__pageHarness ? window.__pageHarness.pastEdge() : [],
  rendered: (document.getElementById("root")?.childElementCount ?? 0) > 0,
  alerts: [...document.querySelectorAll('[role=alert]')].map((e) => e.innerText.slice(0, 120)),
  pitchCounts: document.querySelector('[data-testid="replay-players-on-pitch"]')?.textContent ?? null,
})`;

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Which pages are mounted on a disposable career's answers (`answersSrc`) and which on a real
 * replay (`replaySrc`). The other pages run on the committed fixture career, whose club-scoped
 * answers a different career would not match.
 */
export const NEEDS_CAREER_ANSWERS = ["analysis", "dressingRoom", "liveMatch"];
export const NEEDS_REPLAY = ["liveMatch"];

function caseUrl(base, { page, scale, lang, theme }, extraQuery) {
  const query = new URLSearchParams({ theme: theme ?? "light", scale, lang });
  if (page) query.set("page", page);
  const extra = new URLSearchParams(extraQuery ?? "");
  for (const [key, value] of extra) {
    if (key === "answersSrc" && !NEEDS_CAREER_ANSWERS.includes(page)) continue;
    if (key === "replaySrc" && !NEEDS_REPLAY.includes(page)) continue;
    query.set(key, value);
  }
  return `${base}/style-guide.html?${query}`;
}

async function evaluate(call, expression) {
  const reply = await call("Runtime.evaluate", { expression, returnByValue: true });
  return reply.result?.result?.value;
}

async function measure(call, base, testCase, options) {
  await call("Emulation.setDeviceMetricsOverride", {
    width: testCase.width,
    height: testCase.height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await call("Page.navigate", { url: caseUrl(base, testCase, options.query) });
  // Poll for the harness instead of sleeping a fixed time, then give the page's own loads a beat
  // to settle: a command answered late is still answered, one never answered stays listed.
  for (let attempt = 0; attempt < 50; attempt += 1) {
    await wait(200);
    if ((await evaluate(call, READY)) === true) break;
  }
  await wait(1200);
  const measured = JSON.parse(await evaluate(call, MEASURE));
  // The style guide itself is a design reference whose demos show error states on purpose.
  if (!testCase.page) measured.alerts = [];
  if (!FRAMED_PAGES.includes(testCase.page)) measured.spillsBelow = 0;
  if (options.shots) {
    const picture = await call("Page.captureScreenshot", { format: "png" });
    if (picture.result?.data) {
      const name = `${testCase.page ?? "styleguide"}-${testCase.width}x${testCase.height}-${testCase.scale}-${testCase.lang}-${testCase.theme ?? "light"}.png`;
      writeFileSync(join(options.shots, name), Buffer.from(picture.result.data, "base64"));
    }
  }
  return measured;
}

/** Serves `files` ({ name: path }) on a free local port, readable from the page (CORS), until closed. */
export async function serveFiles(files) {
  const server = createServer((request, response) => {
    const name = decodeURIComponent((request.url ?? "/").slice(1));
    const path = files[name];
    if (!path) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, {
      "content-type": "application/json",
      "content-length": statSync(path).size,
      "access-control-allow-origin": "*",
    });
    createReadStream(path).pipe(response);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return { origin: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

async function main(base, options) {
  const served = {};
  if (options.answers) served["answers.json"] = options.answers;
  if (options.replay) served["replay.json"] = options.replay;
  const files = Object.keys(served).length > 0 ? await serveFiles(served) : null;
  const sources = new URLSearchParams(options.query ?? "");
  if (files && options.answers) sources.set("answersSrc", `${files.origin}/answers.json`);
  if (files && options.replay) sources.set("replaySrc", `${files.origin}/replay.json`);
  options = { ...options, query: sources.toString() };
  try {
    await runCases(base, options);
  } finally {
    files?.close();
  }
}

async function runCases(base, options) {
  const profile = mkdtempSync(join(tmpdir(), "page-layout-check-"));
  const chrome = launchChrome(profile);
  // Listen at once: a failed start (no Chrome on PATH) is reported, not thrown unhandled.
  const exited = new Promise((resolve) => chrome.once("exit", resolve));
  let failed = 0;
  let cases = CASES;
  if (options.shots) mkdirSync(options.shots, { recursive: true });
  try {
    const { socket, call } = await connect(await devtools(profile, chrome));
    cases = options.only
      ? CASES.filter((testCase) => options.only.includes(testCase.page ?? "styleguide"))
      : CASES;
    for (const testCase of cases) {
      const problems = judge({
        ...(await measure(call, base, testCase, options)),
        expectsPitch: testCase.page === "liveMatch",
      });
      const label = `${testCase.page ?? "style guide"} ${testCase.width}×${testCase.height} ${testCase.scale} ${testCase.lang} ${testCase.theme ?? "light"}`;
      console.log(
        `${problems.length === 0 ? "ok  " : "FAIL"} ${label}${problems.length ? `: ${problems.join("; ")}` : ""}`,
      );
      if (problems.length > 0) failed += 1;
    }
    socket.close();
  } finally {
    if (chrome.pid !== undefined && chrome.exitCode === null) {
      stopChrome(chrome);
      await exited;
    }
    rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
  }
  console.log(`${cases.length - failed} of ${cases.length} cases pass`);
  process.exitCode = failed > 0 ? 1 : 0;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const problem = nodeProblem(globalThis.WebSocket, process.version);
  if (problem) {
    console.error(problem);
    process.exit(1);
  }
  const args = process.argv.slice(2);
  const flag = (name) => {
    const at = args.indexOf(name);
    return at >= 0 ? args[at + 1] : undefined;
  };
  const base = args.find((arg) => arg.startsWith("http")) ?? "http://localhost:1420";
  await main(base, {
    only: flag("--only")?.split(","),
    shots: flag("--shots"),
    query: flag("--query"),
    answers: flag("--answers"),
    replay: flag("--replay"),
  });
}
