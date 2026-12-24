{
  config,
  pkgs,
  theme,
  ...
}:
let
  commonExtraConfig = {
    gtk-im-module = "fcitx";
    gtk-cursor-blink = true;
    gtk-cursor-blink-time = 500;
    gtk-decoration-layout = "icon:";
    gtk-enable-animations = true;
    gtk-primary-button-warps-slider = true;
    gtk-sound-theme-name = "ocean";
    gtk-xft-dpi = theme.fonts.gtkDpi;
  };
in
{
  gtk = {
    enable = true;
    font = theme.fonts.gtk;
    theme = {
      package = pkgs.everforest-gtk-theme;
      name = "Everforest-Dark";
    };
    iconTheme = {
      name = "Papirus";
      package = pkgs.papirus-icon-theme;
    };
    # cursorTheme = {
    #   name = "Bibata-Modern-Ice";
    #   package = pkgs.bibata-cursors;
    # };
    gtk3.extraConfig = commonExtraConfig // {
      gtk-application-prefer-dark-theme = true;
      # gtk-cursor-theme-name = "Bibata-Modern-Ice";
      gtk-button-images = true;
      gtk-menu-images = true;
      gtk-toolbar-style = 3;
    };

    gtk4 = {
      theme = config.gtk.theme;
      extraConfig = commonExtraConfig;
    };
  };

  # 覆盖历史上 KDE 写入的静态 gtk.css，由 Home Manager 接管 GTK 4 主题导入。
  xdg.configFile."gtk-4.0/gtk.css".force = true;

  # libadwaita / GTK4 在 Wayland 下也会从 dconf 读取窗口按钮布局。
  dconf.settings."org/gnome/desktop/wm/preferences".button-layout = "icon:";
}
