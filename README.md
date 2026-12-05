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

## 目录结构

```text
.
├── src/                 # Vue 3 前端源码（入口 main.ts、根组件 App.vue）
├── public/              # 静态资源，原样拷贝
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

## 开发说明

前端与 Rust 之间通过 Tauri command 通信：在 `src-tauri/src/lib.rs` 中用 `#[tauri::command]` 定义并 `invoke_handler` 注册，前端用 `@tauri-apps/api/core` 的 `invoke` 调用（参见 `src/App.vue` 中的 `greet` 示例）。

## 许可证

未指定。
