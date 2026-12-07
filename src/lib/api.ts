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

export type LlmChatArgs = {
  provider: "openai" | "response" | "anthropic";
  baseUrl?: string;
  apiKey: string;
  model: string;
  messages: { role: "system" | "user" | "assistant"; content: string }[];
  maxTokens?: number;
  temperature?: number;
  allowInsecure?: boolean;
};

export type LlmChatResult = {
  text: string;
  model: string;
  inputTokens: number;
  outputTokens: number;
  requestId: string | null;
};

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
