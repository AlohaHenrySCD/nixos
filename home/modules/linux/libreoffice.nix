{
  config,
  lib,
  pkgs,
  ...
}:
{
  # aarch64-linux Hydra 上 libreoffice-qt 经常超时无缓存，临时改用有缓存的 GTK 版；稳定后可换回 libreoffice-qt。
  home.packages = [ pkgs.libreoffice ];

  # LibreOffice 会重写整个文件，激活时只合并需关闭的检查项。
  home.activation.libreofficeConfig =
    let
      python = pkgs.python3.withPackages (ps: [ ps.lxml ]);
    in
    lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      run ${python}/bin/python3 ${./libreoffice-configure.py} ${
        lib.escapeShellArgs [
          "${config.xdg.configHome}/libreoffice/4/user/registrymodifications.xcu"
          "${pkgs.procps}/bin/pgrep"
          "/org.openoffice.Office.Linguistic/SpellChecking/IsSpellAuto"
          "/org.openoffice.Office.Linguistic/GrammarChecking/IsAutoCheck"
        ]
      }
    '';
}
