{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  makeWrapper,
  wrapGAppsHook3,
  alsa-lib,
  at-spi2-atk,
  at-spi2-core,
  cairo,
  cups,
  dbus,
  expat,
  fontconfig,
  freetype,
  gdk-pixbuf,
  glib,
  gtk3,
  libGL,
  libayatana-appindicator,
  libdrm,
  libgbm,
  libnotify,
  libpulseaudio,
  libsecret,
  libuuid,
  libx11,
  libxcb,
  libxcomposite,
  libxdamage,
  libxext,
  libxfixes,
  libxkbcommon,
  libxrandr,
  libxscrnsaver,
  libxtst,
  mesa,
  nspr,
  nss,
  openssl,
  pango,
  pipewire,
  systemd,
  vulkan-loader,
  wayland,
  xdg-utils,
  zlib,
}:
let
  version = "1.2.1";
  releases = {
    aarch64-linux = {
      arch = "arm64";
      hash = "sha256-6ROGoIgo2XEybksOmdtu0Z23MJK1G1KHp2kcotIFY/Y=";
    };
    x86_64-linux = {
      arch = "amd64";
      hash = "sha256-CfFD5S79JCPcJ9cUnbyMP9tN9dPnrFu0CwRBjt4bgoc=";
    };
  };
  release = releases.${stdenv.hostPlatform.system};
  runtimeLibs = [
    alsa-lib
    at-spi2-atk
    at-spi2-core
    cairo
    cups
    dbus
    expat
    fontconfig
    freetype
    gdk-pixbuf
    glib
    gtk3
    libGL
    libayatana-appindicator
    libdrm
    libgbm
    libnotify
    libpulseaudio
    libsecret
    libuuid
    libx11
    libxcb
    libxcomposite
    libxdamage
    libxext
    libxfixes
    libxkbcommon
    libxrandr
    libxscrnsaver
    libxtst
    mesa
    nspr
    nss
    openssl
    pango
    pipewire
    stdenv.cc.cc.lib
    systemd
    vulkan-loader
    wayland
    zlib
  ];
in
stdenv.mkDerivation {
  pname = "splayer-next";
  inherit version;

  src = fetchurl {
    url = "https://github.com/SPlayer-Dev/SPlayer-Next/releases/download/v${version}/splayer-next-${version}-${release.arch}.deb";
    inherit (release) hash;
  };

  nativeBuildInputs = [
    autoPatchelfHook
    dpkg
    makeWrapper
    wrapGAppsHook3
  ];

  # 上游自带 Rust NAPI 原生模块（audio-engine/audio-capture）直接链接 PipeWire、PulseAudio、ALSA 与 D-Bus。
  buildInputs = runtimeLibs;

  dontConfigure = true;
  dontBuild = true;
  dontStrip = true;
  dontWrapGApps = true;

  unpackPhase = ''
    runHook preUnpack
    dpkg-deb -x "$src" .
    runHook postUnpack
  '';

  installPhase = ''
    runHook preInstall

    mkdir -p "$out/lib/splayer-next" "$out/bin" "$out/share"
    cp -a opt/SPlayer-Next/. "$out/lib/splayer-next/"
    cp -a usr/share/. "$out/share/"

    for desktop in "$out"/share/applications/*.desktop; do
      substituteInPlace "$desktop" \
        --replace-fail '/opt/SPlayer-Next/SPlayer-Next' "$out/bin/splayer-next"
    done

    runHook postInstall
  '';

  preFixup = ''
    addAutoPatchelfSearchPath "$out/lib/splayer-next"
  '';

  postFixup = ''
    makeWrapper "$out/lib/splayer-next/SPlayer-Next" "$out/bin/splayer-next" \
      "''${gappsWrapperArgs[@]}" \
      --prefix PATH : "${lib.makeBinPath [ xdg-utils ]}" \
      --prefix LD_LIBRARY_PATH : "${
        lib.makeLibraryPath [
          libGL
          libayatana-appindicator
          libgbm
          libnotify
          libpulseaudio
          libsecret
          pipewire
          systemd
          vulkan-loader
        ]
      }" \
      --add-flags "\''${WAYLAND_DISPLAY:+--ozone-platform-hint=auto --enable-features=WaylandWindowDecorations --enable-wayland-ime=true}"
  '';

  meta = {
    description = "Cross-platform desktop music player with NetEase Cloud Music, AMLL lyrics, and Rust audio engine";
    homepage = "https://github.com/SPlayer-Dev/SPlayer-Next";
    license = lib.licenses.agpl3Only;
    mainProgram = "splayer-next";
    platforms = builtins.attrNames releases;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
