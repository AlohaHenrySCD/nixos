# NixOS、macOS 与独立 Home Manager 配置

装好 Nix 后，在克隆的仓库根目录运行：

```bash
./bootstrap.sh
```

脚本会在 Fedora、Ubuntu、Arch 等发行版切换当前用户的 Home Manager，在 NixOS 和 Apple 芯片 macOS 切换系统配置。用 `./bootstrap.sh --dry-run` 预览缓存设置和切换命令，用 `./bootstrap.sh --minimal` 只安装最小命令行环境。指定系统目标时用 `./bootstrap.sh --host <name>`，例如 `./bootstrap.sh --host asahi-debug`。首次安装的硬件配置、Homebrew 等前置步骤见[迁移指南](manual/migration.md)。

普通 Linux 的 AI 命令包括 `agy`、`codex` 和 `t3`。T3 使用浏览器界面。

| 目录或文件 | 用途 |
| --- | --- |
| `flake.nix` | 声明依赖，装配系统与独立 Home Manager 目标 |
| `constants.nix` | 用户名、代理地址等共享值 |
| `theme.nix` | Everforest 配色、字体、光标和配置模板渲染 |
| `packages/` | 定义本地软件包，通过 `packages/overlay.nix` 加入软件包集合 |
| `modules/` | `nixos.nix` 和 `darwin.nix` 分别配置 NixOS 和 macOS，跨平台设置放在 `common/` |
| `hosts/` | 主机硬件、内核和主机专属用户配置 |
| `home/` | 完整用户环境，按共享、Linux、macOS 三层组织 |
| `home/standalone/minimal.nix` | 新机器可独立启用的最小命令行环境 |
| `home/standalone/linux.nix` | 普通 Linux 发行版的独立终端开发环境，复用 `home/home.nix` |
| `secrets/` | 由 sops-nix 管理的加密配置 |
| `manual/` | 快捷键、工具用法和迁移步骤 |

| 目标 | 适用环境 |
| --- | --- |
| `asahi` | Apple 芯片 Mac 上的日常 NixOS 系统 |
| `asahi-debug` | 继承 Asahi 配置，使用本地 Linux 内核源码，需要 `--impure` |
| `x86_64` | x86_64 Linux 主机，安装时需生成该机的 `hardware-configuration.nix` |
| `macbook` | Apple 芯片 Mac 的 nix-darwin 系统 |
| `minimal-*` | 独立 Home Manager，支持 aarch64-linux、x86_64-linux 和 aarch64-darwin |
| `linux-x86_64-linux`、`linux-aarch64-linux` | Fedora、Ubuntu、Arch 等发行版；Kitty 和 Zed 由宿主安装 |

## 常用 Fish 命令

- `bd` 在 NixOS 从 `/etc/nixos` 重建系统，在 macOS 从 `~/my-nix` 重建系统，在普通 Linux 从 `~/my-nix` 切换当前用户的 Home Manager 配置。
- `bd-debug` 在 Asahi 上重建并切换到本地调试内核。
- `nix-clean` 在普通 Linux 以当前用户运行垃圾回收。NixOS 和 macOS 还会以 root 执行一次，NixOS 另将归档日志清理到 300 MB。
- `nix fmt home/linux.nix` 用仓库指定的格式化器整理该文件，可替换为其他 Nix 文件。

[快捷键与工具用法](manual/shortcuts.md) · [系统迁移与重装](manual/migration.md)
