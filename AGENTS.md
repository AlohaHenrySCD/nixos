# 架构与配置放置

从 `flake.nix` 追踪实际导入关系，优先修改现有归属模块；新增模块必须显式导入，避免重复声明，并核对跨平台兼容性而非仅凭目录名判断。始终编辑声明源文件，不直接改已部署产物。

- `flake.nix`：仅保留 inputs 与配置装配；`nixpkgs-kernel` 与 `nixos-apple-silicon` 为刻意固定版本（见 `hosts/asahi/kernel.nix`），不要顺手升级。
- `constants.nix` / `theme.nix`：共享用户与代理常量、Everforest 配色、字体、光标及 `theme.render` 模板工具；优先复用，避免在各模块硬编码。
- `packages/overlay.nix`：本地自定义包统一通过 overlay 暴露为 `pkgs.<name>`，避免在业务模块中分散 `callPackage`。
- `modules/`：NixOS 系统入口为 `modules/nixos.nix`，macOS 系统入口为 `modules/darwin.nix`，共用配置放 `modules/common/`。
- `hosts/<host>/`：主机专属系统配置放 `hosts/<host>/`，主机专属用户配置放 `hosts/<host>/home.nix`（通过 `flake.nix` 的 `hostHomeModules` 注入）；注意继承关系（如 `asahi-debug` 继承 `hosts/asahi` 并共用 `hosts/asahi/home.nix`）。
- `home/`：Home Manager 终端共享层为 `home/home.nix` 与 `home/modules/common/`，桌面共享层为 `home/desktop.nix`，平台层分别为 `home/linux.nix` + `home/modules/linux/` 与 `home/darwin.nix`。独立配置入口放 `home/standalone/`。
- `secrets/`：机密统一经 `sops-nix` 加密管理，不写入明文凭据。

# 配置与实现规范

- 优先通过 NixOS / nix-darwin / Home Manager 声明式管理配置、软件依赖、辅助脚本及 systemd 服务；优先使用原生模块或现成插件，避免不必要的自定义脚本。
- 自定义数据表、特殊字符串和反直觉的环境变量、`overrideAttrs` 和源码补丁、用 `home.activation` 写可编辑文件，以及跨模块的隐式依赖，用 1–4 行说明原因与使用契约；临时适配注明何时可以移除。
- 默认交互 shell 为 Fish，提供终端命令时优先使用 Fish 兼容语法。

# AI 工具配置（AGENTS.md / Skills / 设置）

注意区分**仓库规则**与**各 AI 工具的全局配置**，不要改错目标，也不要直接修改 `~/.gemini/` 或 `~/.codex/` 下的已部署文件：

- **本仓库规则**：根目录 `AGENTS.md`（NixOS 配置仓库规范）、`manual/AGENTS.md`（用法指南编写规范）。
- **Antigravity（`agy`）**：全局规则在 `home/antigravity-agents.md`，由 `home/modules/common/antigravity.nix` 用 `home.file` 链接到 `~/.gemini/config/AGENTS.md`。为避开 `read_file` 对 `/nix/store` 的限制，`home.activation` 先将共享技能复制为 `~/.gemini/config/skills/` 下的普通文件，再由 `t3AntigravityAgents` 将规则与技能链接到各 T3 实例。
- **Codex**：全局规则在 `home/codex-agents.md`，运行配置与 `context`/`skills` 挂载在 `home/modules/common/codex.nix`（`context` 软链到 `~/.codex/AGENTS.md`；`settings` 在 `mutableSettings = true` 下于激活时合并进 `~/.codex/config.toml`，覆盖同名静态键，删除声明后可能残留旧键）。
- **Claude Code**：运行配置与环境变量在 `home/modules/common/claude.nix`（已重定向至 DeepSeek Anthropic 兼容端点；由 `home/desktop.nix` 导入，不在 `home/standalone/linux.nix` 中启用）。
- **共享 Skills**：统一放 `home/skills/`，由 `home/skill-sources.nix` 自动发现并同时部署到 Antigravity 与 Codex；单文件技能用 `<name>.md`（自动去掉 `.md` 后缀），多文件技能用 `<name>/` 目录，忽略 `README.md`。
- **AI 工具包**：跨平台 CLI/工具在 `home/modules/common/packages.nix`，桌面跨平台工具在 `home/desktop.nix`，Linux 桌面端在 `home/modules/linux/packages.nix`。
- **编写与维护规范**：
  - 确定性硬护栏优先下沉到配置、工具或 hook（如权限/只读角色隔离、`PreToolUse` hook，或确认对当前后端生效的深度限制——注意 Codex `agents.max_depth` 仅对 V1 生效、V2 会忽略），能由程序锁死的不要靠提示词软约束。
  - 常驻全局 `AGENTS.md` 保持精简克制，只放每次对话必用、无法从代码推导且反复影响结果的默认契约与关键路标；一次性特例与阶段性方法论不要往常驻规则里堆。
  - Skill 与 Subagent 职责正交：`home/skills/` 放按需加载的思维与工作方法论（管“怎么想”），子代理与委派配置负责上下文隔离、模型匹配和工具权限边界（管“在哪里用什么权限跑”）；主对话可按任务类型把调研、设计、复核类 Skill 直接指派给子代理组合使用。
  - 给 AI 写规则和提示词时，用可观察的触发条件与取舍原则提供思考起点。除程序或配置的真实硬边界外，不用虚构数字、固定小节或机械模板框死 AI。
  - 调整跨引擎委派规则时同步核对 `home/antigravity-agents.md`、`home/codex-agents.md` 与 `home/modules/common/codex.nix`，保持默认路由单向、单层止损声明对称，防止循环委派。

# 快捷键与用法指南（`manual/`）

- 新增、修改或删除快捷键时，同步更新 `manual/` 下对应工具的独立用法指南；增删指南时同步更新 `manual/shortcuts.md` 和 `manual/task-index.md`。具体编写与压缩规范见 `manual/AGENTS.md`。

# 验证与交付

- 修改共享层或跨平台模块时，用 `nix eval --no-write-lock-file` 检查受影响的目标配置（避免隐式改动 `flake.lock`）；新增或调整功能时，除 Nix 求值外还应检查必要依赖、相关服务状态及实际运行数据，未验证项须明确说明。
- 修改会影响当前主机系统或用户环境（如 `modules/`、`hosts/<当前主机>/`、`home/`、`packages/`、`flake.nix`）且通过求值检查后，**默认主动执行 rebuild 使其生效**（NixOS 用 `sudo nixos-rebuild switch -L --flake /etc/nixos#<host>`，macOS 用 `sudo darwin-rebuild switch --impure --flake ~/my-nix#macbook`，独立 Home Manager 用 `home-manager switch`；不先额外跑一轮 `nix build`）：
  - NixOS 上 `wheel` 组已为 `/run/current-system/sw/bin/nixos-rebuild` 配置 `NOPASSWD`（见 `modules/nixos.nix`），直接运行 `sudo -n nixos-rebuild switch -L --flake /etc/nixos#<host>`，不要先索要密码或调用 `request_secret`。仅在 `sudo -n` 明确提示需要密码时（如 macOS 或其他未免密命令）走宿主凭据请求流程（如 T3 Code 的 `request_secret` + `sudo -S -p '' ... < "$file"`）；若受沙盒限制（如 `no new privileges`）或处于无凭据通道的子任务中，则交回主对话执行或向用户说明待执行命令。
  - 以下情况不自动 rebuild：仅改纯文档/指南（`README.md`、`manual/`、仓库 `AGENTS.md`）、仅改其他主机配置、用户要求暂不切换，或改动会引入内核重编/大型本地编译（须先说明构建代价）。
- 完成任务修改并通过必要验证后，默认主动整理并提交本地 commit（除非用户明确要求暂不提交，或处于需主对话统一汇总的并行/分片子任务中）：
  - 只提交本次任务相关改动，不夹带无关的本地未提交修改（也不误提交临时文件、明文凭据或无关的 `flake.lock` 变动）；若包含多个独立主题，按逻辑拆分为清晰的 commit。
  - 提交信息采用 Conventional Commits 风格搭配简洁中文摘要（如 `feat(home): ...`、`fix(keyd): ...`、`chore(agents): ...`）；仅做本地提交，未经要求不 `git push` 或改写已有历史。
- 完成修改后，说明验证结果（含未验证项）、已创建的 commit、rebuild 激活状态，以及是否还需要重启服务、新开会话或重新登录。
