{
  config,
  constants,
  pkgs,
  osConfig,
  theme,
  ...
}:
{
  imports = [
    ./desktop.nix

    # 这组模块向 home.packages 追加内容，导入顺序影响用户环境的派生。
    ./modules/linux/packages.nix
    ./modules/linux/goldendict.nix
    ./modules/linux/clipboard.nix
    ./modules/linux/chromium.nix
    ./modules/linux/quit-focused-app.nix
    ./modules/linux/reminder.nix
    ./modules/linux/kitty-session.nix

    ./modules/linux/bar.nix
    ./modules/linux/fcitx5.nix
    ./modules/linux/fuzzel.nix
    ./modules/linux/gtk.nix
    ./modules/linux/idle.nix
    ./modules/linux/libreoffice.nix
    ./modules/linux/mime.nix
    ./modules/linux/obsidian.nix
    ./modules/linux/plasma.nix
  ];

  # ── 桌面与会话 ──
  home.homeDirectory = "/home/${constants.username}";
  home.sessionPath = [ "${config.home.homeDirectory}/.cargo/bin" ];
  home.sessionVariables.QT_QPA_PLATFORMTHEME = "kde";
  xdg.configFile."niri/config.kdl".text = theme.render ./niri.kdl;
  fonts.fontconfig = theme.fonts.fontconfig;

  home.pointerCursor = {
    enable = true;
    package = pkgs.everforest-cursors;
    inherit (theme.cursor) name size;
    gtk.enable = true;
    x11.enable = true;
  };

  services.mako = {
    enable = true;
    settings = {
      anchor = "top-right";
      default-timeout = 5000;
      ignore-timeout = false;
      max-visible = 5;
      layer = "overlay";
      font = "${theme.fonts.gtk.name} 10";
      background-color = theme.palette.bg0;
      text-color = theme.palette.fg;
      border-color = theme.palette.green;
    };
  };

  # ── 应用与终端 ──
  programs.obs-studio.enable = true;
  programs.kitty = {
    # Compensate for Niri's touchpad scroll-factor 0.2 inside the terminal.
    settings.touch_scroll_multiplier = 5.0;
    keybindings.esc = "combine : send_text all \\x1b : launch --type=background ${pkgs.fcitx5}/bin/fcitx5-remote -c";
  };

  programs.fish = {
    shellAliases.bd = "sudo nixos-rebuild switch -L --flake /etc/nixos#${osConfig.networking.hostName}";
    shellAbbrs = {
      jlog = "journalctl -b -x --all --no-pager";
      nix-clean = "nix-collect-garbage && sudo nix-collect-garbage && sudo journalctl --vacuum-size=300M";
    };
  };

  # ── 用户目录 ──
  xdg.userDirs = {
    enable = true;
    createDirectories = true;
  };

}
