{
  inputs,
  lib,
  osConfig,
  pkgs,
  ...
}:
let
  wechatLaunch = pkgs.writeShellApplication {
    name = "wechat-launch";
    runtimeInputs = [
      pkgs.jq
      pkgs.systemd
      pkgs.wechat
      osConfig.programs.niri.package
    ];
    text = ''
      # 传参（如 URI/文件）时直接交给微信处理；否则优先聚焦已有窗口或通过托盘 SNI 唤起隐藏窗口。
      if [[ $# -gt 0 ]]; then
        exec wechat "$@"
      fi

      if win_id=$(
        niri msg -j windows 2>/dev/null |
          jq -r 'map(select(.app_id == "wechat")) | (map(select(.title == "Weixin" or .title == "微信")) + .) | .[0].id // empty'
      ) && [[ -n "$win_id" ]]; then
        exec niri msg action focus-window --id "$win_id"
      fi

      if sni=$(
        busctl --user --json=short list 2>/dev/null |
          jq -r '.[] | select((.name | startswith("org.kde.StatusNotifierItem-")) and (.process == "wechat" or .process == ".wechat-wrapped")) | .name' |
          head -n 1
      ) && [[ -n "$sni" ]]; then
        if [[ -n "''${XDG_ACTIVATION_TOKEN:-}" ]]; then
          busctl --user call "$sni" /StatusNotifierItem org.kde.StatusNotifierItem ProvideXdgActivationToken s "$XDG_ACTIVATION_TOKEN" >/dev/null 2>&1 || true
        fi
        if busctl --user call "$sni" /StatusNotifierItem org.kde.StatusNotifierItem Activate ii 0 0 >/dev/null 2>&1; then
          exit 0
        fi
      fi

      exec wechat
    '';
  };
in
{
  home.packages =
    let
      llmAgents = inputs.llm-agents.packages.${pkgs.stdenv.hostPlatform.system};
    in
    with pkgs;
    [
      # 桌面与系统工具
      bubblewrap # 为 Codex 提供 Linux 沙箱
      usbutils
      pciutils # 用 lspci 查看 PCI 设备
      lsof # 查看进程打开的文件和占用的端口
      wl-clipboard
      bzmenu # 基于启动器的蓝牙管理工具
      overskride # 图形化蓝牙管理客户端
      deepseek-harness-uncensored # DeepSeek 桌面客户端
      squirreldisk # 图形化查看磁盘空间占用

      # AI 工具
      llmAgents.opencode2 # 终端 AI 编程助手
      llmAgents.t3code-desktop
      chatgpt

      # 文件与开发工具
      gtrash # 在终端将文件移入回收站或还原
      qemu

      # 语言与构建工具链
      glib
      gcc
      gtk4

      # 音频与桌面应用
      halloy
      haruna
      splayer-next # 网易云音乐与多源桌面播放器
      vutronmusic # 第三方网易云音乐桌面播放器
      papers
      prismlauncher
      qbittorrent
      vlc
      vesktop
      obsidian
      wechat
      # Asahi 上 Kazumi 用 Wayland 和 Zink 播放视频；桌面入口也调用 bin/kazumi。
      (
        if osConfig.hardware.asahi.enable or false then
          symlinkJoin {
            name = "kazumi-asahi";
            paths = [ kazumi ];
            nativeBuildInputs = [ makeWrapper ];
            postBuild = ''
              wrapProgram "$out/bin/kazumi" \
                --set GDK_BACKEND wayland \
                --set MESA_LOADER_DRIVER_OVERRIDE zink
            '';
          }
        else
          kazumi
      )

      wiremix # 终端 PipeWire 混音器
      pavucontrol # 图形化调节应用音量和输出设备
      zathura # 键盘操作的 PDF 阅读器
      libnotify

      # 硬件与调试
      bazecor # 配置 Dygma 键盘
      polychromatic # 配置雷蛇设备的灯效等设置
    ];

  xdg.desktopEntries = lib.genAttrs [ "Helix" "btop" "yazi" ] (name: {
    inherit name;
    noDisplay = true;
  });

  # 覆盖 wechat.desktop（~/.local/share/applications 优先级高于 profile），避免与 pkgs.wechat 文件冲突。
  xdg.dataFile."applications/wechat.desktop".text = ''
    [Desktop Entry]
    Name=wechat
    Name[zh_CN]=微信
    Exec=${lib.getExe wechatLaunch} %U
    StartupNotify=true
    Terminal=false
    Icon=wechat
    Type=Application
    Categories=Utility;
    Comment=Wechat Desktop
    Comment[zh_CN]=微信桌面版
  '';
}
