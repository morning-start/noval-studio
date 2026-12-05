export type Actor = "author" | "agent" | "reviewer" | "system";

export type Tool =
  | "read_overview"
  | "read_chapter"
  | "read_outline"
  | "read_world"
  | "read_ledger"
  | "search"
  | "read_readiness"
  | "write_prose"
  | "write_outline"
  | "write_world"
  | "write_volume"
  | "write_event_chain"
  | "write_summary"
  | "run_gate"
  | "finalize"
  | "approve_layer"
  | "switch_book"
  | "pack_import"
  | "pack_export"
  | "write_review"
  | "append_audit"
  | "read_audit"
  | "force_write";

export const AGENT_TOOLS: Tool[] = [
  "read_overview",
  "read_chapter",
  "read_outline",
  "read_world",
  "read_ledger",
  "search",
  "read_readiness",
  "write_prose",
  "write_outline",
  "write_world",
  "write_volume",
  "write_event_chain",
  "write_summary",
  "run_gate",
];

const AUTHOR_ONLY: Tool[] = [
  "finalize",
  "approve_layer",
  "switch_book",
  "pack_import",
  "pack_export",
  "append_audit",
  "read_audit",
  "force_write",
];

export type PermissionResult = { ok: true } | { ok: false; code: "E_PERM"; message: string };

/** 工具层权限：默认拒绝；Agent 只能做 AGENT_TOOLS，force 永远不传。 */
export function canUse(actor: Actor, tool: Tool, options: { force?: boolean } = {}): PermissionResult {
  if (actor === "agent") {
    if (options.force) return { ok: false, code: "E_PERM", message: "Agent 不能 force 覆盖" };
    if (!AGENT_TOOLS.includes(tool)) return { ok: false, code: "E_PERM", message: "Agent 不能调用 " + tool };
    return { ok: true };
  }
  if (actor === "reviewer") {
    if (tool === "write_review" || tool.startsWith("read_") || tool === "search") return { ok: true };
    return { ok: false, code: "E_PERM", message: "审读方只能读与写审读报告" };
  }
  if (actor === "system") {
    if (tool === "finalize" || tool === "approve_layer" || tool === "write_review") {
      return { ok: false, code: "E_PERM", message: "系统不做语义批准" };
    }
    return { ok: true };
  }
  if (AUTHOR_ONLY.includes(tool) || AGENT_TOOLS.includes(tool) || tool === "write_review") return { ok: true };
  return { ok: false, code: "E_PERM", message: "作者不能调用 " + tool };
}
