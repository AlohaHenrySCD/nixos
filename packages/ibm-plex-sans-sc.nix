{
  lib,
  stdenvNoCC,
  fetchurl,
  unzip,
}:

stdenvNoCC.mkDerivation (finalAttrs: {
  pname = "ibm-plex-sans-sc";
  version = "1.1.0";

  src = fetchurl {
    url = "https://github.com/IBM/plex/releases/download/%40ibm/plex-sans-sc%40${finalAttrs.version}/ibm-plex-sans-sc.zip";
    hash = "sha256-CqvXN8jvAgaJK5EsdZEBwQuGxiRL6Z8ua1fGkFxxaDc=";
  };

  nativeBuildInputs = [ unzip ];

  installPhase = ''
    runHook preInstall
    install -Dm644 fonts/complete/otf/hinted/*.otf -t "$out/share/fonts/opentype/"
    runHook postInstall
  '';

  meta = {
    description = "IBM Plex Sans Simplified Chinese font";
    homepage = "https://github.com/IBM/plex";
    license = lib.licenses.ofl;
    platforms = lib.platforms.all;
  };
})
