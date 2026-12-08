#!/usr/bin/env node
// BETA13: names the elements that reach past the right edge of a window, deepest first, for one
// page-harness case. Dev tool: needs a running dev server and Chrome (see page-layout-check.mjs).
//   node scripts/ui-audits/overflow-probe.mjs <page> <width> <height> <scale> <lang> [theme]
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, devtools, launchChrome, stopChrome } from "../lib/chrome-cdp.mjs";

const [page, width, height, scale = "normal", lang = "en", theme = "light"] = process.argv.slice(2);
const base = process.env.BASE ?? "http://localhost:1420";
const EXPR = `const process_env_all = ${process.env.ALL === "1"};
(async () => {
  await new Promise((r) => setTimeout(r, 2500));
  const w = window.innerWidth;
  const out = [];
  for (const el of document.querySelectorAll("#root *")) {
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) continue;
    const cs = getComputedStyle(el);
    if (cs.position === "fixed") continue;
    // Inside its own horizontal scroller (or clipped), an element is not what scrolls the page.
    let clipped = false;
    for (let n = el.parentElement; n && n !== document.body; n = n.parentElement) {
      const ox = getComputedStyle(n).overflowX;
      if (ox === "auto" || ox === "scroll" || ox === "hidden" || ox === "clip") { clipped = true; break; }
    }
    if (clipped && !process_env_all) continue;
    if (r.right > w + 1) {
      out.push({ tag: el.tagName, cls: String(el.className).slice(0, 90), right: Math.round(r.right), width: Math.round(r.width), text: (el.textContent ?? "").slice(0, 50), depth: (() => { let d = 0, n = el; while (n.parentElement) { d++; n = n.parentElement; } return d; })() });
    }
  }
  if (typeof window !== "undefined" && new URLSearchParams(location.search).has("buttons")) {}
  out.sort((a, b) => b.depth - a.depth);
  return JSON.stringify({ scrollWidth: document.documentElement.scrollWidth, innerWidth: w, culprits: [...new Map(out.map((o) => [o.tag + o.cls + o.right + o.text, o])).values()].slice(0, 12) });
})()`;
const profile = mkdtempSync(join(tmpdir(), "overflow-probe-"));
const chrome = launchChrome(profile);
try {
  const { socket, call } = await connect(await devtools(profile, chrome));
  await call("Emulation.setDeviceMetricsOverride", {
    width: +width,
    height: +height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  const q = new URLSearchParams({ theme, scale, lang });
  if (page && page !== "guide") q.set("page", page);
  await call("Page.navigate", { url: `${base}/style-guide.html?${q}` });
  await new Promise((r) => setTimeout(r, 3000));
  const reply = await call("Runtime.evaluate", {
    expression: EXPR,
    awaitPromise: true,
    returnByValue: true,
  });
  console.log(JSON.stringify(JSON.parse(reply.result.result.value), null, 1));
  socket.close();
} finally {
  stopChrome(chrome);
  rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
