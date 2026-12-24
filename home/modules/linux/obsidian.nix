{
  config,
  constants,
  lib,
  pkgs,
  theme,
  ...
}:
let
  obsidianVaultFiles = {
    "community-plugins.json" = pkgs.writeText "obsidian-community-plugins.json" (
      builtins.toJSON [
        "background-tray"
      ]
    );
    "plugins/background-tray/main.js" = pkgs.fetchurl {
      url = "https://github.com/Synaphi/background-tray/releases/download/1.09.14/main.js";
      hash = "sha256-oFFWYLnutOnr1oi85ZHtNK9SCIZyHMsW6pZAeJ9FS10=";
    };
    "plugins/background-tray/manifest.json" = pkgs.fetchurl {
      url = "https://github.com/Synaphi/background-tray/releases/download/1.09.14/manifest.json";
      hash = "sha256-/IbWCCLEwsZ8ggSxAvpeNBo6VA5KVFg0PWuTBqudwoQ=";
    };
    "plugins/background-tray/styles.css" = pkgs.fetchurl {
      url = "https://github.com/Synaphi/background-tray/releases/download/1.09.14/styles.css";
      hash = "sha256-Pj+HusIxpnMdNwWbOBZwgeebYzToMl2T3Kv6V9+Ng3Q=";
    };

    # 保留两个库在 appearance.json 中选用的名称，CSS 的 @色名@ 由系统色板展开。
    "themes/Everforest/theme.css" = pkgs.writeText "obsidian-everforest.css" (
      theme.render ./obsidian-everforest.css
    );
    "themes/Everforest/manifest.json" = pkgs.writeText "obsidian-everforest-manifest.json" (
      builtins.toJSON {
        name = "Everforest";
        version = "1.0.0";
        minAppVersion = "1.16.0";
        author = "${constants.gitName} (local)";
      }
    );
  };
  obsidianVaults = [
    "${config.home.homeDirectory}/Documents/obsidian"
    "${config.home.homeDirectory}/school"
  ];
in
{
  # Obsidian 会在笔记库中更新插件和主题，激活时复制为用户可写的文件。
  home.activation.obsidianVaultFiles = lib.hm.dag.entryAfter [ "linkGeneration" ] (
    lib.concatStringsSep "\n" (
      lib.concatMap (
        vault:
        lib.mapAttrsToList (
          name: source: "run install -Dm644 ${source} ${lib.escapeShellArg "${vault}/.obsidian/${name}"}"
        ) obsidianVaultFiles
      ) obsidianVaults
    )
  );
}
