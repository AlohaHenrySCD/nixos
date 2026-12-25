{
  config,
  constants,
  lib,
  pkgs,
  ...
}:
{
  imports = [
    ./modules/common/antigravity.nix
    ./modules/common/broot.nix
    ./modules/common/btop.nix
    ./modules/common/clash-hkmo.nix
    ./modules/common/codex.nix
    ./modules/common/fish.nix
    ./modules/common/git.nix
    ./modules/common/helix.nix
    ./modules/common/kitty.nix
    ./modules/common/lazygit.nix
    ./modules/common/packages.nix
    ./modules/common/sops.nix
    ./modules/common/ssh.nix
    ./modules/common/starship.nix
    ./modules/common/yazi.nix
    ./modules/common/zed.nix
  ];

  home.stateVersion = "26.05";
  home.enableNixpkgsReleaseCheck = false;
  home.username = lib.mkDefault constants.username;
  home.sessionPath = [ "${config.home.homeDirectory}/.dotnet/tools" ];
  home.sessionVariables = {
    EDITOR = lib.mkDefault "ms";
    VISUAL = lib.mkDefault "ms";
    SUDO_EDITOR = lib.mkDefault "ms";
    RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
    # dotnet 全局工具（如 ilspycmd）的 apphost 需靠 DOTNET_ROOT 定位 Nix store 中的 libhostfxr。
    DOTNET_ROOT = "${pkgs.dotnet-sdk_8}/share/dotnet";
    RUSTUP_DIST_SERVER = "https://rsproxy.cn";
    RUSTUP_UPDATE_ROOT = "https://rsproxy.cn/rustup";
    # T3 Code spawns cloudflared without --grace-period (default 30s) or forceKillAfter,
    # blocking systemd user shutdown. Remove once T3 Code handles shutdown grace period itself.
    TUNNEL_GRACE_PERIOD = "2s";
  };

  xdg.configFile."tlrc/config.toml".source = ./tlrc.toml;

  programs.zoxide.enable = true;
}
