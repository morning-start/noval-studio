import { invoke } from "@tauri-apps/api/core";

export type ShelfBook = {
  id: string;
  name: string;
  hasManifest: boolean;
  status: "ok" | "missing-manifest" | "blocked";
  chapterCount: number;
  words: number;
  revision: string | null;
};

export type ActiveInfo = {
  id: string;
  title: string;
  epoch: number;
};

export type BootInfo = {
  shelfRoot: string;
  books: ShelfBook[];
  active: ActiveInfo | null;
};

export type BookError = {
  code: string;
  message: string;
};

export function toBookError(error: unknown): BookError {
  if (typeof error === "object" && error !== null && "code" in error && "message" in error) {
    const value = error as { code: unknown; message: unknown };
    return { code: String(value.code), message: String(value.message) };
  }
  return { code: "E_IO", message: String(error) };
}

/** 启动：确定书架根、扫描、返回活动书（重启后为空）。 */
export type AppConfig = {
  provider: string;
  gateway: string;
  model: string;
  maxTokens: number;
  temperature: number;
};

export function agentCancel(): Promise<boolean> {
  return invoke<boolean>("agent_cancel");
}

export function configLoad(): Promise<{ config: AppConfig; warning: string | null }> {
  return invoke<{ config: AppConfig; warning: string | null }>("config_load");
}

export function configSave(config: AppConfig): Promise<void> {
  return invoke<void>("config_save", { config });
}

export function appBoot(shelfRoot?: string): Promise<BootInfo> {
  return invoke<BootInfo>("app_boot", shelfRoot ? { shelfRoot } : {});
}

export function shelfScan(): Promise<ShelfBook[]> {
  return invoke<ShelfBook[]>("shelf_scan");
}

export function bookSwitch(id: string): Promise<ActiveInfo> {
  return invoke<ActiveInfo>("book_switch", { id });
}

export function bookCreate(title: string): Promise<ActiveInfo> {
  return invoke<ActiveInfo>("book_create", { title });
}

export type WorkerWorkspace = {
  root: string;
  scratch: string;
  snapshot: string;
  files: number;
  readonly: boolean;
};

export type GateVerdict = "pass" | "fail" | "pending";
export type GateItemOut = {
  id: number;
  name: string;
  severity: "hard" | "soft";
  verdict: GateVerdict;
  evidence?: string;
  metrics?: Record<string, number | null>;
};
export type GateMainOut = { id: string; name: string; pass: boolean; items: GateItemOut[] };
export type GateReport = {
  chapter: number;
  summary: {
    mainGatesPassed: number;
    mainGatesTotal: number;
    itemsPassed: number;
    itemsTotal: number;
    blocking: number;
  };
  gates: GateMainOut[];
  proseRevision?: string;
  generatedAt: number;
};
export type ReadinessItemOut = { id: string; ok: boolean; label: string; evidence?: string };
export type ReadinessResult = {
  ok: boolean;
  code: string;
  items: ReadinessItemOut[];
  failed: ReadinessItemOut[];
  auditReason: string;
};
export type FinalizeResult = {
  ok: boolean;
  code: string;
  msg?: string;
  readiness?: ReadinessResult;
  audit?: Record<string, unknown>;
};

import type { GateEnv } from "../kernel/gates";

export type OrchestrationState = {
  rejections: number;
  escalated: boolean;
  bookEpoch: number;
  cancelled: boolean;
};

export function orchestrationStep(
  state: OrchestrationState,
  ok: boolean,
  currentEpoch: number,
): Promise<OrchestrationState> {
  return invoke<OrchestrationState>("orchestration_step", { state, ok, currentEpoch });
}

export type ReviewImportOut = {
  report: { conclusion: string; scope?: { from: number; to: number }; revisions?: string[] };
  current: boolean;
  warning: string | null;
};

export function reviewParse(text: string, currentRevision: string | null): Promise<ReviewImportOut> {
  return invoke<ReviewImportOut>("review_parse", { text, currentRevision });
}

export function validatorsRun(input: {
  chapter: number;
  prose: string;
  outline?: unknown;
  banned?: unknown;
  citations?: unknown;
  world?: unknown;
  style?: unknown;
  cognitionConfirmed?: boolean;
  hasPrevious?: boolean;
  links?: string[];
}): Promise<GateEnv> {
  return invoke<GateEnv>("validators_run", { input });
}

export function gateCompute(input: {
  chapter: number;
  outline: unknown;
  proseText: string;
  env: unknown;
}): Promise<GateReport> {
  return invoke<GateReport>("gate_compute", { input });
}

export function readinessCheck(input: unknown): Promise<ReadinessResult> {
  return invoke<ReadinessResult>("readiness_check", { input });
}

export function readinessFinalize(input: unknown, actor: string): Promise<FinalizeResult> {
  return invoke<FinalizeResult>("readiness_finalize", { input, actor });
}

export type ContextBlock = { id: string; priority: number; text: string; truncatable: boolean };
export type ContextDecision = { id: string; taken: boolean; chars: number; reason: string };
export type Assembled = { text: string; decisions: ContextDecision[]; usedChars: number; budget: number };

export function contextAssemble(
  blocks: ContextBlock[],
  budget: number,
  separator?: string,
): Promise<Assembled> {
  return invoke<Assembled>("context_assemble", { blocks, budget, separator });
}

export type AgentToolTurn = {
  text: string;
  calls: { id: string; name: string; arguments: Record<string, unknown> }[];
  finished: boolean;
};
export type AgentRunOutcome = {
  stop: "finished" | "rejected" | "limit" | "cancelled" | "interrupted";
  rounds: number;
  toolCalls: number;
  finalText: string;
  steps: {
    round: number;
    tool: string;
    path?: string;
    allowed: boolean;
    code?: string;
    message?: string;
    revision?: string;
  }[];
};


export function agentRunChat(
  bookId: string,
  chat: LlmChatArgs,
  maxRounds?: number,
): Promise<AgentRunOutcome> {
  return invoke<AgentRunOutcome>("agent_run_chat", { bookId, chat, maxRounds });
}
export function agentRun(
  bookId: string,
  script: AgentToolTurn[],
  maxRounds?: number,
): Promise<AgentRunOutcome> {
  return invoke<AgentRunOutcome>("agent_run", { bookId, script, maxRounds });
}

export type AgentActor = "agent" | "author" | "reviewer";
export type AgentTool =
  | "read_overview" | "read_chapter" | "read_outline" | "read_world" | "read_ledger"
  | "read_readiness" | "write_prose" | "write_outline" | "write_world" | "write_volume"
  | "write_event_chain" | "write_summary" | "finalize" | "write_review" | "read_audit";

export type ToolDecision = {
  allowed: boolean;
  code?: string;
  message?: string;
  audit: { action: string; actor: string; tool: string; path?: string; reason?: string; zone: string };
};

export function agentDecide(request: {
  actor: AgentActor;
  tool: AgentTool;
  path?: string;
  force?: boolean;
}): Promise<ToolDecision> {
  return invoke<ToolDecision>("agent_decide", { request });
}

export type StreamEventPayload =
  | { kind: "text"; text: string }
  | { kind: "tool"; call: { id: string; name: string; arguments: Record<string, unknown> } }
  | { kind: "done" }
  | { kind: "other" };

export type LlmChatArgs = {
  provider: "openai" | "response" | "anthropic";
  baseUrl?: string;
  apiKey: string;
  model: string;
  messages: { role: "system" | "user" | "assistant"; content: string }[];
  maxTokens?: number;
  temperature?: number;
  allowInsecure?: boolean;
  tools?: { name: string; description: string; parameters: Record<string, unknown> }[];
};

export type LlmChatResult = {
  text: string;
  model: string;
  inputTokens: number;
  outputTokens: number;
  requestId: string | null;
};

export async function llmStream(
  args: LlmChatArgs,
  onEvent: (event: StreamEventPayload) => void,
): Promise<{ text: string; lines: number; toolCallsSeen: number }> {
  const { Channel } = await import("@tauri-apps/api/core");
  const channel = new Channel<StreamEventPayload>();
  channel.onmessage = onEvent;
  return invoke("llm_stream", { args, onEvent: channel });
}

export function llmChat(args: LlmChatArgs): Promise<LlmChatResult> {
  return invoke<LlmChatResult>("llm_chat", { args });
}

export type AgentSandbox = {
  runId: string;
  cwd: string;
  scratch: string;
  snapshot: string;
  files: number;
  denyAcl: boolean;
};

export function sandboxPrepare(runId: string): Promise<AgentSandbox> {
  return invoke<AgentSandbox>("sandbox_prepare", { runId });
}

export function workerPrepare(runId: string): Promise<WorkerWorkspace> {
  return invoke<WorkerWorkspace>("worker_prepare", { runId });
}

export function bookVersions(): Promise<string[]> {
  return invoke<string[]>("book_versions");
}

export function bookRollback(input: {
  bookId: string;
  epoch: number;
  layer: string;
  version: string;
  rel: string;
  baseRevision: string;
}): Promise<{ revision: string; epoch: number }> {
  return invoke("book_rollback", {
    bookId: input.bookId,
    epoch: input.epoch,
    layer: input.layer,
    version: input.version,
    rel: input.rel,
    baseRevision: input.baseRevision,
  });
}

export function bookRecover(): Promise<number> {
  return invoke<number>("book_recover");
}

export type PackInfo = { title: string; chapters: number; files: number };

export function packExport(path: string): Promise<PackInfo> {
  return invoke<PackInfo>("pack_export", { path });
}

export function packImport(path: string): Promise<PackInfo> {
  return invoke<PackInfo>("pack_import", { path });
}

export function packInspect(path: string): Promise<PackInfo> {
  return invoke<PackInfo>("pack_inspect", { path });
}

export type SearchHit = {
  chapter: number;
  kind: string;
  title: string;
  snippet: string;
};

export function bookSearch(query: string, limit = 20): Promise<SearchHit[]> {
  return invoke<SearchHit[]>("book_search", { query, limit });
}

export function bookActive(): Promise<ActiveInfo | null> {
  return invoke<ActiveInfo | null>("book_active");
}

export type LayerInfo = {
  layer: string;
  name: string;
  status: "locked" | "in_progress" | "review" | "approved" | "skipped";
  hasArtifact: boolean;
};

export type DailyWords = {
  date: string;
  words: number | null;
};

export type OverviewData = {
  book: { id: string; name: string; hasManifest: boolean };
  chapter: number;
  maxChapter: number;
  phases: LayerInfo[];
  progress: {
    chapters: number;
    summaries: number;
    outlines: number;
    words: number;
    todayWords: number | null;
    daily: DailyWords[];
  };
  gate: { chapter: number; blocking: number; stale: boolean } | null;
  todos: { level: "hard" | "warn"; text: string }[];
  generatedAt: number;
};

export function overviewLoad(): Promise<OverviewData> {
  return invoke<OverviewData>("overview_load");
}

export type ReadOutcome = {
  content: string;
  revision: string;
};

export type WriteOutcome = {
  revision: string;
  epoch: number;
};

export type AuditOutcome = {
  path: string;
  bytes: number;
};

export type PhaseLayer = {
  layer: string;
  name: string;
  status: "locked" | "in_progress" | "review" | "approved" | "skipped";
  hasArtifact: boolean;
};

export type ReviewOutcome = {
  path: string;
  bytes: number;
};

export type GateOutcome = {
  path: string;
  bytes: number;
};

export function gateSave(
  bookId: string,
  epoch: number,
  report: unknown,
): Promise<GateOutcome> {
  return invoke<GateOutcome>("gate_save", { bookId, epoch, report });
}

export function phaseState(bookId: string): Promise<PhaseLayer[]> {
  return invoke<PhaseLayer[]>("phase_state", { bookId });
}

export function phaseSubmit(bookId: string, epoch: number, layer: string): Promise<PhaseLayer[]> {
  return invoke<PhaseLayer[]>("phase_submit", { bookId, epoch, layer });
}

export function phaseApprove(bookId: string, epoch: number, layer: string): Promise<PhaseLayer[]> {
  return invoke<PhaseLayer[]>("phase_approve", { bookId, epoch, layer });
}

export function reviewSave(
  bookId: string,
  epoch: number,
  report: Record<string, unknown>,
): Promise<ReviewOutcome> {
  return invoke<ReviewOutcome>("review_save", { bookId, epoch, report });
}

export function appendAudit(
  bookId: string,
  epoch: number,
  event: Record<string, unknown>,
): Promise<AuditOutcome> {
  return invoke<AuditOutcome>("append_audit", { bookId, epoch, event });
}

export function readManaged(bookId: string, rel: string): Promise<ReadOutcome> {
  return invoke<ReadOutcome>("read_managed", { bookId, rel });
}

export function writeManaged(
  bookId: string,
  rel: string,
  content: string,
  baseRevision: string | null,
  epoch: number,
  force = false,
): Promise<WriteOutcome> {
  return invoke<WriteOutcome>("write_managed", {
    bookId,
    rel,
    content,
    baseRevision,
    epoch,
    force,
  });
}
