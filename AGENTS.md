# AGENTS.md

本文件为供所有 AI Agent 调用的工程规则文件。**任何 AI 工具在访问或操作本工程前，均必须先读取本文件并严格遵守以下规则。**

## 核心规则

1. **访问前必读**
   - 任何 AI 工具在访问此工程前，都需要先读取 `AGENTS.md` 文件。

2. **修改前必须向用户确认**
   - 在执行任何新增、删除、修改文件或文件夹的操作前，都必须先向用户说明具体变更内容并征得用户确认，**不得私自新增、删除或修改任何文件或文件夹**。

3. **操作后记录日志**
   - 在进行任何文件新增、删除或修改操作后，都必须在 [Operation.md](./Operation.md) 文件的日志区域**顶部**追加本次操作的日志记录。
   - 日志需包含：日期时间、修改了什么文件、修改文件的作用、进行本次操作的 Agent 工具、进行本次操作的大语言模型。

4. **操作后同步目录结构**
   - 在进行任何文件或文件夹的修改后，都必须在 [README.md](./README.md) 和 `AGENTS.md` 文件中重新修改并整理该工程的目录结构，确保两者保持一致且反映最新状态。

## 目录结构

```text
TODOlist/
├── Docs/                        # 文档目录
│   └── EnvSetupGuide.md         # 本机开发环境检查与配置手册（Tauri v2）
├── Plan/                        # 计划目录
│   └── DevelopmentPlan.md       # 分阶段开发计划
├── Project/                     # 项目源码目录（Tauri v2 + Vue 3 + TypeScript + Tailwind CSS）
│   ├── dist/                    # 前端生产构建产物（自动生成）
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
│   │   ├── gen/schemas/         # Tauri 自动生成的权限架构文件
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
│   │   ├── target/              # Rust 测试与发布产物，安装包位于 release/bundle/nsis/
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
├── README.md                    # 应用介绍、下载安装与开发构建指南
└── TODOlist.code-workspace      # VS Code 工作区配置文件
```
