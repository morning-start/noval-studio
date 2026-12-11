<script setup lang="ts">
import { computed, onMounted, reactive, ref, watch } from "vue";
import { appendAudit, gateSave, phaseApprove, phaseState, phaseSubmit, readManaged, reviewSave, toBookError, type BookError, type PhaseLayer } from "../lib/api";
import { reportFreshness, type ReadinessInput, type ReviewReport } from "../kernel/readiness";
import { gateCompute, readinessCheck, readinessFinalize, type ReadinessResult } from "../lib/api";
import type { GateEnv, GateReport, Outline } from "../kernel/gates";
import { parseOutlineMarkdown } from "../kernel/outline";
import { validatorsRun } from "../lib/api";
import type { BannedTable, Citation, StyleBaseline, WorldGraph } from "../kernel/gates/validators";
import { reviewParse, type ReviewImportOut } from "../lib/api";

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
const outline = ref<Outline | null>(null);
const banned = ref<BannedTable | null>(null);
const citations = ref<Citation[] | null>(null);
const world = ref<WorldGraph | null>(null);
const styleBaseline = ref<StyleBaseline | null>(null);
const prevExists = ref(false);
const cognitionConfirmed = ref(false);
const gate = ref<GateReport | null>(null);
const report = ref<ReviewReport | null>(null);
const result = ref<string>("");
const finalized = ref(false);
const layers = ref<PhaseLayer[]>([]);
const importOpen = ref(false);
const importText = ref("");
const importError = ref("");
// 结构化输入：字段只是 JSON 的另一种写法，判定仍在后端（review_parse）。
// 「高级」开关保留直接编辑 JSON 的能力，两种模式共用同一条校验路径。
const importRaw = ref(false);
const importForm = reactive({
  conclusion: "pass" as "pass" | "fail",
  from: 1,
  to: 1,
  revisionsText: "",
});
const formJson = computed(() =>
  JSON.stringify({
    conclusion: importForm.conclusion,
    scope: { from: Number(importForm.from) || 0, to: Number(importForm.to) || 0 },
    revisions: importForm.revisionsText
      .split(/[,，\s]+/)
      .map((item) => item.trim())
      .filter(Boolean),
  }),
);
// 审读报告解析在后端：这里只保留最近一次解析结果。
const importPreview = ref<{ ok: true; value: ReviewImportOut } | { ok: false; error: string } | null>(null);
watch(importText, async (text) => {
  if (!text.trim()) {
    importPreview.value = null;
    return;
  }
  try {
    const value = await reviewParse(text, revision.value);
    importPreview.value = { ok: true, value };
  } catch (e) {
    importPreview.value = { ok: false, error: (e as { message?: string })?.message ?? "解析失败" };
  }
});
// 表单模式把字段拼成 JSON 喂给同一条解析路径；原始模式由用户直接写。
watch([importRaw, formJson], () => {
  if (!importRaw.value) importText.value = formJson.value;
});

// 这些计算属性只读后端给的解析结果，不做任何再判断。
const importWarning = computed(() => {
  const parsed = importPreview.value;
  if (!parsed || !parsed.ok) return "";
  return parsed.value.warning ?? "报告绑的是当前正文";
});
const importCurrent = computed(() => {
  const parsed = importPreview.value;
  return !!parsed && parsed.ok && parsed.value.current;
});
const l5 = computed(() => layers.value.find((layer) => layer.layer === "L5") ?? null);
const l4 = computed(() => layers.value.find((layer) => layer.layer === "L4") ?? null);
const canSubmit = computed(() => l5.value?.status === "in_progress" && l5.value.hasArtifact && !saving.value);
// 8 个校验器都在后端跑；这里只把书里的材料递过去。
async function runValidators(): Promise<GateEnv> {
  return validatorsRun({
    chapter: props.chapter,
    prose: content.value,
    outline: outline.value,
    banned: banned.value,
    citations: citations.value,
    world: world.value,
    style: styleBaseline.value,
    cognitionConfirmed: cognitionConfirmed.value,
    hasPrevious: prevExists.value,
    links: outline.value?.links ?? [],
  });
}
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
  gate: gate.value as GateReport | null,
  report: report.value,
  currentRevision: revision.value,
}));

// readiness 判定在后端：本地只保留上一次后端返回的结果。
const readiness = ref<ReadinessResult>({ ok: false, code: "E_NOT_READY", items: [], failed: [], auditReason: "" });
watch(inputs, async (next) => {
  try {
    readiness.value = await readinessCheck(next);
  } catch {
    readiness.value = { ok: false, code: "E_NOT_READY", items: [], failed: [], auditReason: "readiness 判定失败" };
  }
}, { immediate: true, deep: true });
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
    try {
      const outlineFile = await readManaged(props.bookId, "章节/章纲/第" + String(props.chapter).padStart(3, "0") + "章.md");
      outline.value = parseOutlineMarkdown(outlineFile.content);
    } catch {
      outline.value = null;
    }
    banned.value = await readJson<BannedTable>("账本/禁词.json");
    const citationRaw = await readJson<{ citations?: Citation[] }>("账本/引证.json");
    citations.value = Array.isArray(citationRaw?.citations) ? citationRaw.citations : null;
    world.value = await readJson<WorldGraph>("设定/world-graph.json");
    styleBaseline.value = await readJson<StyleBaseline>("账本/风格基线.json");
    cognitionConfirmed.value = false;
    prevExists.value = false;
    if (props.chapter > 1) {
      try {
        const prevRel = "章节/正文/第" + String(props.chapter - 1).padStart(3, "0") + "章.md";
        await readManaged(props.bookId, prevRel);
        prevExists.value = true;
      } catch {
        prevExists.value = false;
      }
    }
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
    // 判定在后端：前端只提交输入、展示结果。
    const computed = await gateCompute({
      chapter: props.chapter,
      outline: outline.value,
      proseText: content.value,
      env: await runValidators(),
    });
    const report = { ...computed, proseRevision: revision.value };
    await gateSave(props.bookId, props.epoch, report);
    gate.value = report;
    const pending = report.gates.flatMap((item) => item.items).filter((item) => item.verdict === "pending").length;
    result.value = "门禁报告已落盘：" + report.summary.mainGatesPassed + "/4 主门，" + pending + " 条 pending（pending 不算通过）";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}

function openImport(): void {
  importOpen.value = true;
  importError.value = "";
  importRaw.value = false;
  // 默认值就是最常见的情况：结论 pass、只审本章、绑当前正文。
  importForm.conclusion = "pass";
  importForm.from = 1;
  importForm.to = props.chapter;
  importForm.revisionsText = revision.value ?? "";
}

/** 把当前正文 revision 填进去；正文改过之后旧报告会失效，这里只是省打字。 */
function useCurrentRevision(): void {
  importForm.revisionsText = revision.value ?? "";
}

async function saveImport(): Promise<void> {
  const preview = importPreview.value;
  if (!preview || !preview.ok) {
    importError.value = preview ? preview.error : "还没粘贴报告";
    return;
  }
  saving.value = true;
  importError.value = "";
  try {
    const parsed = preview.value;
    await reviewSave(props.bookId, props.epoch, parsed.report as unknown as Record<string, unknown>);
    report.value = parsed.report;
    importOpen.value = false;
    result.value = parsed.current
      ? "审读报告已保存：绑定当前正文"
      : "审读报告已保存，但绑的是旧 revision";
  } catch (e) {
    importError.value = toBookError(e).message;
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
    // 定稿判定也在后端；前端只负责把审计行写进账本。
    const outcome = await readinessFinalize(inputs.value, "author");
    if (!outcome.ok || !outcome.audit) {
      result.value = (outcome.code || "E_NOT_READY") + "：还有未过项";
      return;
    }
    await appendAudit(props.bookId, props.epoch, outcome.audit as unknown as Record<string, unknown>);
    finalized.value = true;
    result.value = "已定稿：写入 1 条 approve";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="chapter" :data-revision="revision ?? ''">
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
          <button v-if="l5?.status === 'review'" class="btn" type="button" @click="openImport">导入审读</button>
          <button class="btn" type="button" @click="emit('back')">回概览</button>
          <button class="btn primary" type="button" :disabled="finalized || !readiness.ok || saving" :title="finalized ? '本章已定稿' : finalizeTitle" @click="finalize">
            {{ finalized ? "已定稿" : saving ? "写入中…" : "定稿" }}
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

      <label class="cognition-row">
        <input v-model="cognitionConfirmed" type="checkbox" />
        <span>认知边界已核对（作者）——第 9 项必须由人确认，不由 Agent 代判</span>
      </label>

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
        定稿保持禁用：下面逐项列出缺什么。pending 永不算通过——不用 0 项通过冒充完成。
      </div>

      <div v-if="importOpen" class="modal-mask" @click.self="importOpen = false">
        <div class="modal">
          <div class="modal-head">
            <h3>导入审读报告</h3>
            <button class="icon-btn" type="button" aria-label="关闭" @click="importOpen = false">×</button>
          </div>
          <p class="modal-note">当前正文 revision：<code>{{ revision }}</code></p>

          <div v-if="!importRaw" class="review-form">
            <label class="review-row">
              <span>结论</span>
              <select v-model="importForm.conclusion">
                <option value="pass">pass · 通过</option>
                <option value="fail">fail · 不通过</option>
              </select>
            </label>
            <label class="review-row">
              <span>范围</span>
              <span class="review-range">
                第 <input v-model.number="importForm.from" type="number" min="1" /> 章
                至
                第 <input v-model.number="importForm.to" type="number" :min="importForm.from" /> 章
              </span>
            </label>
            <label class="review-row review-row-top">
              <span>revisions</span>
              <span class="review-revs">
                <input v-model="importForm.revisionsText" type="text" spellcheck="false" placeholder="用逗号分隔；一般就是当前 revision" />
                <button class="btn btn-ghost" type="button" @click="useCurrentRevision">用当前版本</button>
              </span>
            </label>
            <p class="modal-note">结论由你给；工具只校验结构与版本是否对得上，不替你判 pass。</p>
          </div>

          <textarea
            v-else
            v-model="importText"
            class="modal-text"
            spellcheck="false"
            placeholder='{"conclusion":"pass","scope":{"from":1,"to":3},"revisions":["当前 revision"]}'
          ></textarea>

          <button class="review-toggle" type="button" @click="importRaw = !importRaw">
            {{ importRaw ? "回到表单" : "高级：直接编辑 JSON" }}
          </button>

          <p v-if="importError" class="notice bad">{{ importError }}</p>
          <p v-else-if="importPreview && importPreview.ok" class="notice" :class="{ bad: !importCurrent }">{{ importWarning }}</p>
          <p v-else class="modal-note">填完这里显示校验结果；保存前不会写盘。</p>
          <div class="modal-acts">
            <button class="btn" type="button" @click="importOpen = false">取消</button>
            <button class="btn primary" type="button" :disabled="!(importPreview && importPreview.ok) || saving" @click="saveImport">保存报告</button>
          </div>
        </div>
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
.modal-mask {
  position: fixed;
  inset: 0;
  z-index: 50;
  display: grid;
  place-items: center;
  background: rgba(0, 0, 0, 0.55);
}
.modal {
  width: min(640px, 92vw);
  display: flex;
  flex-direction: column;
  gap: var(--s3);
  padding: var(--s5);
  background: var(--surface);
  border: 1px solid var(--line-2);
  border-radius: var(--r-md);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
}
.modal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
.modal-head h3 {
  margin: 0;
  font-family: var(--font-serif);
  font-size: var(--fs-18);
  font-weight: 600;
}
.modal-note {
  margin: 0;
  font-size: var(--fs-11);
  color: var(--muted);
  overflow-wrap: anywhere;
}
.review-form {
  display: grid;
  gap: var(--s2);
  padding: var(--s3);
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--bg-deep);
}
.review-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--s2);
  font-size: var(--fs-12);
}
.review-row-top {
  align-items: flex-start;
}
.review-row select,
.review-row input {
  padding: 4px 6px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--bg);
  color: var(--text);
  font: inherit;
}
.review-range {
  display: flex;
  align-items: center;
  gap: 6px;
}
.review-range input {
  width: 64px;
}
.review-revs {
  display: flex;
  gap: 6px;
  align-items: center;
  flex: 1;
}
.review-revs input {
  flex: 1;
  min-width: 0;
  font-family: var(--font-mono);
}
.review-toggle {
  justify-self: start;
  padding: 2px 0;
  border: 0;
  background: none;
  color: var(--muted);
  font-size: var(--fs-11);
  text-decoration: underline;
  cursor: pointer;
}
.modal-text {
  min-height: 170px;
  padding: var(--s3);
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--bg-deep);
  color: var(--text);
  font-family: var(--font-mono);
  font-size: var(--fs-12);
  line-height: 1.6;
  resize: vertical;
}
.modal-acts {
  display: flex;
  justify-content: flex-end;
  gap: var(--s2);
}

.chapter {
  display: contents;
}
.cognition-row {
  display: flex;
  align-items: center;
  gap: var(--s2);
  padding: var(--s2) 0;
  font-size: var(--fs-11);
  color: var(--muted);
}
.cognition-row input {
  accent-color: var(--accent);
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
