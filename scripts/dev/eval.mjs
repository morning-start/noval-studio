#!/usr/bin/env node
/** 在 WebView2 页面里执行一段 JS：node scripts/dev/eval.mjs <port> "<expr>" */
import CDP from "chrome-remote-interface";

const port = Number(process.argv[2] || 9222);
const actions = {
  minimize: 'document.querySelector(".win-controls button").click()',
  maximize: 'document.querySelectorAll(".win-controls button")[1].click()',
  close: 'document.querySelector(".win-controls .close").click()',
  "open-first": 'document.querySelectorAll(".sh-row")[0]?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))',
  "open-second": 'document.querySelectorAll(".sh-row")[1]?.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }))',
};
const raw = process.argv[3] || "";
const expression = actions[raw] || raw;
const targets = await CDP.List({ port });
const target =
  targets.find((t) => t.type === "page" && (t.url.includes("5173") || t.url.includes("1420"))) ||
  targets.find((t) => t.type === "page");
if (!target) {
  console.error("no page target");
  process.exit(1);
}
const client = await CDP({ port, target: target.id });
const { Runtime } = client;
const result = await Runtime.evaluate({ expression, awaitPromise: true, returnByValue: true });
console.log(JSON.stringify(result.result.value ?? result.result.description ?? null));
await client.close();
