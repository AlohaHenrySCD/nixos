{
  lib,
  stdenvNoCC,
  fetchurl,
  unzip,
}:

stdenvNoCC.mkDerivation {
  pname = "harmonyos-sans-sc";
  version = "unstable-2026-12-25";

  src = fetchurl {
    url = "https://developer.huawei.com/images/download/next/HarmonyOS-Sans.zip";
    hash = "sha256-un3fcfxN7jOnFwhpVkrXbUIaLtXFjlqsmlc8OZRe9lQ=";
  };

  nativeBuildInputs = [ unzip ];
  dontUnpack = true;

  # 仅解压 HarmonyOS_SansSC 简体字重，跳过压缩包内的 __MACOSX/ 元数据文件。
  installPhase = ''
    runHook preInstall
    mkdir -p "$out/share/fonts/truetype"
    unzip -j "$src" 'HarmonyOS Sans/HarmonyOS_SansSC/HarmonyOS_SansSC_*.ttf' -d "$out/share/fonts/truetype"
    runHook postInstall
  '';

  meta = {
    description = "HarmonyOS Sans Simplified Chinese font";
    homepage = "https://developer.huawei.com/consumer/en/doc/design-guides/font-0000001828772001";
    license = lib.licenses.unfreeRedistributable;
    platforms = lib.platforms.all;
  };
}
