{
  constants,
  inputs,
  pkgs,
  ...
}:
{
  home.homeDirectory = "/Users/${constants.username}";
  home.packages =
    let
      llmAgents = inputs.llm-agents.packages.${pkgs.stdenv.hostPlatform.system};
    in
    [
      pkgs.halloy # IRC 聊天客户端
      pkgs.qbittorrent
      llmAgents.opencode2
      llmAgents.t3code
    ];
  targets.darwin.copyApps.enable = true;
  programs.fish = {
    shellAliases = {
      bd = "sudo nix run nix-darwin -- switch --impure --flake ~/my-nix#macbook";
    };
    shellAbbrs = {
      nix-clean = "nix-collect-garbage && sudo nix-collect-garbage";
    };
  };
}
