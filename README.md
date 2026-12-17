# TODOlist

这是一款轻量化 Windows 桌面待办事项应用，采用置顶悬浮窗口与屏幕边缘吸附信息条双形态设计，帮助你高效记录和管理日常与未来任务。

## Windows 边缘吸附

拖动标题栏空白区域，在距当前显示器工作区顶部、左侧或右侧 16 个物理像素以内松开，即可吸附。拖动信息条或展开后的标题栏离开边缘，即可恢复悬浮窗口。

标题栏和信息条由应用自行拖动，不更改 Windows 贴靠设置。悬浮窗口和展开面板都可以从四边或四角拖动调整大小，最小尺寸为 280×320 逻辑像素。缩放时拉开贴屏的一边可解除吸附。收起后的信息条尺寸固定，再次展开或拖离时恢复本次运行中调整的尺寸。

信息条显示今日完成进度、下一项待办和提醒时间。提醒点蓝色表示还有 15 分钟以上，黄色表示即将到点，红色表示已到时间。支持在设置中切换**悬停展开**（悬停 180 毫秒展开、移出 160 毫秒后收起）或**点击展开**（点击信息条展开，失焦或点击标题栏收起按钮后缩回）。当多屏拔插或分辨率变化导致窗口离屏或越界时，自动触发工作区复位与边界贴合保护。

## 定时提醒与系统常驻

应用内置基于单定时器（`tokio::select!`）的轻量后台提醒引擎，空闲时避免轮询占用 CPU。待办到点后发送 Windows 原生 Toast 通知，并在悬浮窗口与边缘吸附条上触发视觉高亮与可选提示音；同时支持一键完成或延后 10 分钟。

通过监听 Windows 休眠/睡眠唤醒（`WM_POWERBROADCAST`）、系统时间跳变（`WM_TIMECHANGE`）与锁屏解锁（`WM_WTSSESSION_CHANGE`），可自动检查并补发休眠期间错过的提醒。

支持系统托盘右键菜单（显示/隐藏窗口、切换置顶、恢复居中位置、开机自启、退出）、随 Windows 登录自动启动（`tauri-plugin-autostart`），以及全局快捷键（默认 `Alt+Space`，可在设置面板自定义或切换预设）一键呼出并聚焦快速输入框。

## 个性化设置、容灾保护与安装包交付

- **个性化设置**：支持失焦透明度滑块调节（45%~100%）、吸附展开方式切换（悬停展开 / 点击展开）、三套界面主题切换（深空石板 / 午夜极光 / 浅色磨砂）、昨日未完成自动顺延开关与长文本两行截断悬浮提示。
- **数据库异常备份保护**：启动自动执行 SQLite 完整性校验（`PRAGMA quick_check`）与每日滚动快照备份（最多保留 5 份于 `backups/` 目录，亦支持设置页手动立即备份）；若遇数据库文件损坏，自动隔离损坏文件并优先从最近健康备份恢复。
- **Windows NSIS 安装包**：采用中文安装向导（`SimpChinese`）、当前用户免管理员安装（`currentUser`）、WebView2 `downloadBootstrapper` 静默引导与 `lzma` 压缩，卸载后自动清理开机自启注册表残留。在 `Project/` 目录执行 `pnpm tauri build --bundles nsis` 可生成 `Project/src-tauri/target/release/bundle/nsis/TODOlist_0.1.0_x64-setup.exe`（约 2.34 MB）。

## 目录结构

```text
TODOlist/
├── Docs/                        # 文档目录
│   └── EnvSetupGuide.md         # 本机开发环境检查与配置手册（Tauri v2）
├── Plan/                        # 计划目录
│   └── DevelopmentPlan.md       # 分阶段开发计划
├── Project/                     # 项目源码目录（Tauri v2 + Vue 3 + TypeScript + Tailwind CSS）
│   ├── public/                  # 静态资源目录
│   ├── src/                     # 前端源码目录
│   │   ├── api/                 # Tauri IPC 调用与日期工具封装
│   │   │   ├── todo.ts          # 待办、提醒、自启、快捷键、设置与备份接口封装
│   │   │   └── window.ts        # 指针捕获、拖动缩放、悬停/点击展开与编辑锁定
│   │   ├── assets/              # 前端图片等资源目录
│   │   ├── components/          # 前端界面组件目录
│   │   │   ├── DockedBarView.vue # 顶部和侧边吸附条、主题适配、截断与视觉提醒状态
│   │   │   └── FloatingView.vue # 悬浮视图、提醒横幅、设置面板、主题与透明度控制
│   │   ├── types/               # TypeScript 类型定义目录
│   │   │   └── todo.ts          # 待办、提醒事件、快捷键、主题、设置与备份状态类型
│   │   ├── App.vue              # 根组件（挂载主悬浮视图）
│   │   ├── main.ts              # 前端入口文件
│   │   ├── style.css            # 全局样式、多主题滚动条、滑块与列表动效样式
│   │   └── vite-env.d.ts        # Vite TypeScript 类型声明
│   ├── src-tauri/               # Tauri Rust 后端目录
│   │   ├── capabilities/        # Tauri v2 窗口与插件权限配置
│   │   │   └── default.json     # 主窗口控制与通知插件权限
│   │   ├── icons/               # 应用、托盘与安装包图标资源
│   │   ├── nsis/                # Windows NSIS 安装包扩展脚本目录
│   │   │   └── hooks.nsh        # 卸载后清理开机自启注册表残留钩子
│   │   ├── src/                 # Rust 源码目录
│   │   │   ├── commands/        # Tauri IPC 命令模块
│   │   │   │   └── mod.rs       # 待办、提醒、设置、自启、快捷键与数据库备份 IPC 接口
│   │   │   ├── db/              # SQLite 数据持久化与容灾保护模块
│   │   │   │   └── mod.rs       # 数据库校验、异常隔离恢复、滚动备份、CRUD 与压力单测
│   │   │   ├── reminder/        # 轻量定时提醒引擎模块
│   │   │   │   └── mod.rs       # 单定时器调度、Toast 通知、休眠补发与单元测试
│   │   │   ├── window/          # Windows 窗口吸附与系统事件控制
│   │   │   │   └── mod.rs       # 自定义移动缩放、工作区吸附、多屏复位与唤醒监听
│   │   │   ├── lib.rs           # 应用初始化、容灾托管、托盘菜单与全局快捷键
│   │   │   └── main.rs          # Windows 桌面程序入口
│   │   ├── build.rs             # Tauri 构建脚本
│   │   ├── Cargo.lock           # Rust 依赖锁文件
│   │   ├── Cargo.toml           # Rust 包与依赖配置（主程序名 TODOlist）
│   │   └── tauri.conf.json      # Tauri 无边框窗口与 Windows NSIS 中文安装包配置
│   ├── index.html               # HTML 入口模板
│   ├── package.json             # 前端依赖与脚本配置
│   ├── pnpm-lock.yaml           # pnpm 依赖锁文件
│   ├── README.md                # 子工程说明文档
│   ├── tsconfig.json            # TypeScript 配置
│   ├── tsconfig.node.json       # Node 环境 TypeScript 配置
│   └── vite.config.ts           # Vite 与 Tailwind CSS 构建配置
├── AGENTS.md                    # AI Agent 规则文件（所有 AI 工具访问工程前必须先读取）
├── Operation.md                 # AI Agent 操作日志文件（每次记录在顶部追加）
├── README.md                    # 项目说明文档
└── TODOlist.code-workspace      # VS Code 工作区配置文件
```
