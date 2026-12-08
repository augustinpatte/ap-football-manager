#!/usr/bin/env node
// FINAL15.1 C: the post-match report (PostMatchScreen), mounted by the real match screen on the
// answer the real M12 engine gave for the harness career's own next match, in headless Chrome.
// The page is reached the way a player reaches it: the match screen opens on the preparation
// stage, "Quick simulation" is pressed, the (mocked) command answers with the engine's result, and
// the post-match page replaces the preparation. Both themes, English and French, the supported
// minimum window and a desktop one. For each case it checks that the score on the page is the
// engine's, that the scorers are named (no ids), that every tab of the report opens and holds
// something, layout (sideways scroll, elements past the edge), accessible names, untranslated
// keys, a clean console, and that the harness had an answer for every command the page asked.
//
//   npm run dev                                                     # another terminal
//   APFM_POSTMATCH_OUT=<file> cargo test --manifest-path src-tauri/Cargo.toml --lib \
//       export_a_real_post_match_answer_of_the_harness_career -- --ignored      # once
//   node scripts/post-match-audits/post-match-audit.mjs --answer <file> [--shots DIR] [URL]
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
const answerFile = flag("--answer");
const shots = flag("--shots");
const base = args.find((a) => a.startsWith("http")) ?? "http://localhost:1420";
if (!answerFile) {
  console.error("--answer <real simulate_spatial_match answer json> is required");
  process.exit(2);
}

const answer = JSON.parse(readFileSync(answerFile, "utf-8"));
const goals = answer.events.filter((e) => e.event_type === "Goal");
// The names the career gives its players (the finalised game the engine's answer carries).
const SCORER_NAMES = Object.fromEntries(
  goals
    .map((g) => answer.game.players.find((p) => p.id === g.player_id))
    .filter(Boolean)
    .map((p) => [p.id, p.match_name || p.full_name]),
);
// A match whose possession rounds to the 50/50 placeholder cannot tell the engine's value from it.
if (Math.round(answer.home_possession) === 50)
  console.log(
    `NOTE: the engine's possession is ${answer.home_possession.toFixed(1)}%, which rounds to the pre-match 50/50 placeholder: the possession check cannot discriminate on this answer`,
  );
const server = createServer((_req, res) => {
  res.writeHead(200, {
    "content-type": "application/json",
    "content-length": statSync(answerFile).size,
    "access-control-allow-origin": "*",
  });
  createReadStream(answerFile).pipe(res);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

const SIZES = [
  { w: 960, h: 640 },
  { w: 1440, h: 900 },
];
const THEMES = ["light", "dark"];
const LANGS = ["en", "fr"];

const MEASURE = `(async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const text = () => document.getElementById("root")?.innerText ?? "";
  const press = async (pattern) => {
    for (let waited = 0; waited < 20000; waited += 250) {
      const b = [...document.querySelectorAll("button")].find((x) => pattern.test(x.textContent ?? "") && !x.disabled);
      if (b) { b.click(); return true; }
      await wait(250);
    }
    return false;
  };
  const pressed = await press(/quick simulation|simulation rapide/i);
  let reached = false;
  for (let waited = 0; waited < 40000 && pressed; waited += 250) {
    if (document.querySelector('[role="tab"]')) { reached = true; break; }
    await wait(250);
  }
  await wait(800);
  const names = ${JSON.stringify(SCORER_NAMES)};
  const visible = () => [...document.querySelectorAll("button, input, select, [role=tab]")].filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0; });
  const tabs = [...document.querySelectorAll('[role="tab"]')];
  const perTab = [];
  for (const tab of tabs) {
    tab.click();
    await wait(600);
    const shown = text();
    perTab.push({
      name: (tab.getAttribute("aria-label") || tab.textContent || "").trim(),
      length: shown.length,
      scrollWidth: document.documentElement.scrollWidth,
      pastEdge: window.__pageHarness ? window.__pageHarness.pastEdge() : [],
      leakedKeys: [...new Set((shown.match(/\\b(?:[a-z][A-Za-z0-9]*\\.)+[A-Za-z][A-Za-z0-9]*\\b/g) ?? []).filter((w) => /^(common|dashboard|be|errors|match|settings|home|postMatch)\\./.test(w)))].slice(0, 4),
      rawIds: [...new Set(shown.match(/\\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\\b/g) ?? [])].slice(0, 3),
      hasPossession: shown.includes(Math.round(${answer.home_possession}) + "%"),
    });
  }
  const full = text();
  const controls = visible();
  return JSON.stringify({
    pressed, reached,
    innerWidth: window.innerWidth,
    tabs: perTab,
    headerText: full.slice(0, 1200),
    firstTabText: full.slice(0, 600),
    buttonsWithoutName: controls.filter((b) => b.tagName === "BUTTON" && !(b.getAttribute("aria-label") || b.textContent.trim() || b.getAttribute("title"))).length,
    alerts: [...document.querySelectorAll('[role="alert"]')].map((e) => e.textContent.trim().slice(0, 140)),
    unanswered: window.__pageHarness ? window.__pageHarness.unanswered : [],
    scorersNamed: ${JSON.stringify(goals.map((g) => g.player_id))}.filter((id) => names[id] && full.includes(names[id].split(" ").pop())).length,
  });
})()`;

const profile = mkdtempSync(join(tmpdir(), "post-match-audit-"));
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
          page: "matchPrep",
          state: "populated",
          postMatchSrc: `${origin}/answer.json`,
        });
        await call("Page.navigate", { url: `${base}/style-guide.html?${q}` });
        await new Promise((r) => setTimeout(r, 2500));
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
        const label = `post-match ${size.w}x${size.h} ${theme} ${lang}`;
        const problems = [];
        if (!m.pressed) problems.push("the Quick simulation button was never offered");
        else if (!m.reached) problems.push("the post-match page was not reached");
        // The header shows the score as "<home> - <away>" (possibly with spaces or an en dash).
        const scoreLine = new RegExp(
          `\\b${answer.home_goals}\\b[\\s\\S]{0,60}\\b${answer.away_goals}\\b`,
        );
        if (m.reached && !scoreLine.test(m.headerText))
          problems.push(
            `the engine's score ${answer.home_goals}-${answer.away_goals} is not on the page`,
          );
        if (m.reached && !m.tabs.some((t) => t.hasPossession))
          problems.push(
            `the engine's possession ${Math.round(answer.home_possession)}% is on no tab (the pre-match 50/50 placeholder?)`,
          );
        if (m.tabs.length < 3) problems.push(`only ${m.tabs.length} tab(s) in the report`);
        for (const t of m.tabs) {
          if (t.length < 80) problems.push(`tab "${t.name}" is empty`);
          if (t.scrollWidth > m.innerWidth)
            problems.push(`tab "${t.name}" scrolls sideways ${t.scrollWidth}>${m.innerWidth}`);
          if (t.pastEdge.length)
            problems.push(`tab "${t.name}" past edge: ${t.pastEdge.slice(0, 2).join(", ")}`);
          if (t.leakedKeys.length)
            problems.push(`tab "${t.name}" untranslated: ${t.leakedKeys.join(", ")}`);
          if (t.rawIds.length) problems.push(`tab "${t.name}" shows ids: ${t.rawIds.join(", ")}`);
        }
        if (m.buttonsWithoutName)
          problems.push(`${m.buttonsWithoutName} button(s) without an accessible name`);
        if (m.alerts.length) problems.push(`alert: ${m.alerts.join(" | ")}`);
        if (m.unanswered.length)
          problems.push(`commands the harness could not answer: ${m.unanswered.join(", ")}`);
        if (goals.length && m.scorersNamed < goals.length)
          problems.push(`only ${m.scorersNamed} of ${goals.length} scorers are named on the page`);
        if (consoleErrors.length)
          problems.push(`console: ${[...new Set(consoleErrors)].slice(0, 2).join(" | ")}`);
        if (shots) {
          for (let tab = 0; tab < m.tabs.length; tab += 1) {
            await call("Runtime.evaluate", {
              expression: `(async () => { document.querySelectorAll('[role="tab"]')[${tab}].click(); await new Promise((r) => setTimeout(r, 2200)); })()`,
              awaitPromise: true,
            });
            const img = await call("Page.captureScreenshot", { format: "png" });
            writeFileSync(
              join(shots, `${label.replace(/[^A-Za-z0-9]+/g, "_")}_tab${tab + 1}.png`),
              Buffer.from(img.result.data, "base64"),
            );
          }
        }
        if (problems.length) failures += 1;
        console.log(
          `${problems.length ? "ISSUE" : "ok   "} ${label}${problems.length ? `: ${problems.join("; ")}` : ` [score ${answer.home_goals}-${answer.away_goals}; tabs: ${m.tabs.map((t) => t.name).join(", ")}; scorers named ${m.scorersNamed}/${goals.length}]`}`,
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
