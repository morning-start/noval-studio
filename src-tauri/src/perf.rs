//! 性能基准：长篇书稿下关键路径的耗时，用可重复的合成数据测，不靠"感觉快"。
//!
//! 覆盖三处会随章数线性增长的地方：书架扫描、全文搜索、概览统计。
//! 门槛写在断言里，超了就红——这是「1000 章不能卡死」的可执行版本。

#[cfg(test)]
mod tests {
    use crate::book::MANIFEST_FILE;
    use crate::shelf::AppState;
    use std::fs;
    use std::path::PathBuf;
    use std::time::Instant;

    fn temp_shelf(tag: &str) -> PathBuf {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("noval-perf-{tag}-{stamp}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 造一本书：给定时长的章节，正文长度可控。
    fn seed_book(root: &std::path::Path, chapters: usize, words_per_chapter: usize) {
        let book = root.join("性能书");
        fs::create_dir_all(book.join("章节/正文")).expect("建目录");
        fs::write(
            book.join(MANIFEST_FILE),
            r#"{"format":"noval-book/1","title":"性能书"}"#,
        )
        .expect("写清单");
        let body = "灯下有人。".repeat(words_per_chapter / 5 + 1);
        for i in 1..=chapters {
            let name = format!("第{:03}章.md", i);
            fs::write(book.join("章节/正文").join(name), &body).expect("写正文");
        }
    }

    #[test]
    fn shelf_scan_and_search_stay_fast_at_1000_chapters() {
        let shelf = temp_shelf("1000");
        seed_book(&shelf, 1000, 500);
        let state = AppState::new();
        state.boot(Some(shelf.to_string_lossy().into_owned())).expect("boot");

        // 先开书：search/overview 都要求有活动书。
        state.switch("性能书").expect("开书");

        // 1) 书架扫描：目录遍历 + 每本章节计数
        let t0 = Instant::now();
        let books = state.scan().expect("扫描");
        let scan_ms = t0.elapsed().as_millis();
        assert_eq!(books.len(), 1);
        assert_eq!(books[0].status, "ok", "书必须被识别为可用");
        assert!(books[0].has_manifest);

        // 2) 全文搜索：1000 章线性扫
        let t1 = Instant::now();
        let hits = state.search("灯下有人", 20).expect("搜索");
        let search_ms = t1.elapsed().as_millis();
        assert!(!hits.is_empty(), "必须搜到内容");
        assert!(hits.len() <= 20, "limit 生效");
        assert!(search_ms < 2000, "1000 章搜索应 < 2s，实际 {search_ms}ms");

        // 3) 概览统计：读全量正文
        let t2 = Instant::now();
        let overview = state.overview().expect("概览");
        let open_ms = t2.elapsed().as_millis();
        assert_eq!(overview.progress.chapters, 1000);
        assert!(overview.progress.words > 0, "字数统计必须基于真实正文");

        println!(
            "性能：scan={scan_ms}ms search={search_ms}ms open+overview={open_ms}ms（1000 章 × 500 字）"
        );

        // 书架扫描纯粹是目录遍历，不应该因为章节多而变慢
        assert!(scan_ms < 1500, "书架扫描应 < 1.5s，实际 {scan_ms}ms");
        // 概览要读 1000 个文件，给到 3s
        assert!(open_ms < 3000, "开书+概览应 < 3s，实际 {open_ms}ms");

        fs::remove_dir_all(&shelf).ok();
    }

    #[test]
    fn search_cost_scales_with_chapter_count_not_quadratically() {
        let small = temp_shelf("small");
        seed_book(&small, 100, 500);
        let big = temp_shelf("big");
        seed_book(&big, 1000, 500);

        let measure = |root: &std::path::Path| -> u128 {
            let state = AppState::new();
            state.boot(Some(root.to_string_lossy().into_owned())).expect("boot");
            state.switch("性能书").expect("开书");
            let t0 = Instant::now();
            let _ = state.search("灯下有人", 20).expect("search");
            t0.elapsed().as_micros()
        };
        let small_us = measure(&small);
        let big_us = measure(&big);
        // 10 倍章节 → 耗时应大致线性（放宽到 25 倍以内都算线性范围，避免抖动误判）
        assert!(
            big_us <= small_us.saturating_mul(25).max(50_000),
            "搜索耗时应线性增长：100 章 {small_us}us vs 1000 章 {big_us}us"
        );
        println!("搜索：100 章 {small_us}us，1000 章 {big_us}us");
        fs::remove_dir_all(&small).ok();
        fs::remove_dir_all(&big).ok();
    }
    #[test]
    fn snapshot_growth_does_not_slow_down_open_or_overview() {
        let root = temp_shelf("snap");
        seed_book(&root, 20, 300);
        let state = AppState::new();
        state.boot(Some(root.to_string_lossy().into_owned())).expect("boot");
        state.switch("性能书").expect("开书");
        let epoch = state.active().map(|a| a.epoch).unwrap_or(1);

        // 造大量版本快照：同一章反复写。
        for i in 0..200 {
            let body = format!("第 {i} 版正文。");
            let base = state
                .read_active("性能书", "章节/正文/第001章.md")
                .ok()
                .map(|r| r.revision);
            state
                .write_active("性能书", "章节/正文/第001章.md", &body, base.as_deref(), epoch, false)
                .expect("写");
        }
        let versions_root = root.join("性能书").join("versions");
        let snapshot_files = count_files(&versions_root);
        assert!(snapshot_files >= 100, "应产生大量快照，实际 {snapshot_files}");

        let t0 = Instant::now();
        let overview = state.overview().expect("概览");
        let overview_ms = t0.elapsed().as_millis();
        assert_eq!(overview.progress.chapters, 20);

        let t1 = Instant::now();
        let books = state.scan().expect("扫描");
        let scan_ms = t1.elapsed().as_millis();
        assert_eq!(books.len(), 1);

        println!("快照 {snapshot_files} 个：overview={overview_ms}ms scan={scan_ms}ms");
        assert!(overview_ms < 3000, "快照膨胀后概览应仍 < 3s，实际 {overview_ms}ms");
        assert!(scan_ms < 1500, "快照膨胀后扫描应仍 < 1.5s，实际 {scan_ms}ms");
        fs::remove_dir_all(&root).ok();
    }

    /// 一本「完整」的书：正文 + 章纲 + 摘要 + 世界观 + 版本快照。
    /// 之前只测过纯正文，等于把最容易变慢的部分（章纲/摘要/快照目录）跳过去了。
    #[test]
    fn complete_book_with_outlines_summaries_and_snapshots() {
        let root = temp_shelf("complete");
        let book = root.join("完整书");
        fs::create_dir_all(book.join("章节/正文")).unwrap();
        fs::create_dir_all(book.join("章节/章纲")).unwrap();
        fs::create_dir_all(book.join("账本/摘要")).unwrap();
        fs::create_dir_all(book.join("设定")).unwrap();
        fs::write(
            book.join(MANIFEST_FILE),
            r#"{"format":"noval-book/1","title":"完整书"}"#,
        )
        .unwrap();
        fs::write(
            book.join("设定/world-graph.json"),
            r#"{"characters":[{"id":"灯下人"}],"places":[{"id":"长街"}]}"#,
        )
        .unwrap();

        let chapters = 300;
        let body = "灯下有人。".repeat(160);
        for i in 1..=chapters {
            let n = format!("{:03}", i);
            fs::write(book.join(format!("章节/正文/第{n}章.md")), &body).unwrap();
            fs::write(book.join(format!("章节/章纲/第{n}章.md")), format!("# 第{i}章章纲\n- 事件：灯下见人\n")).unwrap();
            fs::write(book.join(format!("账本/摘要/第{n}章.json")), format!(r#"{{"chapter":{i},"summary":"灯下见人"}}"#)).unwrap();
        }

        let state = AppState::new();
        state.boot(Some(root.to_string_lossy().into_owned())).unwrap();
        state.switch("完整书").unwrap();
        let epoch = state.active().map(|a| a.epoch).unwrap_or(1);

        // 造 100 个快照：同一章反复写，模拟真实改稿。
        for i in 0..100 {
            let base = state
                .read_active("完整书", "章节/正文/第001章.md")
                .ok()
                .map(|r| r.revision);
            state
                .write_active(
                    "完整书",
                    "章节/正文/第001章.md",
                    &format!("第 {i} 版。"),
                    base.as_deref(),
                    epoch,
                    false,
                )
                .expect("写");
        }

        // 1) 概览：章数、字数、摘要、章纲都从磁盘派生
        let t0 = Instant::now();
        let overview = state.overview().expect("概览");
        let overview_ms = t0.elapsed().as_millis();
        assert_eq!(overview.progress.chapters, chapters, "章数必须来自磁盘");
        assert_eq!(overview.progress.outlines, chapters, "章纲数必须来自磁盘");
        assert_eq!(overview.progress.summaries, chapters, "摘要数必须来自磁盘");
        assert!(overview.progress.words > 0);

        // 2) 搜索：完整书里也能扫
        let t1 = Instant::now();
        let hits = state.search("灯下有人", 20).expect("搜索");
        let search_ms = t1.elapsed().as_millis();
        assert!(!hits.is_empty());

        // 3) 版本列表：100 个快照下仍要快
        let t2 = Instant::now();
        let versions = state.versions().expect("版本列表");
        let versions_ms = t2.elapsed().as_millis();
        assert!(versions.len() >= 100, "快照应有 100 个，实际 {}", versions.len());

        println!(
            "完整书：{} 章，overview={overview_ms}ms search={search_ms}ms versions({})={versions_ms}ms",
            chapters,
            versions.len()
        );
        assert!(overview_ms < 3000, "完整书概览应 < 3s，实际 {overview_ms}ms");
        assert!(search_ms < 1500, "完整书搜索应 < 1.5s，实际 {search_ms}ms");
        assert!(versions_ms < 800, "版本列表应 < 800ms，实际 {versions_ms}ms");

        fs::remove_dir_all(&root).ok();
    }

    fn count_files(dir: &std::path::Path) -> usize {
        if !dir.exists() {
            return 0;
        }
        let mut total = 0;
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            if let Ok(entries) = fs::read_dir(&current) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path.is_dir() {
                        stack.push(path);
                    } else {
                        total += 1;
                    }
                }
            }
        }
        total
    }
}
