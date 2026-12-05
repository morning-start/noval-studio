#!/usr/bin/env node
/**
 * 封闭集交叉检查：
 *  - 代码里出现的 E_* 必须都在 src/kernel/closed-set.ts；
 *  - 设计文档里引用的 E_* 也必须都在目录里。
 */
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const read = (rel) => fs.readFileSync(path.join(root, rel), "utf8");

const mod = await import(pathToFileURL(path.join(root, "src/kernel/closed-set.ts")).href);
const codes = new Set(mod.ERROR_CODES);

const SKIP_DIRS = new Set(["node_modules", "dist", ".git", "target", "design", "docs"]);

function walk(relDir, exts, out = []) {
  const abs = path.join(root, relDir);
  if (!fs.existsSync(abs)) return out;
  for (const entry of fs.readdirSync(abs, { withFileTypes: true })) {
    const rel = path.posix.join(relDir, entry.name);
    if (entry.isDirectory()) {
      if (!SKIP_DIRS.has(entry.name)) walk(rel, exts, out);
    } else if (exts.some((ext) => entry.name.endsWith(ext))) {
      out.push(rel);
    }
  }
  return out;
}

const codeFiles = [
  ...walk("src", [".ts", ".vue", ".tsx"]),
  ...walk("src-tauri", [".rs"]),
  ...walk("scripts", [".mjs", ".js"]),
].filter((rel) => rel !== "src/kernel/closed-set.ts" && !rel.endsWith(".test.ts"));

const used = new Map();
for (const rel of codeFiles) {
  for (const m of read(rel).matchAll(/\bE_[A-Z][A-Z0-9_]*\b/g)) {
    if (!used.has(m[0])) used.set(m[0], new Set());
    used.get(m[0]).add(rel);
  }
}

const unknown = [...used.keys()].filter((code) => !codes.has(code));

const docRel = "docs/design/01-目标与资源.md";
const docText = read(docRel);
const docCodes = new Set([...docText.matchAll(/\bE_[A-Z][A-Z0-9_]*\b/g)].map((m) => m[0]));
const unknownDocs = [...docCodes].filter((code) => !codes.has(code));
const missingInDocs = [...codes].filter((code) => !docCodes.has(code));

console.log("封闭集：" + codes.size + " 个错误码");
console.log("代码用到：" + used.size + " 个");
if (unknown.length) {
  console.log("未登记错误码：" + unknown.length);
  for (const code of unknown) console.log("  - " + code + "（" + [...used.get(code)].join(", ") + "）");
}
if (unknownDocs.length) {
  console.log("文档引用但目录没有：" + unknownDocs.length);
  for (const code of unknownDocs) console.log("  - " + code + "（" + docRel + "）");
}
if (missingInDocs.length) {
  console.log("目录里有、01 号文档没列（不阻塞）：" + missingInDocs.join(", "));
}

if (unknown.length || unknownDocs.length) process.exit(1);
