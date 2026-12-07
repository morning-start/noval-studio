<script setup lang="ts">
import { computed, ref } from "vue";
import { agentRunChat, toBookError, type AgentRunOutcome, type BookError, type LlmChatArgs } from "../lib/api";
import { baseUrl, keyFor, llmSettings, maskedKey, setBaseUrl, setSessionKey } from "../stores/llm";

/**
 * Agent 面板：唯一的界面职责是「把指令发出去、把增量显示出来、允许中断」。
 * 所有判定（能不能写、能写哪）都在后端；这里不做任何拦截。
 */
const props = defineProps<{ bookId: string }>();
const prompt = ref("");
const output = ref("");
const running = ref(false);
const error = ref<BookError | null>(null);
const outcome = ref<AgentRunOutcome | null>(null);
let controller: AbortController | null = null;

const hasKey = computed(() => keyFor(llmSettings.provider).trim().length > 0);

/** 面板只展示「本轮运行是否成功」；判定与结果都来自后端返回。 */
const verdict = computed(() => {
  if (!outcome.value) return "";
  if (outcome.value.stop === "finished") return "循环完成";
  if (outcome.value.stop === "rejected") return "被网关拒绝";
  return "到达上限";
});
const keyHint = computed(() => maskedKey(llmSettings.provider));
const canSend = computed(() => !running.value && hasKey.value && prompt.value.trim().length > 0);

function args(): LlmChatArgs {
  return {
    provider: llmSettings.provider,
    baseUrl: baseUrl() || undefined,
    apiKey: keyFor(llmSettings.provider),
    model: llmSettings.model || "group/free",
    messages: [{ role: "user", content: prompt.value.trim() }],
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
  controller = new AbortController();
  try {
    // 进循环：模型决定调什么工具，网关裁决，落盘写回。面板只显示结果。
    const result = await agentRunChat(props.bookId, args(), 6);
    outcome.value = result;
    output.value = result.finalText || "（模型没有给出最终答复）";
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    running.value = false;
    controller = null;
  }
}

function stop(): void {
  controller?.abort();
  running.value = false;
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
        {{ outcome.stop === "finished" ? "完成" : outcome.stop === "rejected" ? "被拒" : "到达上限" }} ·
        {{ outcome.rounds }} 轮 · {{ outcome.toolCalls }} 次调用
      </span>
    </div>

    <p v-if="error" class="agent-error">{{ error.code }} · {{ error.message }}</p>

    <ol v-if="outcome && outcome.steps.length" class="agent-steps">
      <li v-for="(step, i) in outcome.steps" :key="i" :class="{ 'is-deny': !step.allowed }">
        <span class="agent-step-tool">{{ step.tool }}</span>
        <span class="agent-step-path">{{ step.path || "—" }}</span>
        <span class="agent-step-verdict">{{ step.allowed ? "放行" : step.code }}</span>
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
