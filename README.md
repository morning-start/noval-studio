# noval-studio

基于 **Tauri 2 + Vue 3 + TypeScript + Vite** 的桌面应用。

## 环境要求

- [Bun](https://bun.sh/)（包管理与脚本运行）
- [Rust](https://www.rust-lang.org/tools/install)（stable，含 `cargo`）
- 对应平台的 [Tauri 系统依赖](https://tauri.app/start/prerequisites/)
  - Windows：WebView2（Windows 10/11 自带）、Microsoft C++ 生成工具
  - macOS：Xcode Command Line Tools
  - Linux：`libwebkit2gtk-4.1-dev`、`libappindicator3-dev`、`librsvg2-dev`、`patchelf` 等

## 常用命令

| 命令 | 说明 |
| --- | --- |
| `bun install` | 安装前端依赖 |
| `bun run dev` | 仅启动 Vite 前端开发服务器（http://localhost:1420） |
| `bun run build` | 类型检查并构建前端到 `dist/` |
| `bun run tauri dev` | 启动完整桌面应用（前端热更新 + Rust 编译） |
| `bun run tauri build` | 构建可分发的桌面安装包 |
| `bun run seed:sample` | 把 `fixtures/示例小说` 复制到默认书架（不覆盖已有书，`--force` 重置） |

## 目录结构

```text
.
├── src/                 # Vue 3 前端源码（入口 main.ts、根组件 App.vue）
├── public/              # 静态资源，原样拷贝
├── fixtures/           # 书稿数据（示例小说），不参与前端构建
├── src-tauri/           # Rust 后端与 Tauri 配置
│   ├── src/             # Rust 源码（main.rs 入口、lib.rs 应用装配）
│   ├── capabilities/    # 权限声明
│   ├── icons/           # 应用图标
│   ├── Cargo.toml
│   └── tauri.conf.json  # 应用名、窗口、打包等配置
├── index.html           # Vite 入口 HTML
├── vite.config.ts       # Vite 配置（Tauri 固定端口 1420）
└── package.json
```

> 修改应用名 / 窗口标题 / 标识符：编辑 `src-tauri/tauri.conf.json`，其中 `productName`、`identifier`、`app.windows[0].title` 需保持一致。

## 书稿数据与示例

- **应用启动时书架是空的**，不会自动生成书、正文或示例数据。
- 小说正文、设定、章纲、摘要只来自书架目录里的文件；`src/` 里只有界面文案，不内置任何小说段落。
- `fixtures/示例小说/` 是一本完整的示例书（`noval-book.json` + 立意 + 世界图 + 卷纲 + 事件链 + 章纲 + 正文 + 摘要），是**数据文件**，不是代码。
- 放进默认书架：

  ```powershell
  bun run seed:sample
  ```

  已有同名书时不覆盖；要重置加 `--force`。
- Rust/Vitest 测试只写系统临时目录，不写用户的 `%USERPROFILE%\NovalStudio\books`。

## 开发说明

前端与 Rust 之间通过 Tauri command 通信：在 `src-tauri/src/lib.rs` 中注册命令，前端用 `@tauri-apps/api/core` 的 `invoke` 调用。当前命令与验收点见 [实现记录](docs/design/实现记录.md) 和 [后续执行计划](docs/design/后续执行计划.md)。书稿目录、文件职责与权限留位见 [书稿存储结构](docs/design/04-书稿存储结构.md)；Agent 能做什么、物理隔离怎么做见 [Agent 隔离与权限](docs/design/05-Agent隔离与权限.md)；后续场景与批次见 [后续目标与场景](docs/design/06-后续目标与场景.md)、[后续批次与排序](docs/design/07-后续批次与矩阵.md)。

## 许可证

未指定。
