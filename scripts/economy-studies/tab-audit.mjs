#!/usr/bin/env node
// BALANCE11 B3/B8: loads every dashboard tab the page harness can mount in headless Chrome, at the
// MacBook-sized and desktop windows, in both themes and two languages, and (BETA13, `--states`) in each
// backend state the harness can imitate (populated, empty, loading, failed, actionFailed), and for each case reports the
// commands the mocked backend could not answer, sideways scroll, elements past the edge, the console's
// errors, the time to first content, and (with --shots DIR) writes a screenshot.
//
//   npm run dev                                              # another terminal
//   node scripts/economy-studies/tab-audit.mjs [--shots DIR] [--pages a,b] [--states populated,empty,loading,failed]
//                                          [--sizes 960x640,1440x900] [--quick] [URL]
//
// This is a real browser rendering the real components against a mocked IPC: it is NOT the native
// Tauri window, and it says nothing about the backend's answers beyond what the fixture holds.
import { mkdtempSync, rmSync, mkdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, devtools, launchChrome, stopChrome } from "../lib/chrome-cdp.mjs";

const args = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};
const shots = flag("--shots");
const only = flag("--pages")?.split(",");
const quick = args.includes("--quick");
const STATES = flag("--states")?.split(",") ?? ["populated"];
const sizeFlag = flag("--sizes")
  ?.split(",")
  .map((s) => {
    const [w, h] = s.split("x").map(Number);
    return { w, h };
  });
const base = args.find((a) => a.startsWith("http")) ?? "http://localhost:1420";

const PAGES = [
  "home",
  "inbox",
  "squad",
  "tactics",
  "training",
  "staff",
  "staffAvailable",
  "staffManagement",
  "scouting",
  "youth",
  "finances",
  "transfers",
  "globalMarket",
  "schedule",
  "tournaments",
  "news",
  "manager",
  "playerProfile",
  "matchPrep",
  "teamSelection",
  "settings",
  "mainMenu",
].filter((p) => !only || only.includes(p));
const SIZES =
  sizeFlag ??
  (quick
    ? [{ w: 1280, h: 800 }]
    : [
        { w: 1440, h: 900 },
        { w: 1280, h: 800 },
        { w: 1024, h: 700 },
      ]);
const THEMES = flag("--themes")?.split(",") ?? (quick ? ["light"] : ["light", "dark"]);
const LANGS = flag("--langs")?.split(",") ?? (quick ? ["en"] : ["en", "fr"]);
// Screens built from the game snapshot, whose secondary reads degrade silently by design (their
// warnings and verdicts are simply absent): a failed read is not asked to show an error there.
// A screen reached from another one: the harness mounts `base`, the audit then clicks `click`.
const REACHED_BY_CLICK = {
  // The staff screen's two other views (its view buttons are the first three aria-pressed buttons).
  staffAvailable: {
    base: "staff",
    click: `(() => { const b = document.querySelectorAll("button[aria-pressed]")[1]; b?.click(); return !!b; })()`,
  },
  staffManagement: {
    base: "staff",
    click: `(() => { const b = document.querySelectorAll("button[aria-pressed]")[2]; b?.click(); return !!b; })()`,
  },
  playerProfile: {
    base: "squad",
    click: `(() => { const row = document.querySelector("tbody tr"); const opener = row?.querySelector("button, a") ?? row; opener?.click(); return !!row; })()`,
  },
};
// Commands the mocked backend could not answer and that are known not to matter: none (the staff overview and
// the player's advanced statistics are answered from fixture.commands.generated.ts, FINAL15 C2).
const KNOWN_GAPS = {};
// Match preparation is opened with the engine's snapshot of the fixture in its route state; when that cannot be
// read or restored the app returns to the dashboard with an error dialog (MatchSimulation, covered by its own
// tests), so only the populated state is a screen to look at.
const POPULATED_ONLY = new Set(["matchPrep"]);
// `teamSelection` is drawn from the world in memory; its only backend call is the select_team write on confirm
// (useTeamSelection.ts), so it has no read to fail.
const FAILED_READ_IS_SILENT = new Set([
  "teamSelection",
  "inbox",
  "playerProfile",
  "settings",
  "mainMenu",
  "manager",
]);

const MEASURE = `(async () => {
  const t0 = performance.now();
  const harness = window.__pageHarness;
  let waited = 0;
  while (waited < 6000 && (document.getElementById("root")?.innerText ?? "").length < 40) {
    await new Promise((r) => setTimeout(r, 100)); waited += 100;
  }
  await new Promise((r) => setTimeout(r, 1200));
  const root = document.getElementById("root");
  const text = root?.innerText ?? "";
  return JSON.stringify({
    contentMs: window.__firstContentMs ?? -1,
    scrollWidth: document.documentElement.scrollWidth,
    innerWidth: window.innerWidth,
    unanswered: harness ? harness.unanswered : ["<no harness>"],
    pastEdge: harness ? harness.pastEdge() : [],
    textLength: text.length,
    mainText: ((document.querySelector("main") ?? document.getElementById("root"))?.innerText ?? "").length,
    mainSample: ((document.querySelector("main") ?? document.getElementById("root"))?.innerText ?? "").slice(0, 3000),
    leakedKeys: [...new Set((text.match(/\\b(?:[a-z][A-Za-z0-9]*\\.)+[A-Za-z][A-Za-z0-9]*\\b/g) ?? []).filter((w) => /^(common|dashboard|be|errors|squad|finances|scouting|transfers|tactics|training|staff|schedule|news|inbox|globalMarket|youth|match|settings|tournaments|home|manager|fastForward)\\./.test(w)))].slice(0, 4),
    hasBusy: !!document.querySelector('[aria-busy="true"], [role="progressbar"], [role="status"], .animate-spin, .animate-pulse'),
    leftDashboard: /left the dashboard/.test(text),
    alerts: [...document.querySelectorAll('[role="alert"]')].map((e) => e.textContent.trim().slice(0, 120)),
    buttonsWithoutName: [...document.querySelectorAll("button")].filter((b) => !(b.getAttribute("aria-label") || b.textContent.trim() || b.getAttribute("title"))).length,
    imagesWithoutAlt: [...document.querySelectorAll("img")].filter((i) => !i.hasAttribute("alt")).length,
  });
})()`;

const profile = mkdtempSync(join(tmpdir(), "tab-audit-"));
const chrome = launchChrome(profile);
const exited = new Promise((resolve) => chrome.once("exit", resolve));
const rows = [];
try {
  const { socket, call } = await connect(await devtools(profile, chrome));
  const consoleErrors = [];
  socket.addEventListener("message", (e) => {
    const m = JSON.parse(e.data);
    if (m.method === "Runtime.exceptionThrown")
      consoleErrors.push(
        m.params.exceptionDetails.text +
          " " +
          (m.params.exceptionDetails.exception?.description ?? "").slice(0, 160),
      );
    if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error")
      consoleErrors.push(
        m.params.args
          .map((a) => a.value ?? a.description ?? "")
          .join(" ")
          .slice(0, 200),
      );
  });
  await call("Runtime.enable");
  await call("Page.enable");
  // First paint of real content: when #root first holds text, in ms from the navigation start. The
  // IPC is mocked and the dev server unminified, so this bounds what the components cost to render
  // the fixture career; it is not the native window's latency.
  await call("Page.addScriptToEvaluateOnNewDocument", {
    source: `new MutationObserver((_, obs) => { const r = document.getElementById("root"); if (r && (r.innerText ?? "").length >= 40) { window.__firstContentMs = Math.round(performance.now()); obs.disconnect(); } }).observe(document, { childList: true, subtree: true, characterData: true });`,
  });
  if (shots) mkdirSync(shots, { recursive: true });
  for (const page of PAGES)
    for (const state of STATES.filter((s) => s === "populated" || !POPULATED_ONLY.has(page)))
      for (const size of SIZES)
        for (const theme of THEMES)
          for (const lang of LANGS) {
            consoleErrors.length = 0;
            await call("Emulation.setDeviceMetricsOverride", {
              width: size.w,
              height: size.h,
              deviceScaleFactor: 1,
              mobile: false,
            });
            const q = new URLSearchParams({
              theme,
              scale: "normal",
              lang,
              page: REACHED_BY_CLICK[page]?.base ?? page,
              state,
            });
            await call("Page.navigate", { url: `${base}/style-guide.html?${q}` });
            await new Promise((r) => setTimeout(r, 1500));
            if (REACHED_BY_CLICK[page]) {
              await call("Runtime.evaluate", {
                expression: REACHED_BY_CLICK[page].click,
                returnByValue: true,
              });
              await new Promise((r) => setTimeout(r, 1200));
            }
            // A navigation can swallow the first evaluation (the page is replaced under it): ask again.
            let reply;
            for (let attempt = 0; attempt < 3 && !reply?.result?.result; attempt += 1) {
              reply = await call("Runtime.evaluate", {
                expression: MEASURE,
                awaitPromise: true,
                returnByValue: true,
              });
              if (!reply?.result?.result) await new Promise((r) => setTimeout(r, 1500));
            }
            const m = JSON.parse(reply.result.result.value);
            const label = `${page}${STATES.length > 1 ? ` [${state}]` : ""} ${size.w}x${size.h} ${theme} ${lang}`;
            if (shots) {
              const img = await call("Page.captureScreenshot", { format: "png" });
              writeFileSync(
                join(shots, `${page}_${state}_${size.w}x${size.h}_${theme}_${lang}.png`),
                Buffer.from(img.result.data, "base64"),
              );
            }
            const problems = [];
            if (m.scrollWidth > m.innerWidth)
              problems.push(`sideways scroll ${m.scrollWidth}>${m.innerWidth}`);
            if (m.pastEdge.length) problems.push(`past edge: ${m.pastEdge.slice(0, 3).join(", ")}`);
            // Only a populated screen is asked to be answered in full; the other states answer by design.
            const gaps = new Set(KNOWN_GAPS[page] ?? []);
            const unexpected = [...new Set(m.unanswered)].filter((c) => !gaps.has(c.split(" ")[0]));
            if (unexpected.length && state === "populated")
              problems.push(`unanswered: ${unexpected.join(", ")}`);
            if (m.mainText < 20) problems.push("blank content area");
            if (m.leakedKeys.length) problems.push(`untranslated text: ${m.leakedKeys.join(", ")}`);
            if (
              state === "failed" &&
              !FAILED_READ_IS_SILENT.has(page) &&
              !m.alerts.length &&
              !/could not be loaded|could not|n’a pas pu|pas pu être chargé|Reference|Référence/i.test(
                m.mainSample,
              )
            )
              problems.push("a failed read shows no error");
            if (m.leftDashboard) problems.push("left the dashboard");
            if (m.textLength < 40) problems.push("nothing rendered");
            if (m.alerts.length && state !== "failed" && state !== "actionFailed")
              problems.push(`alerts: ${m.alerts.join(" | ")}`);
            if (m.buttonsWithoutName)
              problems.push(`${m.buttonsWithoutName} button(s) without an accessible name`);
            if (m.imagesWithoutAlt) problems.push(`${m.imagesWithoutAlt} image(s) without alt`);
            // A known gap's own failure is already named as a gap; any other console error is a finding.
            const surprising = consoleErrors.filter(
              (line) => ![...gaps].some((gap) => line.includes(gap)),
            );
            if (surprising.length && state !== "failed" && state !== "actionFailed")
              problems.push(`console: ${[...new Set(surprising)].slice(0, 2).join(" | ")}`);
            rows.push({ label, contentMs: m.contentMs, problems });
            console.log(
              `${problems.length ? "ISSUE" : "ok   "} ${label} (${m.contentMs} ms)${problems.length ? `: ${problems.join("; ")}` : ""}`,
            );
          }
  socket.close();
} finally {
  if (chrome.pid !== undefined && chrome.exitCode === null) {
    stopChrome(chrome);
    await exited;
  }
  rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
console.log(`${rows.filter((r) => !r.problems.length).length} of ${rows.length} cases clean`);
