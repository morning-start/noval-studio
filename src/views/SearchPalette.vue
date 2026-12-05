<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { bookSearch, toBookError, type BookError, type SearchHit } from "../lib/api";

const emit = defineEmits<{
  close: [];
  select: [chapter: number];
}>();

const input = ref<HTMLInputElement | null>(null);
const query = ref("");
const hits = ref<SearchHit[]>([]);
const error = ref<BookError | null>(null);
const loading = ref(false);
const searched = ref(false);
let timer: ReturnType<typeof setTimeout> | null = null;

watch(query, (value) => {
  if (timer) clearTimeout(timer);
  error.value = null;
  hits.value = [];
  searched.value = false;
  const text = value.trim();
  if (text.length < 2) return;
  timer = setTimeout(() => void run(text), 140);
});

async function run(text: string): Promise<void> {
  loading.value = true;
  try {
    hits.value = await bookSearch(text);
    searched.value = true;
  } catch (e) {
    error.value = toBookError(e);
  } finally {
    loading.value = false;
  }
}

function pick(hit: SearchHit): void {
  emit("select", hit.chapter);
}

onMounted(() => input.value?.focus());
</script>

<template>
  <div class="search-mask" @click.self="emit('close')">
    <div class="search-panel" role="dialog" aria-modal="true" aria-label="搜索">
      <div class="search-head">
        <svg class="i"><use href="/icons.svg#i-search" /></svg>
        <input
          ref="input"
          v-model="query"
          class="search-input"
          placeholder="搜正文 / 章纲 / 摘要，至少 2 个字"
          spellcheck="false"
          @keydown.esc="emit('close')"
        />
        <button class="icon-btn" type="button" aria-label="关闭搜索" @click="emit('close')">×</button>
      </div>
      <div class="search-body">
        <p v-if="error" class="search-note bad">{{ error.code }} · {{ error.message }}</p>
        <p v-else-if="loading" class="search-note">正在搜…</p>
        <p v-else-if="query.trim().length < 2" class="search-note">至少输入 2 个字；只读搜索，不改书。</p>
        <p v-else-if="searched && !hits.length" class="search-note">没有命中。试试更短的词，或确认正文/章纲/摘要里确实有这个词。</p>
        <button
          v-for="hit in hits"
          :key="hit.chapter + '-' + hit.kind"
          class="search-hit"
          type="button"
          @click="pick(hit)"
        >
          <span class="hit-top"><b>第 {{ hit.chapter }} 章</b><span class="chip">{{ hit.kind }}</span></span>
          <span class="hit-snippet">{{ hit.snippet }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.search-mask {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: grid;
  place-items: start center;
  padding-top: 88px;
  background: rgba(0, 0, 0, 0.55);
}
.search-panel {
  width: min(680px, 92vw);
  max-height: 70vh;
  display: flex;
  flex-direction: column;
  background: var(--surface);
  border: 1px solid var(--line-2);
  border-radius: var(--r-md);
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
  overflow: hidden;
}
.search-head {
  display: flex;
  align-items: center;
  gap: var(--s2);
  padding: var(--s3);
  border-bottom: 1px solid var(--line);
}
.search-input {
  flex: 1;
  height: 34px;
  border: 0;
  background: transparent;
  color: var(--text);
  font-size: var(--fs-14);
  outline: none;
}
.search-body {
  overflow: auto;
  padding: var(--s2);
}
.search-note {
  margin: 0;
  padding: var(--s3);
  font-size: var(--fs-11);
  color: var(--muted);
}
.search-note.bad {
  color: var(--bad);
}
.search-hit {
  width: 100%;
  display: flex;
  flex-direction: column;
  gap: var(--s1);
  padding: var(--s2) var(--s3);
  border: 0;
  border-radius: var(--r-sm);
  background: transparent;
  color: var(--text);
  text-align: left;
  cursor: pointer;
}
.search-hit:hover {
  background: var(--surface-2);
}
.hit-top {
  display: flex;
  align-items: center;
  gap: var(--s2);
  font-size: var(--fs-12);
}
.hit-snippet {
  font-size: var(--fs-11);
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
