{
  lib,
  stdenv,
  mkElectronDeb,
  libayatana-appindicator,
  libpulseaudio,
  pipewire,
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
in
mkElectronDeb {
  pname = "vutronmusic";
  inherit version releases;

  urlFor =
    r:
    "https://github.com/stark81/VutronMusic/releases/download/v${version}/VutronMusic-${version}_linux_${r.arch}.deb";

  optDir = "opt/VutronMusic";
  execName = "vutron";
  desktopExec = "/opt/VutronMusic/vutron";

  extraRuntimeLibs = [
    libayatana-appindicator
    libpulseaudio
    pipewire
  ];
  extraLdLibs = [
    libayatana-appindicator
    libpulseaudio
    pipewire
  ];

  # 移除上游混打的跨平台与 musl prebuild，避免 autoPatchelfHook 扫描无关架构/libc 报错。
  extraPostInstall = ''
    unpacked="$out/lib/vutronmusic/resources/app.asar.unpacked/node_modules"
    if [ -d "$unpacked/better-sqlite3/prebuilds" ]; then
      find "$unpacked/better-sqlite3/prebuilds" -maxdepth 1 -type f ! -name "linux-${release.nodeArch}.node" -delete
    fi
    rm -rf \
      "$unpacked/@napi-rs/nice-linux-"*"-musl" \
      "$unpacked/@img/sharp-linuxmusl-"* \
      "$unpacked/@img/sharp-libvips-linuxmusl-"*
  '';

  extraPreFixup = ''
    addAutoPatchelfSearchPath "$out/lib/vutronmusic/resources/app.asar.unpacked/node_modules/@img/sharp-libvips-linux-${release.nodeArch}/lib"
  '';

  extraWrapperArgs = ''--add-flags "\''${WAYLAND_DISPLAY:+--ozone-platform-hint=auto --enable-features=WaylandWindowDecorations --enable-wayland-ime=true}"'';

  meta = {
    description = "Third-party NetEase Cloud Music player with local music and streaming server support";
    homepage = "https://github.com/stark81/VutronMusic";
    license = lib.licenses.mit;
  };
}
