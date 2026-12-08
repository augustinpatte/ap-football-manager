#!/usr/bin/env node
// FINAL15 C2: the live 2D match screen (M12ReplayViewer, the component the match flow mounts) on a REAL
// M12 replay of the harness career's own match, in headless Chrome: both themes, English and French,
// the supported minimum window and a desktop one. For each case it checks layout (sideways scroll,
// elements past the edge, overlapping controls), that the pitch canvas is drawn, that player names
// are the career's names and not ids, that every control has a name, that pause really stops the
// clock and play restarts it, that no key leaks and that the console is clean. It also checks the
// failure states (no source, an unreadable document) show an alert instead of a blank page.
//
//   npm run dev                                                     # another terminal
//   APFM_REPLAY_OUT=<file> cargo test --manifest-path src-tauri/Cargo.toml --lib \
//       export_a_real_match_of_the_harness_career -- --ignored      # once
//   node scripts/post-match-audits/live-match-audit.mjs --replay <file> [--shots DIR] [URL]
//
// A real browser on a mocked IPC: NOT the native window.
import {
  createReadStream,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, devtools, launchChrome, stopChrome } from "../lib/chrome-cdp.mjs";

const args = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};
const replayFile = flag("--replay");
const shots = flag("--shots");
// A replay from the synthetic fixture world (`home-p6`, ...) names no career player: the check that
// the line-ups show the career's names does not apply to it; every other check still does.
const syntheticRoster = args.includes("--synthetic-roster");
const base = args.find((a) => a.startsWith("http")) ?? "http://localhost:1420";
if (!replayFile) {
  console.error("--replay <real replay json> is required");
  process.exit(2);
}

// The replay is large and lives outside the repository: serve it from here, with CORS.
const bad = join(mkdtempSync(join(tmpdir(), "live-audit-files-")), "unreadable.json");
writeFileSync(bad, "{ this is not a replay");
const server = createServer((req, res) => {
  const file = req.url?.startsWith("/unreadable") ? bad : replayFile;
  res.writeHead(200, {
    "content-type": "application/json",
    "content-length": statSync(file).size,
    "access-control-allow-origin": "*",
  });
  createReadStream(file).pipe(res);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

const SIZES = [
  { w: 960, h: 640 },
  { w: 1440, h: 900 },
];
const THEMES = ["light", "dark"];
const LANGS = ["en", "fr"];

const ROSTER = JSON.parse(readFileSync(replayFile, "utf-8")).roster;
const MEASURE = `(async () => {
  const ROSTER = ${JSON.stringify(ROSTER)};
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  let waited = 0;
  while (waited < 30000 && !document.querySelector("canvas") && !document.querySelector('[role="alert"]')) { await wait(250); waited += 250; }
  await wait(800);
  const text = document.getElementById("root")?.innerText ?? "";
  const harness = window.__pageHarness;
  const visibleButtons = [...document.querySelectorAll("button, input, select")].filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; });
  const rects = visibleButtons.map((e) => { const r = e.getBoundingClientRect(); return { n: (e.getAttribute("aria-label") || e.textContent || e.tagName).trim().slice(0, 24), l: r.left, t: r.top, r: r.right, b: r.bottom }; });
  const overlaps = [];
  for (let i = 0; i < rects.length; i += 1) for (let j = i + 1; j < rects.length; j += 1) {
    const a = rects[i], b = rects[j];
    const w = Math.min(a.r, b.r) - Math.max(a.l, b.l), h = Math.min(a.b, b.b) - Math.max(a.t, b.t);
    if (w > 2 && h > 2) overlaps.push(a.n + " x " + b.n);
  }
  // Player identities: the line-ups tab must name the career's own players, not ids.
  let namedPlayers = -1;
  const lineupsTab = [...document.querySelectorAll('[role="tab"], button')].find((b) => /line-?ups|compositions|alineaciones|formazioni/i.test(b.textContent ?? ""));
  if (lineupsTab) {
    lineupsTab.click();
    await wait(800);
    const known = window.__harnessPlayerNames ?? {};
    const shown = document.body.innerText;
    namedPlayers = ROSTER.filter((id) => known[id] && shown.includes(known[id])).length;
    const pitchTab = [...document.querySelectorAll('[role="tab"], button')].find((b) => /2d pitch|terrain 2d/i.test(b.textContent ?? ""));
    pitchTab?.click();
    await wait(600);
  }
  const canvas = document.querySelector("canvas");
  let drawn = false;
  if (canvas) {
    const ctx = canvas.getContext("2d");
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    const seen = new Set();
    for (let i = 0; i < data.length; i += 4 * 97) seen.add((data[i] << 16) | (data[i + 1] << 8) | data[i + 2]);
    drawn = seen.size > 4;
  }
  const clock = () => (document.querySelector('[role="timer"], [data-testid="replay-clock"]')?.textContent ?? (document.body.innerText.match(/\\b\\d{1,2}:\\d{2}\\b/) ?? [""])[0]);
  const range = document.querySelector('input[type="range"]');
  const pauseButton = [...document.querySelectorAll("button")].find((b) => /pause|mettre en pause|pausa/i.test(b.textContent ?? ""));
  let paused = null;
  if (pauseButton) {
    const before = range?.value;
    pauseButton.click();
    await wait(1500);
    const mid = range?.value;
    await wait(1500);
    const after = range?.value;
    paused = { stopped: mid === after, before, mid, after };
    const play = [...document.querySelectorAll("button")].find((b) => /play|lecture|reprendre|resume/i.test(b.textContent ?? ""));
    play?.click();
    await wait(2500);
    paused.resumed = range?.value !== after;
    paused.resumedAt = range?.value;
  }
  return JSON.stringify({
    scrollWidth: document.documentElement.scrollWidth, innerWidth: window.innerWidth,
    pastEdge: harness ? harness.pastEdge() : [],
    drawn, hasCanvas: !!canvas, namedPlayers,
    alerts: [...document.querySelectorAll('[role="alert"]')].map((e) => e.textContent.trim().slice(0, 120)),
    buttonsWithoutName: visibleButtons.filter((b) => b.tagName === "BUTTON" && !(b.getAttribute("aria-label") || b.textContent.trim() || b.getAttribute("title"))).length,
    controlsWithoutName: visibleButtons.filter((b) => b.tagName !== "BUTTON" && !(b.getAttribute("aria-label") || b.labels?.length)).length,
    overlaps: overlaps.slice(0, 4),
    leakedKeys: [...new Set((text.match(/\\b(?:[a-z][A-Za-z0-9]*\\.)+[A-Za-z][A-Za-z0-9]*\\b/g) ?? []).filter((w) => /^(common|dashboard|be|errors|match|settings|home)\\./.test(w)))].slice(0, 4),
    rawIds: [...new Set(text.match(/\\b(?:home|away)-p\\d+\\b/g) ?? [])].slice(0, 4),
    text: text.slice(0, 1500),
    paused,
  });
})()`;

const profile = mkdtempSync(join(tmpdir(), "live-audit-"));
const chrome = launchChrome(profile);
const exited = new Promise((resolve) => chrome.once("exit", resolve));
let failures = 0;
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
  if (shots) mkdirSync(shots, { recursive: true });

  const cases = [];
  for (const size of SIZES)
    for (const theme of THEMES)
      for (const lang of LANGS) cases.push({ size, theme, lang, source: "replay.json" });
  cases.push({
    size: SIZES[0],
    theme: "light",
    lang: "en",
    source: "unreadable.json",
    failure: true,
  });
  cases.push({
    size: SIZES[0],
    theme: "dark",
    lang: "fr",
    source: "unreadable.json",
    failure: true,
  });
  cases.push({ size: SIZES[0], theme: "light", lang: "en", source: null, failure: true });

  for (const c of cases) {
    consoleErrors.length = 0;
    await call("Emulation.setDeviceMetricsOverride", {
      width: c.size.w,
      height: c.size.h,
      deviceScaleFactor: 1,
      mobile: false,
    });
    const q = new URLSearchParams({
      theme: c.theme,
      scale: "normal",
      lang: c.lang,
      page: "liveMatch",
      state: "populated",
    });
    if (c.source) q.set("replaySrc", `${origin}/${c.source}`);
    await call("Page.navigate", { url: `${base}/style-guide.html?${q}` });
    await new Promise((r) => setTimeout(r, 2000));
    let reply;
    for (let attempt = 0; attempt < 3 && !reply?.result?.result; attempt += 1) {
      reply = await call("Runtime.evaluate", {
        expression: MEASURE,
        awaitPromise: true,
        returnByValue: true,
      });
      if (!reply?.result?.result) await new Promise((r) => setTimeout(r, 2000));
    }
    const m = JSON.parse(reply.result.result.value);
    const label = `${c.failure ? "failure(" + (c.source ?? "no source") + ")" : "live match"} ${c.size.w}x${c.size.h} ${c.theme} ${c.lang}`;
    const problems = [];
    if (m.scrollWidth > m.innerWidth)
      problems.push(`sideways scroll ${m.scrollWidth}>${m.innerWidth}`);
    if (m.pastEdge.length) problems.push(`past edge: ${m.pastEdge.slice(0, 3).join(", ")}`);
    if (m.leakedKeys.length) problems.push(`untranslated text: ${m.leakedKeys.join(", ")}`);
    if (c.failure) {
      if (!m.alerts.length) problems.push("a failed replay shows no alert");
      if (m.hasCanvas) problems.push("a pitch was drawn for a replay that could not be read");
    } else {
      if (!m.hasCanvas || !m.drawn) problems.push("the pitch canvas is blank");
      if (m.alerts.length) problems.push(`alert on a healthy match: ${m.alerts.join(" | ")}`);
      if (!syntheticRoster && m.namedPlayers < ROSTER.length - 8)
        problems.push(`the line-ups name only ${m.namedPlayers} of the replay's roster`);
      if (!syntheticRoster && m.rawIds.length)
        problems.push(`player ids shown instead of names: ${m.rawIds.join(", ")}`);
      if (m.buttonsWithoutName || m.controlsWithoutName)
        problems.push(
          `${m.buttonsWithoutName + m.controlsWithoutName} control(s) without an accessible name`,
        );
      if (m.overlaps.length) problems.push(`overlapping controls: ${m.overlaps.join("; ")}`);
      if (!m.paused) problems.push("no pause control found");
      else {
        if (!m.paused.stopped) problems.push("pause did not stop the clock");
        if (!m.paused.resumed) problems.push("play did not restart the clock");
      }
      if (consoleErrors.length)
        problems.push(`console: ${[...new Set(consoleErrors)].slice(0, 2).join(" | ")}`);
    }
    if (shots) {
      const img = await call("Page.captureScreenshot", { format: "png" });
      writeFileSync(
        join(shots, `${label.replace(/[^A-Za-z0-9]+/g, "_")}.png`),
        Buffer.from(img.result.data, "base64"),
      );
    }
    if (problems.length) failures += 1;
    const trace = m.paused
      ? ` [players named: ${m.namedPlayers}; replay clock: running ${m.paused.before} -> paused ${m.paused.mid}/${m.paused.after} -> resumed ${m.paused.resumedAt}]`
      : "";
    console.log(
      `${problems.length ? "ISSUE" : "ok   "} ${label}${problems.length ? `: ${problems.join("; ")}` : trace}`,
    );
  }
  socket.close();
} finally {
  stopChrome(chrome);
  await exited;
  server.close();
}
console.log(`${failures === 0 ? "all" : "NOT all"} cases clean (${failures} with findings)`);
process.exit(failures === 0 ? 0 : 1);
