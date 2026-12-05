import { canUse, type Actor, type Tool } from "./permissions";

export type ToolRequest = { tool: Tool; args?: Record<string, unknown>; force?: boolean };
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
