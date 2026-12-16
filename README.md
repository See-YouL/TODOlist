# TODOlist

这是一款简单的待办事项应用，帮助你记录和管理日常任务。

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
│   │   ├── assets/              # 前端图片等资源目录
│   │   ├── App.vue              # 根组件（Phase 0 透明圆角置顶窗口界面）
│   │   ├── main.ts              # 前端入口文件
│   │   ├── style.css            # 全局样式与 Tailwind CSS 入口
│   │   └── vite-env.d.ts        # Vite TypeScript 类型声明
│   ├── src-tauri/               # Tauri Rust 后端目录
│   │   ├── capabilities/        # Tauri v2 窗口权限配置
│   │   │   └── default.json     # 主窗口默认能力与窗口控制权限
│   │   ├── icons/               # 应用与托盘图标资源
│   │   ├── src/                 # Rust 源码目录
│   │   │   ├── lib.rs           # Tauri 应用初始化、单实例插件与系统托盘逻辑
│   │   │   └── main.rs          # Windows 桌面程序入口
│   │   ├── build.rs             # Tauri 构建脚本
│   │   ├── Cargo.lock           # Rust 依赖锁文件
│   │   ├── Cargo.toml           # Rust 包与依赖配置
│   │   └── tauri.conf.json      # Tauri 应用与窗口配置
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


