import { describe, expect, it } from "vitest";
import { useAgentLoop, type LoopDeps } from "./useAgentLoop";

function makeAgentDeps(overrides: Partial<LoopDeps> = {}): LoopDeps { return makeDeps(overrides); }

function makeDeps(overrides: Partial<LoopDeps> = {}): LoopDeps & { writes: string[] } {
  const writes: string[] = [];
  const deps = {
    writes,
    step: async (state: any, ok: boolean, epoch: number) => {
      if (epoch !== state.bookEpoch) return { ...state, cancelled: true };
      if (ok) return { ...state, rejections: 0 };
      const rejections = state.rejections + 1;
      return { ...state, rejections, escalated: rejections >= 3 };
    },
    decide: async (_actor: string, tool: string, path?: string) => {
      // 与后端同规则的最小替身：finalize/审读报告永远拒，证据区与追踪区拒。
      if (tool === "finalize" || tool === "write_review") {
        return { allowed: false, code: "E_PERM", message: "Agent 不能调用 " + tool };
      }
      if (path && (path.startsWith("审读/") || path.startsWith("追踪/"))) {
        return { allowed: false, code: "E_PERM", message: "路径不可访问" };
      }
      return { allowed: true };
    },
    bookActive: async () => ({ epoch: 1 }),
    sandboxPrepare: async () => ({ runId: "r", cwd: "c", scratch: "s", snapshot: "n", files: 0, denyAcl: true }),
    readManaged: async () => ({ revision: "rev-1" }),
    writeManaged: async (_b: string, rel: string, content: string) => {
      writes.push(rel + ":" + content);
      return { revision: "rev-2" };
    },
    ...overrides,
  } as LoopDeps & { writes: string[] };
  return deps;
}

describe("agent loop", () => {
  it("每次 run 重置编排：被拒次数不跨 run 累计", async () => {
    const deps = makeAgentDeps();
    const loop = useAgentLoop(deps);
    for (let i = 0; i < 3; i += 1) {
      await loop.run("book", [{ tool: "finalize" as never }]);
      expect(loop.state.value).toBe("rejected");
      expect(loop.orchestration.value.rejections).toBe(1);
    }
  });

  it("允许的写工具落盘一次，状态 done", async () => {
    const deps = makeDeps();
    const loop = useAgentLoop(deps);
    await loop.run("book", [
      { tool: "write_prose", path: "章节/正文/第001章.md", content: "新正文" },
    ]);
    expect(loop.state.value).toBe("done");
    expect(deps.writes).toEqual(["章节/正文/第001章.md:新正文"]);
    expect(loop.steps.value).toHaveLength(1);
    expect(loop.steps.value[0].ok).toBe(true);
  });

  it("碰证据区被网关拒绝：零写入、状态 rejected", async () => {
    const deps = makeDeps();
    const loop = useAgentLoop(deps);
    await loop.run("book", [{ tool: "read_chapter", path: "审读/报告.json" }]);
    expect(loop.state.value).toBe("rejected");
    expect(deps.writes).toEqual([]);
    expect(loop.steps.value[0].code).toBe("E_PERM");
  });

  it("切书后取消，不再落盘", async () => {
    let epoch = 1;
    const deps = makeDeps({
      bookActive: async () => ({ epoch }),
    });
    const loop = useAgentLoop(deps);
    const original = deps.readManaged;
    deps.readManaged = async (b: string, rel: string) => {
      epoch = 9;
      return original(b, rel);
    };
    await loop.run("book", [
      { tool: "write_prose", path: "章节/正文/第001章.md", content: "a" },
      { tool: "write_prose", path: "章节/正文/第002章.md", content: "b" },
    ]);
    expect(loop.state.value).toBe("cancelled");
    expect(deps.writes).toHaveLength(1);
  });

  it("单次运行被拒即停，不会在一次 run 里累计到升级", async () => {
    const deps = makeDeps();
    const loop = useAgentLoop(deps);
    await loop.run("book", [
      { tool: "finalize" as never },
      { tool: "write_prose", path: "章节/正文/第001章.md", content: "不该执行" },
    ]);
    expect(loop.state.value).toBe("rejected");
    expect(loop.steps.value).toHaveLength(1);
    expect(deps.writes).toEqual([]);
  });
});
