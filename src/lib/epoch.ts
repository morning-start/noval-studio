import { getCurrentWindow } from "@tauri-apps/api/window";
import { bookActive } from "../lib/api";

export type EpochCancel = { epoch: number; cancelled: boolean };

/**
 * 运行时的切书监听：轮询 book_active 的 epoch；变化即把旧 epoch 标记 cancelled。
 * 纯规则在 orchestration.ts，这里只负责“什么时候知道变了”。
 */
export function watchEpoch(onChange: (epoch: number) => void, intervalMs = 1500): () => void {
  let stopped = false;
  let last: number | null = null;
  const tick = async (): Promise<void> => {
    if (stopped || document.visibilityState === "hidden") return;
    try {
      const active = await bookActive();
      if (!active) return;
      if (last !== null && active.epoch !== last) onChange(active.epoch);
      last = active.epoch;
    } catch {
      // 没有活动书时静默：不是错误，只是还没开书。
    }
  };
  void tick();
  const timer = setInterval(() => void tick(), intervalMs);
  const stopWindow = (): void => {
    stopped = true;
  };
  void getCurrentWindow()
    .listen("tauri://close-requested", stopWindow)
    .catch(() => () => {});
  return () => {
    stopped = true;
    clearInterval(timer);
  };
}

/** 写入前核对 epoch：旧 epoch 一律拒绝，不写一个字节。 */
export function guardEpoch(current: number, mine: number): boolean {
  return current === mine;
}
