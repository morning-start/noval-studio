<script setup lang="ts">
import { reactive, ref } from "vue";
import { toBookError, type BookError } from "../lib/api";
import { applyConfig, collectConfig, persistConfig } from "../stores/llm";

/**
 * 设置页：只改「可以落盘」的东西——协议、网关、模型、生成参数。
 * 密钥不在这里：它只存在内存，或由环境变量注入。
 */
const emit = defineEmits<{ close: [] }>();

const draft = reactive(collectConfig());
const saving = ref(false);
const saved = ref(false);
const error = ref<BookError | null>(null);

async function save(): Promise<void> {
  saving.value = true;
  saved.value = false;
  error.value = null;
  try {
    // 先写盘，成功了再灌内存：写失败时界面不该显示「已生效」。
    // 注意要传 draft——写的是表单里的值，不是灌内存时读回来的旧值。
    const next = { ...draft };
    await persistConfig(next);
    applyConfig(next);
    saved.value = true;
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="settings-mask" @click.self="emit('close')">
    <section class="settings" role="dialog" aria-label="设置">
      <header class="settings-head">
        <h2>设置</h2>
        <button class="icon-btn" type="button" aria-label="关闭" @click="emit('close')">×</button>
      </header>

      <div class="settings-row">
        <label for="cfg-provider">协议</label>
        <select id="cfg-provider" v-model="draft.provider">
          <option value="openai">OpenAI Chat</option>
          <option value="response">OpenAI Responses</option>
          <option value="anthropic">Anthropic Messages</option>
        </select>
      </div>

      <div class="settings-row">
        <label for="cfg-gateway">网关地址</label>
        <input id="cfg-gateway" v-model="draft.gateway" type="url" spellcheck="false" placeholder="http://host:port/v1；留空用官方端点" />
      </div>

      <div class="settings-row">
        <label for="cfg-model">模型</label>
        <input id="cfg-model" v-model="draft.model" type="text" spellcheck="false" placeholder="例如 group/free" />
      </div>

      <div class="settings-row">
        <label for="cfg-max">单次上限</label>
        <input id="cfg-max" v-model.number="draft.maxTokens" type="number" min="64" step="64" />
      </div>

      <div class="settings-row">
        <label for="cfg-temp">温度</label>
        <input id="cfg-temp" v-model.number="draft.temperature" type="number" min="0" max="2" step="0.1" />
      </div>

      <p class="settings-note">
        密钥不在这里：它只存在内存（刷新即失效），或由环境变量 <code>NOVAL_OPENAI_KEY</code> /
        <code>NOVAL_ANTHROPIC_KEY</code> 注入。写进磁盘等于交给任何能读这个文件的进程。
      </p>

      <p v-if="error" class="settings-error">{{ error.code }} · {{ error.message }}</p>
      <p v-else-if="saved" class="settings-ok">已保存。下次启动会读这份配置。</p>

      <footer class="settings-acts">
        <button class="btn" type="button" @click="emit('close')">关闭</button>
        <button class="btn primary" type="button" :disabled="saving" @click="save">
          {{ saving ? "保存中" : "保存" }}
        </button>
      </footer>
    </section>
  </div>
</template>

<style scoped>
.settings-mask {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: grid;
  place-items: center;
  background: rgba(0, 0, 0, 0.55);
}

.settings {
  width: min(520px, 92vw);
  display: grid;
  gap: var(--s3);
  padding: var(--s4);
  border: 1px solid var(--line);
  border-radius: var(--r-md);
  background: var(--bg);
  box-shadow: 0 18px 48px rgba(0, 0, 0, 0.45);
}

.settings-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}

.settings-head h2 {
  margin: 0;
  font-size: var(--fs-15);
}

.settings-row {
  display: grid;
  grid-template-columns: 96px 1fr;
  align-items: center;
  gap: var(--s2);
  font-size: var(--fs-12);
}

.settings-row input,
.settings-row select {
  padding: 6px 8px;
  border: 1px solid var(--line);
  border-radius: var(--r-sm);
  background: var(--bg-deep);
  color: var(--text);
  font: inherit;
}

.settings-note {
  margin: 0;
  font-size: var(--fs-11);
  color: var(--muted);
  line-height: 1.6;
}

.settings-note code {
  font-family: var(--font-mono);
}

.settings-error {
  margin: 0;
  color: var(--danger, #d9534f);
  font-size: var(--fs-11);
}

.settings-ok {
  margin: 0;
  color: var(--ok, #4f9d69);
  font-size: var(--fs-11);
}

.settings-acts {
  display: flex;
  justify-content: flex-end;
  gap: var(--s2);
}
</style>
