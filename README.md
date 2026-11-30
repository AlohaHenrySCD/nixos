# NixOS、macOS 与独立 Home Manager 配置

从 `flake.nix` 选择系统或用户环境。NixOS 与 macOS 的系统目标同时加载 Home Manager，普通 Linux 发行版可单独启用 `home-linux`。

| 目录或文件 | 用途 |
| --- | --- |
| `flake.nix` | 声明依赖，装配系统与独立 Home Manager 目标 |
| `constants.nix` | 用户名、代理地址等共享值 |
| `theme.nix` | Everforest 配色、字体、光标和配置模板渲染 |
| `overlays/`、`packages/` | 定义本地软件包，通过 overlay 加入软件包集合 |
| `modules/` | NixOS 共享系统配置，跨平台部分放在 `common/` |
| `hosts/` | 主机硬件、内核和主机专属用户配置 |
| `home/` | 完整用户环境，按共享、Linux、macOS 三层组织 |
| `home-minimal/` | 新机器可独立启用的最小命令行环境 |
| `home-linux/` | 普通 Linux 发行版的独立终端开发环境，复用 `home/home.nix` |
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
