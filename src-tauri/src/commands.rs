//! Tauri 命令：书架、开书、切书、活动书。
//! 数据不变量在 shelf/book/store 里；命令只做参数透传。

use crate::book::BookError;
use crate::gate::GateOutcome;
use crate::phase::PhaseLayer;
use crate::review::ReviewOutcome;
use crate::search::SearchHit;
use crate::pack::{self, PackInfo};
use crate::shelf::{ActiveInfo, AppState, AuditOutcome, BootInfo, ReadOutcome, ShelfBook, WriteOutcome};
use crate::state::Overview;
use tauri::{Manager, State};

#[tauri::command]
pub fn app_boot(
    state: State<'_, AppState>,
    shelf_root: Option<String>,
) -> Result<BootInfo, BookError> {
    state.boot(shelf_root)
}

#[tauri::command]
pub fn shelf_scan(state: State<'_, AppState>) -> Result<Vec<ShelfBook>, BookError> {
    state.scan()
}

#[tauri::command]
pub fn book_switch(state: State<'_, AppState>, id: String) -> Result<ActiveInfo, BookError> {
    state.switch(&id)
}

#[tauri::command]
pub fn book_create(state: State<'_, AppState>, title: String) -> Result<ActiveInfo, BookError> {
    state.create(&title)
}

#[tauri::command]
pub fn book_search(
    state: State<'_, AppState>,
    query: String,
    limit: Option<usize>,
) -> Result<Vec<SearchHit>, BookError> {
    state.search(&query, limit.unwrap_or(20))
}

#[tauri::command]
pub fn sandbox_prepare(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<crate::sandbox::AgentSandbox, BookError> {
    state.prepare_sandbox(&run_id)
}

#[tauri::command]
pub fn worker_prepare(
    state: State<'_, AppState>,
    run_id: String,
) -> Result<crate::worker::WorkerWorkspace, BookError> {
    state.prepare_worker(&run_id)
}

#[tauri::command]
pub fn book_versions(state: State<'_, AppState>) -> Result<Vec<String>, BookError> {
    state.versions()
}

#[tauri::command]
pub fn book_rollback(
    state: State<'_, AppState>,
    book_id: String,
    epoch: u64,
    layer: String,
    version: String,
    rel: String,
    base_revision: String,
) -> Result<WriteOutcome, BookError> {
    state.rollback(&book_id, epoch, &layer, &version, &rel, &base_revision)
}

#[tauri::command]
pub fn book_recover(state: State<'_, AppState>) -> Result<usize, BookError> {
    state.recover()
}

#[tauri::command]
pub fn pack_export(state: State<'_, AppState>, path: String) -> Result<PackInfo, BookError> {
    state.pack_export(&path)
}

#[tauri::command]
pub fn pack_import(state: State<'_, AppState>, path: String) -> Result<PackInfo, BookError> {
    state.pack_import(&path)
}

#[tauri::command]
pub fn pack_inspect(path: String) -> Result<PackInfo, BookError> {
    pack::inspect(std::path::Path::new(&path))
}

/// 中断当前 Agent 运行：只置一个标志，循环在轮次之间停下。
/// 不做线程强杀——那会留下写了一半的文件。
#[tauri::command]
pub fn agent_cancel(state: State<'_, AppState>) -> bool {
    state.request_cancel();
    true
}

/// 读用户配置：永远返回一份可用配置，读不出来时带一句原因。
#[tauri::command]
pub fn config_load() -> serde_json::Value {
    let (config, warning) = crate::config::load(&crate::config::default_path());
    serde_json::json!({ "config": config, "warning": warning })
}

/// 存用户配置：只写非密钥字段（模块层面也保证没有 apiKey）。
#[tauri::command]
pub fn config_save(config: crate::config::AppConfig) -> Result<(), BookError> {
    crate::config::save(&crate::config::default_path(), &config)
}
#[tauri::command]
pub fn book_active(state: State<'_, AppState>) -> Option<ActiveInfo> {
    state.active()
}

#[tauri::command]
pub fn phase_approve(
    state: State<'_, AppState>,
    book_id: String,
    epoch: u64,
    layer: String,
) -> Result<Vec<PhaseLayer>, BookError> {
    state.phase_approve(&book_id, epoch, &layer)
}

#[tauri::command]
pub fn gate_save(
    state: State<'_, AppState>,
    book_id: String,
    epoch: u64,
    report: serde_json::Value,
) -> Result<GateOutcome, BookError> {
    state.gate_save(&book_id, epoch, &report)
}

#[tauri::command]
pub fn phase_state(
    state: State<'_, AppState>,
    book_id: String,
) -> Result<Vec<PhaseLayer>, BookError> {
    state.phase_state(&book_id)
}

#[tauri::command]
pub fn phase_submit(
    state: State<'_, AppState>,
    book_id: String,
    epoch: u64,
    layer: String,
) -> Result<Vec<PhaseLayer>, BookError> {
    state.phase_submit(&book_id, epoch, &layer)
}

#[tauri::command]
pub fn review_save(
    state: State<'_, AppState>,
    book_id: String,
    epoch: u64,
    report: serde_json::Value,
) -> Result<ReviewOutcome, BookError> {
    state.review_save(&book_id, epoch, &report)
}

#[tauri::command]
pub fn append_audit(
    state: State<'_, AppState>,
    book_id: String,
    epoch: u64,
    event: serde_json::Value,
) -> Result<AuditOutcome, BookError> {
    state.append_audit(&book_id, epoch, event)
}

#[tauri::command]
pub fn read_managed(
    state: State<'_, AppState>,
    book_id: String,
    rel: String,
) -> Result<ReadOutcome, BookError> {
    state.read_active(&book_id, &rel)
}

#[tauri::command]
pub fn write_managed(
    state: State<'_, AppState>,
    book_id: String,
    rel: String,
    content: String,
    base_revision: Option<String>,
    epoch: u64,
    force: Option<bool>,
) -> Result<WriteOutcome, BookError> {
    state.write_active(
        &book_id,
        &rel,
        &content,
        base_revision.as_deref(),
        epoch,
        force.unwrap_or(false),
    )
}

#[tauri::command]
pub fn overview_load(state: State<'_, AppState>) -> Result<Overview, BookError> {
    state.overview()
}

/// 模型调用放在 Rust 侧：webview 打局域网网关会被 CORS 拦，密钥也不必交给页面。
/// 门禁判定：输入是章纲 + 正文 + 校验器信封，输出 4×12 报告。判定在后端，前端只展示。
/// 一次跑齐 8 个校验器，返回门禁要的信封集合。
/// 编排推进：给定上一次状态与这次工具结果，返回新状态。纯函数，无副作用。
#[tauri::command]
pub fn orchestration_step(
    state: crate::orchestration::OrchestrationState,
    ok: bool,
    current_epoch: u64,
) -> crate::orchestration::OrchestrationState {
    crate::orchestration::after_tool_call(state, ok, current_epoch)
}

/// 审读报告解析：只校验结构，不替人判断结论。
#[tauri::command]
pub fn review_parse(
    text: String,
    current_revision: Option<String>,
) -> Result<crate::orchestration::ReviewImport, BookError> {
    crate::orchestration::parse_review_report(&text, current_revision.as_deref())
        .map_err(|e| BookError::new("E_ARGS", e))
}

#[tauri::command]
pub fn validators_run(input: crate::validators::ValidatorInput) -> crate::gate_engine::GateEnv {
    crate::validators::run_all(&input)
}

#[tauri::command]
pub fn gate_compute(input: crate::gate_engine::GateInput) -> crate::gate_engine::GateReport {
    crate::gate_engine::compute(&input)
}

/// readiness：五处输入聚合；成败都在这里算。
#[tauri::command]
pub fn readiness_check(input: crate::readiness::ReadinessInput) -> crate::readiness::ReadinessResult {
    crate::readiness::chapter_readiness(&input)
}

/// 定稿：只有作者能过；Agent/审读方一律 E_PERM。
#[tauri::command]
pub fn readiness_finalize(
    input: crate::readiness::ReadinessInput,
    actor: String,
) -> crate::readiness::FinalizeResult {
    crate::readiness::finalize_chapter(&input, &actor)
}

/// 纯裁决：给定角色/工具/路径，返回是否放行与对应审计行。不执行任何 IO。
/// 上下文组装：按预算与优先级挑选块，返回拼接结果与每块的取舍记录。
/// 跑一次 Agent 循环：脚本化轮次（真实模型接线由 llm 层负责）。
/// 返回每一步的裁决与落盘结果，便于界面与复盘。
/// 真实模型驱动：给定 chat 配置，跑完整循环（模型 → 工具 → 裁决 → 落盘 → 观察）。
/// 一次 Agent 运行可能要几十秒。**必须是 async + spawn_blocking**：
/// 同步命令跑在窗口线程上，会把整个界面卡住——用户点不了切书，取消也就永远触发不了。
#[tauri::command]
pub async fn agent_run_chat(
    app: tauri::AppHandle,
    book_id: String,
    chat: crate::llm::ChatArgs,
    max_rounds: Option<u32>,
) -> Result<crate::agent_loop::RunOutcome, BookError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        // 清掉上一次遗留的中断，别让新运行一启动就停。
        state.take_cancel();
        let active = state
            .active()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        let mut env = crate::agent_env::BookEnv::new(&state, book_id, active.epoch, Vec::new());
        env.chat = Some(chat);
        let limits = crate::agent_loop::Limits {
            max_rounds: max_rounds.unwrap_or(6),
            max_tool_calls: 16,
        };
        crate::agent_loop::run(&mut env, limits).map_err(|e| BookError::new("E_IO", e))
    })
    .await
    .map_err(|e| BookError::new("E_IO", format!("运行线程失败：{e}")))?
}

/// 脚本化运行：和 agent_run_chat 一样必须离开窗口线程。
/// 脚本轮次很快，但它会真的写盘；卡在窗口线程上没有好处。
#[tauri::command]
pub async fn agent_run(
    app: tauri::AppHandle,
    book_id: String,
    script: Vec<crate::tools::ToolTurn>,
    max_rounds: Option<u32>,
) -> Result<crate::agent_loop::RunOutcome, BookError> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        state.take_cancel();
        let active = state
            .active()
            .ok_or_else(|| BookError::new("E_NOT_ACTIVE_BOOK", "还没有活动书"))?;
        let mut env = crate::agent_env::BookEnv::new(&state, book_id, active.epoch, script);
        let limits = crate::agent_loop::Limits {
            max_rounds: max_rounds.unwrap_or(8),
            max_tool_calls: 16,
        };
        crate::agent_loop::run(&mut env, limits).map_err(|e| BookError::new("E_IO", e))
    })
    .await
    .map_err(|e| BookError::new("E_IO", format!("运行线程失败：{e}")))?
}

#[tauri::command]
pub fn context_assemble(
    blocks: Vec<crate::context::Block>,
    budget: usize,
    separator: Option<String>,
) -> crate::context::Assembled {
    crate::context::assemble(&blocks, budget, separator.as_deref().unwrap_or("\n\n"))
}

#[tauri::command]
pub fn agent_decide(request: crate::agent_gateway::ToolRequest) -> crate::agent_gateway::ToolDecision {
    crate::agent_gateway::decide(&request)
}

/// 流式补全：把增量通过 Channel 推给前端，返回最终统计。
#[tauri::command]
pub async fn llm_stream(
    args: crate::llm::ChatArgs,
    on_event: tauri::ipc::Channel<serde_json::Value>,
) -> Result<crate::stream::StreamSummary, BookError> {
    let summary = crate::stream::stream_chat(&args, |event| {
        let payload = match &event {
            crate::tools::StreamEvent::Text(t) => serde_json::json!({ "kind": "text", "text": t }),
            crate::tools::StreamEvent::ToolCall(c) => serde_json::json!({ "kind": "tool", "call": c }),
            crate::tools::StreamEvent::Done => serde_json::json!({ "kind": "done" }),
            crate::tools::StreamEvent::Other => serde_json::json!({ "kind": "other" }),
        };
        on_event.send(payload).is_ok()
    })
    .await?;
    Ok(summary)
}

#[tauri::command]
pub async fn llm_chat(args: crate::llm::ChatArgs) -> Result<crate::llm::ChatResult, BookError> {
    crate::llm::chat(args).await
}
