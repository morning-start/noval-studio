//! 上下文组装：把整本书压进模型的窗口，而不是把整本书倒进去。
//!
//! 规则：
//!   - 有优先级：指令 > 本章章纲 > 前文尾部 > 设定 > 风格样本 > 历史对话
//!   - 按预算装：装不下就整块跳过，不切半句话
//!   - 记录取舍：每个候选块写明"装入/跳过 + 原因"，便于复盘提示词
//!
//! 这里不读盘：输入由调用方从书里取好，本模块只做挑选与拼接。

use serde::{Deserialize, Serialize};

/// 一块候选上下文。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    /// 块标识，例如 "outline" / "prev-tail" / "world" / "style"
    pub id: String,
    /// 优先级：数值越小越先装
    pub priority: u8,
    pub text: String,
    /// 是否可切：可切的超长块会按预算截断尾部
    pub truncatable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub id: String,
    pub taken: bool,
    pub chars: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assembled {
    /// 拼好的上下文（按装入顺序）
    pub text: String,
    /// 每个候选块的处置
    pub decisions: Vec<Decision>,
    pub used_chars: usize,
    pub budget: usize,
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

/// 从尾部取不超过 limit 个字符，并尽量从句子边界切，避免半句话。
fn tail_by_chars(text: &str, limit: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= limit {
        return text.to_string();
    }
    let start = chars.len() - limit;
    let slice: String = chars[start..].iter().collect();
    // 在开头附近找一个句子边界，最多再让掉 40 字
    let breaks = ['。', '！', '？', '\n', '”', '」'];
    for (offset, ch) in slice.chars().enumerate() {
        if offset > 40 {
            break;
        }
        if breaks.contains(&ch) {
            return slice.chars().skip(offset + 1).collect::<String>().trim_start().to_string();
        }
    }
    slice
}

/// 按预算与优先级组装。同优先级按输入顺序。
pub fn assemble(blocks: &[Block], budget: usize, separator: &str) -> Assembled {
    let mut ordered: Vec<&Block> = blocks.iter().collect();
    ordered.sort_by_key(|b| (b.priority, b.id.clone()));

    let mut used = 0usize;
    let mut parts: Vec<String> = Vec::new();
    let mut decisions: Vec<Decision> = Vec::new();

    for block in ordered {
        let len = char_len(&block.text);
        if len == 0 {
            decisions.push(Decision { id: block.id.clone(), taken: false, chars: 0, reason: "空块".into() });
            continue;
        }
        let remaining = budget.saturating_sub(used);
        if len <= remaining {
            used += len;
            parts.push(block.text.clone());
            decisions.push(Decision { id: block.id.clone(), taken: true, chars: len, reason: "整块装入".into() });
            continue;
        }
        // 装不下整块：可切的取尾部，不可切的整块跳过（不切半句）。
        if block.truncatable && remaining > 20 {
            let piece = tail_by_chars(&block.text, remaining);
            let taken = char_len(&piece);
            used += taken;
            parts.push(piece);
            decisions.push(Decision {
                id: block.id.clone(),
                taken: true,
                chars: taken,
                reason: format!("超出预算，截尾 {taken}/{len} 字"),
            });
        } else {
            decisions.push(Decision {
                id: block.id.clone(),
                taken: false,
                chars: 0,
                reason: format!("预算不足（需 {len}，余 {remaining}），整块跳过"),
            });
        }
    }

    Assembled {
        text: parts.join(separator),
        decisions,
        used_chars: used,
        budget,
    }
}

/// 默认优先级：数值越小越先装。写在这里，避免各处各写一套。
pub mod priority {
    pub const INSTRUCTION: u8 = 0;
    pub const OUTLINE: u8 = 1;
    pub const PREV_TAIL: u8 = 2;
    pub const REQUIREMENTS: u8 = 3;
    pub const WORLD: u8 = 4;
    pub const STYLE: u8 = 5;
    pub const HISTORY: u8 = 6;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: &str, priority: u8, text: &str, truncatable: bool) -> Block {
        Block { id: id.into(), priority, text: text.into(), truncatable }
    }

    #[test]
    fn higher_priority_goes_in_first() {
        let blocks = vec![
            block("history", priority::HISTORY, "很长的历史", false),
            block("instruction", priority::INSTRUCTION, "你是编辑", false),
        ];
        let out = assemble(&blocks, 100, "\n");
        assert!(out.text.starts_with("你是编辑"));
        assert!(out.decisions.iter().any(|d| d.id == "history" && d.taken));
    }

    #[test]
    fn non_truncatable_block_is_dropped_whole_not_halved() {
        let blocks = vec![
            block("instruction", priority::INSTRUCTION, "你是编辑", false),
            block("outline", priority::OUTLINE, "章纲".repeat(50).as_str(), false),
        ];
        let out = assemble(&blocks, 20, "\n");
        let outline = out.decisions.iter().find(|d| d.id == "outline").unwrap();
        assert!(!outline.taken);
        assert!(outline.reason.contains("整块跳过"));
        assert!(!out.text.contains("章纲"));
    }

    #[test]
    fn truncatable_block_keeps_the_tail() {
        let long = "开头。".to_string() + &"中段".repeat(100) + "结尾。";
        let blocks = vec![block("prev-tail", priority::PREV_TAIL, &long, true)];
        let out = assemble(&blocks, 50, "\n");
        let tail = out.decisions.iter().find(|d| d.id == "prev-tail").unwrap();
        assert!(tail.taken);
        assert!(tail.chars <= 50);
        assert!(out.text.contains("结尾"), "尾部必须在");
    }

    #[test]
    fn tail_prefers_sentence_boundary() {
        let text = "第一句。第二句。第三句。第四句。";
        let piece = tail_by_chars(text, 10);
        assert!(piece.starts_with("第"), "尽量从句子开头起：{piece}");
        assert!(!piece.starts_with("句"));
    }

    #[test]
    fn decisions_are_recorded_for_every_block() {
        let blocks = vec![
            block("a", 0, "甲", false),
            block("b", 1, "", false),
            block("c", 2, &"长".repeat(100), false),
        ];
        let out = assemble(&blocks, 5, "|");
        assert_eq!(out.decisions.len(), 3);
        assert!(out.decisions.iter().any(|d| d.reason == "空块"));
    }

    #[test]
    fn budget_is_never_exceeded() {
        let blocks = vec![
            block("a", 0, &"甲".repeat(30), false),
            block("b", 1, &"乙".repeat(30), true),
            block("c", 2, &"丙".repeat(30), true),
        ];
        let out = assemble(&blocks, 40, "\n");
        assert!(out.used_chars <= 40, "used={} budget=40", out.used_chars);
        assert_eq!(out.text.chars().filter(|c| !c.is_whitespace()).count() >= out.used_chars - 2, true);
    }
}
