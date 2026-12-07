<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { bookRollback, bookVersions, readManaged, writeManaged, toBookError, type BookError } from "../lib/api";
import { gateCompute } from "../lib/api";
import { gateFreshness, type GateReport } from "../kernel/gates";

const props = defineProps<{
  bookId: string;
  epoch: number;
  chapter: number;
}>();

const emit = defineEmits<{
  back: [];
  saved: [];
}>();

const rel = computed(() => "章节/正文/第" + String(props.chapter).padStart(3, "0") + "章.md");
const content = ref("");
const revision = ref<string | null>(null);
const versions = ref<string[]>([]);
const rollbackMsg = ref("");
const loading = ref(true);
const saving = ref(false);
const dirty = ref(false);
const conflict = ref(false);
const error = ref<BookError | null>(null);
const gate = ref<GateReport | null>(null);
const gateStale = ref(false);

const words = computed(() => content.value.replace(/\s/g, "").length);
const gateLabel = computed(() => {
  if (!gate.value) return "门禁未跑";
  const fresh = gateFreshness(gate.value, revision.value ?? "");
  if (gateStale.value || !fresh.ok) return "门禁 stale · 保存后需重跑";
  return "门禁 " + gate.value.summary.mainGatesPassed + "/4 · 待跑 " + gate.value.gates.flatMap((item) => item.items).filter((item) => item.verdict === "pending").length + " 条";
});

onMounted(() => {
  void load();
  void loadVersions();
});

async function load(): Promise<void> {
  loading.value = true;
  error.value = null;
  conflict.value = false;
  try {
    const result = await readManaged(props.bookId, rel.value);
    content.value = result.content;
    revision.value = result.revision;
    dirty.value = false;
    gate.value = null;
    gateStale.value = false;
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    loading.value = false;
  }
}

function onInput(): void {
  dirty.value = true;
  if (gate.value) gateStale.value = true;
}

function shortVersion(version: string): string {
  const [layer, hash] = version.split("/");
  return layer + "·" + hash.slice(0, 6);
}

async function loadVersions(): Promise<void> {
  try {
    versions.value = await bookVersions();
  } catch {
    versions.value = [];
  }
}

async function rollback(version: string): Promise<void> {
  if (!revision.value) return;
  const [layer, name] = version.split("/");
  try {
    await bookRollback({
      bookId: props.bookId,
      epoch: props.epoch,
      layer,
      version: name,
      rel: rel.value,
      baseRevision: revision.value,
    });
    rollbackMsg.value = "已回滚到 " + version + "（旧快照保留）";
    await load();
    await loadVersions();
    emit("saved");
  } catch (e) {
    error.value = toBookError(e);
  }
}

async function save(force = false): Promise<void> {
  saving.value = true;
  error.value = null;
  try {
    const result = await writeManaged(
      props.bookId,
      rel.value,
      content.value,
      revision.value,
      props.epoch,
      force,
    );
    revision.value = result.revision;
    dirty.value = false;
    conflict.value = false;
    // 门禁判定在后端：前端只提交正文与版本。
    const computed = await gateCompute({
      chapter: props.chapter,
      outline: null,
      proseText: content.value,
      env: {},
    });
    gate.value = { ...computed, proseRevision: result.revision };
    gateStale.value = false;
    void loadVersions();
    emit("saved");
  } catch (e) {
    const failure = toBookError(e);
    if (failure.code === "E_CONFLICT") {
      conflict.value = true;
    } else {
      error.value = failure;
    }
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="writing">
    <main class="main">
      <div class="head">
        <div class="head-top">
          <h1>第 {{ chapter }} 章</h1>
          <span class="sub">正文章节 · {{ words }} 字</span>
          <span class="spacer"></span>
          <span v-if="dirty" class="chip warn">未保存</span>
          <button class="btn" type="button" @click="emit('back')">回概览</button>
          <button class="btn primary" type="button" :disabled="saving || !dirty" @click="save(false)">
            {{ saving ? "保存中…" : "保存" }}
          </button>
        </div>
        <div class="head-bar">
          <span class="mini"><i class="dot" :class="dirty ? 'warn' : 'ok'"></i>{{ dirty ? "有未保存修改" : "已同步" }}</span>
          <span class="spacer"></span>
          <span class="mono">{{ rel }}</span>
        </div>
      </div>

      <div v-if="conflict" class="conflict" role="alert">
        <div>
          <b>正文已被外部修改（E_CONFLICT）</b>
          <p>磁盘上是另一个版本。载入它，或者用你的版本覆盖（覆盖仍以当前磁盘 revision 为基线再走一次 CAS）。</p>
        </div>
        <button class="btn sm" type="button" @click="load">载入磁盘版本</button>
        <button class="btn sm" type="button" :disabled="saving" @click="save(true)">以我的版本覆盖</button>
        <button class="icon-btn" type="button" aria-label="先放着" @click="conflict = false">×</button>
      </div>

      <div v-if="error" class="conflict" role="alert">
        <div>
          <b>{{ error.code }}</b>
          <p>{{ error.message }}</p>
        </div>
        <button class="btn sm" type="button" @click="load">重试</button>
      </div>

      <div v-if="loading" class="editor-empty">正在读正文…</div>
      <textarea
        v-else
        v-model="content"
        class="editor-prose"
        spellcheck="false"
        aria-label="正文（Markdown）"
        @input="onInput"
      ></textarea>

      <footer class="statusbar">
        <span class="sb-item"><i class="dot" :class="gateStale ? 'warn' : 'pending'"></i>{{ gateLabel }}</span>
        <span class="sb-sep"></span>
        <span class="sb-item">正文是 Markdown；保存带 revision</span>
        <span class="sb-sep"></span>
        <span class="sb-item">版本 {{ versions.length }}</span>
        <button
          v-for="version in versions.slice(-3)"
          :key="version"
          class="btn sm"
          type="button"
          :title="'回滚到 ' + version"
          @click="rollback(version)"
        >
          回滚 {{ shortVersion(version) }}
        </button>
        <span v-if="rollbackMsg" class="sb-item">{{ rollbackMsg }}</span>
        <span class="spacer"></span>
        <span class="sb-item mono">{{ words }} 字</span>
      </footer>
    </main>
  </div>
</template>

<style scoped>
.writing {
  display: contents;
}
.editor-prose {
  flex: 1;
  min-height: 0;
  width: 100%;
  margin: 0;
  padding: var(--s8) var(--s10);
  border: 0;
  outline: 0;
  resize: none;
  background: var(--bg);
  color: var(--text);
  font: var(--fs-16) / 1.9 var(--font-serif);
  tab-size: 2;
}
.editor-prose:focus-visible {
  outline: none;
}
.conflict {
  display: flex;
  align-items: flex-start;
  gap: var(--s3);
  margin: var(--s3) var(--s5) 0;
  padding: var(--s3) var(--s4);
  border: 1px solid var(--bad-line);
  border-left: 2px solid var(--bad);
  border-radius: 0 var(--r-sm) var(--r-sm) 0;
  background: var(--bad-dim);
}
.conflict b { font-size: var(--fs-12); color: var(--text); }
.conflict p { margin: 3px 0 0; font-size: var(--fs-11); line-height: 1.65; color: var(--muted); }
.editor-empty {
  flex: 1;
  display: grid;
  place-items: center;
  color: var(--muted);
  font-size: var(--fs-13);
}
</style>
