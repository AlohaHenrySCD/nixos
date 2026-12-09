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
      features.memories = true;
      memories = {
        generate_memories = true;
        use_memories = false;
      };
    };
  };
}
