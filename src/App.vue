<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import ShelfView from "./views/ShelfView.vue";
import {
  appBoot,
  bookSwitch,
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

watch(
  state,
  (value) => {
    document.documentElement.dataset.state = value;
  },
  { immediate: true },
);

onBeforeUnmount(() => {
  delete document.documentElement.dataset.state;
});

onMounted(async () => {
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
    selectedId.value = id;
    state.value = "default";
  } catch (e) {
    error.value = toBookError(e);
    state.value = "switchfail";
  }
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
  <div class="app">
    <header class="titlebar" data-tauri-drag-region>
      <div class="brand">
        <svg class="i"><use href="/icons.svg#i-logo" /></svg>
        <span class="brand-name">Noval Studio</span>
      </div>
      <div class="crumb">
        <b>书架</b>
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
        <button class="icon-btn" type="button" title="搜索（批 6 接入）" disabled>
          <svg class="i"><use href="/icons.svg#i-search" /></svg>
        </button>
        <button class="icon-btn" type="button" title="切换主题" @click="toggleTheme">
          <svg class="i"><use href="/icons.svg#i-moon" /></svg>
        </button>
        <button class="icon-btn" type="button" title="设置（批 8 接入）" disabled>
          <svg class="i"><use href="/icons.svg#i-settings" /></svg>
        </button>
      </div>
    </header>

    <nav class="rail" aria-label="模块">
      <button class="rail-item is-on" type="button" aria-current="page" aria-label="书架" title="书架">
        <svg class="i"><use href="/icons.svg#i-folder" /></svg>
      </button>
      <button class="rail-item" type="button" aria-label="概览" title="概览（批 3 接入）" disabled>
        <svg class="i"><use href="/icons.svg#i-overview" /></svg>
      </button>
      <button class="rail-item" type="button" aria-label="写作" title="写作（批 4 接入）" disabled>
        <svg class="i"><use href="/icons.svg#i-writing" /></svg>
      </button>
      <button class="rail-item" type="button" aria-label="单章" title="单章（批 4 接入）" disabled>
        <svg class="i"><use href="/icons.svg#i-flow" /></svg>
      </button>
      <div class="rail-sep"></div>
      <div class="rail-spacer"></div>
      <button class="rail-item" type="button" aria-label="设置" title="设置（批 8 接入）" disabled>
        <svg class="i"><use href="/icons.svg#i-settings" /></svg>
      </button>
    </nav>

    <ShelfView
      :books="books"
      :shelf-root="shelfRoot"
      :active="active"
      :selected-id="selectedId"
      :state="state"
      :error="error"
      @select="selectBook"
      @open="openBook"
      @choose-root="chooseShelfRoot"
      @retry="retrySwitch"
    />
  </div>
</template>

<style>
/* 网格的 1fr 默认 min-width:auto，主区内容会把整行撑出窗口；
   这里把主列改成 minmax(0,1fr)，窄窗口才真正收得住。 */
.app { grid-template-columns: var(--w-rail) auto minmax(0, 1fr) auto; }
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
