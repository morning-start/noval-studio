export type OrchestrationState = {
  rejections: number;
  escalated: boolean;
  bookEpoch: number;
  cancelled: boolean;
};

export function initialOrchestration(bookEpoch: number): OrchestrationState {
  return { rejections: 0, escalated: false, bookEpoch, cancelled: false };
}

export type GatewayOutcome = { ok: true } | { ok: false; code: string };

/** 每次工具调用后的编排判定：3 次被拒升级，切书取消，pending 永不当通过。 */
export function afterToolCall(
  state: OrchestrationState,
  outcome: GatewayOutcome,
  currentEpoch: number,
): OrchestrationState {
  if (currentEpoch !== state.bookEpoch) {
    return { ...state, cancelled: true };
  }
  if (outcome.ok) {
    return { ...state, rejections: 0 };
  }
  const rejections = state.rejections + 1;
  return { ...state, rejections, escalated: rejections >= 3 };
}

/** 门禁/readiness 判定：只有 pass 算通过；pending 一律不算。 */
export function verdictPasses(verdict: "pass" | "fail" | "pending"): boolean {
  return verdict === "pass";
}

/** 门禁整体是否可定稿：全部 pass 且无 pending。 */
export function canFinalize(verdicts: ("pass" | "fail" | "pending")[]): boolean {
  return verdicts.length > 0 && verdicts.every(verdictPasses);
}
