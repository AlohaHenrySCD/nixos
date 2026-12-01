# 系统迁移与重装指南

装好 Nix 并克隆仓库后，在仓库根目录运行 `./bootstrap.sh`。它会按系统和架构选择目标；加 `--dry-run` 可先查看配置改动和切换命令。首次安装的命令可在 Bash 中执行。普通 Linux 发行版可直接从[独立用户环境](#fedoraubuntuarch-等普通-linux-发行版)开始。

**目录**：[1. 旧机先带走什么](#1-旧机先带走什么) · [2. 新机先起临时环境](#2-新机先起临时环境) · [3. 切到完整系统](#3-切到完整系统) · [普通 Linux 发行版](#fedoraubuntuarch-等普通-linux-发行版) · [4. 切完收尾与常见坑](#4-切完收尾与常见坑)

---

## 1. 旧机先带走什么

仓库里已经存了全部系统配置，只有**私钥**和**本地用户数据**不在 Git 里：

| 类别 | 路径 | 说明 |
| --- | --- | --- |
| **SSH 私钥** | `~/.ssh/id_ed25519`、`id_ed25519_blog`、`id_ed25519_nixpkgs` | 沿用旧机的 Git SSH 身份时恢复（见 [ssh.nix](../home/modules/common/ssh.nix)） |
| **sops 密钥** | `~/.config/sops/age/keys.txt` | NixOS 和 macOS 用它解密 [secrets.yaml](../secrets/secrets.yaml)。普通 Linux 以后添加需要解密的机密时再恢复 |
| **Obsidian 笔记** | `~/Documents/obsidian` | 笔记本体不在仓库里，主题和插件会自动同步 |
| **Flatpak 应用数据** | `~/.var/app/<app-id>/` | Vesktop、qBittorrent、PrismLauncher、网易云、VLC、Haruna、Halloy、Bazecor 等登录态与存档 |
| **浏览器与微信** | `~/.config/chromium`、`~/.xwechat` | 书签、登录态与聊天记录 |
| **Clash 订阅** | Linux: `~/.local/share/io.github.clash-verge-rev.clash-verge-rev/`<br>macOS: `~/Library/Application Support/io.github.clash-verge-rev.clash-verge-rev/` | 订阅链接与配置，分流规则会自动同步 |
| **个人词库 / 本地源码** | `~/.local/share/fcitx5/rime/*.userdb`、`~/git/mitos` | 按需带走；`mitos` 用于本地编译 `ms` |

---

## 2. 新机先起临时环境

需要先改配置或适配硬件时，可单独启用最小环境，获得 `hx`、`fish`、`git`、`ssh`、`sops`/`age`、`nil`、`nixfmt` 和 `pi`。要直接切换完整配置，跳到[下一节](#3-切到完整系统)。

1. 克隆仓库并进入目录。下面以普通 Linux 和 macOS 的惯用位置为例，NixOS 通常用 `/etc/nixos`。脚本也支持其他克隆位置。
   ```bash
   git clone https://github.com/AlohaHenrySCD/nixos.git ~/my-nix
   cd ~/my-nix
   ```
2. 用日常用户启用 [最小命令行环境](../home/standalone/minimal.nix)：
   ```bash
   ./bootstrap.sh --minimal
   ```
3. 放回密钥并收紧权限：
   ```bash
   mkdir -p ~/.ssh ~/.config/sops/age
   chmod 700 ~/.ssh
   chmod 600 ~/.ssh/id_ed25519* ~/.config/sops/age/keys.txt
   ```

---

## 3. 切到完整系统

### Fedora、Ubuntu、Arch 等普通 Linux 发行版

装好 Nix 后，在克隆的仓库内用日常用户运行：

```bash
./bootstrap.sh --dry-run
./bootstrap.sh
```

脚本会补齐 flakes、清华 TUNA 镜像和 Numtide 缓存公钥。多用户安装使用系统配置，Determinate Nix 使用 `nix.custom.conf`，修改后重启已安装的 Nix daemon；单用户安装写入用户的 Nix 配置。Home Manager 通过 `--impure` 读取当前用户的 `USER` 和 `HOME`。

切换后运行 `fish`，再用 `agy`、`codex` 或 `t3`。`t3` 在浏览器里打开工作区。T3 包自带包括 Claude Code 和 OpenCode 在内的后端；此配置禁用独立的 Claude Code，也不安装独立的 `opencode2` 或 T3 桌面版。首次安装可跳过 sops 密钥。

Fedora 桌面可用 `sudo dnf install kitty` 安装 Kitty。Zed 推荐官方 Linux 版，使用 Fedora 的 Vulkan 驱动，直接读取 `~/.config/zed/settings.json`。用日常用户安装：

```bash
curl -f https://zed.dev/install.sh | sh
```

从 Fish 运行 `~/.local/bin/zed .`，Zed 会继承开发环境的 `PATH`，可找到 `nil`、`rust-analyzer`、`ty`、`taplo` 等语言服务器。从 GNOME/KDE 菜单启动时，Zed 通过登录 shell 获取环境。[Linux 安装说明](https://zed.dev/docs/linux) · [Zed 环境变量](https://zed.dev/docs/environment)

也可使用 Flathub 的 `dev.zed.Zed`。它默认允许调用宿主工具，沙箱模式仍可能影响语言服务器。首次启动前，用以下命令接入同一份配置。如果 `~/.var/app/dev.zed.Zed/config/zed` 已是目录，先合并需要保留的设置并移走原目录，再运行 `ln -sT`。[Flatpak 包说明](https://github.com/flathub/dev.zed.Zed#usage)

```bash
flatpak install flathub dev.zed.Zed
mkdir -p ~/.var/app/dev.zed.Zed/config
ln -sT ~/.config/zed ~/.var/app/dev.zed.Zed/config/zed
```

### 新 NixOS 机器（如 `x86_64`）

1. 生成硬件配置并让 Git 看见新文件：
   ```fish
   nixos-generate-config --show-hardware-config > hosts/x86_64/hardware-configuration.nix
   git add -N hosts/x86_64/hardware-configuration.nix
   ```
2. 按新机器情况补几项主机配置（参考 [hosts/asahi/](../hosts/asahi/default.nix)）：
   - 主机名：`networking.hostName`（要和 [flake.nix](../flake.nix) 里的配置名一致，`bd` 依赖它）
   - 显示器：进桌面后跑 `niri msg outputs`，可参考 [Asahi 的输出配置](../hosts/asahi/niri-outputs.kdl)，按需建 `hosts/<host>/niri-outputs.kdl`
   - 键盘映射：如需在内置/外接键盘启用 `keyd` 分层，用 `sudo keyd monitor` 查设备 ID，填进 `my.keyd.internalKeyboardIds`（见 [modules/keyd.nix](../modules/keyd.nix)）
   - 非 Btrfs 机器不要开 `services.btrfs.autoScrub`
3. 如有旧的 Flatpak 应用数据，**先复制到 `~/.var/app/<app-id>/`**（不覆盖已有文件）：
   ```fish
   cp -a --update=none <备份目录>/.var/app/* ~/.var/app/
   ```
4. 切换完整系统：
   ```fish
   ./bootstrap.sh
   ```
   切换时 `flatpak-sync.service` 会自动从 Flathub 补装 [flatpak.nix](../home/modules/linux/flatpak.nix) 声明的 14 个应用，另开终端看进度：
   ```fish
   journalctl --user -u flatpak-sync -f
   ```

### 重装 Asahi（Apple Silicon Linux）

1. 把新分区的硬件配置覆盖到 `hosts/asahi/hardware-configuration.nix`。
2. 运行以下命令切换到默认的 `asahi`。指定其他目标用 `./bootstrap.sh --host <name>`；例如，已有本地调试内核源码时可用 `./bootstrap.sh --host asahi-debug`。
   ```fish
   ./bootstrap.sh
   ```
3. 注意：[flake.nix](../flake.nix) 里的 `nixpkgs-kernel` 和 `nixos-apple-silicon` 是刻意锁定的版本，别顺手 `nix flake update` 它们。

### 新 macOS（Apple Silicon）

1. 安装 Homebrew 和官方多用户版 Nix，进入克隆的仓库。`macbook` 由 nix-darwin 管理 Nix，与 Determinate 自有的 `determinate-nixd` 冲突。保留该 daemon 时可用 `./bootstrap.sh --minimal`。
2. 默认使用 `macbook`。如果已在 [flake.nix](../flake.nix) 定义其他 macOS 目标，用 `./bootstrap.sh --host <name>` 选择。
3. 首次切换时，脚本把 flakes 和缓存设置传给本次 root 命令，随后由 nix-darwin 写入系统配置。如果之前用过 `--minimal`，脚本会先移除自己添加的配置块。其他自定义设置按 nix-darwin 的提示迁移。
   ```fish
   ./bootstrap.sh
   ```
4. 首次手动收尾（macOS 系统限制，做一次就行）：
   - 登录 Tailscale：`tailscale up --accept-dns=false --operator=alohahenry`
   - 在系统设置给 Raycast、LinearMouse、MonitorControl、Background Music 放行辅助功能/音频权限
   - 在 Clash Verge 导入订阅（已有分流规则会自动同步）

---

## 4. 切完收尾与常见坑

- **新文件报找不到**：Flake 只认 Git 追踪的文件，任何新建的 `.nix`/`.kdl` 都要先 `git -C /etc/nixos add -N <文件>`。
- **编辑器**：普通 Linux 默认用 `hx`。编译好 Mitos（`~/.cargo/bin/ms`）后可直接运行 `ms`，Kitty 也会优先用它查看滚屏记录。NixOS 和 macOS 默认用 `ms`。
- **服务或快捷键没生效**：NixOS 首次切换完重新登录一次 Niri，让 `cliphist`、`waybar`、`fcitx5` 和新主机名全部生效。
- **一条命令查核心服务状态（NixOS）**：
  ```fish
  systemctl --user status flatpak-sync cliphist cliphist-images waybar --no-pager
  ```
- **后续日常更新**：在仓库根目录运行 `./bootstrap.sh`。仓库放在默认位置时也可用 `bd`；清理旧代用 `nix-clean`。

[返回全部指南](shortcuts.md) · [按用途查找](task-index.md)
