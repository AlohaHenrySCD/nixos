final: prev:
let
  inherit (final) callPackage;
  inherit (prev) lib stdenv;
  mkElectronDeb = callPackage ./mk-electron-deb.nix { };
in
{
  anthropic-serif-cjk = callPackage ./anthropic-serif-cjk.nix { };
  ecdict-stardict = callPackage ./ecdict-stardict.nix { };
  harmonyos-sans-sc = callPackage ./harmonyos-sans-sc.nix { };
  jetbrains-sans = callPackage ./jetbrains-sans.nix { };
  lxgw-wenkai-gb-screen = callPackage ./lxgw-wenkai-gb-screen.nix { };
}
// lib.optionalAttrs stdenv.hostPlatform.isLinux {
  quit-focused-app = callPackage ./quit-focused-app { };
  reminder = callPackage ./reminder { };
  squirreldisk = callPackage ./squirreldisk.nix { };
  waybar-niri-windows = callPackage ./waybar-niri-windows.nix { };
}
// lib.optionalAttrs (stdenv.hostPlatform.system == "aarch64-linux") {
  bazecor = callPackage ./bazecor { };
}
//
  lib.optionalAttrs
    (builtins.elem stdenv.hostPlatform.system [
      "aarch64-linux"
      "x86_64-linux"
    ])
    {
      deepseek-harness-uncensored = callPackage ./deepseek-harness-uncensored.nix {
        inherit mkElectronDeb;
      };
      vutronmusic = callPackage ./vutronmusic.nix { inherit mkElectronDeb; };
    }
