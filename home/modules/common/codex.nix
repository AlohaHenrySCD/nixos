{
  inputs,
  lib,
  pkgs,
  specialArgs,
  ...
}:
let
  agents = ../../codex-agents.md;
  # 只为 NixOS 上的 Codex 补充分工规则，保留其他平台和共享技能的默认行为。
  nixosCollab = ''
    # NixOS 主对话分工（优先于下方通用规则）

    - 遇到多线索排查、跨模块实现、批量日志分析、调研或需要独立验证的任务，先加载 `ai-collab` 决定分工，再展开搜索和实现。简单任务中途出现独立分支或反复试错时，立即补用该技能。
    - 有可独立推进的工作就主动委派，不等用户提醒。互不依赖的排查、实现和验证尽早并行，主对话负责关键决策、整合与验收。遵守用户授权、单层委派和写入边界。
    - 简单问答、单点核实和边界清楚的单步修改直接处理。被委派的子代理不加载 `ai-collab`，不再委派。

  '';
in
{
  programs.codex = {
    enable = true;
    package = inputs.llm-agents.packages.${pkgs.stdenv.hostPlatform.system}.codex;
    mutableSettings = true;
    context =
      if (specialArgs.osClass or null) == "nixos" then nixosCollab + builtins.readFile agents else agents;
    skills = import ../../skill-sources.nix { inherit lib; };
    settings = {
      approvals_reviewer = "auto_review";
      approval_policy = "on-request";
      sandbox_mode = "workspace-write";
      sandbox_workspace_write.network_access = true;
      # 仅对 Codex V1 multi-agent 后端生效的嵌套深度兜底（V2 后端如 gpt-6.3-astra 会忽略此项）。
      agents.max_depth = 1;
      features.memories = true;
      memories = {
        generate_memories = true;
        use_memories = false;
      };
    };
  };
}
