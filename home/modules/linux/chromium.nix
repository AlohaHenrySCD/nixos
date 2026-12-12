{ pkgs, ... }:
let
  # 桌面入口与 Niri 都调用 chromium；只有交互浏览器使用 MCP 的固定端口。
  launcher = pkgs.writeShellScript "chromium" ''
    for arg in "$@"; do
      case "$arg" in
        --headless*) exec ${pkgs.chromium}/bin/chromium "$@" ;;
      esac
    done
    exec ${pkgs.chromium}/bin/chromium \
      --password-store=kwallet6 \
      --blink-settings=preferredColorScheme=1 \
      --enable-blink-features=MiddleClickAutoscroll \
      --remote-debugging-address=127.0.0.1 --remote-debugging-port=9222 "$@"
  '';
in
{
  home.packages = [
    (pkgs.symlinkJoin {
      name = "chromium-desktop";
      paths = [ pkgs.chromium ];
      postBuild = ''
        ln -sfn ${launcher} "$out/bin/chromium"
        ln -sfn chromium "$out/bin/chromium-browser"
      '';
    })
  ];

  home.file.".local/share/codex-browser/chromium-mcp.py" = {
    force = true;
    text = ''
      import os

      os.execv('${pkgs.nodejs}/bin/npx', [
          'npx', '-y', 'chrome-devtools-mcp@1.10.1',
          '--browser-url=http://127.0.0.1:9222',
          '--no-usage-statistics', '--no-performance-crux',
      ])
    '';
  };
}
