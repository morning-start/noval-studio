import type { Outline } from "./gates/index";

/** 从章纲 Markdown 里取第一个 json 代码块；块外内容忽略。 */
export function parseOutlineMarkdown(raw: string): Outline | null {
  const fence = String.fromCharCode(96).repeat(3);
  const start = raw.indexOf(fence + "json");
  if (start < 0) return null;
  const bodyStart = raw.indexOf("\n", start);
  if (bodyStart < 0) return null;
  const end = raw.indexOf(fence, bodyStart + 1);
  if (end < 0) return null;
  const body = raw.slice(bodyStart + 1, end).trim();
  if (!body) return null;
  try {
    const value = JSON.parse(body) as unknown;
    if (!value || typeof value !== "object" || Array.isArray(value)) return null;
    return value as Outline;
  } catch {
    return null;
  }
}
