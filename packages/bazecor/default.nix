{
  lib,
  stdenv,
  fetchFromGitHub,
  fetchYarnDeps,
  electron,
  nodejs_22,
  yarn,
  yarnConfigHook,
  pkg-config,
  python3,
  zip,
  removeReferencesTo,
  makeWrapper,
  makeDesktopItem,
  copyDesktopItems,
  systemd,
  libusb1,
  libx11,
  libxrandr,
  libxtst,
  libxt,
  libxext,
  libxi,
  xorgproto,
}:

stdenv.mkDerivation (finalAttrs: {
  pname = "bazecor";
  version = "1.13.0";

  src = fetchFromGitHub {
    owner = "Dygmalab";
    repo = "Bazecor";
    tag = "v${finalAttrs.version}";
    hash = "sha256-pRlUQO/qSESyqJ/vIZ1fLAJ5pHhXAdXA82Kpzy0DqAQ=";
  };

  yarnOfflineCache = fetchYarnDeps {
    inherit (finalAttrs) src;
    hash = "sha256-RcdYa1Zh1/UoQJSvp2oY5CmCS/CFbfTV2w15DeFa1Pk=";
  };

  patches = [
    # 设备权限由 modules/nixos.nix 中的两条 udev 规则管理。
    ./system-udev.patch
    # 上游支持 Sonsei BLE、复用已授权设备，并按设备串行收发、按参数边界分包及正确识别回包后可移除。
    ./sonsei-bluetooth.patch
    # Forge 的二次安装复用锁定的依赖，原生模块留给下面的离线编译。
    ./offline-forge.patch
  ];

  nativeBuildInputs = [
    nodejs_22
    (yarn.override { nodejs = nodejs_22; })
    yarnConfigHook
    pkg-config
    (python3.withPackages (ps: [ ps.setuptools ]))
    zip
    removeReferencesTo
    makeWrapper
    copyDesktopItems
  ];

  buildInputs = [
    systemd
    libusb1
    libx11
    libxrandr
    libxtst
    libxt
    libxext
    libxi
    xorgproto
  ];

  # ── 离线打包与原生模块 ──
  env = {
    CI = "1";
    ELECTRON_SKIP_BINARY_DOWNLOAD = "1";
    npm_config_nodedir = electron.headers;
  };

  buildPhase = ''
    runHook preBuild

    rebuildAddon() {
      node node_modules/node-gyp/bin/node-gyp.js rebuild \
        --directory="$1" --nodedir="$npm_config_nodedir" --jobs="$NIX_BUILD_CORES"
    }

    # webpack 将 drivelist 复制进主进程 bundle，其余模块在 Forge 裁剪依赖后才就位。
    rebuildAddon node_modules/drivelist
    cp -r ${electron.dist} "$TMPDIR/electron-dist"
    chmod -R u+w "$TMPDIR/electron-dist"
    (cd "$TMPDIR/electron-dist" && zip -0Xqr "$TMPDIR/electron.zip" .)
    substituteInPlace node_modules/@electron/packager/dist/packager.js \
      --replace-fail 'await this.getElectronZipPath(downloadOpts)' 'process.env.TMPDIR + "/electron.zip"'

    # Forge 把项目的 .yarnrc 复制到临时应用目录，供第二次 Yarn 安装使用。
    echo "yarn-offline-mirror \"$yarnOfflineCache\"" > .yarnrc
    yarn --offline package

    app=out/Bazecor-linux-arm64/resources/app
    for name in uiohook-napi node-hid usb @serialport/bindings-cpp; do
      module="$app/node_modules/$name"
      rebuildAddon "$module"
      rm -rf "$module/prebuilds"
      find "$module/build" -mindepth 1 -maxdepth 1 ! -name Release -exec rm -rf '{}' +
      find "$module/build/Release" -mindepth 1 -maxdepth 1 ! -name '*.node' -exec rm -rf '{}' +
    done
    rm "$app/.yarnrc"
    # node-hid 带有指向编译器和开发头文件的调试信息，默认 strip 不扫描 share/。
    find "$app" -type f -name '*.node' -exec "$STRIP" --strip-debug '{}' + \
      -exec remove-references-to -t ${nodejs_22} -t ${electron.headers} '{}' +

    runHook postBuild
  '';

  # ── 桌面入口与资源 ──
  installPhase = ''
    runHook preInstall

    mkdir -p "$out/share/bazecor"
    cp -r out/Bazecor-linux-arm64/resources "$out/share/bazecor/"
    app="$out/share/bazecor/resources/app"
    # 通过系统 Electron 打开 app 目录时，托盘、备份和更新说明走开发模式的相对路径。
    mkdir -p "$app/build" "$app/src"
    ln -s ../../logo.png "$app/build/logo.png"
    ln -s ../../defaultBackups "$app/src/defaultBackups"
    ln -s ../NEWS.md "$app/NEWS.md"
    install -Dm644 build/logo.png "$out/share/icons/hicolor/512x512/apps/bazecor.png"

    makeWrapper ${lib.getExe electron} "$out/bin/bazecor" \
      --add-flags "$app" \
      --add-flags "\''${NIXOS_OZONE_WL:+\''${WAYLAND_DISPLAY:+--ozone-platform-hint=auto --enable-features=WaylandWindowDecorations --enable-wayland-ime=true}}" \
      --inherit-argv0

    runHook postInstall
  '';

  desktopItems = [
    (makeDesktopItem {
      name = "bazecor";
      desktopName = "Bazecor";
      exec = "bazecor %U";
      icon = "bazecor";
      startupWMClass = "Bazecor";
      categories = [ "Utility" ];
      comment = "Configurator for Dygma keyboards";
    })
  ];

  meta = {
    description = "Configurator for Dygma keyboards";
    homepage = "https://github.com/Dygmalab/Bazecor";
    changelog = "https://github.com/Dygmalab/Bazecor/releases/tag/v${finalAttrs.version}";
    license = lib.licenses.gpl3Only;
    mainProgram = "bazecor";
    platforms = [ "aarch64-linux" ];
  };
})
