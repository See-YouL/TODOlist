# Operation.md

本文件为供 AI Agent 工具撰写的操作日志文件，用于追踪每次对工程文件的变更。

## 记录规范

1. **顶部追加**：每次新的操作记录都必须在下方 `## 操作记录` 区域的**顶部**进行追加（即最新记录位于最上方）。
2. **必填字段**：每条日志必须完整记录以下五项信息：
   - **日期时间**
   - **修改的文件**
   - **修改文件的作用**
   - **Agent 工具**
   - **大语言模型**

### 记录模板

```markdown
### YYYY-MM-DD HH:MM:SS (+08:00)

- **修改的文件**：`文件路径`（新增 / 修改 / 删除）
- **修改文件的作用**：说明本次修改的目的与作用
- **Agent 工具**：执行本次操作的 AI Agent 工具名称
- **大语言模型**：执行本次操作的大语言模型名称
```

---

## 操作记录

### 2026-12-19 01:17:51 (+08:00)

- **修改的文件**：`README.md`、`AGENTS.md`、`Operation.md`。
- **修改文件的作用**：准备 v0.1.0 正式发布。将首页改为中文应用介绍，提供 Windows x64 安装包链接、使用指南、签名提示、SHA-256 和构建命令，折叠工程目录并同步目录说明。沿用本次测试生成的安装包，实机验收待确认。
- **Agent 工具**：Codex
- **大语言模型**：GPT-6

### 2026-12-19 01:13:02 (+08:00)

- **修改的文件**：同步 `README.md` 和 `AGENTS.md` 的目录结构，更新 `Operation.md`。构建涉及 `Project/dist/`、`Project/src-tauri/gen/schemas/` 和 `Project/src-tauri/target/`，生成 `release/bundle/nsis/TODOlist_0.1.0_x64-setup.exe`（相对 target 目录）。
- **修改文件的作用**：复验 Phase 4 并重新打包。沙箱网络超时后重试成功，前端类型检查和生产构建通过，`cargo test --locked` 通过 14 项，NSIS 安装包为 2,452,968 字节，未签名。SHA-256 为 `297FCA9D8215EB3F74166A0FF9977DFD0C2B67E21AC2364780624DA4846D3CCE`。
- **待实机验收**：干净安装、升级与卸载，跨天与重启持久化，多屏混合 DPI、展开缩放与编辑锁定，休眠补发、托盘、快捷键、自启及空闲资源占用。本次未安装或卸载应用。
- **Agent 工具**：Codex
- **大语言模型**：GPT-6

### 2026-12-17 20:46:18 (+08:00)

- **修改的文件**：
  - `Project/src-tauri/nsis/hooks.nsh`（新增）
  - `Project/src-tauri/src/db/mod.rs`、`Project/src-tauri/src/window/mod.rs`、`Project/src-tauri/src/commands/mod.rs`、`Project/src-tauri/src/lib.rs`（修改）
  - `Project/src-tauri/tauri.conf.json`、`Project/src-tauri/Cargo.toml`（修改）
  - `Project/src/types/todo.ts`、`Project/src/api/todo.ts`、`Project/src/api/window.ts`、`Project/src/style.css`、`Project/src/components/DockedBarView.vue`、`Project/src/components/FloatingView.vue`（修改）
  - `README.md`、`AGENTS.md`、`Operation.md`（修改）
- **修改文件的作用**：
  - 执行 Phase 4 计划：扩展 `AppSettings` 持久化支持失焦透明度（`blur_opacity`，45~100）、边缘吸附展开方式（`expand_mode`：`hover` / `click`）与三套界面主题（`theme`：`slate` / `midnight` / `light`）。
  - 在 `db/mod.rs` 新增 SQLite 完整性校验（`PRAGMA quick_check`）、损坏库自动隔离与备份优先恢复机制，以及每日自动滚动快照备份（最多保留 5 份）与手动备份 IPC（`db_health_get`、`db_backup_now`）。
  - 在 `window/mod.rs` 补全多屏拔插与分辨率变化时的悬浮窗口离屏自动居中与越界贴合保护，新增吸附态一键收起动作（`collapse`）与默认悬浮尺寸初始化。
  - 完善前端设置面板与视觉打磨：新增失焦透明度滑块与平滑淡化、悬停/点击双展开模式、三套主题适配悬浮窗与吸附条、数据库容灾提示与手动备份入口、吸附展开态收起按钮，以及待办列表两行截断（`line-clamp-2` + 任意字符断行）与横竖吸附条溢出截断。
  - 配置 Windows NSIS 中文安装包（`SimpChinese`、`currentUser` 免管理员安装、WebView2 `downloadBootstrapper` 静默引导、`lzma` 压缩、应用与安装器图标、开始菜单目录），并新增 `nsis/hooks.nsh` 在卸载后自动清理开机自启注册表残留。
  - 验证通过：`pnpm --dir Project build`（`vue-tsc` + `vite build`）、`cargo test`（14 项单元与压力测试全通过，含损坏库恢复、500 条批量压力与多屏离屏复位测试）、`pnpm --dir Project tauri build --bundles nsis` 成功产出 `TODOlist_0.1.0_x64-setup.exe`（2.34 MiB，满足 `< 10 MB` 目标）。
  - 同步更新 `README.md` 与 `AGENTS.md` 目录结构，并在 `Operation.md` 顶部追加本次操作日志。
- **Agent 工具**：Antigravity
- **大语言模型**：Gemini 4 Neon (High)

### 2026-12-17 20:09:49 (+08:00)

- **修改的文件**：
  - `Project/src-tauri/src/reminder/mod.rs`（新增）
  - `Project/src-tauri/Cargo.toml`、`Project/src-tauri/Cargo.lock`、`Project/src-tauri/capabilities/default.json`（修改）
  - `Project/src-tauri/src/db/mod.rs`、`Project/src-tauri/src/commands/mod.rs`、`Project/src-tauri/src/window/mod.rs`、`Project/src-tauri/src/lib.rs`（修改）
  - `Project/src/types/todo.ts`、`Project/src/api/todo.ts`、`Project/src/components/DockedBarView.vue`、`Project/src/components/FloatingView.vue`（修改）
  - `README.md`、`AGENTS.md`、`Operation.md`（修改）
- **修改文件的作用**：
  - 执行 Phase 3 计划，引入 `tokio`、`tauri-plugin-notification`、`tauri-plugin-autostart` 与 `tauri-plugin-global-shortcut`，新增基于 `tokio::select!` 的单定时器后台提醒调度器 `reminder/mod.rs`，支持 Windows 原生 Toast 通知与 `todo:reminder-triggered` 前端事件广播，避免空转轮询。
  - 为 SQLite `todos` 表平滑迁移增加 `reminded_at` 防重发字段及索引，新增待提醒查询、延后提醒（Snooze）与设置项持久化（`reminder_sound_enabled`、`global_shortcut`）。
  - 在 Win32 窗口子类监听 `WM_POWERBROADCAST`、`WM_TIMECHANGE` 与 `WM_WTSSESSION_CHANGE`（锁屏解锁），实现休眠/锁屏唤醒后自动检查补发错过提醒；新增窗口居中复位与快捷呼出展开逻辑。
  - 升级系统托盘右键菜单（显示/隐藏、窗口置顶同步、恢复居中位置、开机自启同步、退出），并接入全局快捷键（默认 `Alt+Space`，冲突时优雅降级提示并支持设置页切换）实现快速呼出并聚焦输入框。
  - 在前端新增到点/补发提醒交互横幅（定位、延后 10 分钟、一键完成）、列表高亮与轻提示音、吸附条脉冲视觉提醒以及扩展设置面板。
  - 验证通过：`pnpm --dir Project build`（`vue-tsc` + `vite build`）、`cargo test`（10 项单元测试全通过，含数据库迁移与提醒调度/补发测试）与 `cargo build` 全量编译零警告。
  - 同步更新 `README.md` 和 `AGENTS.md` 目录结构，并在 `Operation.md` 顶部追加本次操作日志。
- **Agent 工具**：Antigravity
- **大语言模型**：Gemini 4 Neon (High)

### 2026-12-17 04:44:59 (+08:00)

- **修改的文件**：`Project/src-tauri/src/window/mod.rs`、`Project/src-tauri/tauri.conf.json`、`Project/src-tauri/capabilities/default.json`、`Project/src/api/window.ts`、`Project/src/components/FloatingView.vue`、`Project/src/components/DockedBarView.vue`、`AGENTS.md`、`README.md`、`Operation.md`。
- **修改文件的作用**：改用应用内拖动避免系统贴靠，增加八方向缩放、最小尺寸和停靠尺寸恢复，按指针事件位移提交缩放，更新使用说明和目录。
- **验证**：前端与桌面构建成功，7 项 Rust 测试通过。初版实测悬浮缩放、左侧吸附及拖离恢复成功。展开缩放出现跳变后已修正取值方式，用户停止桌面操作，最终实机复测未完成。
- **Agent 工具**：Codex
- **大语言模型**：GPT-6

### 2026-12-17 04:21:42 (+08:00)

- **修改的文件**：新增 `Project/src-tauri/src/window/mod.rs`、`Project/src/api/window.ts`、`Project/src/components/DockedBarView.vue`。修改 `Project/src-tauri/src/lib.rs`、`Project/src-tauri/Cargo.toml`、`Project/src-tauri/Cargo.lock`、`Project/src/components/FloatingView.vue`、`README.md`、`AGENTS.md`、`Operation.md`。
- **修改文件的作用**：实现 Phase 2 的 Win32 工作区检测、三边吸附与脱离、DPI 换算、今日摘要信息条、悬停展开和编辑锁定，补充测试、使用说明并同步目录结构。
- **验证**：前端类型检查和生产构建通过，Rust 5 项测试通过（含隐藏原生窗口定位测试）。Clippy 仅报告 3 项已有警告。混合 DPI 多屏拖动和悬停视觉效果尚未实机验收。
- **Agent 工具**：Codex
- **大语言模型**：GPT-6

### 2026-12-16 22:31:30 (+08:00)

- **修改的文件**：
  - `Project/src-tauri/Cargo.toml`、`Project/src-tauri/Cargo.lock`（修改）
  - `Project/src-tauri/src/db/mod.rs`（新增）
  - `Project/src-tauri/src/commands/mod.rs`（新增）
  - `Project/src-tauri/src/lib.rs`（修改）
  - `Project/src/types/todo.ts`（新增）
  - `Project/src/api/todo.ts`（新增）
  - `Project/src/components/FloatingView.vue`（新增）
  - `Project/src/App.vue`、`Project/src/style.css`（修改）
  - `README.md`、`AGENTS.md`、`Operation.md`（修改）
- **修改文件的作用**：
  - 执行 Phase 1 计划，在 Rust 后端引入 `rusqlite`（bundled）与 `chrono`，实现 SQLite 本地持久化（`todos` 表与 `app_settings` 表）、逾期未完成顺延及全套待办 IPC 命令（`todo_list_by_date`、`todo_list_future`、`todo_get_summary`、`todo_create`、`todo_toggle`、`todo_update`、`todo_delete`、`todo_rollover_overdue`、`settings_get`、`settings_update`）。
  - 实现 Vue 3 置顶悬浮主界面 `FloatingView.vue`，包含今日/未来日程切换、快速输入（支持快捷日期/日期选择、提醒时间与优先级）、点击完成与撤销（含 `<TransitionGroup>` 动效）、行内编辑/删除、以及零点跨天自动刷新与昨日未完成顺延开关。
  - 完成 `pnpm build`、`cargo test`（2 项数据库持久化与顺延单测全通过）与 `cargo build` 编译验证。
  - 同步更新 `README.md` 和 `AGENTS.md` 的目录结构，并在 `Operation.md` 顶部追加本次操作日志。
- **Agent 工具**：Antigravity
- **大语言模型**：Gemini 4 Neon (Medium)

### 2026-12-16 22:11:00 (+08:00)

- **修改的文件**：
  - `Project/`（新增 Tauri v2 + Vue 3 + TypeScript + Tailwind CSS 脚手架工程，含 `package.json`、`vite.config.ts`、`index.html`、`src/App.vue`、`src/main.ts`、`src/style.css`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json`、`src-tauri/src/lib.rs` 等文件）
  - `README.md`（修改）
  - `AGENTS.md`（修改）
  - `Operation.md`（修改）
- **修改文件的作用**：
  - 执行 Phase 0 计划，在 `Project/` 下初始化 Tauri v2 + Vue 3 + TypeScript + Tailwind CSS 桌面应用工程。
  - 配置无边框透明圆角置顶窗口（`decorations: false`、`transparent: true`、`alwaysOnTop: true`、`skipTaskbar: true`），接入 `tauri-plugin-single-instance` 防止多开，并配置系统托盘图标（左键显示/隐藏、右键菜单切换与退出）。
  - 完成 `pnpm build`（`vue-tsc` + `vite build`）与 `cargo build` 全量编译链接验证。
  - 修改 `README.md` 和 `AGENTS.md` 同步最新工程目录结构，并在 `Operation.md` 顶部追加本次操作日志。
- **Agent 工具**：Antigravity
- **大语言模型**：Gemini 4 Neon (Medium)

### 2026-12-16 20:54:43 (+08:00)

- **修改的文件**：
  - `Plan/DevelopmentPlan.md`（新增）
  - `Docs/EnvSetupGuide.md`（新增）
  - `README.md`（修改）
  - `AGENTS.md`（修改）
  - `Operation.md`（修改）
- **修改文件的作用**：
  - 新增 `Plan/DevelopmentPlan.md`，编写基于 Tauri v2 + Vue 3 + TypeScript + Tailwind CSS 的 Windows 轻量化 Todo 软件分阶段开发计划与验收标准。
  - 新增 `Docs/EnvSetupGuide.md`，记录本机开发环境实测检查结果，并提供 Rust、VS C++ Build Tools 及 pnpm 的安装配置与验收手册。
  - 修改 `README.md` 和 `AGENTS.md`，同步更新工程最新目录结构。
  - 修改 `Operation.md`，在操作日志顶部追加本次文件变更记录。
- **Agent 工具**：Antigravity
- **大语言模型**：Gemini 4 Neon (Medium)

### 2026-12-16 20:31:58 (+08:00)

- **修改的文件**：
  - `AGENTS.md`（新增）
  - `Operation.md`（新增）
  - `README.md`（修改）
- **修改文件的作用**：
  - 新增 `AGENTS.md`，定义所有 AI Agent 工具访问和操作本工程必须遵守的规则，并整理当前工程目录结构。
  - 新增 `Operation.md`，定义 AI Agent 操作日志的顶部追加规范与记录格式，并记录本次初始化操作。
  - 修改 `README.md`，补充并整理最新的工程目录结构。
- **Agent 工具**：Antigravity
- **大语言模型**：Gemini 4 Neon (Medium)
