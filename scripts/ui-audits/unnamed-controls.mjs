#!/usr/bin/env node
// BETA13: lists the buttons of one page-harness case that have no accessible name, with the markup
// that identifies them. Dev tool: needs a running dev server and Chrome.
//   node scripts/ui-audits/unnamed-controls.mjs <page> [lang] [theme]
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, devtools, launchChrome, stopChrome } from "../lib/chrome-cdp.mjs";

const [page, lang = "en", theme = "light"] = process.argv.slice(2);
const base = process.env.BASE ?? "http://localhost:1420";
const EXPR = `(async () => {
  await new Promise((r) => setTimeout(r, 2500));
  return JSON.stringify([...document.querySelectorAll("button")]
    .filter((b) => !(b.getAttribute("aria-label") || b.textContent.trim() || b.getAttribute("title")))
    .map((b) => b.outerHTML.slice(0, 220)));
})()`;
const profile = mkdtempSync(join(tmpdir(), "unnamed-controls-"));
const chrome = launchChrome(profile);
try {
  const { socket, call } = await connect(await devtools(profile, chrome));
  await call("Emulation.setDeviceMetricsOverride", {
    width: 1280,
    height: 800,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await call("Page.navigate", {
    url: `${base}/style-guide.html?${new URLSearchParams({ theme, scale: "normal", lang, page })}`,
  });
  await new Promise((r) => setTimeout(r, 3000));
  const reply = await call("Runtime.evaluate", {
    expression: EXPR,
    awaitPromise: true,
    returnByValue: true,
  });
  console.log(JSON.parse(reply.result.result.value).join("\n\n"));
  socket.close();
} finally {
  stopChrome(chrome);
  rmSync(profile, { recursive: true, force: true, maxRetries: 10, retryDelay: 200 });
}
