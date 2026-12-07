//! 8 个校验器：禁词/引证/覆盖率/世界图/衔接/认知/承载力/风格。
//!
//! 每个校验器只回答自己的问题，输出统一成 Envelope（门禁只聚合）。
//! 「跑不了」用 error 表达（例如缺世界图），它会让门禁记 pending，而不是 pass。

use serde::{Deserialize, Serialize};

use crate::gate_engine::{Blocking, Envelope};

#[derive(Debug, Clone, Deserialize, Default)]
pub struct BannedTable {
    #[serde(default)]
    pub banned: Vec<String>,
    #[serde(default)]
    pub fatigue: Vec<String>,
    #[serde(default)]
    pub ai_tone: Vec<String>,
    #[serde(default)]
    pub limits: Option<Limits>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Limits {
    #[serde(default)]
    pub fatigue: Option<f64>,
    #[serde(default)]
    pub ai_tone: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Citation {
    #[serde(default)]
    pub ok: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WorldGraph {
    #[serde(default)]
    pub last_checked_chapter: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StyleBaseline {
    #[serde(default)]
    pub pov: Option<String>,
    #[serde(default)]
    pub forbidden_patterns: Vec<String>,
    #[serde(default)]
    pub max_sentence_length: Option<u32>,
}

fn word_count(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

/// 非重叠计数：按字面找，不推断同义。
fn count_of(text: &str, needle: &str) -> usize {
    if needle.is_empty() {
        return 0;
    }
    text.matches(needle).count()
}

fn envelope(data: serde_json::Value) -> Envelope {
    Envelope { error: None, blocking: Vec::new(), data }
}

fn runnable_error(code: &str) -> Envelope {
    Envelope { error: Some(code.to_string()), blocking: Vec::new(), data: serde_json::Value::Null }
}

/// 禁词/疲劳词/AI 腔：一次扫描，给门禁 2 与 6 共用。
pub fn scan_banned(prose: &str, table: &BannedTable) -> Envelope {
    let leaks: Vec<&String> = table.banned.iter().filter(|w| count_of(prose, w) > 0).collect();
    let words = word_count(prose).max(1) as f64;
    let fatigue_hits: usize = table.fatigue.iter().map(|w| count_of(prose, w)).sum();
    let tone_hits: usize = table.ai_tone.iter().map(|w| count_of(prose, w)).sum();
    let blocking: Vec<Blocking> = leaks
        .iter()
        .take(8)
        .map(|w| Blocking { code: "E_BANNED".into(), msg: format!("命中禁词：{w}") })
        .collect();
    let fatigue_limit = table.limits.as_ref().and_then(|l| l.fatigue).unwrap_or(3.0);
    let tone_limit = table.limits.as_ref().and_then(|l| l.ai_tone).unwrap_or(2.0);
    Envelope {
        error: None,
        blocking,
        data: serde_json::json!({
            "bannedWords": table.banned.len(),
            "fatigue": { "density": (fatigue_hits as f64 / words) * 1000.0, "limit": fatigue_limit },
            "aiTone": { "density": (tone_hits as f64 / words) * 1000.0, "limit": tone_limit },
        }),
    }
}

pub fn citation_envelope(items: &[Citation]) -> Envelope {
    let total = items.len();
    let failed = items.iter().filter(|i| i.ok != Some(true)).count();
    envelope(serde_json::json!({
        "allOk": failed == 0,
        "counts": { "total": total, "failed": failed },
    }))
}

fn beat_tokens(beat: &str) -> Vec<String> {
    let mut out = Vec::new();
    for segment in beat.split(|c: char| !(c.is_alphanumeric() || c.is_alphabetic())) {
        let segment = segment.trim();
        if segment.chars().count() < 2 {
            continue;
        }
        let has_cjk = segment.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
        if has_cjk {
            let chars: Vec<char> = segment.chars().collect();
            for window in chars.windows(2) {
                out.push(window.iter().collect::<String>());
            }
        } else {
            out.push(segment.to_string());
        }
    }
    out
}

/// 章纲 beats 在正文里的粗覆盖率；没有 beats 就判「跑不了」。
pub fn coverage_envelope(beats: &[String], prose: &str, threshold: f64) -> Envelope {
    let clean: Vec<&String> = beats.iter().filter(|b| !b.trim().is_empty()).collect();
    if clean.is_empty() {
        return runnable_error("E_ARGS");
    }
    let matched = clean
        .iter()
        .filter(|beat| {
            let tokens = beat_tokens(beat);
            !tokens.is_empty() && tokens.iter().any(|t| prose.contains(t))
        })
        .count();
    let total = clean.len();
    let coverage = matched as f64 / total as f64;
    envelope(serde_json::json!({
        "coverage": coverage,
        "threshold": threshold,
        "passed": coverage >= threshold,
        "matched": matched,
        "total": total,
    }))
}

/// 世界图是否核对到本章；没有 lastCheckedChapter 就是跑不了，不是通过。
pub fn world_envelope(world: &WorldGraph, chapter: u32) -> Envelope {
    match world.last_checked_chapter {
        None => runnable_error("E_NO_GRAPH"),
        Some(checked) => envelope(serde_json::json!({
            "pendingChanges": [],
            "travelWarnings": [],
            "stale": checked < chapter,
            "lastCheckedChapter": checked,
        })),
    }
}

/// 7 衔接：首章放行；后续章必须有上一章，且章纲声明上一章。
pub fn continuity_envelope(chapter: u32, has_previous: bool, links: &[String]) -> Envelope {
    if chapter <= 1 {
        return envelope(serde_json::json!({ "hasPrevious": false, "linked": true, "reason": "首章" }));
    }
    if !has_previous {
        return envelope(serde_json::json!({ "hasPrevious": false, "linked": false, "reason": "上一章正文不存在" }));
    }
    let linked = links.iter().any(|link| {
        let t = link.trim();
        t.contains("上一章") || t.contains("prev") || t.starts_with('第') && t.ends_with('章')
    });
    envelope(serde_json::json!({
        "hasPrevious": true,
        "linked": linked,
        "reason": if linked { "已声明上一章" } else { "章纲未声明上一章" },
    }))
}

/// 9 认知边界：作者显式确认，不是机器猜。
pub fn cognition_envelope(confirmed: bool) -> Envelope {
    envelope(serde_json::json!({ "confirmed": confirmed }))
}

/// 11 承载力：beats 数量与目标字数要配得上。
pub fn capacity_envelope(outline: Option<&serde_json::Value>) -> Envelope {
    let outline = match outline {
        Some(o) => o,
        None => return runnable_error("E_ARGS"),
    };
    let beats: Vec<String> = outline
        .get("beats")
        .and_then(|b| b.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).filter(|s| !s.trim().is_empty()).collect())
        .unwrap_or_default();
    let target = outline.get("wordTarget");
    let (min, max) = match target {
        Some(t) => (
            t.get("min").and_then(|v| v.as_f64()),
            t.get("max").and_then(|v| v.as_f64()),
        ),
        None => (None, None),
    };
    let (min, max) = match (min, max) {
        (Some(a), Some(b)) => (a, b),
        _ => return runnable_error("E_ARGS"),
    };
    if beats.is_empty() {
        return runnable_error("E_ARGS");
    }
    let passed = beats.len() <= 8 && max >= beats.len() as f64 * 150.0 && max >= min;
    envelope(serde_json::json!({
        "beats": beats.len(),
        "min": min,
        "max": max,
        "passed": passed,
        "perBeat": max / beats.len() as f64,
    }))
}

/// 12 风格基线：禁用的写法与句长。
pub fn style_envelope(prose: &str, baseline: &StyleBaseline) -> Envelope {
    let mut violations: Vec<String> = Vec::new();
    for pattern in &baseline.forbidden_patterns {
        if !pattern.is_empty() && prose.contains(pattern) {
            violations.push(format!("命中风格禁词：{pattern}"));
        }
    }
    if baseline.pov.as_deref() == Some("third") {
        // 「我们」不算第一人称叙述：只看「我」后面不是「们」。
        let chars: Vec<char> = prose.chars().collect();
        let mut hit = false;
        for (i, c) in chars.iter().enumerate() {
            if *c == '我' && chars.get(i + 1) != Some(&'们') {
                hit = true;
                break;
            }
        }
        if hit {
            violations.push("第三人称里出现第一人称叙述".into());
        }
    }
    if let Some(limit) = baseline.max_sentence_length {
        if limit > 0 {
            let sentences: Vec<&str> = prose
                .split(|c| c == '。' || c == '！' || c == '？' || c == '!' || c == '?' || c == '\n')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            let long = sentences
                .iter()
                .filter(|s| word_count(s) > limit as usize)
                .count();
            if long > 0 {
                violations.push(format!("{long} 句超过 {limit} 字"));
            }
        }
    }
    envelope(serde_json::json!({ "violations": violations, "passed": violations.is_empty() }))
}


/// 8 个校验器一起跑：缺输入的项返回「跑不了」，让门禁记 pending。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ValidatorInput {
    pub chapter: u32,
    #[serde(default)]
    pub prose: String,
    #[serde(default)]
    pub outline: Option<serde_json::Value>,
    #[serde(default)]
    pub banned: Option<BannedTable>,
    #[serde(default)]
    pub citations: Option<Vec<Citation>>,
    #[serde(default)]
    pub world: Option<WorldGraph>,
    #[serde(default)]
    pub style: Option<StyleBaseline>,
    #[serde(default)]
    pub cognition_confirmed: Option<bool>,
    /// 上一章正文是否存在；None 表示未检查（首章之外要判 pending）。
    #[serde(default)]
    pub has_previous: Option<bool>,
    #[serde(default)]
    pub links: Vec<String>,
}

pub fn run_all(input: &ValidatorInput) -> crate::gate_engine::GateEnv {
    let prose = input.prose.as_str();
    let banned = input.banned.as_ref().map(|t| scan_banned(prose, t));
    let citation = input.citations.as_ref().map(|c| citation_envelope(c));
    let coverage = input.outline.as_ref().and_then(|o| {
        let beats: Vec<String> = o
            .get("beats")
            .and_then(|b| b.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        if beats.is_empty() {
            None
        } else {
            Some(coverage_envelope(&beats, prose, 0.5))
        }
    });
    let world = input.world.as_ref().map(|w| world_envelope(w, input.chapter));
    let continuity = input
        .has_previous
        .map(|prev| continuity_envelope(input.chapter, prev, &input.links));
    let cognition = input.cognition_confirmed.map(cognition_envelope);
    let capacity = input.outline.as_ref().map(|o| capacity_envelope(Some(o)));
    let style = input
        .style
        .as_ref()
        .map(|b| style_envelope(prose, b));
    crate::gate_engine::GateEnv {
        banned,
        citation,
        coverage,
        world_check: world,
        continuity,
        cognition,
        capacity,
        style,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> BannedTable {
        BannedTable {
            banned: vec!["众所周知".into()],
            fatigue: vec!["立刻".into()],
            ai_tone: vec!["不禁".into()],
            limits: None,
        }
    }

    #[test]
    fn banned_hit_becomes_blocking_not_error() {
        let env = scan_banned("众所周知，他立刻走了。", &table());
        assert!(env.error.is_none());
        assert_eq!(env.blocking.len(), 1);
        assert_eq!(env.blocking[0].code, "E_BANNED");
        assert!(env.blocking[0].msg.contains("众所周知"));
    }

    #[test]
    fn clean_prose_has_no_blocking_and_reports_density() {
        let env = scan_banned("他走了。", &table());
        assert!(env.blocking.is_empty());
        assert_eq!(env.data["fatigue"]["density"], 0.0);
    }

    #[test]
    fn missing_world_graph_is_unrunnable_not_pass() {
        let env = world_envelope(&WorldGraph { last_checked_chapter: None }, 3);
        assert_eq!(env.error.as_deref(), Some("E_NO_GRAPH"));
    }

    #[test]
    fn chapter_one_continuity_is_always_linked() {
        let env = continuity_envelope(1, false, &[]);
        assert_eq!(env.data["linked"], true);
        let env2 = continuity_envelope(3, false, &[]);
        assert_eq!(env2.data["linked"], false);
        let env3 = continuity_envelope(3, true, &["上一章".to_string()]);
        assert_eq!(env3.data["linked"], true);
    }

    #[test]
    fn capacity_needs_beats_and_target() {
        let ok = serde_json::json!({ "beats": ["甲", "乙"], "wordTarget": { "min": 100, "max": 800 } });
        assert_eq!(capacity_envelope(Some(&ok)).data["passed"], true);
        let too_tight = serde_json::json!({ "beats": ["甲", "乙"], "wordTarget": { "min": 100, "max": 200 } });
        assert_eq!(capacity_envelope(Some(&too_tight)).data["passed"], false);
        assert_eq!(capacity_envelope(None).error.as_deref(), Some("E_ARGS"));
    }

    #[test]
    fn style_flags_first_person_but_not_we() {
        let baseline = StyleBaseline { pov: Some("third".into()), forbidden_patterns: vec![], max_sentence_length: None };
        let hit = style_envelope("我来了。", &baseline);
        assert_eq!(hit.data["passed"], false);
        let ok = style_envelope("我们来了。", &baseline);
        assert_eq!(ok.data["passed"], true);
    }

    #[test]
    fn style_flags_forbidden_pattern_and_long_sentences() {
        let baseline = StyleBaseline {
            pov: None,
            forbidden_patterns: vec!["众所周知".into()],
            max_sentence_length: Some(5),
        };
        let env = style_envelope("众所周知，这句话特别长而且还是超出了限制。", &baseline);
        let violations = env.data["violations"].as_array().unwrap();
        assert!(violations.len() >= 1);
    }

    #[test]
    fn coverage_uses_bigrams_for_chinese() {
        let beats = vec!["林砚收摊".to_string()];
        let env = coverage_envelope(&beats, "林砚收了摊子", 0.5);
        assert_eq!(env.data["passed"], true, "bigram 命中「林砚」");
        assert_eq!(coverage_envelope(&[], "x", 0.5).error.as_deref(), Some("E_ARGS"));
    }

    #[test]
    fn citations_count_failures() {
        let env = citation_envelope(&[Citation { ok: Some(true) }, Citation { ok: Some(false) }]);
        assert_eq!(env.data["allOk"], false);
        assert_eq!(env.data["counts"]["failed"], 1);
    }
}
