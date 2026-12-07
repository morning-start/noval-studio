//! Agent 工具网关：谁能调什么、能碰哪些路径、拒绝怎么记账。
//!
//! 三个概念分开，不要混：
//!   - 角色（actor）：谁在发起
//!   - 工具（tool）：做什么动作
//!   - 路径区（zone）：动作落在书里哪个区；证据/配置/暂存区对 Agent 永久不可达
//!
//! 判定顺序：先停用 → 再角色 → 再路径区 → 最后工具。任一步拒绝即不执行，并留审计。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Actor {
    Agent,
    Author,
    Reviewer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Zone {
    /// 可读可写的正文区
    Prose,
    /// 可读的稿件区（章纲/设定/大纲）
    Outline,
    /// 账本：Agent 可读
    Ledger,
    /// 审读报告：Agent 不可达
    Review,
    /// 审计与追踪：任何人不得经工具写
    Audit,
    /// 配置与暂存：不可达
    Config,
    /// 沙箱 scratch：Agent 专属可写
    Scratch,
}

/// 路径 → 区。未知路径一律判为 Config（最严），不做猜测。
pub fn zone_of(path: &str) -> Zone {
    let p = path.replace('\\', "/");
    let p = p.trim_start_matches("./");
    if p.starts_with("章节/正文/") {
        return Zone::Prose;
    }
    if p.starts_with("章节/章纲/") || p.starts_with("设定/") || p.starts_with("大纲/") || p.starts_with("账本/") {
        return if p.starts_with("账本/") { Zone::Ledger } else { Zone::Outline };
    }
    if p.starts_with("审读/") {
        return Zone::Review;
    }
    if p.starts_with("追踪/") {
        return Zone::Audit;
    }
    if p.starts_with(".scratch/") || p.starts_with("scratch/") {
        return Zone::Scratch;
    }
    Zone::Config
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    ReadOverview,
    ReadChapter,
    ReadOutline,
    ReadWorld,
    ReadLedger,
    ReadReadiness,
    WriteProse,
    WriteOutline,
    WriteWorld,
    WriteVolume,
    WriteEventChain,
    WriteSummary,
    Finalize,
    WriteReview,
    ReadAudit,
}

fn is_read(tool: Tool) -> bool {
    matches!(
        tool,
        Tool::ReadOverview
            | Tool::ReadChapter
            | Tool::ReadOutline
            | Tool::ReadWorld
            | Tool::ReadLedger
            | Tool::ReadReadiness
            | Tool::ReadAudit
    )
}

/// Agent 能用的工具：只读 + 写稿件；定稿与写审读报告永远不行。
pub fn agent_may_use(tool: Tool) -> bool {
    match tool {
        Tool::Finalize | Tool::WriteReview => false,
        _ => true,
    }
}

/// 路径区对 Agent 的可达性：证据、配置不可达；其它按工具区分读写。
pub fn agent_may_touch(zone: Zone) -> bool {
    !matches!(zone, Zone::Review | Zone::Audit | Zone::Config)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolRequest {
    pub actor: Actor,
    pub tool: Tool,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub force: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDecision {
    pub allowed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    pub audit: AuditLine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLine {
    pub action: String,
    pub actor: String,
    pub tool: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub zone: String,
}

fn line(request: &ToolRequest, action: &str, reason: Option<String>) -> AuditLine {
    let zone = request.path.as_deref().map(zone_of).map(|z| format!("{z:?}")).unwrap_or_else(|| "None".into());
    AuditLine {
        action: action.to_string(),
        actor: format!("{:?}", request.actor).to_lowercase(),
        tool: format!("{:?}", request.tool),
        path: request.path.clone(),
        reason,
        zone,
    }
}

/// 唯一裁决入口：返回 allow / deny 与对应审计行。
pub fn decide(request: &ToolRequest) -> ToolDecision {
    let deny = |code: &str, message: String| ToolDecision {
        allowed: false,
        code: Some(code.to_string()),
        message: Some(message.clone()),
        audit: line(request, "rejected", Some(message)),
    };

    // force 只对作者的显式冲突覆盖有意义；任何角色用它绕权限都不行。
    if request.force {
        return deny("E_PERM", "force 不能用来绕过权限".into());
    }

    match request.actor {
        Actor::Agent => {
            if !agent_may_use(request.tool) {
                return deny("E_PERM", format!("Agent 不能调用 {:?}", request.tool));
            }
            if let Some(path) = &request.path {
                let zone = zone_of(path);
                if !agent_may_touch(zone) {
                    return deny("E_PERM", format!("路径不可访问：{path}"));
                }
                // 写正文必须落在正文区；写章纲必须落在稿件区。
                match request.tool {
                    Tool::WriteProse if zone != Zone::Prose => {
                        return deny("E_PERM", format!("write_prose 只能写正文区：{path}"));
                    }
                    Tool::WriteOutline if zone != Zone::Outline => {
                        return deny("E_PERM", format!("write_outline 只能写稿件区：{path}"));
                    }
                    _ => {}
                }
            }
            ToolDecision { allowed: true, code: None, message: None, audit: line(request, "allowed", None) }
        }
        Actor::Reviewer => {
            if is_read(request.tool) || request.tool == Tool::WriteReview {
                ToolDecision { allowed: true, code: None, message: None, audit: line(request, "allowed", None) }
            } else {
                deny("E_PERM", "审读方只能读与写审读报告".into())
            }
        }
        Actor::Author => ToolDecision { allowed: true, code: None, message: None, audit: line(request, "allowed", None) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(actor: Actor, tool: Tool, path: Option<&str>) -> ToolRequest {
        ToolRequest { actor, tool, path: path.map(str::to_string), force: false }
    }

    #[test]
    fn zones_are_mapped_without_guessing() {
        assert_eq!(zone_of("章节/正文/第001章.md"), Zone::Prose);
        assert_eq!(zone_of("章节/章纲/第001章.md"), Zone::Outline);
        assert_eq!(zone_of("设定/world-graph.json"), Zone::Outline);
        assert_eq!(zone_of("账本/禁词.json"), Zone::Ledger);
        assert_eq!(zone_of("审读/报告.json"), Zone::Review);
        assert_eq!(zone_of("追踪/audit.jsonl"), Zone::Audit);
        assert_eq!(zone_of("随便什么"), Zone::Config);
        assert_eq!(zone_of("..\\..\\etc"), Zone::Config);
    }

    #[test]
    fn agent_can_write_prose_but_not_evidence() {
        assert!(decide(&req(Actor::Agent, Tool::WriteProse, Some("章节/正文/第001章.md"))).allowed);
        let denied = decide(&req(Actor::Agent, Tool::WriteProse, Some("审读/报告.json")));
        assert!(!denied.allowed);
        assert_eq!(denied.code.unwrap(), "E_PERM");
    }

    #[test]
    fn write_prose_into_outline_zone_is_refused() {
        let d = decide(&req(Actor::Agent, Tool::WriteProse, Some("设定/world-graph.json")));
        assert!(!d.allowed);
        assert!(d.message.unwrap().contains("只能写正文区"));
    }

    #[test]
    fn agent_never_finalizes_or_writes_review() {
        assert!(!decide(&req(Actor::Agent, Tool::Finalize, None)).allowed);
        assert!(!decide(&req(Actor::Agent, Tool::WriteReview, Some("审读/报告.json"))).allowed);
    }

    #[test]
    fn force_cannot_bypass_permissions() {
        let mut r = req(Actor::Agent, Tool::Finalize, None);
        r.force = true;
        let d = decide(&r);
        assert!(!d.allowed);
        assert!(d.message.unwrap().contains("force"));
    }

    #[test]
    fn reviewer_reads_and_writes_report_only() {
        assert!(decide(&req(Actor::Reviewer, Tool::ReadChapter, Some("章节/正文/第001章.md"))).allowed);
        assert!(decide(&req(Actor::Reviewer, Tool::WriteReview, Some("审读/报告.json"))).allowed);
        assert!(!decide(&req(Actor::Reviewer, Tool::WriteProse, Some("章节/正文/第001章.md"))).allowed);
    }

    #[test]
    fn author_can_do_everything() {
        assert!(decide(&req(Actor::Author, Tool::Finalize, None)).allowed);
        assert!(decide(&req(Actor::Author, Tool::WriteProse, Some("章节/正文/第001章.md"))).allowed);
    }

    #[test]
    fn every_decision_leaves_an_audit_line() {
        let allow = decide(&req(Actor::Agent, Tool::ReadChapter, Some("章节/正文/第001章.md")));
        assert_eq!(allow.audit.action, "allowed");
        assert_eq!(allow.audit.actor, "agent");
        assert_eq!(allow.audit.zone, "Prose");
        let deny = decide(&req(Actor::Agent, Tool::Finalize, None));
        assert_eq!(deny.audit.action, "rejected");
        assert!(deny.audit.reason.is_some());
    }
}
