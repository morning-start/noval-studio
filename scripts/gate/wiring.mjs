#!/usr/bin/env node
/**
 * 接线扫描：命令与导出“写了没接线”。
 *
 * 规则：
 *  - src-tauri 注册的每个命令，必须在 src/** 里被 invoke 调过，或在 allowlist.keepCommands 里；
 *  - src/** 里 invoke 的名字，必须真的注册过；
 *  - src/kernel/** 的导出，如果只有测试引用、生产零调用，记 todo（keepExports 例外）；
 *  - todo 数不得超过 allowlist.maxTodo（只降不升）。
 */
import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const read = (rel) => fs.readFileSync(path.join(root, rel), "utf8");

const allowlist = JSON.parse(read("scripts/gate/allowlist.json"));
const keepCommands = new Set(allowlist.keepCommands || []);
const keepExports = new Set(allowlist.keepExports || []);
const allowInvokes = new Set(allowlist.allowInvokes || []);
const maxTodo = Number(allowlist.maxTodo ?? 0);

/** 棘轮：maxTodo 只能降，不能升。以 HEAD 里的值为基线。 */
function committedMaxTodo() {
  try {
    const raw = execFileSync("git", ["show", "HEAD:scripts/gate/allowlist.json"], {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
    return JSON.parse(raw).maxTodo ?? null;
  } catch {
    return null;
  }
}

const previousMaxTodo = committedMaxTodo();
if (previousMaxTodo !== null && maxTodo > Number(previousMaxTodo)) {
  console.error("棘轮：maxTodo 不能上调（HEAD=" + previousMaxTodo + "，当前=" + maxTodo + "）。");
  process.exit(1);
}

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

/* ---------- Rust 命令 ---------- */
const libRs = read("src-tauri/src/lib.rs");
const handlerBlock = libRs.match(/generate_handler!\s*\[([\s\S]*?)\]/);
const commands = handlerBlock
  ? [...handlerBlock[1].matchAll(/(?:[A-Za-z_]\w*::)*([A-Za-z_]\w*)/g)].map((m) => m[1])
  : [];

/* ---------- 前端 invoke ---------- */
const frontendFiles = walk("src", [".ts", ".vue", ".tsx"]);
const invokes = new Set();
for (const rel of frontendFiles) {
  for (const m of read(rel).matchAll(/invoke\s*(?:<[^>]*>)?\s*\(\s*["']([^"']+)["']/g)) {
    invokes.add(m[1]);
  }
}

const commandSet = new Set(commands);
const deadCommands = commands.filter((name) => !invokes.has(name) && !keepCommands.has(name));
const unknownInvokes = [...invokes].filter(
  (name) => !commandSet.has(name) && !allowInvokes.has(name) && !name.startsWith("plugin:"),
);

/* ---------- kernel 导出（只有测试引用 = todo） ---------- */
const kernelFiles = walk("src/kernel", [".ts"]).filter((rel) => !rel.endsWith(".test.ts"));
const testFiles = walk("src", [".ts"]).filter((rel) => rel.endsWith(".test.ts"));
const prodFiles = walk("src", [".ts", ".vue", ".tsx"]).filter((rel) => !rel.endsWith(".test.ts"));

const prodText = new Map(prodFiles.map((rel) => [rel, read(rel)]));
const testText = testFiles.map((rel) => read(rel)).join("\n");

function countRefs(name, texts) {
  let n = 0;
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const re = new RegExp("\\b" + escaped + "\\b", "g");
  for (const text of texts) n += (text.match(re) || []).length;
  return n;
}

const deadExports = [];
for (const rel of kernelFiles) {
  const source = read(rel);
  for (const m of source.matchAll(/export\s+(?:async\s+)?(?:function|const|class)\s+([A-Za-z_$][\w$]*)/g)) {
    const name = m[1];
    const others = prodFiles.filter((file) => file !== rel).map((file) => prodText.get(file));
    const prodRefs = countRefs(name, others);
    const testRefs = countRefs(name, [testText]);
    if (prodRefs === 0 && testRefs > 0 && !keepExports.has(name)) {
      deadExports.push({ name, file: rel });
    }
  }
}

/* ---------- 报告 ---------- */
const todo = deadCommands.length + deadExports.length;
const lines = [];
lines.push("命令：" + commands.length + " 个（" + (commands.join(", ") || "无") + "）");
lines.push("UI 调用：" + invokes.size + " 个（" + ([...invokes].join(", ") || "无") + "）");

if (deadCommands.length) {
  lines.push("未接线命令：" + deadCommands.length);
  for (const name of deadCommands) lines.push("  - " + name + "（注册了，没有 invoke，也不在 keepCommands）");
}
if (unknownInvokes.length) {
  lines.push("未登记调用：" + unknownInvokes.length);
  for (const name of unknownInvokes) lines.push("  - " + name + "（UI 调了，但 Rust 没注册）");
}
if (deadExports.length) {
  lines.push("只有测试引用的导出：" + deadExports.length);
  for (const item of deadExports) lines.push("  - " + item.name + "（" + item.file + "）");
}

lines.push("todo=" + todo + " / maxTodo=" + maxTodo);
console.log(lines.join("\n"));

if (unknownInvokes.length) process.exit(1);
if (todo > maxTodo) {
  console.error("\n接线门禁失败：todo " + todo + " 超过 maxTodo " + maxTodo + "（只降不升）。");
  process.exit(1);
}
