<div align="center">

# TODOlist

**把今天的待办放在 Windows 屏幕边缘。**

展开时是一张置顶清单，收起后只留一条进度栏。看一眼就知道今天完成了多少、下一件事是什么。

[**下载 Windows x64 安装包 · 2.34 MiB**](https://github.com/See-YouL/TODOlist/releases/download/v0.1.0/TODOlist_0.1.0_x64-setup.exe) · [v0.1.0 发布说明](https://github.com/See-YouL/TODOlist/releases/tag/v0.1.0)

</div>

## 从第一条待办开始

1. **安装**　运行 `TODOlist_0.1.0_x64-setup.exe`，按向导为当前用户安装。若系统缺少 WebView2，安装程序需要联网下载运行时。
2. **记录**　按 `Alt + Space` 呼出清单并聚焦输入框。可以先记下今天的任务，也可以为未来某一天安排提醒。快捷键冲突时可在设置中更换。
3. **贴边**　拖动标题栏到屏幕顶部、左侧或右侧附近松手。悬停展开清单，拖离边缘恢复悬浮窗。喜欢手动控制时，可在设置中改为点击展开。

> 安装包未签名，Windows 可能显示“未知发布者”。请从本仓库的 Release 下载并核对下方校验值。

## 日常使用

| 想做什么 | 怎么用 |
| --- | --- |
| 快速查看进度 | 吸附条显示今日进度、下一条待办和提醒时间。黄色表示即将到点，红色表示已到时间。 |
| 暂时推迟任务 | 收到提醒后可直接完成或延后 10 分钟。电脑从睡眠中唤醒后，应用会检查错过的提醒。 |
| 接着处理昨天的事 | 在设置中开启自动顺延，昨天未完成的事项会转到今天。 |
| 减少遮挡 | 拖动窗口四边或四角调整大小，在三套主题间切换，或将失焦透明度调至 45%–100%。 |
| 找回窗口 | 从系统托盘菜单恢复居中，也可切换置顶和开机自启。 |
| 备份清单 | 数据保存在本机 SQLite 数据库中。每日自动备份最多保留 5 份，设置页也可立即备份。 |

<details>
<summary>核对 v0.1.0 安装包的 SHA-256</summary>

在下载目录中打开 PowerShell，运行以下命令。

```powershell
Get-FileHash .\TODOlist_0.1.0_x64-setup.exe -Algorithm SHA256
```

结果应为 `297FCA9D8215EB3F74166A0FF9977DFD0C2B67E21AC2364780624DA4846D3CCE`。

</details>

## 开发与构建

使用 Tauri 2、Vue 3、TypeScript、Tailwind CSS 和 Rust 构建。请先阅读[环境配置手册](Docs/EnvSetupGuide.md)和[开发计划](Plan/DevelopmentPlan.md)。

在仓库根目录执行以下命令。

```powershell
pnpm --dir Project install --frozen-lockfile
pnpm --dir Project tauri dev
```

退出开发模式后，运行测试并构建 Windows 安装包。

```powershell
cargo test --locked --manifest-path Project/src-tauri/Cargo.toml
pnpm --dir Project tauri build --bundles nsis
```

<details>
<summary>目录结构</summary>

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

</details>
