import { reactive } from "vue";
import { afterToolCall, initialOrchestration, type GatewayOutcome } from "../kernel/agent/orchestration";

/** 运行时编排状态：只由 App 的 Agent 入口写入，视图只读。 */
export const agentRuntime = reactive({
  ...initialOrchestration(0),
  lastTool: "",
});

export function recordOutcome(outcome: GatewayOutcome, currentEpoch: number, tool: string): void {
  const next = afterToolCall(
    {
      rejections: agentRuntime.rejections,
      escalated: agentRuntime.escalated,
      bookEpoch: agentRuntime.bookEpoch,
      cancelled: agentRuntime.cancelled,
    },
    outcome,
    currentEpoch,
  );
  Object.assign(agentRuntime, next, { lastTool: tool });
}

export function resetAgentRuntime(epoch: number): void {
  Object.assign(agentRuntime, initialOrchestration(epoch), { lastTool: "" });
}

export function agentLabel(): string {
  if (agentRuntime.cancelled) return "Agent：切书已取消";
  if (agentRuntime.escalated) return "Agent：连续被拒，已升级";
  if (agentRuntime.rejections > 0) return "Agent：被拒 " + agentRuntime.rejections + " 次";
  return "";
}
