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
│   │   ├── api/                 # Tauri IPC 调用与日期工具封装
│   │   │   └── todo.ts          # 待办、设置与跨天日期相关接口封装
│   │   ├── assets/              # 前端图片等资源目录
│   │   ├── components/          # 前端界面组件目录
│   │   │   └── FloatingView.vue # 置顶悬浮主形态 Todo 界面组件
│   │   ├── types/               # TypeScript 类型定义目录
│   │   │   └── todo.ts          # 待办、摘要与设置类型声明
│   │   ├── App.vue              # 根组件（挂载主悬浮视图）
│   │   ├── main.ts              # 前端入口文件
│   │   ├── style.css            # 全局样式、滚动条与列表动效样式
│   │   └── vite-env.d.ts        # Vite TypeScript 类型声明
│   ├── src-tauri/               # Tauri Rust 后端目录
│   │   ├── capabilities/        # Tauri v2 窗口权限配置
│   │   │   └── default.json     # 主窗口默认能力与窗口控制权限
│   │   ├── icons/               # 应用与托盘图标资源
│   │   ├── src/                 # Rust 源码目录
│   │   │   ├── commands/        # Tauri IPC 命令模块
│   │   │   │   └── mod.rs       # 待办增删改查、顺延与设置 IPC 接口
│   │   │   ├── db/              # SQLite 数据持久化模块
│   │   │   │   └── mod.rs       # 数据库初始化、表结构、CRUD 与单元测试
│   │   │   ├── lib.rs           # Tauri 应用初始化、数据库注入、单实例与托盘逻辑
│   │   │   └── main.rs          # Windows 桌面程序入口
│   │   ├── build.rs             # Tauri 构建脚本
│   │   ├── Cargo.lock           # Rust 依赖锁文件
│   │   ├── Cargo.toml           # Rust 包与依赖配置（含 rusqlite、chrono）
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


