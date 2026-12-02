#!/usr/bin/env node
// BALANCE11 B3/B8: loads every dashboard tab the page harness can mount in headless Chrome, at the
// MacBook-sized and desktop windows, in both themes and two languages, and for each case reports the
// commands the mocked backend could not answer, sideways scroll, elements past the edge, the console's
// errors, the time to first content, and (with --shots DIR) writes a screenshot.
//
//   npm run dev                                              # another terminal
//   node scripts/balance11/tab-audit.mjs [--shots DIR] [--pages a,b] [--quick] [URL]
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
const base = args.find((a) => a.startsWith("http")) ?? "http://localhost:1420";

const PAGES = [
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
].filter((p) => !only || only.includes(p));
const SIZES = quick
  ? [{ w: 1280, h: 800 }]
  : [
      { w: 1440, h: 900 },
      { w: 1280, h: 800 },
      { w: 1024, h: 700 },
    ];
const THEMES = quick ? ["light"] : ["light", "dark"];
const LANGS = quick ? ["en"] : ["en", "fr"];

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
          const q = new URLSearchParams({ theme, scale: "normal", lang, page });
          await call("Page.navigate", { url: `${base}/style-guide.html?${q}` });
          await new Promise((r) => setTimeout(r, 1500));
          const reply = await call("Runtime.evaluate", {
            expression: MEASURE,
            awaitPromise: true,
            returnByValue: true,
          });
          const m = JSON.parse(reply.result.result.value);
          const label = `${page} ${size.w}x${size.h} ${theme} ${lang}`;
          if (shots) {
            const img = await call("Page.captureScreenshot", { format: "png" });
            writeFileSync(
              join(shots, `${page}_${size.w}x${size.h}_${theme}_${lang}.png`),
              Buffer.from(img.result.data, "base64"),
            );
          }
          const problems = [];
          if (m.scrollWidth > m.innerWidth)
            problems.push(`sideways scroll ${m.scrollWidth}>${m.innerWidth}`);
          if (m.pastEdge.length) problems.push(`past edge: ${m.pastEdge.slice(0, 3).join(", ")}`);
          if (m.unanswered.length)
            problems.push(`unanswered: ${[...new Set(m.unanswered)].join(", ")}`);
          if (m.leftDashboard) problems.push("left the dashboard");
          if (m.textLength < 40) problems.push("nothing rendered");
          if (m.alerts.length) problems.push(`alerts: ${m.alerts.join(" | ")}`);
          if (m.buttonsWithoutName)
            problems.push(`${m.buttonsWithoutName} button(s) without an accessible name`);
          if (m.imagesWithoutAlt) problems.push(`${m.imagesWithoutAlt} image(s) without alt`);
          if (consoleErrors.length)
            problems.push(`console: ${[...new Set(consoleErrors)].slice(0, 2).join(" | ")}`);
          rows.push({ label, contentMs: m.contentMs, problems });
          console.log(
            `${problems.length ? "ISSUE" : "ok   "} ${label} (${m.contentMs} ms)${problems.length ? ": " + problems.join("; ") : ""}`,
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
