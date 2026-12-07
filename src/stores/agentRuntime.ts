import { reactive } from "vue";
import { orchestrationStep, type OrchestrationState } from "../lib/api";

/**
 * 运行时编排状态：只由 App 的 Agent 入口写入，视图只读。
 * 推进规则在后端（orchestration_step），这里只缓存结果。
 */
export const agentRuntime = reactive<OrchestrationState & { lastTool: string }>({
  rejections: 0,
  escalated: false,
  bookEpoch: 0,
  cancelled: false,
  lastTool: "",
});

export async function recordOutcome(ok: boolean, currentEpoch: number, tool: string): Promise<void> {
  const next = await orchestrationStep(
    {
      rejections: agentRuntime.rejections,
      escalated: agentRuntime.escalated,
      bookEpoch: agentRuntime.bookEpoch,
      cancelled: agentRuntime.cancelled,
    },
    ok,
    currentEpoch,
  );
  Object.assign(agentRuntime, next, { lastTool: tool });
}

export function resetAgentRuntime(epoch: number): void {
  Object.assign(agentRuntime, { rejections: 0, escalated: false, bookEpoch: epoch, cancelled: false, lastTool: "" });
}

export function agentLabel(): string {
  if (agentRuntime.cancelled) return "Agent：切书已取消";
  if (agentRuntime.escalated) return "Agent：连续被拒，已升级";
  if (agentRuntime.rejections > 0) return "Agent：被拒 " + agentRuntime.rejections + " 次";
  return "";
}
