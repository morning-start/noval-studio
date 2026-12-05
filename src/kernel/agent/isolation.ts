export type Zone = "manuscript" | "evidence" | "config" | "scratch" | "staging" | "unknown";

/** 路径先归区，再按区给 Agent 权限；这是物理隔离的策略层，不代替 OS ACL。 */
export function zoneOf(rel: string): Zone {
  const path = rel.split("\\").join("/").replace(/^\/+/, "");
  if (path.split("/").some((part: string) => part === ".." || part === ".")) return "unknown";
  if (path.startsWith("章节/正文/") || path.startsWith("章节/章纲/") || path.startsWith("设定/") || path.startsWith("大纲/") || path.startsWith("账本/")) return "manuscript";
  if (path === "noval-book.json") return "manuscript";
  if (path.startsWith("门禁/") || path.startsWith("审读/") || path.startsWith("追踪/") || path.startsWith("versions/")) return "evidence";
  if (path.startsWith("settings/") || path.startsWith("secrets/")) return "config";
  if (path.startsWith("agent/") || path.startsWith("scratch/")) return "scratch";
  if (path.startsWith("staging/") || path.startsWith("pack-tmp/")) return "staging";
  return "unknown";
}

/** Agent 只能直接读稿件区、读写 scratch；证据/配置/暂存一律不可直接访问。 */
export function canAgentAccess(rel: string, mode: "read" | "write"): boolean {
  const zone = zoneOf(rel);
  if (zone === "manuscript") return mode === "read";
  if (zone === "scratch") return true;
  return false;
}
