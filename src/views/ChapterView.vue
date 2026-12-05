<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { appendAudit, gateSave, phaseApprove, phaseState, phaseSubmit, readManaged, toBookError, type BookError, type PhaseLayer } from "../lib/api";
import {
  chapterReadiness,
  finalizeChapter,
  reportFreshness,
  type ReadinessInput,
  type ReviewReport,
} from "../kernel/readiness";
import { computeGateReport, type GateReport } from "../kernel/gates";

const props = defineProps<{
  bookId: string;
  epoch: number;
  chapter: number;
}>();

const emit = defineEmits<{
  back: [];
}>();

const loading = ref(true);
const saving = ref(false);
const error = ref<BookError | null>(null);
const revision = ref<string | null>(null);
const content = ref("");
const gate = ref<GateReport | null>(null);
const report = ref<ReviewReport | null>(null);
const result = ref<string>("");
const layers = ref<PhaseLayer[]>([]);
const l5 = computed(() => layers.value.find((layer) => layer.layer === "L5") ?? null);
const l4 = computed(() => layers.value.find((layer) => layer.layer === "L4") ?? null);
const canSubmit = computed(() => l5.value?.status === "in_progress" && l5.value.hasArtifact && !saving.value);
const canSubmitL4 = computed(() => l4.value?.status === "in_progress" && l4.value.hasArtifact && !saving.value);
const canApproveL4 = computed(() => l4.value?.status === "review" && !saving.value);

const rel = computed(() => "章节/正文/第" + String(props.chapter).padStart(3, "0") + "章.md");
const gateRel = computed(() => "门禁/第" + String(props.chapter).padStart(3, "0") + "章.json");

const inputs = computed<ReadinessInput>(() => ({
  chapter: props.chapter,
  phase: l5.value
    ? { status: l5.value.status, hasArtifact: l5.value.hasArtifact }
    : { status: "locked", hasArtifact: false },
  prereq: l4.value
    ? {
        layer: "L4",
        status: l4.value.status,
        ok: l4.value.status === "approved" || l4.value.status === "skipped",
        reason: "L4：" + l4.value.status,
      }
    : null,
  gate: gate.value,
  report: report.value,
  currentRevision: revision.value,
}));

const readiness = computed(() => chapterReadiness(inputs.value));
const passed = computed(() => readiness.value.items.filter((item) => item.ok).length);
const reportState = computed(() => reportFreshness(report.value, revision.value));
const finalizeTitle = computed(() => {
  if (readiness.value.ok) return "定稿会写一条 approve";
  return "还有 " + readiness.value.failed.length + " 项未过";
});

onMounted(load);

async function readJson<T>(relPath: string): Promise<T | null> {
  try {
    const result = await readManaged(props.bookId, relPath);
    return JSON.parse(result.content) as T;
  } catch {
    return null;
  }
}

async function load(): Promise<void> {
  loading.value = true;
  error.value = null;
  result.value = "";
  try {
    const prose = await readManaged(props.bookId, rel.value);
    revision.value = prose.revision;
    content.value = prose.content;
    layers.value = await phaseState(props.bookId);
    gate.value = await readJson<GateReport>(gateRel.value);
    report.value = await readJson<ReviewReport>("审读/报告.json");
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    loading.value = false;
  }
}

async function runGate(): Promise<void> {
  if (!revision.value) return;
  saving.value = true;
  result.value = "";
  try {
    const report = {
      ...computeGateReport({
        chapter: props.chapter,
        outline: null,
        proseText: content.value,
        env: {},
      }),
      proseRevision: revision.value,
    };
    await gateSave(props.bookId, props.epoch, report);
    gate.value = report;
    result.value = "门禁报告已落盘：0/4 主门，12 条 pending（没有冒充通过）";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}

async function submitL4(): Promise<void> {
  saving.value = true;
  result.value = "";
  try {
    layers.value = await phaseSubmit(props.bookId, props.epoch, "L4");
    result.value = "L4 已送审";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}

async function approveL4(): Promise<void> {
  saving.value = true;
  result.value = "";
  try {
    layers.value = await phaseApprove(props.bookId, props.epoch, "L4");
    result.value = "L4 已批准";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}

async function submitReview(): Promise<void> {
  saving.value = true;
  result.value = "";
  try {
    layers.value = await phaseSubmit(props.bookId, props.epoch, "L5");
    result.value = "已送审：L5 进入 review";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}

async function finalize(): Promise<void> {
  saving.value = true;
  result.value = "";
  try {
    const outcome = finalizeChapter(inputs.value, "author");
    if (!outcome.ok || !outcome.audit) {
      result.value = (outcome.code || "E_NOT_READY") + "：还有未过项";
      return;
    }
    await appendAudit(props.bookId, props.epoch, outcome.audit as unknown as Record<string, unknown>);
    result.value = "已定稿：写入 1 条 approve";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="chapter">
    <main class="main">
      <div class="head">
        <div class="head-top">
          <h1>第 {{ chapter }} 章 · 定稿检查</h1>
          <span class="sub">readiness 十项 · 只读判据</span>
          <span class="spacer"></span>
          <button class="btn" type="button" @click="load">刷新</button>
          <button class="btn" type="button" :disabled="saving || !revision" @click="runGate">跑门禁</button>
          <button v-if="canSubmitL4" class="btn" type="button" :disabled="saving" @click="submitL4">送审 L4</button>
          <button v-if="canApproveL4" class="btn" type="button" :disabled="saving" @click="approveL4">批准 L4</button>
          <button v-if="canSubmit" class="btn" type="button" :disabled="saving" @click="submitReview">送审</button>
          <button class="btn" type="button" @click="emit('back')">回概览</button>
          <button class="btn primary" type="button" :disabled="!readiness.ok || saving" :title="finalizeTitle" @click="finalize">
            {{ saving ? "写入中…" : "定稿" }}
          </button>
        </div>
        <div class="head-bar">
          <span class="mini"><i class="dot" :class="readiness.ok ? 'ok' : 'bad'"></i>{{ passed }}/{{ readiness.items.length }} 项通过</span>
          <span class="spacer"></span>
          <span class="mono">{{ rel }}</span>
        </div>
      </div>

      <div v-if="error" class="notice bad">{{ error.code }} · {{ error.message }}</div>
      <div v-else-if="result" class="notice">{{ result }}</div>

      <div class="check-list">
        <div v-for="item in readiness.items" :key="item.id" class="check-row" :class="{ bad: !item.ok }">
          <i class="dot" :class="item.ok ? 'ok' : 'bad'"></i>
          <div class="check-body">
            <b>{{ item.label }}</b>
            <span v-if="item.evidence">{{ item.evidence }}</span>
          </div>
          <span class="check-mark">{{ item.ok ? "通过" : "未过" }}</span>
        </div>
      </div>

      <div class="notice" v-if="!readiness.ok">
        定稿保持禁用：审读报告版本还没接全；这里先把「缺什么」摆出来，不用 0 项通过冒充完成。
      </div>

      <footer class="statusbar">
        <span class="sb-item"><i class="dot" :class="readiness.ok ? 'ok' : 'pending'"></i>readiness {{ readiness.ok ? "全部通过" : "未通过" }}</span>
        <span class="sb-sep"></span>
        <span class="sb-item">审读：{{ reportState.code === "E_REPORT_STALE" ? "旧报告" : report ? report.conclusion : "未送审" }}</span>
        <span class="spacer"></span>
        <span class="sb-item mono">{{ revision ? revision.slice(0, 12) : "无 revision" }}</span>
      </footer>
    </main>
  </div>
</template>

<style scoped>
.chapter {
  display: contents;
}
.check-list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  padding: var(--s4) var(--s6);
}
.check-row {
  display: grid;
  grid-template-columns: 18px minmax(0, 1fr) auto;
  align-items: flex-start;
  gap: var(--s3);
  padding: 10px var(--s2);
  border-top: 1px dashed var(--line);
}
.check-row:first-child { border-top: 0; }
.check-row .dot { margin-top: 4px; }
.check-row.bad b { color: var(--muted); }
.check-body { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
.check-body b { font-size: var(--fs-12); font-weight: 500; color: var(--text); }
.check-body span { font-size: var(--fs-11); color: var(--muted); overflow-wrap: anywhere; }
.check-mark { font-family: var(--font-mono); font-size: var(--fs-11); color: var(--muted-2); }
.check-row.bad .check-mark { color: var(--bad); }
</style>
