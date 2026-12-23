{
  lib,
  rustPlatform,
  pkg-config,
  wrapGAppsHook4,
  gtk4,
  glib,
  pango,
  cairo,
  gdk-pixbuf,
  graphene,
  gsettings-desktop-schemas,
  adwaita-icon-theme,
  sqlite,
}:
# 源码与 /home/alohahenry/.t3/projects/reminder 同步；留在仓库内以保证 /etc/nixos 在多机纯 flake 下可独立求值。
rustPlatform.buildRustPackage {
  pname = "reminder";
  version = "0.1.0";

  src = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions [
      ./Cargo.toml
      ./Cargo.lock
      ./src
    ];
  };

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [
    pkg-config
    wrapGAppsHook4
  ];

  buildInputs = [
    gtk4
    glib
    pango
    cairo
    gdk-pixbuf
    graphene
    gsettings-desktop-schemas
    adwaita-icon-theme
    sqlite
  ];

  meta = {
    description = "Lightweight GTK4 desktop rhythm and screentime daemon for Niri";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "reminder";
  };
}
