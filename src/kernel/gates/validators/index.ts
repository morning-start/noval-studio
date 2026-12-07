export type BannedTable = {
  banned?: string[];
  fatigue?: string[];
  aiTone?: string[];
  limits?: { fatigue?: number; aiTone?: number };
};

export type Citation = { text?: string; ok?: boolean };

export type WorldGraph = {
  lastCheckedChapter?: number | null;
};

export type StyleBaseline = {
  pov?: string;
  forbiddenPatterns?: string[];
  maxSentenceLength?: number;
};


// 校验器实现已迁到 Rust：src-tauri/src/validators.rs。这里只剩类型。
