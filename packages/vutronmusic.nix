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
  version = "4.2.0";
  releases = {
    aarch64-linux = {
      arch = "arm64";
      nodeArch = "arm64";
      hash = "sha256-pOoYf9dAg45ow4GJ9+hwhey6Wom0R7ePYlnrpnNe80U=";
    };
    x86_64-linux = {
      arch = "amd64";
      nodeArch = "x64";
      hash = "sha256-EoC6cnvSFS+UfXabLdBwcVVIb4r36LV9IA9JpojHkjc=";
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
  pname = "vutronmusic";
  inherit version;

  src = fetchurl {
    url = "https://github.com/stark81/VutronMusic/releases/download/v${version}/VutronMusic-${version}_linux_${release.arch}.deb";
    inherit (release) hash;
  };

  nativeBuildInputs = [
    autoPatchelfHook
    dpkg
    makeWrapper
    wrapGAppsHook3
  ];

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

    mkdir -p "$out/lib/vutronmusic" "$out/bin" "$out/share"
    cp -a opt/VutronMusic/. "$out/lib/vutronmusic/"
    cp -a usr/share/. "$out/share/"

    # 移除上游混打的跨平台与 musl prebuild，避免 autoPatchelfHook 扫描无关架构/libc 报错。
    unpacked="$out/lib/vutronmusic/resources/app.asar.unpacked/node_modules"
    if [ -d "$unpacked/better-sqlite3/prebuilds" ]; then
      find "$unpacked/better-sqlite3/prebuilds" -maxdepth 1 -type f ! -name "linux-${release.nodeArch}.node" -delete
    fi
    rm -rf \
      "$unpacked/@napi-rs/nice-linux-"*"-musl" \
      "$unpacked/@img/sharp-linuxmusl-"* \
      "$unpacked/@img/sharp-libvips-linuxmusl-"*

    for desktop in "$out"/share/applications/*.desktop; do
      substituteInPlace "$desktop" \
        --replace-fail '/opt/VutronMusic/vutron' "$out/bin/vutronmusic"
    done

    runHook postInstall
  '';

  preFixup = ''
    addAutoPatchelfSearchPath "$out/lib/vutronmusic"
    addAutoPatchelfSearchPath "$out/lib/vutronmusic/resources/app.asar.unpacked/node_modules/@img/sharp-libvips-linux-${release.nodeArch}/lib"
  '';

  postFixup = ''
    makeWrapper "$out/lib/vutronmusic/vutron" "$out/bin/vutronmusic" \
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
    description = "Third-party NetEase Cloud Music player with local music and streaming server support";
    homepage = "https://github.com/stark81/VutronMusic";
    license = lib.licenses.mit;
    mainProgram = "vutronmusic";
    platforms = builtins.attrNames releases;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
