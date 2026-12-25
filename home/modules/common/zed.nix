{ lib, pkgs, ... }:
{
  programs.zed-editor = {
    enable = true;
    # macOS installs Zed via Homebrew cask (modules/darwin.nix).
    package = lib.mkDefault (if pkgs.stdenv.hostPlatform.isLinux then pkgs.zed-editor else null);
    extensions = [
      "fish"
      "html"
      "latex"
      "nix"
      "toml"
    ];
  };
}
