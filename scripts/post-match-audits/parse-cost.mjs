#!/usr/bin/env node
// FINAL15 D2: what the webview pays to receive the per-day payload. Serves `payload.json` (written by
// `ui_payload`, the real `Game::ui_clone()` of an FM24 career after some days) to headless Chrome and times, in the
// page, reading it as text, `JSON.parse`, and one structured clone (what a store copy or a worker hand-off
// costs). Run each a few times: the first parse is the cold one. This is Chrome's V8, the engine of the webview's
// kind, not the native WKWebView, and it says nothing of the React render of the result.
//
//   node scripts/post-match-audits/parse-cost.mjs <payload.json>
import { createReadStream, mkdtempSync, statSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, devtools, launchChrome, stopChrome } from "../lib/chrome-cdp.mjs";

const file = process.argv[2];
if (!file) {
  console.error("usage: parse-cost.mjs <payload.json>");
  process.exit(2);
}
const server = createServer((_req, res) => {
  res.writeHead(200, {
    "content-type": "application/json",
    "content-length": statSync(file).size,
    "access-control-allow-origin": "*",
  });
  createReadStream(file).pipe(res);
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const url = `http://127.0.0.1:${server.address().port}/payload.json`;

const profile = mkdtempSync(join(tmpdir(), "parse-cost-"));
const chrome = launchChrome(profile);
const exited = new Promise((resolve) => chrome.once("exit", resolve));
try {
  const { socket, call } = await connect(await devtools(profile, chrome));
  await call("Runtime.enable");
  const expression = `(async () => {
    const rows = [];
    for (let run = 0; run < 3; run += 1) {
      const t0 = performance.now();
      const text = await (await fetch(${JSON.stringify(url)})).text();
      const t1 = performance.now();
      const parsed = JSON.parse(text);
      const t2 = performance.now();
      const copy = structuredClone(parsed);
      const t3 = performance.now();
      rows.push({
        run: run + 1,
        megabytes: +(text.length / 1048576).toFixed(1),
        fetchAndReadMs: Math.round(t1 - t0),
        jsonParseMs: Math.round(t2 - t1),
        structuredCloneMs: Math.round(t3 - t2),
        players: parsed.players.length,
        heapMB: Math.round((performance.memory?.usedJSHeapSize ?? 0) / 1048576),
      });
      void copy;
    }
    return JSON.stringify(rows);
  })()`;
  const reply = await call("Runtime.evaluate", {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  for (const row of JSON.parse(reply.result.result.value)) console.log(JSON.stringify(row));
  socket.close();
} finally {
  stopChrome(chrome);
  await exited;
  server.close();
}
