# 架构与配置放置

从 `flake.nix` 追踪实际导入关系，优先修改现有归属模块；新增模块必须显式导入，避免重复声明，并核对跨平台兼容性而非仅凭目录名判断。始终编辑声明源文件，不直接改已部署产物。

- `flake.nix`：仅保留 inputs 与配置装配；`nixpkgs-kernel` 与 `nixos-apple-silicon` 为刻意固定版本（见 `hosts/asahi/kernel.nix`），不要顺手升级。
- `constants.nix` / `theme.nix`：共享用户与代理常量、Everforest 配色、字体、光标及 `theme.render` 模板工具；优先复用，避免在各模块硬编码。
- `packages/overlay.nix`：本地自定义包统一通过 overlay 暴露为 `pkgs.<name>`，避免在业务模块中分散 `callPackage`。
- `modules/`：NixOS 系统入口为 `modules/nixos.nix`，macOS 系统入口为 `modules/darwin.nix`，共用配置放 `modules/common/`。
- `hosts/<host>/`：主机专属系统配置放 `hosts/<host>/`，主机专属用户配置放 `hosts/<host>/home.nix`（通过 `flake.nix` 的 `hostHomeModules` 注入）；注意继承关系（如 `asahi-debug` 继承 `hosts/asahi` 并共用 `hosts/asahi/home.nix`）。
- `home/`：Home Manager 共享层为 `home/home.nix` 与 `home/modules/common/`，平台层分别为 `home/linux.nix` + `home/modules/linux/` 与 `home/darwin.nix`。独立配置入口放 `home/standalone/`。
- `secrets/`：机密统一经 `sops-nix` 加密管理，不写入明文凭据。

# 配置与实现规范

- 优先通过 NixOS / nix-darwin / Home Manager 声明式管理配置、软件依赖、辅助脚本及 systemd 服务；优先使用原生模块或现成插件，避免不必要的自定义脚本。
- 自定义数据表、特殊字符串和反直觉的环境变量、`overrideAttrs` 和源码补丁、用 `home.activation` 写可编辑文件，以及跨模块的隐式依赖，用 1–4 行说明原因与使用契约；临时适配注明何时可以移除。
- 默认交互 shell 为 Fish，提供终端命令时优先使用 Fish 兼容语法。

# 快捷键与用法指南（`manual/`）

- 新增、修改或删除快捷键时，同步更新 `manual/` 下对应工具的独立用法指南；增删指南时同步更新 `manual/shortcuts.md` 和 `manual/task-index.md`。具体编写与压缩规范见 `manual/AGENTS.md`。

# 验证与交付

- 修改共享层或跨平台模块时，用 `nix eval --no-write-lock-file` 检查受影响的目标配置（避免隐式改动 `flake.lock`）；新增或调整功能时，除 Nix 求值外还应检查必要依赖、相关服务状态及实际运行数据，未验证项须明确说明。
- 配置调整后不单独进行耗时构建验证；需要构建或应用改动时直接使用 `nixos-rebuild` / `darwin-rebuild`，不先额外运行一轮 `nix build`。关注二进制缓存和构建成本，不在未说明代价的情况下引入大型本地编译。
- 完成任务修改并通过必要验证后，默认主动整理并提交本地 commit（除非用户明确要求暂不提交，或处于需主对话统一汇总的并行/分片子任务中）：
  - 只提交本次任务相关改动，不夹带无关的本地未提交修改（也不误提交临时文件、明文凭据或无关的 `flake.lock` 变动）；若包含多个独立主题，按逻辑拆分为清晰的 commit。
  - 提交信息采用 Conventional Commits 风格搭配简洁中文摘要（如 `feat(home): ...`、`fix(keyd): ...`、`chore(agents): ...`）；仅做本地提交，未经要求不 `git push` 或改写已有历史。
- 完成修改后，说明验证结果（含未验证项）、已创建的 commit，以及是否需要 rebuild、重启服务或重新登录。
