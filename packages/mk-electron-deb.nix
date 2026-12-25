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
  libdrm,
  libgbm,
  libnotify,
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
  systemd,
  vulkan-loader,
  wayland,
  xdg-utils,
  zlib,
}:
let
  baseRuntimeLibs = [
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
    libdrm
    libgbm
    libnotify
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
    stdenv.cc.cc.lib
    systemd
    vulkan-loader
    wayland
    zlib
  ];
  baseLdLibs = [
    libGL
    libgbm
    libnotify
    libsecret
    systemd
    vulkan-loader
  ];
in
{
  pname,
  version,
  releases,
  urlFor,
  optDir,
  execName,
  desktopExec,
  extraRuntimeLibs ? [ ],
  extraLdLibs ? [ ],
  extraAutoPatchelfIgnoreMissingDeps ? [ ],
  extraPostInstall ? "",
  extraPreFixup ? "",
  extraWrapperArgs ? "",
  meta,
}:
let
  release = releases.${stdenv.hostPlatform.system};
in
stdenv.mkDerivation {
  inherit pname version;

  src = fetchurl {
    url = urlFor release;
    inherit (release) hash;
  };

  nativeBuildInputs = [
    autoPatchelfHook
    dpkg
    makeWrapper
    wrapGAppsHook3
  ];

  buildInputs = baseRuntimeLibs ++ extraRuntimeLibs;
  autoPatchelfIgnoreMissingDeps = extraAutoPatchelfIgnoreMissingDeps;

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

    mkdir -p "$out/lib/${pname}" "$out/bin" "$out/share"
    cp -a ${lib.escapeShellArg "${optDir}/."} "$out/lib/${pname}/"
    cp -a usr/share/. "$out/share/"
    ${extraPostInstall}

    for desktop in "$out"/share/applications/*.desktop; do
      [ -f "$desktop" ] || continue
      substituteInPlace "$desktop" \
        --replace-fail ${lib.escapeShellArg desktopExec} "$out/bin/${pname}"
    done

    runHook postInstall
  '';

  preFixup = ''
    addAutoPatchelfSearchPath "$out/lib/${pname}"
    ${extraPreFixup}
  '';

  postFixup = ''
    makeWrapper "$out/lib/${pname}/${execName}" "$out/bin/${pname}" \
      "''${gappsWrapperArgs[@]}" \
      --prefix PATH : "${lib.makeBinPath [ xdg-utils ]}" \
      --prefix LD_LIBRARY_PATH : "${lib.makeLibraryPath (baseLdLibs ++ extraLdLibs)}" \
      ${extraWrapperArgs}
  '';

  meta = meta // {
    mainProgram = pname;
    platforms = builtins.attrNames releases;
    sourceProvenance = [ lib.sourceTypes.binaryNativeCode ];
  };
}
