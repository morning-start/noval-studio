<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { agentCancel, agentRunChat, contextAssemble, readManaged, toBookError, type AgentRunOutcome, type Assembled, type BookError, type LlmChatArgs } from "../lib/api";
import { baseUrl, keyFor, llmSettings, maskedKey, setBaseUrl, setSessionKey } from "../stores/llm";

/**
 * Agent 面板：唯一的界面职责是「把指令发出去、把增量显示出来、允许中断」。
 * 所有判定（能不能写、能写哪）都在后端；这里不做任何拦截。
 */
const props = defineProps<{ bookId: string; chapter: number }>();
const prompt = ref("");
const output = ref("");
const running = ref(false);
const error = ref<BookError | null>(null);
const outcome = ref<AgentRunOutcome | null>(null);
const context = ref<Assembled | null>(null);
// 已发出中断、等待后端停下。
const stopping = ref(false);

/**
 * 换书就把上一轮的结论清掉。
 * 否则面板会把 A 书的步骤和输出挂在 B 书下面——看起来像是 B 书跑出来的。
 */
watch(
  () => props.bookId,
  () => {
    outcome.value = null;
    output.value = "";
    error.value = null;
    context.value = null;
  },
);

/** 章号 → 书内路径。缺文件是常态（新书没写章纲），读不到就跳过。 */
function chapterRel(n: number): string {
  return "章节/正文/第" + String(n).padStart(3, "0") + "章.md";
}
function outlineRel(n: number): string {
  return "章节/章纲/第" + String(n).padStart(3, "0") + "章.md";
}

/**
 * 组装上下文：优先级与预算都在后端，这里只决定递哪些材料。
 * 装不下由后端整块跳过，面板不裁剪。
 */
async function buildContext(): Promise<string> {
  const blocks = [
    { id: "instruction", priority: 0, text: prompt.value.trim(), truncatable: false },
  ];
  const outline = await readManaged(props.bookId, outlineRel(props.chapter)).catch(() => null);
  if (outline?.content.trim()) {
    blocks.push({ id: "outline", priority: 1, text: outline.content, truncatable: false });
  }
  if (props.chapter > 1) {
    const prev = await readManaged(props.bookId, chapterRel(props.chapter - 1)).catch(() => null);
    if (prev?.content.trim()) {
      blocks.push({ id: "prev-tail", priority: 2, text: prev.content, truncatable: true });
    }
  }
  const assembled = await contextAssemble(blocks, llmSettings.maxTokens * 3);
  context.value = assembled;
  return assembled.text;
}

const hasKey = computed(() => keyFor(llmSettings.provider).trim().length > 0);

/** 面板只展示「本轮运行是否成功」；判定与结果都来自后端返回。 */
/** 一处定义，两处显示：状态栏和摘要都用它，避免一个说取消一个说上限。 */
const stopLabel = computed(() => {
  if (!outcome.value) return "";
  switch (outcome.value.stop) {
    case "finished":
      return "完成";
    case "rejected":
      return "被拒";
    case "cancelled":
      return "已取消";
    case "interrupted":
      return "已中断";
    default:
      return "到达上限";
  }
});

const verdict = computed(() => {
  if (!outcome.value) return "";
  const failed = outcome.value.steps.filter((step) => step.code).length;
  const base =
    outcome.value.stop === "finished"
      ? "循环完成"
      : outcome.value.stop === "rejected"
        ? "被网关拒绝"
        : outcome.value.stop === "cancelled"
          ? "切书已取消"
          : outcome.value.stop === "interrupted"
            ? "已中断"
            : "到达上限";
  // 模型说完话不等于写成功：有失败步骤必须并排说出来。
  return failed > 0 ? base + " · " + failed + " 步失败" : base;
});
const keyHint = computed(() => maskedKey(llmSettings.provider));
const canSend = computed(() => !running.value && hasKey.value && prompt.value.trim().length > 0);

async function args(): Promise<LlmChatArgs> {
  const assembled = await buildContext();
  return {
    provider: llmSettings.provider,
    baseUrl: baseUrl() || undefined,
    apiKey: keyFor(llmSettings.provider),
    model: llmSettings.model || "group/free",
    messages: [
      { role: "system", content: "以下是这本书的上下文，写的时候以此为准：\n\n" + assembled },
      { role: "user", content: prompt.value.trim() },
    ],
    maxTokens: llmSettings.maxTokens,
    temperature: llmSettings.temperature,
    allowInsecure: true,
  };
}

async function send(): Promise<void> {
  if (!canSend.value) return;
  running.value = true;
  error.value = null;
  output.value = "";
  outcome.value = null;
  try {
    // 进循环：模型决定调什么工具，网关裁决，落盘写回。面板只显示结果。
    const result = await agentRunChat(props.bookId, await args(), 6);
    outcome.value = result;
    output.value = result.finalText || "（模型没有给出最终答复）";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    running.value = false;
  }
}

/**
 * 一步的结论。注意 allowed 只代表「网关放行」，执行失败仍会带 code——
 * 放行但没写成，必须显示失败，不能显示「放行」。
 */
function stepLabel(step: AgentRunOutcome["steps"][number]): string {
  if (!step.allowed) return step.code ?? "拒绝";
  if (step.code) return "失败·" + step.code;
  return "放行";
}

/** 中断：交给后端标志位，循环在下一轮之间停下。
 *  这里不把 running 置 false —— 运行还没真的结束，界面不该先说结束。 */
async function stop(): Promise<void> {
  if (!running.value || stopping.value) return;
  stopping.value = true;
  try {
    await agentCancel();
  } finally {
    stopping.value = false;
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
    event.preventDefault();
    void send();
  }
}

defineExpose({ send, stop });
</script>

<template>
  <section class="agent">
    <header class="agent-head">
      <h2>Agent</h2>
      <span class="agent-state">{{ running ? "运行中…" : verdict || "待命" }}</span>
    </header>

    <div class="agent-key">
      <label for="agent-base">网关地址</label>
      <input
        id="agent-base"
        type="url"
        autocomplete="off"
        placeholder="http://192.168.30.34:3425/v1"
        :value="baseUrl()"
        @input="setBaseUrl(($event.target as HTMLInputElement).value)"
      />
    </div>

    <div class="agent-key">
      <label for="agent-key">会话密钥</label>
      <input
        id="agent-key"
        type="password"
        autocomplete="off"
        placeholder="只存在内存，刷新即失效"
        :value="llmSettings.sessionKey"
        @input="setSessionKey(($event.target as HTMLInputElement).value)"
      />
      <span class="agent-key-hint">{{ hasKey ? "已配置 " + keyHint : "未配置，无法发送" }}</span>
    </div>

    <textarea
      v-model="prompt"
      class="agent-input"
      rows="4"
      placeholder="给 Agent 的指令；Ctrl+Enter 发送"
      :disabled="running"
      @keydown="onKeydown"
    />

    <div class="agent-actions">
      <button class="btn" type="button" :disabled="!canSend" @click="send">
        {{ running ? "生成中" : "发送" }}
      </button>
      <button class="btn btn-ghost" type="button" :disabled="!running" @click="stop">中断</button>
      <span v-if="outcome" class="agent-meta">
        {{ stopLabel }} ·
        {{ outcome.rounds }} 轮 · {{ outcome.toolCalls }} 次调用
      </span>
    </div>

    <p v-if="error" class="agent-error">{{ error.code }} · {{ error.message }}</p>

    <ul v-if="context" class="agent-context">
      <li v-for="d in context.decisions" :key="d.id" :class="{ 'is-skip': !d.taken }">
        <span class="agent-context-id">{{ d.id }}</span>
        <span class="agent-context-note">{{ d.taken ? d.chars + " 字" : "跳过" }} · {{ d.reason }}</span>
      </li>
      <li class="agent-context-total">
        上下文 {{ context.usedChars }} / {{ context.budget }} 字
      </li>
    </ul>

    <ol v-if="outcome && outcome.steps.length" class="agent-steps">
      <li v-for="(step, i) in outcome.steps" :key="i" :class="{ 'is-deny': !step.allowed || step.code }">
        <span class="agent-step-tool">{{ step.tool }}</span>
        <span class="agent-step-path">{{ step.path || "—" }}</span>
        <span class="agent-step-verdict">{{ stepLabel(step) }}</span>
      </li>
    </ol>

    <pre class="agent-output">{{ output || (running ? "运行中…" : "还没有输出") }}</pre>
  </section>
</template>

<style scoped>
.agent {
  display: grid;
  gap: var(--sp-3);
  align-content: start;
  padding: 16px 20px;
  gap: 14px;
  height: 100%;
  overflow: auto;
  border-left: 1px solid var(--line);
  background: var(--bg-0, #14161a);
  position: fixed;
  top: 46px;
  right: 0;
  bottom: 0;
  width: 360px;
  z-index: 20;
  box-sizing: border-box;
  box-shadow: -12px 0 24px rgba(0, 0, 0, 0.35);
}

.agent-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
}

.agent-head h2 {
  margin: 0;
  font-size: var(--fs-13);
  font-weight: 600;
}

.agent-state {
  color: var(--fg-2);
  font-size: var(--fs-10);
}

.agent-key {
  display: grid;
  gap: var(--sp-1);
  font-size: var(--fs-10);
  color: var(--fg-2);
}

.agent-key input {
  padding: var(--sp-1) var(--sp-2);
  border: 1px solid var(--line);
  border-radius: var(--r-1);
  background: var(--bg-0);
  color: var(--fg-0);
  font: inherit;
}

.agent-key-hint {
  color: var(--fg-3);
}

.agent-input {
  padding: var(--sp-2);
  border: 1px solid var(--line);
  border-radius: var(--r-1);
  background: var(--bg-0);
  color: var(--fg-0);
  font: inherit;
  resize: vertical;
}

.agent-actions {
  display: flex;
  gap: var(--sp-2);
  align-items: center;
}

.agent-meta {
  color: var(--fg-3);
  font-size: var(--fs-10);
}

.agent-error {
  margin: 0;
  color: var(--danger, #d9534f);
  font-size: var(--fs-10);
}

.agent-context {
  margin: 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 4px;
  font-size: var(--fs-10);
  color: var(--fg-3);
}

.agent-context li {
  display: flex;
  gap: 8px;
  justify-content: space-between;
}

.agent-context li.is-skip {
  opacity: 0.55;
}

.agent-context-note {
  text-align: right;
}

.agent-context-total {
  border-top: 1px solid var(--line);
  padding-top: 4px;
  color: var(--fg-2);
}

.agent-steps {
  margin: 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 6px;
}

.agent-steps li {
  display: grid;
  grid-template-columns: 1fr 1.4fr auto;
  gap: 8px;
  align-items: baseline;
  padding: 4px 6px;
  border-radius: var(--r-1);
  background: var(--bg-1);
  font-size: var(--fs-10);
}

.agent-steps li.is-deny {
  border-left: 2px solid var(--danger, #d9534f);
}

.agent-step-path {
  color: var(--fg-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.agent-step-verdict {
  color: var(--fg-2);
}

.agent-steps li.is-deny .agent-step-verdict {
  color: var(--danger, #d9534f);
}

.agent-output {
  margin: 0;
  padding: var(--sp-2);
  border: 1px solid var(--line);
  border-radius: var(--r-1);
  background: var(--bg-0);
  color: var(--fg-1);
  font-size: var(--fs-11);
  line-height: 1.6;
  white-space: pre-wrap;
  word-break: break-word;
  min-height: 120px;
}
</style>
