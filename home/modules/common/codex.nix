{
  inputs,
  lib,
  pkgs,
  ...
}:
{
  programs.codex = {
    enable = true;
    package = inputs.llm-agents.packages.${pkgs.stdenv.hostPlatform.system}.codex;
    mutableSettings = true;
    context = ../../codex-agents.md;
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
