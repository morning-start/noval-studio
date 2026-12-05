<script setup lang="ts">
import { computed } from "vue";
import type { BookError, OverviewData } from "../lib/api";

type OverviewState = "loading" | "ready" | "empty" | "error";

const props = defineProps<{
  data: OverviewData | null;
  state: OverviewState;
  error: BookError | null;
}>();

const emit = defineEmits<{
  back: [];
  writeFirst: [];
}>();

const phaseText: Record<string, string> = {
  locked: "未开始",
  in_progress: "进行中",
  review: "待审",
  approved: "已批准",
  skipped: "已跳过",
};

const progress = computed(() => props.data?.progress ?? null);
const chapters = computed(() => progress.value?.chapters ?? 0);
const todayText = computed(() => {
  const value = progress.value?.todayWords;
  return value === null || value === undefined ? "没有提交记录" : value.toLocaleString() + " 字";
});

function phaseLabel(status: string): string {
  return phaseText[status] ?? status;
}
</script>

<template>
  <div class="overview" :data-state="state">
    <main class="main">
      <div class="content">
        <div class="page">
          <div v-if="state === 'loading'" class="ov-empty" style="display: flex">
            <div class="ov-body">
              <h1>正在读这本书</h1>
              <p class="ov-lead">只读磁盘，不改任何文件。</p>
            </div>
          </div>

          <div v-else-if="state === 'error'" class="ov-empty" style="display: flex">
            <div class="ov-cover">!</div>
            <div class="ov-body">
              <p class="ov-k">{{ error?.code ?? "E_IO" }}</p>
              <h1>概览读不出来</h1>
              <p class="ov-lead">{{ error?.message ?? "未知错误" }}</p>
              <div class="ov-acts">
                <button class="btn" type="button" @click="emit('back')">回书架</button>
              </div>
            </div>
          </div>

          <div v-else-if="state === 'empty'" class="ov-empty">
            <div class="ov-cover">{{ data?.book.name.slice(0, 1) ?? "书" }}</div>
            <div class="ov-body">
              <p class="ov-k">{{ data?.book.name }} · 还没有正文</p>
              <h1>这本书还没有章节</h1>
              <p class="ov-lead">
                清单和目录已经建好。先写第一章，或者先把立意与卷纲立住——概览不会用一个 0 字的进度条假装有进展。
              </p>
              <div class="ov-acts">
                <button class="btn primary" type="button" disabled title="批 4 接入">写第一章</button>
                <button class="btn" type="button" @click="emit('back')">回书架</button>
              </div>
              <p class="ov-note">章节数、字数、摘要与章纲都从书目录派生；这里只读。</p>
            </div>
          </div>

          <template v-else-if="data">
            <header class="hero">
              <div class="cover">
                <div class="ov-cover" style="width: 100%; height: 100%; border: 0; border-radius: 0">
                  {{ data.book.name.slice(0, 1) }}
                </div>
              </div>
              <div class="hero-body">
                <div class="eyebrow2">正在写 · {{ data.book.name }}</div>
                <h1>{{ data.book.name }}</h1>
                <p class="tagline">正文、章纲、摘要与待办都从书目录派生；这里只读，不写任何文件。</p>
                <div class="meta-row">
                  <span class="kv"><b>{{ progress?.words.toLocaleString() ?? 0 }}</b> 字</span>
                  <span class="kv"><b>{{ chapters }}</b> 章</span>
                  <span class="kv">摘要 <b>{{ progress?.summaries ?? 0 }}</b></span>
                  <span class="kv">章纲 <b>{{ progress?.outlines ?? 0 }}</b></span>
                </div>
                <div class="actions">
                  <button class="btn primary" type="button" disabled title="批 4 接入">
                    写第 {{ data.chapter || 1 }} 章
                  </button>
                  <button class="btn" type="button" @click="emit('back')">回书架</button>
                  <span class="more">今天：{{ todayText }}</span>
                </div>
              </div>
            </header>

            <div class="kpis">
              <div class="kpi">
                <div class="k">章节</div>
                <div class="v">{{ progress?.chapters ?? 0 }}</div>
                <div class="d">正文文件数</div>
              </div>
              <div class="kpi">
                <div class="k">字数</div>
                <div class="v">{{ progress?.words.toLocaleString() ?? 0 }}</div>
                <div class="d">非空白字符</div>
              </div>
              <div class="kpi">
                <div class="k">摘要</div>
                <div class="v">{{ progress?.summaries ?? 0 }}</div>
                <div class="d">账本/摘要</div>
              </div>
              <div class="kpi">
                <div class="k">章纲</div>
                <div class="v">{{ progress?.outlines ?? 0 }}</div>
                <div class="d">章节/章纲</div>
              </div>
            </div>

            <div class="cols">
              <section class="card">
                <div class="sect">
                  <div class="sect-head"><h3>六层</h3><span class="hint">按产物存在</span></div>
                  <div class="todo">
                    <div v-for="layer in data.phases" :key="layer.layer" class="row-line">
                      <span class="nm">{{ layer.layer }} · {{ layer.name }}</span>
                      <span class="ch">
                        <i class="dot" :class="layer.status === 'in_progress' ? 'ok' : 'pending'"></i>
                        {{ phaseLabel(layer.status) }}
                      </span>
                    </div>
                  </div>
                </div>
              </section>

              <section class="card">
                <div class="sect">
                  <div class="sect-head"><h3>待办</h3><span class="hint">{{ data.todos.length }} 条</span></div>
                  <div v-if="data.todos.length" class="todo">
                    <div v-for="todo in data.todos" :key="todo.text" class="row-line">
                      <i class="dot" :class="todo.level === 'hard' ? 'bad' : 'warn'"></i>
                      <span class="nm">{{ todo.text }}</span>
                    </div>
                  </div>
                  <p v-else class="ov-note" style="margin: 0">没有待办。</p>
                </div>
              </section>
            </div>
          </template>
        </div>
      </div>
    </main>
  </div>
</template>

<style scoped>
.overview {
  display: contents;
}
</style>
