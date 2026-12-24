{
  lib,
  stdenvNoCC,
  fetchurl,
}:

stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "anthropic-serif-cjk";
  version = "1.2.2-rare-cjk";

  src = fetchurl {
    url = "https://github.com/Moirania/Anthropic-Serif-CJK-Extension/releases/download/v${finalAttrs.version}/AnthropicSerifWebText-Full.ttf";
    hash = "sha256-r6UXU8LkSancVAjR/3vZ0ccEm2q+skvRtz0Vb1M8qno=";
  };

  dontUnpack = true;
  installPhase = ''
    runHook preInstall
    install -Dm644 "$src" "$out/share/fonts/truetype/AnthropicSerifWebText-Full.ttf"
    runHook postInstall
  '';

  meta = {
    description = "Anthropic Serif Web Text extended with CJK, Kana, and Hangul glyphs";
    homepage = "https://github.com/Moirania/Anthropic-Serif-CJK-Extension";
    license = lib.licenses.unfree;
    platforms = lib.platforms.all;
  };
})
