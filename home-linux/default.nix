{
  config,
  constants,
  lib,
  pkgs,
  theme,
  ...
}:
let
  envUser = builtins.getEnv "USER";
  envHome = builtins.getEnv "HOME";
in
{
  imports = [ ../home/home.nix ];

  targets.genericLinux = {
    enable = true;
    # 图形应用使用发行版驱动，无需 Home Manager 准备 /run/opengl-driver。
    gpu.enable = false;
  };
  programs.home-manager.enable = true;
  # Fedora already provides .bashrc and .bash_profile; leave both to the distro.
  programs.bash.enable = lib.mkForce false;
  programs.kitty.package = lib.mkForce null;
  programs.zed-editor.package = lib.mkForce null;

  # Allow a first switch before the user's age identity has been restored.
  systemd.user.services.sops-nix.Unit.ConditionPathExists = config.sops.age.keyFile;
  # Desktop launchers resolve terminal apps by name; keep distro tools first.
  systemd.user.sessionVariables.PATH = "\${PATH:-/usr/local/bin:/usr/bin}:${config.home.profileDirectory}/bin";

  home = {
    username = lib.mkForce (if envUser == "" then constants.username else envUser);
    homeDirectory = lib.mkForce (if envHome == "" then "/home/${config.home.username}" else envHome);
    sessionPath = [ "${config.home.homeDirectory}/.cargo/bin" ];
    sessionVariables = {
      EDITOR = lib.mkForce "hx";
      VISUAL = lib.mkForce "hx";
      SUDO_EDITOR = lib.mkForce "hx";
    };
    # This profile does not install the qBittorrent Flatpak.
    activation.qbittorrentConfig = lib.mkForce (lib.hm.dag.entryAfter [ "writeBoundary" ] "");
    packages =
      lib.remove pkgs.corefonts theme.fonts.packages
      ++ (with pkgs; [
        bubblewrap
        gcc
        wl-clipboard
        xclip
        gtrash
      ]);
  };
  fonts.fontconfig = theme.fonts.fontconfig;

  programs.fish = {
    shellInit = lib.mkBefore ''
      if not type -q nix
        if test -f /nix/var/nix/profiles/default/etc/profile.d/nix-daemon.fish
          source /nix/var/nix/profiles/default/etc/profile.d/nix-daemon.fish
        else if test -d /nix/var/nix/profiles/default/bin
          fish_add_path -g /nix/var/nix/profiles/default/bin
        end
      end
    '';
    shellAliases.bd = "home-manager switch --impure --flake ~/my-nix#linux-${pkgs.stdenv.hostPlatform.system}";
    shellAbbrs = {
      jlog = "journalctl -b -x --all --no-pager";
      nix-clean = "nix-collect-garbage";
    };
  };
}
