# TODOlist

这是一款简单的待办事项应用，帮助你记录和管理日常任务。

## Windows 边缘吸附

拖动标题栏空白区域，在距当前显示器工作区顶部、左侧或右侧 16 个物理像素以内松开，即可吸附。拖动信息条或展开后的标题栏离开边缘，即可恢复悬浮窗口。

标题栏和信息条由应用自行拖动，不更改 Windows 贴靠设置。悬浮窗口和展开面板都可以从四边或四角拖动调整大小，最小尺寸为 280×320 逻辑像素。缩放时拉开贴屏的一边可解除吸附。收起后的信息条尺寸固定，再次展开或拖离时恢复本次运行中调整的尺寸。

信息条显示今日完成进度、下一项待办和提醒时间。提醒点蓝色表示还有 15 分钟以上，黄色表示即将到点，红色表示已到时间。悬停 180 毫秒展开，移出 160 毫秒后收起。输入框聚焦、行内编辑、创建选项或设置面板打开时保持展开。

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
│   │   │   ├── todo.ts          # 待办、设置与跨天日期相关接口封装
│   │   │   └── window.ts        # 指针捕获、拖动缩放、悬停与编辑锁定
│   │   ├── assets/              # 前端图片等资源目录
│   │   ├── components/          # 前端界面组件目录
│   │   │   ├── DockedBarView.vue # 顶部和侧边吸附条、进度与提醒状态
│   │   │   └── FloatingView.vue # 悬浮视图、八方向缩放区与吸附条切换
│   │   ├── types/               # TypeScript 类型定义目录
│   │   │   └── todo.ts          # 待办、摘要与设置类型声明
│   │   ├── App.vue              # 根组件（挂载主悬浮视图）
│   │   ├── main.ts              # 前端入口文件
│   │   ├── style.css            # 全局样式、滚动条与列表动效样式
│   │   └── vite-env.d.ts        # Vite TypeScript 类型声明
│   ├── src-tauri/               # Tauri Rust 后端目录
│   │   ├── capabilities/        # Tauri v2 窗口权限配置
│   │   │   └── default.json     # 主窗口控制权限（无需系统拖动权限）
│   │   ├── icons/               # 应用与托盘图标资源
│   │   ├── src/                 # Rust 源码目录
│   │   │   ├── commands/        # Tauri IPC 命令模块
│   │   │   │   └── mod.rs       # 待办增删改查、顺延与设置 IPC 接口
│   │   │   ├── db/              # SQLite 数据持久化模块
│   │   │   │   └── mod.rs       # 数据库初始化、表结构、CRUD 与单元测试
│   │   │   ├── window/          # Windows 窗口吸附控制
│   │   │   │   └── mod.rs       # 自定义移动、缩放、工作区吸附与测试
│   │   │   ├── lib.rs           # 应用初始化、窗口控制、数据库、单实例与托盘
│   │   │   └── main.rs          # Windows 桌面程序入口
│   │   ├── build.rs             # Tauri 构建脚本
│   │   ├── Cargo.lock           # Rust 依赖锁文件
│   │   ├── Cargo.toml           # Rust 包与依赖配置（含 rusqlite、chrono、windows-sys）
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


