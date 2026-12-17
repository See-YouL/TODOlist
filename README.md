# TODOlist

这是一款简单的待办事项应用，帮助你记录和管理日常任务。

## Windows 边缘吸附

拖动标题栏空白区域，在距当前显示器工作区顶部、左侧或右侧 16 个物理像素以内松开，即可吸附。拖动信息条或展开后的标题栏离开边缘，即可恢复悬浮窗口。

标题栏和信息条由应用自行拖动，不更改 Windows 贴靠设置。悬浮窗口和展开面板都可以从四边或四角拖动调整大小，最小尺寸为 280×320 逻辑像素。缩放时拉开贴屏的一边可解除吸附。收起后的信息条尺寸固定，再次展开或拖离时恢复本次运行中调整的尺寸。

信息条显示今日完成进度、下一项待办和提醒时间。提醒点蓝色表示还有 15 分钟以上，黄色表示即将到点，红色表示已到时间。悬停 180 毫秒展开，移出 160 毫秒后收起。输入框聚焦、行内编辑、创建选项或设置面板打开时保持展开。

## 定时提醒与系统常驻

应用内置基于单定时器（`tokio::select!`）的轻量后台提醒引擎，空闲时避免轮询占用 CPU。待办到点后发送 Windows 原生 Toast 通知，并在悬浮窗口与边缘吸附条上触发视觉高亮与可选提示音；同时支持一键完成或延后 10 分钟。

通过监听 Windows 休眠/睡眠唤醒（`WM_POWERBROADCAST`）、系统时间跳变（`WM_TIMECHANGE`）与锁屏解锁（`WM_WTSSESSION_CHANGE`），可自动检查并补发休眠期间错过的提醒。

支持系统托盘右键菜单（显示/隐藏窗口、切换置顶、恢复居中位置、开机自启、退出）、随 Windows 登录自动启动（`tauri-plugin-autostart`），以及全局快捷键（默认 `Alt+Space`，可在设置面板自定义或切换预设）一键呼出并聚焦快速输入框。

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
│   │   │   ├── todo.ts          # 待办、提醒、自启、快捷键与设置接口封装
│   │   │   └── window.ts        # 指针捕获、拖动缩放、悬停与编辑锁定
│   │   ├── assets/              # 前端图片等资源目录
│   │   ├── components/          # 前端界面组件目录
│   │   │   ├── DockedBarView.vue # 顶部和侧边吸附条、进度与视觉提醒状态
│   │   │   └── FloatingView.vue # 悬浮视图、提醒横幅、设置面板与吸附条切换
│   │   ├── types/               # TypeScript 类型定义目录
│   │   │   └── todo.ts          # 待办、提醒事件、快捷键与设置类型声明
│   │   ├── App.vue              # 根组件（挂载主悬浮视图）
│   │   ├── main.ts              # 前端入口文件
│   │   ├── style.css            # 全局样式、滚动条与列表动效样式
│   │   └── vite-env.d.ts        # Vite TypeScript 类型声明
│   ├── src-tauri/               # Tauri Rust 后端目录
│   │   ├── capabilities/        # Tauri v2 窗口与插件权限配置
│   │   │   └── default.json     # 主窗口控制与通知插件权限
│   │   ├── icons/               # 应用与托盘图标资源
│   │   ├── src/                 # Rust 源码目录
│   │   │   ├── commands/        # Tauri IPC 命令模块
│   │   │   │   └── mod.rs       # 待办增删改查、顺延、延后提醒、自启与快捷键 IPC 接口
│   │   │   ├── db/              # SQLite 数据持久化模块
│   │   │   │   └── mod.rs       # 数据库初始化、迁移、CRUD、提醒查询与单元测试
│   │   │   ├── reminder/        # 轻量定时提醒引擎模块
│   │   │   │   └── mod.rs       # 单定时器调度、Toast 通知、休眠补发与单元测试
│   │   │   ├── window/          # Windows 窗口吸附与系统事件控制
│   │   │   │   └── mod.rs       # 自定义移动缩放、工作区吸附、居中复位与唤醒监听
│   │   │   ├── lib.rs           # 应用初始化、插件集成、托盘菜单与全局快捷键
│   │   │   └── main.rs          # Windows 桌面程序入口
│   │   ├── build.rs             # Tauri 构建脚本
│   │   ├── Cargo.lock           # Rust 依赖锁文件
│   │   ├── Cargo.toml           # Rust 包与依赖配置（含 rusqlite、tokio、提醒/自启/快捷键插件）
│   │   └── tauri.conf.json      # Tauri 无边框窗口配置（由应用处理缩放）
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


