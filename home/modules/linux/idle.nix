{
  config,
  lib,
  osConfig,
  pkgs,
  theme,
  ...
}:
let
  colors = lib.mapAttrs (_: lib.removePrefix "#") theme.palette;
  niri = lib.getExe osConfig.programs.niri.package;
  swaylock = lib.getExe config.programs.swaylock.package;
  # 手动锁屏也可能已启动 swaylock，兼容 Nix 包装后的进程名。
  lock = ''${lib.getExe' pkgs.procps "pgrep"} -u ${config.home.username} -x "swaylock|[.]swaylock-wrapp" >/dev/null || exec ${swaylock} -f'';
in
{
  programs.swaylock = {
    enable = true;
    settings = {
      font = theme.fonts.gtk.name;
      color = colors.bg_dim;
      inside-color = colors.bg0;
      ring-color = colors.green;
      key-hl-color = colors.yellow;
      bs-hl-color = colors.orange;
      text-color = colors.fg;
      inside-ver-color = colors.bg_blue;
      ring-ver-color = colors.blue;
      text-ver-color = colors.fg;
      inside-wrong-color = colors.bg_red;
      ring-wrong-color = colors.red;
      text-wrong-color = colors.fg;
      show-failed-attempts = true;
    };
  };

  services.swayidle = {
    enable = true;
    systemdTargets = [ "niri.service" ];
    events = {
      inherit lock;
      before-sleep = lock;
    };
    timeouts = [
      {
        timeout = 900;
        command = lock;
      }
      {
        timeout = 960;
        command = "${niri} msg action power-off-monitors";
        resumeCommand = "${niri} msg action power-on-monitors";
      }
    ];
  };
}
