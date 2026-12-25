{
  lib,
  mkElectronDeb,
  libxcrypt-legacy,
}:
let
  version = "2026.11.24.3";
in
mkElectronDeb {
  pname = "deepseek-harness-uncensored";
  inherit version;

  releases = {
    aarch64-linux = {
      arch = "arm64";
      hash = "sha512-Ao+DwSJYtql5n424tZ4+8MIqvgLNRingk1AJqqR3VNfZ/hP8nFbnvhBbbwve/yQUyFDq81652beFaad9BLb+9g==";
    };
    x86_64-linux = {
      arch = "amd64";
      hash = "sha512-l7gQ3UoB5Mng1FUDm29LO7sOYi7Defo1mn2DBtqptrLlK2u6AkZ3wiI/oW2dwe4d5OBvjLMNneX+7rUbRAiAdw==";
    };
  };

  urlFor =
    release:
    "https://github.com/Water-Run/deepseek-harness-uncensored/releases/download/v${version}/deepseek-harness-uncensored-${version}-linux-${release.arch}-unsigned.deb";

  optDir = "opt/DeepSeek Harness Uncensored";
  execName = "deepseek-harness-uncensored";
  desktopExec = ''"/opt/DeepSeek Harness Uncensored/deepseek-harness-uncensored"'';

  extraRuntimeLibs = [ libxcrypt-legacy ];
  extraAutoPatchelfIgnoreMissingDeps = [
    "libc.musl-aarch64.so.1"
    "libc.musl-x86_64.so.1"
  ];
  extraWrapperArgs = ''--add-flags "--ozone-platform=x11"'';

  meta = {
    description = "DeepSeek Harness Uncensored desktop application";
    homepage = "https://github.com/Water-Run/deepseek-harness-uncensored";
    license = lib.licenses.gpl3Plus;
  };
}
