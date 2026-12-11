import { reactive } from "vue";
import { configLoad, configSave, type AppConfig } from "../lib/api";
export type ProviderId = "openai" | "response" | "anthropic";

/**
 * 模型配置：密钥只存在内存里，或由环境变量注入。
 * 不做「存进 localStorage / 配置明文文件」——写进磁盘就等于交给任何进程。
 */
/** 默认指向局域网网关；换官方端点时把 baseUrl 清空即可。 */
export const llmEndpoint = reactive({
  baseUrl: "",
  allowInsecure: false,
});

/** 面板读写的字段，与 endpoint 保持同一份真值。 */
export function baseUrl(): string {
  return llmEndpoint.baseUrl;
}

export function setBaseUrl(url: string): void {
  llmEndpoint.baseUrl = url.trim();
  llmEndpoint.allowInsecure = llmEndpoint.baseUrl.startsWith("http://");
}

const ENV_KEYS: Record<ProviderId, string> = {
  openai: "NOVAL_OPENAI_KEY",
  response: "NOVAL_OPENAI_KEY",
  anthropic: "NOVAL_ANTHROPIC_KEY",
};

export const llmSettings = reactive({
  provider: "openai" as ProviderId,
  model: "",
  maxTokens: 1024,
  temperature: 0.7,
  /** 仅内存，刷新即失效。 */
  sessionKey: "",
});

export function keyFor(provider: ProviderId): string {
  if (llmSettings.sessionKey) return llmSettings.sessionKey;
  return import.meta.env?.[ENV_KEYS[provider]] ?? "";
}

export function hasKey(provider: ProviderId): boolean {
  return keyFor(provider).trim().length > 0;
}

/** 只暴露末尾四位，用于界面上确认「配的是哪把钥匙」。 */
export function maskedKey(provider: ProviderId): string {
  const key = keyFor(provider);
  if (!key) return "";
  return key.length <= 4 ? "****" : "****" + key.slice(-4);
}

export function setSessionKey(key: string): void {
  llmSettings.sessionKey = key.trim();
}

/** 落盘字段：只有非密钥项。密钥永远不在这里。 */
export function collectConfig(): AppConfig {
  return {
    provider: llmSettings.provider,
    gateway: llmEndpoint.baseUrl,
    model: llmSettings.model,
    maxTokens: llmSettings.maxTokens,
    temperature: llmSettings.temperature,
  };
}

/** 把读回来的配置灌进内存；返回那句「读不出来」的原因（有就要显示）。 */
export function applyConfig(config: AppConfig): void {
  if (config.provider === "openai" || config.provider === "response" || config.provider === "anthropic") {
    llmSettings.provider = config.provider;
  }
  llmSettings.model = config.model;
  llmSettings.maxTokens = config.maxTokens;
  llmSettings.temperature = config.temperature;
  setBaseUrl(config.gateway);
}

/** 启动时调用：配置坏了也要能用（后端已经给了默认值）。 */
export async function hydrateConfig(): Promise<string | null> {
  const { config, warning } = await configLoad();
  applyConfig(config);
  return warning;
}

export async function persistConfig(config: AppConfig = collectConfig()): Promise<void> {
  await configSave(config);
}
