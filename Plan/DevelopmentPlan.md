# Windows 轻量化 Todo 软件分阶段开发计划

## 1. 项目定位与确定技术栈

- **目标平台**：Windows 10 / Windows 11（最终交付 Windows `.exe` 安装包）
- **产品形态**：轻量化、以**置顶悬浮窗口**为主形态、支持**屏幕边缘吸附且在吸附形态展示基础信息**
- **核心技术栈**：
  - **桌面宿主与后端**：Tauri v2 + Rust
  - **前端框架**：Vue 3 (Composition API) + TypeScript + Vite
  - **样式方案**：Tailwind CSS
  - **本地存储**：Rust 侧 `rusqlite`（SQLite 单文件数据库）
  - **Windows 原生集成**：`windows` crate (`windows-rs`)、Tauri 官方插件（`single-instance`、`autostart`、`global-shortcut`、`notification`）与系统托盘
  - **打包交付**：Tauri v2 Bundler + NSIS（生成中文本地化 `.exe` 安装程序）

---

## 2. 核心功能需求清单

1. 每日可以快速添加 Todo 事项。
2. 可以提前设置未来日期的 Todo 事项，到期自动流转至今日清单。
3. 完成事项后可以点击勾选标记完成（支持撤销与视觉反馈）。
4. 支持定时提醒功能（Windows 原生 Toast 通知 + 窗口视觉/提示音反馈）。
5. 支持拖拽吸附在屏幕边缘（顶部 / 左侧 / 右侧）。
6. 主形态为置顶窗口化（Always-on-Top），可随时切换置顶状态与失焦透明度。
7. 边缘吸附形态不完全隐藏，直接展示基础信息（今日完成进度 `已完成/总数`、下一条即将到期事项摘要或倒计时）。

---

## 3. 分阶段实施路线

### Phase 0：本机环境准备与工程脚手架初始化
- **目标**：配齐 Windows 下 Tauri v2 开发环境，在 `Project/` 目录下跑通最小可运行桌面窗口。
- **核心任务**：
  1. 按照 [Docs/EnvSetupGuide.md](../Docs/EnvSetupGuide.md) 完成 VS C++ Build Tools、Rust 工具链及可选 `pnpm` 安装与校验。
  2. 在 `Project/` 初始化 Tauri v2 + Vue 3 + TypeScript + Tailwind CSS 工程。
  3. 配置 `tauri.conf.json`：无边框（`decorations: false`）、透明背景（`transparent: true`）、默认置顶（`alwaysOnTop: true`）、隐藏任务栏图标（`skipTaskbar: true`）。
  4. 接入 `tauri-plugin-single-instance`（防止多开）与基础系统托盘图标。
- **验收标准**：
  - 执行开发启动命令能正常弹出透明圆角置顶窗口，支持自定义标题栏拖拽与托盘退出。

---

### Phase 1：MVP 数据持久化与每日/未来 Todo 核心闭环
- **目标**：实现完整的待办增删改查、今日与未来日期管理、点击完成及本地 SQLite 持久化。
- **核心任务**：
  1. **Rust 后端 (`db/`)**：引入 `rusqlite`，设计并自动初始化 `todos` 表与 `app_settings` 表。
     - `todos` 核心字段：`id`, `title`, `scheduled_date (YYYY-MM-DD)`, `remind_at`, `is_completed`, `completed_at`, `priority`, `sort_order`, `created_at`, `updated_at`。
  2. **IPC 接口 (`commands/`)**：实现 `todo_list_by_date`、`todo_list_future`、`todo_get_summary`、`todo_create`、`todo_toggle`、`todo_update`、`todo_delete`。
  3. **Vue 3 主形态 UI (`FloatingView`)**：
     - 顶部极简栏：日期切换（今日 / 未来日程）、置顶开关、手动吸附/设置按钮。
     - 顶部/底部快速输入框：支持回车直接创建今日事项，或选择未来日期与提醒时间。
     - 事项列表：点击复选框标记完成（带 Vue `<TransitionGroup>` 动效）、支持编辑与删除。
  4. **跨天流转机制**：支持零点自动刷新及可选“昨日未完成自动顺延至今日”。
- **验收标准**：
  - 可添加今日与未来日期事项，点击完成可持久化保存，重启应用后数据完整保留。

---

### Phase 2：窗口形态状态机与边缘吸附信息条（核心差异化）
- **目标**：实现“置顶主窗口 ↔ 屏幕边缘吸附信息条”的丝滑切换与高 DPI 多屏精准贴边。
- **核心任务**：
  1. **Rust 窗口控制引擎 (`window/`)**：
     - 通过 Win32 API（`MonitorFromWindow` + `GetMonitorInfoW`）获取当前显示器扣除任务栏后的工作区（`rcWork`）与 DPI 缩放比（`scale_factor`）。
     - 拖拽结束检测：距离屏幕顶部 / 左侧 / 右侧边缘 `≤ 16px` 时，自动切换为对应边缘的吸附形态并记住停靠偏移。
     - 状态机流转：`Floating` ↔ `DockedTop` / `DockedLeft` / `DockedRight` ↔ `DockedExpanded`（临时展开态）。
  2. **吸附形态基础信息 UI (`DockedBarView`)**：
     - **顶部横向条（推荐默认，如 `360×34`）**：展示 `✓ 已完成/总数 | 下一项内容 (倒计时/时间)`。
     - **左/右侧竖向条（如 `46×180`）**：展示进度数字/环形进度、临近提醒状态点与图标。
  3. **防误触与编辑锁定**：
     - 鼠标移入吸附条延迟 `150~200ms` 再展开，避免划过误触。
     - 输入框聚焦或弹窗打开时通知后端锁定展开态（`window_set_lock_expanded(true)`），编辑完毕失焦后再自动缩回边缘。
- **验收标准**：
  - 在 100% / 125% / 150% DPI 及多显示器环境下贴边精准、不遮挡任务栏；吸附态能清晰展示今日进度与下一条待办，悬停展开与编辑锁定自然无闪烁。

---

### Phase 3：轻量提醒引擎与系统常驻体验
- **目标**：以接近零空闲 CPU 占用的方式实现准时提醒、休眠补偿与开机自启。
- **核心任务**：
  1. **单定时器提醒调度器 (`reminder/`)**：
     - Rust 后台异步任务通过 `tokio::select!` 计算并等待最近一条未完成提醒的精确剩余时间，数据变更时自动重算，避免轮询浪费资源。
     - 到点发送 **Windows 原生 Toast 通知**（支持通知上直接操作或点击定位），并向前端广播 `todo:reminder-triggered` 事件触发吸附条/窗口视觉提醒。
  2. **休眠/锁屏唤醒补偿**：监听系统唤醒或时间跳变，自动检查并补发休眠期间错过的提醒。
  3. **系统托盘与常驻配置**：
     - 接入 `tauri-plugin-autostart` 支持开机自启开关。
     - 接入 `tauri-plugin-global-shortcut` 支持全局快捷键（如 `Alt+Space`）快速呼出/聚焦输入框。
     - 托盘右键菜单：显示/隐藏、切换置顶、恢复居中位置、开机自启、退出。
- **验收标准**：
  - 设置未来时间点提醒可准时弹出 Windows 通知；休眠唤醒后不漏提醒；静置状态下内存占用稳定在轻量区间（目标 `< 60 MB`），CPU 占用接近 `0%`。

---

### Phase 4：视觉打磨、稳定性测试与 Windows 安装包交付
- **目标**：完善用户设置、完成多场景自测并构建可分发的 Windows NSIS 安装包。
- **核心任务**：
  1. **设置面板完善**：失焦透明度调节、展开方式切换（悬停展开 / 点击展开）、昨日未完成自动顺延开关、主题微调。
  2. **边界与压力测试**：多屏拔插/分辨率变化时的窗口复位机制、数据库异常备份保护、长文本截断展示。
  3. **NSIS 安装包配置与打包**：
     - 配置应用图标（`.ico`）、中文安装向导（`SimpChinese`）、当前用户免管理员安装（`currentUser`）、桌面与开始菜单快捷方式、卸载清理逻辑。
     - WebView2 采用 `downloadBootstrapper` 模式控制安装包体积（目标 `< 10 MB`）。
     - 执行 `pnpm tauri build --bundles nsis`（或 `npm run tauri build -- --bundles nsis`）产出正式安装包并完成全新安装、升级、卸载实测。
- **验收标准**：
  - 产出可直接双击安装的 `*_x64-setup.exe` 安装包，在干净环境下安装、运行、开机自启及卸载全程无报错。
