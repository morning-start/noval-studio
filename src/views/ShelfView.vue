<script setup lang="ts">
import { computed, ref } from "vue";
import type { ActiveInfo, BookError, ShelfBook } from "../lib/api";

type ViewState = "loading" | "default" | "empty" | "switching" | "switchfail" | "error";

const props = defineProps<{
  books: ShelfBook[];
  shelfRoot: string;
  active: ActiveInfo | null;
  selectedId: string | null;
  state: ViewState;
  error: BookError | null;
  creating: boolean;
  createError: BookError | null;
}>();

const emit = defineEmits<{
  select: [id: string];
  open: [id: string];
  retry: [];
  "choose-root": [];
  "create-book": [title: string];
  "open-create": [];
  "close-create": [];
  "import-pack": [];
  "export-pack": [];
}>();

const createOpen = ref(false);
const newTitle = ref("");

function openCreate(): void {
  newTitle.value = "";
  createOpen.value = true;
  emit("open-create");
}

function closeCreate(): void {
  createOpen.value = false;
  emit("close-create");
}

function submitCreate(): void {
  const title = newTitle.value.trim();
  if (!title || props.creating) return;
  emit("create-book", title);
}

const selected = computed(() => props.books.find((book) => book.id === props.selectedId) ?? null);

function cover(name: string): string {
  return name.slice(0, 1) || "书";
}

function pathOf(book: ShelfBook): string {
  return props.shelfRoot + "\\" + book.id;
}

function openBook(book: ShelfBook): void {
  if (!book.hasManifest) return;
  emit("open", book.id);
}
</script>

<template>
  <main class="main">
    <div class="head">
      <div class="head-top">
        <h1>书架</h1>
        <span class="sub">
          本机 ·
          <span class="only-full">
            {{ books.length }} 本<span v-if="active"> · 活动书 {{ active.title }}</span>
          </span>
          <span class="only-empty">0 本 · 还没有开书</span>
          <span class="only-switch">{{ books.length }} 本 · 正在切书</span>
        </span>
        <span class="spacer"></span>
        <button class="btn" type="button" @click="emit('choose-root')">选择目录</button>
        <button class="btn" type="button" @click="emit('import-pack')">导入书包</button>
        <button class="btn primary" type="button" @click="openCreate">新建书</button>
      </div>
      <div class="head-bar">
        <span class="only-full">
          <span class="mini"><i class="dot ok"></i>可写 <b>{{ books.filter((book) => book.hasManifest).length }}</b></span>
          <span class="mini"><i class="dot pending"></i>缺清单 {{ books.filter((book) => !book.hasManifest).length }}</span>
        </span>
        <span class="only-empty"><i class="dot pending"></i>空书架 · 新建或导入都会落在这个目录</span>
        <span class="only-switch"><i class="dot warn"></i>切书会先等在途写入结束</span>
        <span class="spacer"></span>
        <span class="mono">{{ shelfRoot || "正在确定书架…" }}</span>
      </div>
    </div>

    <div class="sh-scroll">
      <div v-if="state === 'error'" class="sh-err" role="alert" style="display: flex">
        <svg class="i"><use href="/icons.svg#i-x" /></svg>
        <div class="sh-err-b">
          <b>书架打不开 · <span class="code">{{ error?.code ?? "E_IO" }}</span></b>
          <p>{{ error?.message ?? "未知错误" }}</p>
        </div>
      </div>

      <div v-if="state === 'switching'" class="sh-switch" role="status">
        <svg class="i"><use href="/icons.svg#i-undo" /></svg>
        <div>
          <b>正在切书</b>
          <ol>
            <li class="is-done"><span class="n">1</span>等在途写入结束</li>
            <li><span class="n">2</span>epoch +1 · 旧请求失效</li>
            <li><span class="n">3</span>绑定活动书 · 各屏重取</li>
          </ol>
        </div>
        <span class="chip mute">≤ 1s</span>
      </div>

      <div v-if="state === 'switchfail'" class="sh-fail" role="alert">
        <svg class="i"><use href="/icons.svg#i-x" /></svg>
        <div>
          <b>切书失败<template v-if="selected"> · {{ selected.name }}</template></b>
          <p>{{ error?.message ?? "目标书打不开" }}。活动书没有变，指针没有停在中间态。</p>
        </div>
        <span class="spacer"></span>
        <button class="btn sm" type="button" @click="emit('retry')">再试一次</button>
      </div>

      <div v-if="state === 'loading'" class="sh-empty" style="display: flex">
        <span class="ico"><svg class="i"><use href="/icons.svg#i-folder" /></svg></span>
        <h2>正在扫描书架</h2>
        <p>扫描只读目录，不改任何文件。</p>
      </div>

      <div v-else-if="books.length" class="sh-list">
        <button
          v-for="book in books"
          :key="book.id"
          class="sh-row"
          :class="{ 'is-active': active?.id === book.id }"
          type="button"
          :aria-current="book.id === selectedId"
          @click="emit('select', book.id)"
          @dblclick="openBook(book)"
        >
          <span class="sh-cover">{{ cover(book.name) }}</span>
          <span class="sh-meta">
            <span class="sh-name">
              <span class="nm">{{ book.name }}</span>
              <span v-if="active?.id === book.id" class="chip brass">当前</span>
              <span v-if="!book.hasManifest" class="chip mute">旧稿</span>
            </span>
            <span class="sh-sub">{{ book.hasManifest ? "noval-book.json · 通过" : "缺 noval-book.json · 只读" }}</span>
          </span>
          <span class="sh-prog no-bar">
            <span class="bar"></span>
            <span>{{ book.words ? book.words.toLocaleString() + " 字" : "字数待扫描" }}</span>
          </span>
          <span class="sh-st"><i class="dot" :class="book.hasManifest ? 'ok' : 'pending'"></i>{{ book.hasManifest ? "可写" : "只读" }}</span>
          <span class="sh-st">{{ book.chapterCount ? book.chapterCount + " 章" : "章数待扫描" }}</span>
          <span class="sh-go"><svg class="i"><use href="/icons.svg#i-chevron-right" /></svg></span>
        </button>
      </div>

      <div v-else class="sh-empty">
        <span class="ico"><svg class="i"><use href="/icons.svg#i-folder" /></svg></span>
        <h2>书架是空的</h2>
        <p>新建一本书会落下清单和约定目录；导入则把已有的书包搬进来。两条路都不需要先建文件夹。</p>
        <div class="sh-act">
          <button class="btn" type="button" @click="emit('choose-root')">选择目录</button>
          <button class="btn" type="button" @click="emit('import-pack')">导入书包</button>
          <button class="btn primary" type="button" @click="openCreate">新建书</button>
        </div>
        <p class="sh-note">书架目录：{{ shelfRoot || "…" }}<br />新建与导入在批 7 接入；「选择目录」本次运行生效，重启回默认目录。</p>
      </div>
    </div>
  </main>

  <aside class="inspector">
    <div class="inspect-body">
      <section v-if="selected" class="sect">
        <h2 class="sh-title">{{ selected.name }}</h2>
        <p class="sh-title-sub">{{ pathOf(selected) }}</p>
        <div class="sh-acts">
          <button class="btn primary" type="button" :disabled="!selected.hasManifest || state === 'switching'" @click="openBook(selected)">
            {{ !selected.hasManifest ? "缺清单，只读" : "打开这本书" }}
          </button>
          <button class="btn" type="button" @click="emit('export-pack')">导出书包</button>
        </div>
        <p class="sh-hint">
          打开 = 切书。切书会先等在途写入结束，另一本不会被动到；失败时活动书不变。
        </p>
      </section>

      <section v-if="selected" class="sect">
        <div class="sect-head"><h3>清单</h3></div>
        <p class="sh-hint" style="margin-top: 0">
          {{ selected.hasManifest ? "noval-book.json · 通过" : "缺失 · 目录里有正文，没有清单" }}
        </p>
        <p class="sh-hint">
          {{ selected.chapterCount ? selected.chapterCount + " 章" : "章数与字数在批 3 扫描" }}
        </p>
      </section>

      <section v-if="selected" class="sect">
        <div class="sect-head"><h3>这本书</h3></div>
        <p class="sh-hint" style="margin-top: 0">
          id：{{ selected.id }}<br />
          状态：{{ selected.status }}<br />
          revision：{{ selected.revision ?? "—" }}
        </p>
      </section>

      <section v-if="state === 'switching'" class="sect sh-switch-card">
        <div class="sect-head"><h3>正在切书</h3></div>
        <p class="sh-hint" style="margin-top: 0">
          写请求会阻塞到绑定完成；旧 epoch 的请求返回 E_SWITCHING，不落盘。
        </p>
      </section>

      <section v-if="state === 'switchfail'" class="sect sh-fail-card">
        <div class="sect-head"><h3>切书失败</h3></div>
        <p class="sh-hint" style="margin-top: 0">
          {{ error?.code ?? "E_NO_BOOK" }} · {{ error?.message ?? "目标书打不开" }}
        </p>
        <p class="sh-hint">活动书仍是 {{ active?.title ?? "—" }}；没有中间态指针。</p>
      </section>

      <section v-if="!selected" class="sect">
        <p class="sh-hint">左边选一本书，这里显示清单与操作。</p>
      </section>
    </div>
  </aside>

  <div v-if="createOpen" class="create-mask" @click.self="closeCreate">
    <div class="create-modal" role="dialog" aria-modal="true" aria-labelledby="create-title">
      <div class="create-head">
        <h3 id="create-title">新建一本书</h3>
        <button class="icon-btn" type="button" aria-label="关闭" @click="closeCreate">×</button>
      </div>
      <p class="create-note">只创建空书：清单 + 标准目录，不写正文或示例。</p>
      <input
        v-model="newTitle"
        class="create-input"
        maxlength="60"
        placeholder="书名"
        spellcheck="false"
        autofocus
        @keyup.enter="submitCreate"
      />
      <p v-if="createError" class="create-err" role="alert">{{ createError.code }} · {{ createError.message }}</p>
      <div class="create-actions">
        <button class="btn" type="button" @click="closeCreate">取消</button>
        <button class="btn primary" type="button" :disabled="creating || !newTitle.trim()" @click="submitCreate">
          {{ creating ? "创建中…" : "创建" }}
        </button>
      </div>
    </div>
  </div>

  <footer class="statusbar">
    <span class="sb-item"><i class="dot ok"></i>本地</span>
    <span class="sb-sep"></span>
    <span class="sb-item sb-book">活动书 <b>{{ active?.title ?? "—" }}</b></span>
    <span class="sb-item sb-sel">选中 <b>{{ selected?.name ?? "—" }}</b></span>
    <span class="sb-item only-switch"><i class="dot warn"></i>正在切书</span>
    <span class="sb-item only-fail"><i class="dot bad"></i>切书失败</span>
    <span class="sb-item only-empty">空书架</span>
    <span class="spacer"></span>
    <span class="sb-item mono">{{ books.length }} 本</span>
  </footer>
</template>

<style scoped>
.create-mask {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: rgba(0, 0, 0, 0.55);
}
.create-modal {
  width: min(460px, 92vw);
  display: flex;
  flex-direction: column;
  gap: var(--s3);
  padding: var(--s5);
  background: var(--surface);
  border: 1px solid var(--line-2);
  border-radius: var(--r-md);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
}
.create-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.create-head h3 {
  margin: 0;
  font-family: var(--font-serif);
  font-size: var(--fs-18);
  font-weight: 600;
}
.create-note {
  margin: 0;
  font-size: var(--fs-11);
  color: var(--muted);
}
.create-input {
  height: 38px;
  padding: 0 var(--s3);
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--bg-deep);
  color: var(--text);
  font-size: var(--fs-14);
}
.create-err {
  margin: 0;
  font-size: var(--fs-11);
  color: var(--bad);
  overflow-wrap: anywhere;
}
.create-actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--s2);
}
</style>