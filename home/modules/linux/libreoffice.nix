{
  config,
  lib,
  pkgs,
  ...
}:
{
  home.packages = [ pkgs.libreoffice-qt6 ];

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
