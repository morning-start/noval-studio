import { computed, ref, shallowRef } from "vue";
import {
  agentDecide,
  bookActive,
  readManaged,
  sandboxPrepare,
  writeManaged,
  type AgentSandbox,
  type AgentTool,
  type BookError,
  toBookError,
} from "../lib/api";
import { orchestrationStep, type OrchestrationState } from "../lib/api";

/**
 * Agent 循环的最小外壳：把「模型给出的工具调用」变成被网关裁决的落盘动作。
 *
 * 它不调用模型——模型由外部（用户或上层驱动）提供。这里负责：
 *   1. 每次运行一个隔离沙箱（书外 cwd + 只读快照 + 独立 scratch）；
 *   2. 工具调用一律走后端裁决（agentDecide），拒绝即停并升级；
 *   3. 每次落盘前后核对 epoch，切书即取消；
 *   4. 每一步都写进可读的运行记录，不做静默重试。
 */

export type StepRecord = {
  index: number;
  tool: AgentTool;
  path?: string;
  ok: boolean;
  code?: string;
  message?: string;
  at: number;
};

export type RunState = "idle" | "running" | "done" | "rejected" | "cancelled" | "escalated";

export type Step = { tool: AgentTool; path?: string; content?: string };

export type LoopDeps = {
  decide: (actor: "agent" | "author" | "reviewer", tool: AgentTool, path?: string) => Promise<{ allowed: boolean; code?: string; message?: string }>;
  bookActive: () => Promise<{ epoch: number } | null>;
  step: (state: OrchestrationState, ok: boolean, epoch: number) => Promise<OrchestrationState>;
  sandboxPrepare: (runId: string) => Promise<unknown>;
  readManaged: (bookId: string, rel: string) => Promise<{ revision: string }>;
  writeManaged: (
    bookId: string,
    rel: string,
    content: string,
    base: string | null,
    epoch: number,
    force: boolean,
  ) => Promise<unknown>;
};

const realDeps: LoopDeps = {
  step: orchestrationStep,
  decide: (actor, tool, path) => agentDecide({ actor, tool, path }),
  bookActive,
  sandboxPrepare,
  readManaged: (bookId, rel) => readManaged(bookId, rel),
  writeManaged,
};

export function useAgentLoop(deps: LoopDeps = realDeps) {
  const state = ref<RunState>("idle");
  const steps = shallowRef<StepRecord[]>([]);
  const sandbox = ref<AgentSandbox | null>(null);
  const error = ref<BookError | null>(null);
  const orchestration = ref<OrchestrationState>({ rejections: 0, escalated: false, bookEpoch: 0, cancelled: false });
  let epoch = 0;
  let runId = "";

  const canRun = computed(() => state.value !== "running");
  const lastStep = computed(() => steps.value[steps.value.length - 1] ?? null);

  function pushStep(tool: AgentTool, allowed: boolean, code: string | undefined, message: string | undefined, path?: string): void {
    steps.value = [
      ...steps.value,
      {
        index: steps.value.length + 1,
        tool,
        path,
        ok: allowed,
        code,
        message,
        at: Date.now(),
      },
    ];
  }

  function finish(next: RunState): void {
    state.value = next;
  }

  async function run(bookId: string, plan: Step[]): Promise<void> {
    if (state.value === "running") return;
    error.value = null;
    steps.value = [];
    runId = "run-" + Date.now();
    state.value = "running";
    try {
      const active = await deps.bookActive();
      epoch = active?.epoch ?? 0;
      orchestration.value = { rejections: 0, escalated: false, bookEpoch: epoch, cancelled: false };
      sandbox.value = (await deps.sandboxPrepare(runId)) as AgentSandbox;

      for (const step of plan) {
        const current = (await deps.bookActive())?.epoch ?? 0;
        if (current !== epoch) {
          pushStep(step.tool, false, "E_PERM", "切书，运行已取消", step.path);
          finish("cancelled");
          return;
        }
        const write = step.tool === "write_prose" || step.tool === "write_outline";
        // 裁决在后端：前端只传「谁、什么工具、哪条路径」。
        const decision = await deps.decide("agent", step.tool, step.path);
        pushStep(step.tool, decision.allowed, decision.code, decision.message, step.path);
        // 推进规则在后端；这里只缓存结果。
        orchestration.value = await deps.step(orchestration.value, decision.allowed, current);
        if (!decision.allowed) {
          finish(orchestration.value.escalated ? "escalated" : "rejected");
          return;
        }
        if (write && step.path && step.content !== undefined) {
          const disk = await deps.readManaged(bookId, step.path).catch(() => null);
          await deps.writeManaged(bookId, step.path, step.content, disk?.revision ?? null, current, false);
        }
      }
      finish("done");
    } catch (e) {
      error.value = toBookError(e);
      finish("rejected");
    }
  }

  return { state, steps, sandbox, error, orchestration, canRun, lastStep, run };
}
