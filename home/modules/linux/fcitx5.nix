{ osConfig, theme, ... }:
{
  home.sessionVariables = {
    # GLFW 通过 IBus 协议连接 Fcitx5。
    GLFW_IM_MODULE = "ibus";
    SDL_IM_MODULE = "fcitx";
    QT_IM_MODULE = "fcitx";
  };

  home.file.".local/share/fcitx5/rime/default.custom.yaml".source = ../../rime-default.custom.yaml;
  # 语法模型依赖本地 ~/.local/share/fcitx5/rime/wanxiang-lts-zh-hans.gram
  # （上游 RIME-LMDG LTS 标签原地覆盖更新，不便固定 hash 纳入 nixpkgs）。
  home.file.".local/share/fcitx5/rime/rime_ice.custom.yaml".text = ''
    patch:
      "switches/@1/reset": 1
      "engine/processors/@before 0": lua_processor@*raw_on_symbol
      grammar:
        language: wanxiang-lts-zh-hans
        collocation_max_length: 5
        collocation_min_length: 2
        collocation_penalty: -12
        non_collocation_penalty: -12
        weak_collocation_penalty: -24
        rear_penalty: -18
      "translator/contextual_suggestions": true
      "translator/max_homophones": 7
      "translator/max_homographs": 7
      # 补开雾凇默认注释掉的音节内颠倒纠错（可能与全拼简拼混输及「会啊、追啊、去哪、露娜」等词冲突）。
      "speller/algebra/+":
        - 'derive/([qjx])ia$/$1ai/' # qai → qia
        - 'derive/([wrtypsdfghklzcbnm])an$/$1na/' # dna → dan
        - 'derive/([wrpsdfghklzcbnm])en$/$1ne/' # rne → ren
        - 'derive/([qypjlxbnm])in$/$1ni/' # qni → qin
        - 'derive/([qrtysdghjklzxc])un$/$1nu/' # qnu → qun
        - 'derive/([qtpdjlxbnm])ian$/$1ain/'
        - 'derive/([g|h|k|zh|ch|sh])uai$/$1uia/'
        - 'derive/([qrtysdghjklzxcn])uan$/$1una/'
  '';
  home.file.".local/share/fcitx5/rime/lua/raw_on_symbol.lua".source = ../../rime-raw-on-symbol.lua;

  xdg.configFile."fcitx5/config".source = ../../fcitx5.conf;
  # Leave Ctrl+Shift+U available for Kitty scrollback.
  xdg.configFile."fcitx5/conf/unicode.conf".text = ''
    DirectUnicodeMode=
  '';
  xdg.configFile."fcitx5/conf/classicui.conf".text = ''
    Font=${theme.fonts.fcitx}
    Theme=everforest
    DarkTheme=everforest
    UseDarkTheme=False
    UseAccentColor=False
  '';
  xdg.dataFile."fcitx5/themes/everforest/theme.conf".text = theme.render ../../fcitx5-everforest.conf;
  xdg.configFile."fcitx5/conf/rime.conf".text = ''
    # Commit the typed pinyin when switching away from Rime.
    SwitchInputMethodBehavior=Commit raw input
  '';

  # 系统输入法包包含 NixOS 配置的 Rime 等附加组件。
  systemd.user.services.fcitx5-daemon = {
    Unit = {
      Description = "Fcitx5 input method editor";
      PartOf = [ "graphical-session.target" ];
      After = [ "graphical-session.target" ];
    };
    Service.ExecStart = "${osConfig.i18n.inputMethod.package}/bin/fcitx5";
    Install.WantedBy = [ "graphical-session.target" ];
  };
}
