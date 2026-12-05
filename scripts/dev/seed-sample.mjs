#!/usr/bin/env node
/** 把仓库里的示例书复制到书架；不覆盖已有书，除非 --force。 */
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

const args = process.argv.slice(2);
const force = args.includes("--force");
const destIndex = args.indexOf("--dest");
const src = path.resolve("fixtures/示例小说");
const shelf =
  destIndex >= 0
    ? path.resolve(args[destIndex + 1])
    : process.env.NOVAL_SHELF || path.join(os.homedir(), "NovalStudio", "books");
const dest = path.join(shelf, "灯下长街");

if (!fs.existsSync(path.join(src, "noval-book.json"))) {
  console.error("找不到示例书：" + src);
  process.exit(1);
}
if (fs.existsSync(dest) && !force) {
  console.log("已存在同名书，未覆盖：" + dest);
  console.log("要重置请加 --force");
  process.exit(0);
}
fs.mkdirSync(shelf, { recursive: true });
if (force) fs.rmSync(dest, { recursive: true, force: true });
fs.cpSync(src, dest, { recursive: true });
console.log("示例书已复制到：" + dest);
