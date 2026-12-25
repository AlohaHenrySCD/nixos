{
  inputs,
  lib,
  pkgs,
  ...
}:
let
  reminder = inputs.reminder.packages.${pkgs.stdenv.hostPlatform.system}.default;
in
{
  home.packages = [ reminder ];

  # 跟随 Niri 会话自启：首次登录未规划或解锁 swaylock 时自动拉起浮窗，后台采集窗口屏幕时间并整点提醒。
  systemd.user.services.reminder = {
    Unit = {
      Description = "Reminder rhythm and screentime daemon";
      After = [ "niri.service" ];
      PartOf = [ "niri.service" ];
      ConditionEnvironment = "WAYLAND_DISPLAY";
    };
    Service = {
      ExecStart = "${lib.getExe reminder} daemon";
      Restart = "on-failure";
      RestartSec = 3;
    };
    Install = {
      WantedBy = [ "niri.service" ];
    };
  };
}
