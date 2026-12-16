# Windows 本机开发环境检查与配置手册（Tauri v2）

本文档记录了本机用于开发和打包 **Tauri v2 + Vue 3 + TypeScript + Tailwind CSS** Windows 桌面应用的环境检查结果及缺失依赖的配置步骤。

---

## 1. 本机环境检查结果

> 检查时间：`2026-12-16`（Windows 平台）

| 检查项 | 当前状态 | 实测版本 / 详情 | 是否需要处理 |
| :--- | :--- | :--- | :--- |
| **Node.js** | ✅ 已就绪 | `v24.19.0` | 无需安装 |
| **npm** | ✅ 已就绪 | `11.17.0` | 无需安装 |
| **WebView2 Runtime** | ✅ 已就绪 | `159.0.4402.55` | 无需安装（系统已自带） |
| **pnpm** | ⚠️ 未安装 | 命令未找到 | 可选（推荐安装以加快前端依赖安装） |
| **VS C++ Build Tools** | ❌ 缺失 | 未检测到 `VC.Tools.x86.x64` 组件 | **必须安装**（Rust 编译与链接必需） |
| **Rust 工具链** | ❌ 缺失 | `rustc` / `cargo` / `rustup` 未安装 | **必须安装**（Tauri 后端与打包必需） |

---

## 2. 缺失环境逐项配置指南

请按以下顺序完成安装（建议先装 C++ 编译工具，再装 Rust，安装完成后**重启终端或 VS Code** 使环境变量生效）。

### 步骤 1：安装 Microsoft C++ Build Tools（必须）

Rust 在 Windows 上使用 MSVC 工具链进行编译与链接，必须具备 C++ 构建工具和 Windows SDK。

1. 下载官方安装器：[Visual Studio Build Tools](https://visualstudio.microsoft.com/zh-hans/visual-cpp-build-tools/)（或直接打开本机已有的 **Visual Studio Installer** 点击“修改”）。
2. 在“工作负荷（Workloads）”页面勾选：**使用 C++ 的桌面开发（Desktop development with C++）**。
3. 在右侧“安装详细信息”中确认已包含：
   - **MSVC v143 - VS 2022 C++ x64/x86 生成工具**（或最新对应版本）
   - **Windows 11 SDK**（或 Windows 10 SDK）
4. 点击安装并等待完成（约需 3~6 GB 磁盘空间）。

### 步骤 2：安装 Rust 工具链（必须）

1. 访问 [Rust 官网安装页](https://www.rust-lang.org/zh-CN/tools/install) 下载 `rustup-init.exe`（64 位）。
2. 双击运行 `rustup-init.exe`，出现安装选项时直接按回车选择默认选项 **`1) Proceed with standard installation (default)`**。
   - 默认会安装 `stable-x86_64-pc-windows-msvc` 工具链、`rustc`、`cargo` 和 `rustup`，并自动写入用户环境变量 `%USERPROFILE%\.cargo\bin`。
3. （可选）如果下载速度较慢，可在运行 `rustup-init.exe` 前，在当前 PowerShell 窗口中临时设置国内镜像再运行安装器：
   ```powershell
   $env:RUSTUP_DIST_SERVER="https://rsproxy.cn"
   $env:RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
   ```
4. （可选）配置 Cargo 国内镜像加速后续依赖下载：在 `%USERPROFILE%\.cargo\config.toml` 中写入：
   ```toml
   [source.crates-io]
   replace-with = 'rsproxy-sparse'

   [source.rsproxy-sparse]
   registry = "sparse+https://rsproxy.cn/index/"
   ```

### 步骤 3：启用 pnpm（可选但推荐）

Node.js 已自带 `npm`，如果你希望依赖安装更快、磁盘占用更少，可执行以下任一命令安装 `pnpm`：

```powershell
# 方式 A：通过 npm 全局安装（最稳妥）
npm install -g pnpm

# 方式 B：使用 Node 自带的 corepack 启用
corepack enable
corepack prepare pnpm@latest --activate
```

---

## 3. 配置完成后的一键验收

安装完成并**重新打开一个新的 PowerShell 终端**后，运行以下命令验证全部环境：

```powershell
node -v
npm -v
pnpm -v
rustc -V
cargo -V
rustup show
```

### 预期输出标准
- `node -v` / `npm -v`：正常输出版本号。
- `rustc -V` 与 `cargo -V`：正常输出版本号（如 `rustc 1.8x.x ...`）。
- `rustup show`：Default host 与 active toolchain 包含 `x86_64-pc-windows-msvc`。

同时可验证 C++ 工具链是否被系统识别：

```powershell
& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property displayName
```

若输出类似 `Visual Studio Build Tools 2022`（或完整版 VS 名称），即表示 C++ 环境已就绪。

---

## 4. Windows 下 Tauri v2 常见排坑参考

1. **报错 `linker 'link.exe' not found`**
   - 原因：未安装步骤 1 中的“使用 C++ 的桌面开发”工作负荷，或未勾选 MSVC 生成工具。
   - 解决：打开 Visual Studio Installer 补装对应组件后重启终端。
2. **首次 `tauri build --bundles nsis` 下载 NSIS 工具慢或失败**
   - 原因：Tauri 首次打包 NSIS 安装包时会自动从 GitHub 下载 NSIS 与插件缓存到 `%LOCALAPPDATA%\tauri\`。
   - 解决：确保网络可访问 GitHub（或配置终端代理环境变量 `HTTP_PROXY` / `HTTPS_PROXY`），首次缓存成功后后续打包均为秒级离线构建。
3. **杀毒软件误报或拦截编译产物**
   - 原因：本地编译的未签名 `.exe` 有时会被 Defender 或第三方安全软件短暂扫描锁定。
   - 解决：可将工程的 `Project/src-tauri/target` 目录添加到排除项，显著提升编译速度。
