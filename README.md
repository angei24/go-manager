# gm — Go 工具链管理器

类 [uv](https://github.com/astral-sh/uv) 体验的 Go 项目管理 CLI：多版本 SDK、模块依赖、全局工具。

#### 目前仅作为学习项目,不推荐实际生产使用

## 安装

### 从 GitHub Release 安装

发布 tag（如 `v0.1.0`）后，安装脚本会自动下载对应平台的预编译包：

```bash
curl -fsSL https://raw.githubusercontent.com/angei24/go-manager/main/scripts/install.sh | bash
# 指定版本
GM_VERSION=v0.1.0 curl -fsSL https://raw.githubusercontent.com/angei24/go-manager/main/scripts/install.sh | bash
```

### 一键安装（推荐）

**macOS / Linux：**

```bash
curl -fsSL https://raw.githubusercontent.com/angei24/go-manager/main/scripts/install.sh | bash
```

或在仓库目录内：

```bash
./scripts/install.sh              # 安装最新 GitHub Release
./scripts/install.sh --local      # 从当前仓库源码编译安装（开发时用）
```

**Windows（PowerShell）：**

```powershell
irm https://raw.githubusercontent.com/angei24/go-manager/main/scripts/install.ps1 | iex
.\scripts\install.ps1 -Local      # 从本地仓库编译
```

或 CMD：

```cmd
scripts\install.bat
scripts\install.bat --local
```

默认安装到 `~/.local/bin`（Windows 为 `%USERPROFILE%\.local\bin`）。若该目录不在 PATH 中，脚本会提示如何配置。

### 安装选项

| 选项 | 说明 |
|------|------|
| （默认） | 下载安装最新 GitHub Release |
| `--local` / `-Local` | 从**当前仓库目录**源码编译安装（须在 go-manager 根目录执行） |
| `--from-source` / `-FromSource` | 从源码编译（优先本地仓库，否则 git clone） |
| `--dir PATH` / `-InstallDir PATH` | 自定义安装目录 |
| `--repo OWNER/REPO` | GitHub 仓库（默认 `angei24/go-manager`） |
| `--version TAG` | 指定 Release 标签 |
| `-AddToPath`（仅 Windows） | 自动加入当前用户 PATH |

示例：

```bash
# 安装最新 Release（默认）
./scripts/install.sh

# 开发中：安装当前本地代码
./scripts/install.sh --local

# 安装到 ~/bin
GM_INSTALL_DIR=$HOME/bin ./scripts/install.sh --local
```

### 手动编译（Rust）

```bash
git clone https://github.com/angei24/go-manager.git
cd go-manager
cargo build --release
# 可执行文件位于 target/release/gm（Windows 为 gm.exe）
```

> **说明：** 若 GitHub 尚未发布 Release，安装脚本会自动克隆仓库并使用 Cargo 编译。`--local` 和 `--from-source` 需要先安装 Rust/Cargo。

## 发布 Release（维护者）

仓库已配置 [`.github/workflows/release.yml`](.github/workflows/release.yml)：推送 `v*` 标签后会自动构建并上传资产。

```bash
# 1. 确认 Cargo.toml 中的版本号
# 2. 提交并推送到 main
git push origin main

# 3. 打标签并推送（触发 CI 发布）
git tag v0.1.0
git push origin v0.1.0
```

也可在 GitHub 网页：**Releases → Draft a new release → 选择 tag `v0.1.0`**，若已跑完 Actions 会自动附带构建产物。

本地试打包（与 CI 相同）：

```bash
chmod +x scripts/release-build.sh
./scripts/release-build.sh v0.1.0
```

手动发布（未用 Actions 时）：

```bash
gh release create v0.1.0 dist/* --title "v0.1.0" --notes "首个正式版本"
```

## 快速开始

```bash
# 安装并切换 Go 版本
gm go install 1.22.5
gm go use 1.22.5 --global

# 新建项目
gm init myapp --module example.com/myapp
cd myapp

# 依赖管理
gm add github.com/spf13/cobra@latest
gm sync
gm remove github.com/spf13/cobra

# 全局工具（类似 pipx / uv tool）
gm tool install golang.org/x/tools/gopls@latest
# 工具安装到 ~/go/bin（与官方 go install 相同，需已在 PATH 中）
gm tool list
```

## 命令

| 命令 | 说明 |
|------|------|
| `gm version` | 显示 gm 版本（简写） |
| `gm self version` | 显示 gm 版本与可执行文件路径 |
| `gm self update` | 检查 GitHub Release 并自动更新 gm |
| `gm build [flags] [packages]` | 使用项目 Go 版本构建（等同 `go build`） |
| `gm init [dir]` | 创建项目（git、go.mod、main.go、README、.gm-version） |
| `gm go list` | 已安装版本 + 当前支持安装的最新两个 stable minor（如 1.25.x / 1.26.x 的最新 patch） |
| `gm go install <ver> [ver...]` | 下载安装一个或多个 Go SDK |
| `gm go use <ver> [--global]` | 同步更新 `.gm-version` 与 `go.mod` 的 `go`/`toolchain` 行 |
| `gm go uninstall <ver> [ver...]` | 卸载一个或多个已安装版本 |
| `gm add <pkg> [pkg...]` | `go get` 添加一个或多个依赖 |
| `gm remove <pkg> [pkg...]` | `go mod edit -droprequire` 移除多个依赖 |
| `gm sync [--check]` | `go mod tidy` + `go mod download` |
| `gm tool install/uninstall <name> [names...]` | 安装/卸载一个或多个全局工具（`~/go/bin`） |
| `gm tool list` | 列出 `~/go/bin` 中的工具及编译所用 Go 版本 |

## 配置与目录

| 路径 | 用途 |
|------|------|
| `~/.local/share/gm/versions/` | 已安装的 Go SDK（GOROOT） |
| `~/go/bin/` | 全局工具目录（与 `go install` 默认一致，可用 `GOBIN` 覆盖） |
| `~/.config/gm/config.toml` | 全局默认 Go 版本 |
| `.gm-version` | 项目锁定 Go 版本 |

版本解析优先级：**`.gm-version` > `GM_GO_VERSION` > 全局 config > 系统 PATH 中的 `go`**。

## 环境变量

| 变量 | 说明 |
|------|------|
| `GM_GO_VERSION` | 覆盖当前 Go 版本 |
| `GM_DATA_DIR` | 数据目录（默认 `~/.local/share/gm`） |
| `GM_CONFIG_DIR` | 配置目录 |
| `GM_GO_DOWNLOAD_BASE` | 下载镜像前缀（如 `https://mirrors.example/go/`） |
| `GM_GO_DOWNLOAD_API` | 版本列表 API URL |

## 验证

```bash
./scripts/verify.sh
```

`gm` 由 Rust/Cargo 构建。运行项目命令时需要可用的 Go SDK，首次使用可以先执行 `gm go install 1.26`。

## 鸣谢

- [Cursor](https://cursor.com/cn/home)
- [Codex](https://openai.com/codex/)

## 许可

MIT
