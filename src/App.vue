<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { open, save } from "@tauri-apps/plugin-dialog";
import { agentDecide, agentRun, appendAudit, bookActive, contextAssemble, llmChat, llmStream, type AgentTool, type LlmChatArgs, type LlmChatResult, type ToolDecision } from "./lib/api";
import { hydrateConfig } from "./stores/llm";
import { agentLabel, recordOutcome, resetAgentRuntime } from "./stores/agentRuntime";
import { getCurrentWindow } from "@tauri-apps/api/window";
import ShelfView from "./views/ShelfView.vue";
import OverviewView from "./views/OverviewView.vue";
import WritingView from "./views/WritingView.vue";
import ChapterView from "./views/ChapterView.vue";
import SearchPalette from "./views/SearchPalette.vue";
import AgentPanel from "./views/AgentPanel.vue";
import SettingsView from "./views/SettingsView.vue";
import { useOverviewStore } from "./stores/overview";
import {
  appBoot,
  bookCreate,
  bookRecover,
  bookSwitch,
  packExport,
  packImport,
  shelfScan,
  toBookError,
  type ActiveInfo,
  type BookError,
  type BootInfo,
  type ShelfBook,
} from "./lib/api";

export type ViewState = "loading" | "default" | "empty" | "switching" | "switchfail" | "error";

const books = ref<ShelfBook[]>([]);
const shelfRoot = ref("");
const active = ref<ActiveInfo | null>(null);
const selectedId = ref<string | null>(null);
const state = ref<ViewState>("loading");
const error = ref<BookError | null>(null);
const appWindow = getCurrentWindow();
const store = useOverviewStore();
const view = ref<"shelf" | "overview" | "writing" | "chapter">("shelf");
const agentOpen = ref(false);
const settingsOpen = ref(false);
const configWarning = ref<string | null>(null);
const creating = ref(false);
const createError = ref<BookError | null>(null);
const searchOpen = ref(false);
const chapterOverride = ref<number | null>(null);
const chapterNo = computed(() => chapterOverride.value ?? store.data?.chapter ?? 1);

watch(
  state,
  (value) => {
    document.documentElement.dataset.state = value;
  },
  { immediate: true },
);

function onGlobalKey(event: KeyboardEvent): void {
  if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
    event.preventDefault();
    searchOpen.value = true;
  }
}

onBeforeUnmount(() => {
  delete document.documentElement.dataset.state;
  window.removeEventListener("keydown", onGlobalKey);
});

onMounted(async () => {
  window.addEventListener("keydown", onGlobalKey);
  // 配置在启动时读一次：读坏了后端会给默认值，这里只把原因留给界面。
  try {
    configWarning.value = await hydrateConfig();
  } catch {
    configWarning.value = "配置读取失败，暂用默认值";
  }
  // Agent 网关的唯一运行时入口：调试台与后续 worker 都从这里进来。
  (window as unknown as Record<string, unknown>).__novalAgentTool = runAgentTool;
  (window as unknown as Record<string, unknown>).__novalContext = contextAssemble;
  (window as unknown as Record<string, unknown>).__novalAgentRun = agentRun;
  // 流式探针：把增量打成数组交给调试台。
  (window as unknown as Record<string, unknown>).__novalStream = async (args: LlmChatArgs) => {
    const chunks: string[] = [];
    const summary = await llmStream(args, (e) => {
      if (e.kind === "text") chunks.push(e.text);
    });
    return { chunks, summary };
  };
  // 连通探针：只在调试台用；真实密钥由调用方传入，不落盘。
  (window as unknown as Record<string, unknown>).__novalChat = (
    id: LlmChatArgs["provider"],
    baseUrl: string,
    apiKey: string,
    model: string,
  ): Promise<LlmChatResult> =>
    llmChat({
      provider: id,
      baseUrl,
      apiKey,
      model,
      messages: [{ role: "user", content: "Reply exactly: OK" }],
      maxTokens: 32,
      allowInsecure: true,
    });
  try {
    const boot: BootInfo = await appBoot();
    books.value = boot.books;
    shelfRoot.value = boot.shelfRoot;
    active.value = boot.active;
    selectedId.value = boot.active?.id ?? boot.books[0]?.id ?? null;
    state.value = boot.books.length ? "default" : "empty";

  } catch (e) {
    error.value = toBookError(e);
    state.value = "error";
  }
});

async function openBook(id: string): Promise<void> {
  if (state.value === "switching") return;
  const book = books.value.find((item) => item.id === id);
  if (!book || !book.hasManifest) return;
  state.value = "switching";
  try {
    active.value = await bookSwitch(id);
    resetAgentRuntime(active.value.epoch);
    await bookRecover();
    selectedId.value = id;
    state.value = "default";
    view.value = "overview";
    void store.load();
  } catch (e) {
    error.value = toBookError(e);
    state.value = "switchfail";
  }
}

async function createBook(title: string): Promise<void> {
  if (creating.value) return;
  creating.value = true;
  createError.value = null;
  try {
    const info = await bookCreate(title);
    books.value = await shelfScan();
    active.value = info;
    selectedId.value = info.id;
    state.value = "default";
    view.value = "overview";
    await store.load();
  } catch (e) {
    createError.value = toBookError(e);
  } finally {
    creating.value = false;
  }
}

function clearCreateError(): void {
  createError.value = null;
}


/** Agent 的唯一入口：网关判权 → 编排判定 → 拒绝也留审计。 */
async function runAgentTool(tool: AgentTool, path?: string, write = false): Promise<ToolDecision> {
  const activeBook = active.value;
  const current = activeBook ? (await bookActive())?.epoch ?? 0 : 0;
  // 裁决在后端：前端只提交「谁、什么工具、哪条路径」。
  const decision = await agentDecide({ actor: "agent", tool, path });
  if (activeBook) {
    await recordOutcome(decision.allowed, current, tool);
  }
  if (!decision.allowed && activeBook) {
    try {
      await appendAudit(activeBook.id, activeBook.epoch, {
        action: "reject",
        actor: "agent",
        kind: "tool",
        layer: tool,
        reason: decision.message ?? "被拒",
        at: Date.now(),
      });
    } catch {
      // 没有活动书时无法落审计：不吞掉原错误，只放弃这条记录。
    }
  }
  void write;
  return decision;
}

async function importPack(): Promise<void> {
  const picked = await open({ multiple: false, filters: [{ name: "Noval 书包", extensions: ["zip"] }] });
  if (!picked || Array.isArray(picked)) return;
  try {
    await packImport(picked);
    books.value = await shelfScan();
    state.value = books.value.length ? "default" : "empty";
  } catch (e) {
    error.value = toBookError(e);
    state.value = "error";
  }
}

async function exportPack(): Promise<void> {
  if (!active.value) return;
  const path = await save({ defaultPath: active.value.title + ".noval.zip", filters: [{ name: "Noval 书包", extensions: ["zip"] }] });
  if (!path) return;
  try {
    await packExport(path);
  } catch (e) {
    error.value = toBookError(e);
    state.value = "error";
  }
}

function openSearchHit(chapter: number): void {
  chapterOverride.value = chapter;
  searchOpen.value = false;
  view.value = "chapter";
}

function minimizeWindow(): void {
  void appWindow.minimize();
}

function toggleMaximize(): void {
  void appWindow.toggleMaximize();
}

function closeWindow(): void {
  void appWindow.close();
}

async function chooseShelfRoot(): Promise<void> {
  try {
    const picked = await open({ directory: true, multiple: false, title: "选择书架目录" });
    if (!picked || Array.isArray(picked)) return;
    const boot: BootInfo = await appBoot(picked);
    books.value = boot.books;
    shelfRoot.value = boot.shelfRoot;
    active.value = boot.active;
    selectedId.value = boot.books[0]?.id ?? null;
    state.value = boot.books.length ? "default" : "empty";
  } catch (e) {
    error.value = toBookError(e);
    state.value = "error";
  }
}

const overviewState = computed<"loading" | "ready" | "empty" | "error">(() => {
  if (store.loading && !store.data) return "loading";
  if (store.error && !store.data) return "error";
  if (store.data && store.data.progress.chapters === 0) return "empty";
  return "ready";
});

function openOverview(): void {
  if (!active.value) return;
  view.value = "overview";
  void store.load();
}

function openWriting(): void {
  if (!active.value || !store.data || store.data.chapter <= 0) return;
  view.value = "writing";
}

function openChapter(): void {
  if (!active.value || !store.data || store.data.chapter <= 0) return;
  view.value = "chapter";
}

function backToOverview(): void {
  view.value = "overview";
  void store.load();
}

function selectBook(id: string): void {
  selectedId.value = id;
}

function retrySwitch(): void {
  if (selectedId.value) void openBook(selectedId.value);
}

function toggleTheme(): void {
  const root = document.documentElement;
  const next = root.dataset.theme === "light" ? "dark" : "light";
  root.dataset.theme = next;
  try {
    localStorage.setItem("noval:theme", next);
  } catch {
    /* 无痕模式：只改当前窗口 */
  }
}
</script>

<template>
  <div class="app" :class="{ 'is-agent-open': agentOpen }">
    <header class="titlebar" data-tauri-drag-region>
      <div class="brand">
        <svg class="i"><use href="/icons.svg#i-logo" /></svg>
        <span class="brand-name">Noval Studio</span>
      </div>
      <div class="crumb">
        <b>{{ view === "shelf" ? "书架" : view === "overview" ? "概览" : view === "writing" ? "写作" : "单章" }}</b>
        <span class="sep">›</span>
        <span>本机</span>
        <span class="sep">›</span>
        <span class="num">{{ shelfRoot || "…" }}</span>
      </div>
      <div class="title-spacer"></div>
      <div class="win-controls">
        <button type="button" aria-label="最小化" @click="minimizeWindow"><svg class="i"><use href="/icons.svg#i-minus" /></svg></button>
        <button type="button" aria-label="最大化" @click="toggleMaximize"><svg class="i"><use href="/icons.svg#i-file" /></svg></button>
        <button class="close" type="button" aria-label="关闭" @click="closeWindow"><svg class="i"><use href="/icons.svg#i-x" /></svg></button>
      </div>
      <div class="title-tools">
        <button class="icon-btn" type="button" title="搜索" @click="searchOpen = true">
          <svg class="i"><use href="/icons.svg#i-search" /></svg>
        </button>
        <span v-if="agentLabel()" class="agent-chip">{{ agentLabel() }}</span>
        <button class="icon-btn" type="button" title="切换主题" @click="toggleTheme">
          <svg class="i"><use href="/icons.svg#i-moon" /></svg>
        </button>
        <button class="icon-btn" type="button" title="设置" aria-label="设置" @click="settingsOpen = true">
          <svg class="i"><use href="/icons.svg#i-settings" /></svg>
        </button>
      </div>
    </header>

    <p v-if="configWarning" class="config-warning">{{ configWarning }}（已在设置里用默认值继续）</p>

    <nav class="rail" aria-label="模块">
      <button class="rail-item" :class="{ 'is-on': view === 'shelf' }" type="button" :aria-current="view === 'shelf' ? 'page' : undefined" aria-label="书架" title="书架" @click="view = 'shelf'">
        <svg class="i"><use href="/icons.svg#i-folder" /></svg>
      </button>
      <button class="rail-item" :class="{ 'is-on': view === 'overview' }" type="button" :aria-current="view === 'overview' ? 'page' : undefined" aria-label="概览" title="概览" :disabled="!active" @click="openOverview">
        <svg class="i"><use href="/icons.svg#i-overview" /></svg>
      </button>
      <button class="rail-item" :class="{ 'is-on': view === 'writing' }" type="button" :aria-current="view === 'writing' ? 'page' : undefined" aria-label="写作" title="写作" :disabled="!active" @click="openWriting">
        <svg class="i"><use href="/icons.svg#i-writing" /></svg>
      </button>
      <button class="rail-item" :class="{ 'is-on': view === 'chapter' }" type="button" :aria-current="view === 'chapter' ? 'page' : undefined" aria-label="单章" title="单章" :disabled="!active" @click="openChapter">
        <svg class="i"><use href="/icons.svg#i-flow" /></svg>
      </button>
      <div class="rail-sep"></div>
      <button
        class="rail-item"
        :class="{ 'is-on': agentOpen }"
        type="button"
        :aria-current="agentOpen ? 'page' : undefined"
        aria-label="Agent"
        title="Agent 面板"
        :disabled="!active"
        @click="agentOpen = !agentOpen"
      >
        <svg class="i"><use href="/icons.svg#i-flow" /></svg>
      </button>
      <div class="rail-spacer"></div>
      <button class="rail-item" type="button" aria-label="设置" title="设置" @click="settingsOpen = true">
        <svg class="i"><use href="/icons.svg#i-settings" /></svg>
      </button>
    </nav>

    <ShelfView
      v-if="view === 'shelf'"
      :books="books"
      :shelf-root="shelfRoot"
      :active="active"
      :selected-id="selectedId"
      :state="state"
      :error="error"
      :creating="creating"
      :create-error="createError"
      @select="selectBook"
      @open="openBook"
      @create-book="createBook"
      @import-pack="importPack"
      @export-pack="exportPack"
      @open-create="clearCreateError"
      @close-create="clearCreateError"
      @choose-root="chooseShelfRoot"
      @retry="retrySwitch"
    />
    <OverviewView
      v-else-if="view === 'overview'"
      :data="store.data"
      :state="overviewState"
      :error="store.error"
      @back="view = 'shelf'"
      @write="openWriting"
    />
    <WritingView
      v-else-if="view === 'writing' && active"
      :book-id="active.id"
      :epoch="active.epoch"
      :chapter="chapterNo"
      @back="backToOverview"
      @saved="store.load()"
    />
    <AgentPanel v-if="agentOpen && active" :book-id="active.id" :chapter="chapterNo" class="agent-slot" />
    <SettingsView v-if="settingsOpen" @close="settingsOpen = false" />
    <ChapterView
      v-else-if="view === 'chapter' && active"
      :book-id="active.id"
      :epoch="active.epoch"
      :chapter="chapterNo"
      @back="backToOverview"
    />
  </div>

  <SearchPalette v-if="searchOpen" @close="searchOpen = false" @select="openSearchHit" />
</template>

<style>
.agent-chip {
  max-width: 220px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  padding: 2px 8px;
  border: 1px solid var(--warn, #d9a441);
  border-radius: 999px;
  color: var(--warn, #d9a441);
  font-size: var(--fs-10, 10px);
}

/* 网格的 1fr 默认 min-width:auto，主区内容会把整行撑出窗口；
   这里把主列改成 minmax(0,1fr)，窄窗口才真正收得住。 */
.app { grid-template-columns: var(--w-rail) auto minmax(0, 1fr) auto; }

.agent-slot { min-width: 0; }

.config-warning {
  grid-column: 1 / -1;
  margin: 0;
  padding: 4px 12px;
  border-bottom: 1px solid var(--line);
  background: var(--bg-deep);
  color: var(--muted);
  font-size: var(--fs-11);
}

/* 面板打开时给主区留出位置，避免被浮层盖住内容。 */
.app.is-agent-open .main { padding-right: 360px; }
.main { min-width: 0; }

/* 标题栏右侧固定：窄窗口时路径先让位，按钮不跟着被挤出视口。 */
.titlebar { position: relative; }
.crumb { flex: 1 1 auto; overflow: hidden; }
.crumb .num { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.title-tools {
  position: absolute;
  right: 132px;
  top: 0;
  height: 100%;
  align-items: center;
  flex: none;
}
.win-controls {
  position: absolute;
  right: 0;
  top: 0;
  height: 100%;
}
</style>
