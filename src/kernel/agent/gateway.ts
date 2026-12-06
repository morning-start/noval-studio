import { canUse, type Actor, type Tool } from "./permissions";
import { canAgentAccess } from "./isolation";

export type ToolRequest = {
  tool: Tool;
  args?: Record<string, unknown>;
  force?: boolean;
  /** 请求要碰的书内相对路径；给了就先过路径归区，再谈工具权限。 */
  path?: string;
  write?: boolean;
};
export type ToolHandler = (args: Record<string, unknown>) => unknown;
export type GatewayResult =
  | { ok: true; data: unknown }
  | { ok: false; code: "E_PERM" | "E_ARGS"; message: string };

export type GatewayAudit = (event: {
  actor: Actor;
  tool: Tool;
  action: "allowed" | "rejected";
  reason?: string;
}) => void;

/** 可信网关：actor 由宿主传入（不由模型传），权限失败先记 rejected，再零调用。 */
export function dispatchTool(
  actor: Actor,
  request: ToolRequest,
  handlers: Partial<Record<Tool, ToolHandler>>,
  audit: GatewayAudit = () => {},
): GatewayResult {
  // 路径归区按「读」判定：Agent 对稿件区只读，但经 write_prose/write_outline 写回是允许的
  // （写权限由工具矩阵决定，且必须带 revision）。证据/配置/暂存区任何情况都不可达。
  if (request.path !== undefined) {
    const zoneCheck = canAgentAccess(request.path, "read");
    if (!zoneCheck) {
      audit({ actor, tool: request.tool, action: "rejected", reason: "路径不在该角色的可访问区" });
      return { ok: false, code: "E_PERM", message: "路径不可访问：" + request.path };
    }
  }
  const permission = canUse(actor, request.tool, { force: request.force });
  if (!permission.ok) {
    audit({ actor, tool: request.tool, action: "rejected", reason: permission.message });
    return { ok: false, code: "E_PERM", message: permission.message };
  }
  const handler = handlers[request.tool];
  if (!handler) {
    audit({ actor, tool: request.tool, action: "rejected", reason: "工具未注册" });
    return { ok: false, code: "E_ARGS", message: "工具未注册：" + request.tool };
  }
  audit({ actor, tool: request.tool, action: "allowed" });
  return { ok: true, data: handler(request.args ?? {}) };
}
