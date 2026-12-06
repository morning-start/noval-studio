import { computed, ref, shallowRef } from "vue";
import {
  bookActive,
  readManaged,
  sandboxPrepare,
  writeManaged,
  type AgentSandbox,
  type BookError,
  toBookError,
} from "../lib/api";
import { dispatchTool, type GatewayResult } from "../kernel/agent/gateway";
import { afterToolCall, initialOrchestration, type OrchestrationState } from "../kernel/agent/orchestration";
import type { Tool } from "../kernel/agent/permissions";

/**
 * Agent 循环的最小外壳：把「模型给出的工具调用」变成被网关裁决的落盘动作。
 *
 * 它不调用模型——模型由外部（用户或上层驱动）提供。这里负责：
 *   1. 每次运行一个隔离沙箱（书外 cwd + 只读快照 + 独立 scratch）；
 *   2. 工具调用一律走 dispatchTool，拒绝即停并升级；
 *   3. 每次落盘前后核对 epoch，切书即取消；
 *   4. 每一步都写进可读的运行记录，不做静默重试。
 */

export type StepRecord = {
  index: number;
  tool: Tool;
  path?: string;
  ok: boolean;
  code?: string;
  message?: string;
  at: number;
};

export type RunState = "idle" | "running" | "done" | "rejected" | "cancelled" | "escalated";

export type Step = { tool: Tool; path?: string; content?: string };

export type LoopDeps = {
  bookActive: () => Promise<{ epoch: number } | null>;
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
  const orchestration = ref<OrchestrationState>(initialOrchestration(0));
  let epoch = 0;
  let runId = "";

  const canRun = computed(() => state.value !== "running");
  const lastStep = computed(() => steps.value[steps.value.length - 1] ?? null);

  function pushStep(tool: Tool, result: GatewayResult, path?: string): void {
    steps.value = [
      ...steps.value,
      {
        index: steps.value.length + 1,
        tool,
        path,
        ok: result.ok,
        code: result.ok ? undefined : result.code,
        message: result.ok ? undefined : result.message,
        at: Date.now(),
      },
    ];
  }

  /** 只读工具在这里只做占位：真正的读由 execute 注入，避免把 IO 写进裁决层。 */
  const table = { read_chapter: () => true, read_outline: () => true, write_prose: () => true, write_outline: () => true };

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
      orchestration.value = initialOrchestration(epoch);
      sandbox.value = (await deps.sandboxPrepare(runId)) as AgentSandbox;

      for (const step of plan) {
        const current = (await deps.bookActive())?.epoch ?? 0;
        if (current !== epoch) {
          pushStep(step.tool, { ok: false, code: "E_PERM", message: "切书，运行已取消" }, step.path);
          finish("cancelled");
          return;
        }
        const write = step.tool === "write_prose" || step.tool === "write_outline";
        const result = dispatchTool(
          "agent",
          { tool: step.tool, path: step.path, write },
          table,
          () => {},
        );
        pushStep(step.tool, result, step.path);
        orchestration.value = afterToolCall(orchestration.value, result, current);
        if (!result.ok) {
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
