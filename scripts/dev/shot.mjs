#!/usr/bin/env node
/**
 * 用 WebView2 的 CDP 截真窗口，并把视口临时改成设计尺寸。
 *
 * 前置：应用启动时带 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222
 * 用法：node scripts/dev/shot.mjs [--width 1280] [--height 800] [--out tmp-shot.png]
 */
import fs from "node:fs";
import CDP from "chrome-remote-interface";

const args = process.argv.slice(2);
function arg(name, fallback) {
  const i = args.indexOf("--" + name);
  return i >= 0 ? args[i + 1] : fallback;
}
const width = Number(arg("width", "1280"));
const height = Number(arg("height", "800"));
const out = arg("out", "tmp-shot.png");
const port = Number(arg("port", "9222"));
const reload = args.includes("--reload");
const js = arg("js", "");

const targets = await CDP.List({ port });
const target =
  targets.find((t) => t.type === "page" && (t.url.includes("5173") || t.url.includes("1420"))) ||
  targets.find((t) => t.type === "page");
if (!target) {
  console.error("没有找到页面 target；先启动应用并打开 remote-debugging-port");
  process.exit(1);
}

const client = await CDP({ port, target: target.id });
const { Page, Emulation, Runtime } = client;
await Page.enable();
if (reload) {
  await Page.reload({ ignoreCache: true });
  await new Promise((resolve) => setTimeout(resolve, 1200));
}
await Emulation.setDeviceMetricsOverride({
  width,
  height,
  deviceScaleFactor: 1,
  mobile: false,
});
await new Promise((resolve) => setTimeout(resolve, 400));
if (js) {
  await Runtime.evaluate({ expression: js, awaitPromise: true });
  await new Promise((resolve) => setTimeout(resolve, 1200));
}

const probe = await Runtime.evaluate({
  expression: `JSON.stringify((() => {
    const rect = (sel) => {
      const el = document.querySelector(sel);
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)];
    };
    return {
      vw: innerWidth,
      vh: innerHeight,
      state: document.documentElement.dataset.state || null,
      tools: rect(".title-tools"),
      win: rect(".win-controls"),
      rail: rect(".rail"),
      inspector: rect(".inspector"),
      main: rect(".main"),
      scrollWidth: document.documentElement.scrollWidth,
      titlebarScroll: (() => { const e = document.querySelector(".titlebar"); return e ? e.scrollWidth : null; })(),
    };
  })())`,
  returnByValue: true,
});
console.log(probe.result.value);

const shot = await Page.captureScreenshot({ format: "png", fromSurface: true });
fs.writeFileSync(out, Buffer.from(shot.data, "base64"));
console.log("saved " + out + " (" + width + "x" + height + ")");
await client.close();
