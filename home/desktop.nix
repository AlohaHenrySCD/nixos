{
  inputs,
  pkgs,
  ...
}:
let
  llmAgents = inputs.llm-agents.packages.${pkgs.stdenv.hostPlatform.system};
in
{
  imports = [
    ./modules/common/claude.nix
    ./modules/common/qbittorrent.nix
  ];

  programs.bash.enable = true;

  home.packages = [
    pkgs.halloy # IRC 聊天客户端
    pkgs.qbittorrent
    llmAgents.opencode2 # 终端 AI 编程助手
  ];
}
