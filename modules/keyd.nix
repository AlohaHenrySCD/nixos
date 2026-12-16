{ config, lib, ... }:
{
  options.my.keyd = {
    keymapIds = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Mac-layout keyboard device IDs that use the layered home-row keymap.";
    };
    standardKeymapIds = lib.mkOption {
      type = lib.types.listOf lib.types.str;
      default = [ ];
      description = "Standard PC-layout keyboard device IDs that use the layered home-row keymap with adapted bottom-row positions.";
    };
  };

  # ── 键盘与鼠标 ──
  config.services.keyd =
    let
      topRowKeys =
        lib.stringToCharacters "1234567890"
        ++ [
          "minus"
          "equal"
        ];
      noopTopRow = lib.genAttrs topRowKeys (_: "noop");
      layerKeys = lib.stringToCharacters "qwertyuiopasdfghjklzxcvbnm" ++ [
        "semicolon"
        "comma"
        "dot"
        "slash"
      ];
      mkNoopLayer = bindings: noopTopRow // lib.genAttrs layerKeys (_: "noop") // bindings;

      mkLayeredSettings =
        {
          mainBottomRow,
          symbolBottomRow,
        }:
        let
          # raw 层按 main 的键集恢复 keyd 默认绑定，增删键位时两层保持同步。
          rawDefaultFor =
            key:
            {
              leftcontrol = "toggle(raw)";
              leftshift = "layer(shift)";
              rightshift = "layer(shift)";
              leftalt = "layer(alt)";
              rightalt = "layer(altgr)";
              leftmeta = "layer(meta)";
              rightmeta = "layer(meta)";
              rightcontrol = "layer(control)";
            }
            .${key} or key;

          main = {
            grave = "timeout(C-S-f12, 150, capslock)";
            "1" = "C-S-c";
            "2" = "C-S-v";
            "3" = "C-c";
            "4" = "C-v";
            "5" = "C-x";
            "6" = "brightnessdown";
            "7" = "brightnessup";
            "8" = "mute";
            "9" = "volumedown";
            "0" = "volumeup";

            esc = "timeout(C-S-f12, 150, capslock)";
            capslock = "backspace";
            backspace = "toggle(plain)";
            leftshift = "esc";
            rightshift = "delete";

            a = "overloadt(alt, a, 150)";
            s = "overloadt(meta, s, 150)";
            d = "overloadt(shift, d, 150)";
            f = "overloadt(control, f, 150)";
            g = "overloadt(symbol, g, 150)";
            h = "overloadt(symbol, h, 150)";
            j = "overloadt(control, j, 150)";
            k = "overloadt(shift, k, 150)";
            l = "overloadt(meta, l, 150)";
            semicolon = "overloadt(altgr, semicolon, 150)";
          }
          // mainBottomRow;
        in
        {
          inherit main;
          plain = lib.genAttrs (lib.stringToCharacters "1234567890" ++ layerKeys) lib.id;
          raw = lib.genAttrs (builtins.attrNames main) rawDefaultFor;

          symbol =
            noopTopRow
            // {
              q = "`";
              w = "<";
              e = ">";
              r = "-";
              t = "$";
              y = "^";
              u = "{";
              i = "}";
              o = "|";
              p = "'";

              a = "!";
              s = ":";
              d = "_";
              f = "=";
              g = "&";
              h = "#";
              j = "(";
              k = ")";
              l = "\"";
              semicolon = ";";

              z = "~";
              x = "?";
              c = "[";
              v = "]";
              b = "+";
              n = "\\";
              m = "*";
              comma = ",";
              dot = ".";
              slash = "/";
            }
            // symbolBottomRow;

          nav = mkNoopLayer {
            "1" = "C-S-c";
            "2" = "C-S-v";
            "3" = "C-c";
            "4" = "C-v";
            "5" = "C-x";

            w = "C-S-u";
            e = "C-S-d";

            a = "C-a";
            s = "C-u";
            d = "C-d";
            f = "C-f";
            j = "left";
            k = "down";
            l = "up";
            semicolon = "right";

            x = "pageup";
            c = "pagedown";
            b = "C-b";
            m = "home";
            comma = "pagedown";
            dot = "pageup";
            slash = "end";
          };

          num = mkNoopLayer {
            q = "f1";
            w = "f2";
            e = "f3";
            r = "f4";
            t = "f5";
            y = "f6";
            u = "f7";
            i = "f8";
            o = "f9";
            p = "f10";

            a = "1";
            s = "overloadt(meta, 2, 150)";
            d = "3";
            f = "overloadt(control, 4, 150)";
            g = "5";
            h = "6";
            j = "overloadt(control, 7, 150)";
            k = "8";
            l = "overloadt(meta, 9, 150)";
            semicolon = "0";

            z = "+";
            x = "-";
            c = "*";
            v = "/";
            b = "f11";
            n = "f12";
            m = "-";
            comma = "=";
            dot = ".";
            slash = "%";
          };
        };
    in
    {
      enable = true;
      keyboards = {
        default = {
          ids = [
            "*"
            "-1d50:615e" # pskeeb5 uses its own ZMK keymap.
            "m:1532:00b8" # Razer Viper V3 HyperSpeed
            "m:35ef:0031" # Sonsei-BLE - 3
            "m:3554:fa09" # Compx 2.4G Wireless Receiver
          ];
          settings = {
            main = {
              mouseback = "layer(control)";
              mouseforward = "layer(meta)";
            };
          };
        };

        # ── Mac 底部排列（Ctrl / Opt / Cmd / Space / Cmd / Opt） ──
        internal = lib.mkIf (config.my.keyd.keymapIds != [ ]) {
          ids = config.my.keyd.keymapIds;
          settings = mkLayeredSettings {
            mainBottomRow = {
              leftcontrol = "toggle(raw)";
              leftalt = "layer(symbol)";
              leftmeta = "layer(num)";
              rightmeta = "layer(nav)";
              rightalt = "noop";
            };
            symbolBottomRow = {
              leftcontrol = "%";
              rightalt = "@";
            };
          };
        };

        # ── 标准 PC 底部排列（Ctrl / Super / Alt / Space / Alt / [Fn] / Ctrl） ──
        standard = lib.mkIf (config.my.keyd.standardKeymapIds != [ ]) {
          ids = config.my.keyd.standardKeymapIds;
          settings = mkLayeredSettings {
            mainBottomRow = {
              leftcontrol = "toggle(raw)";
              leftmeta = "layer(symbol)";
              leftalt = "layer(num)";
              rightalt = "layer(nav)";
              rightcontrol = "noop";
            };
            symbolBottomRow = {
              leftcontrol = "%";
              rightcontrol = "@";
            };
          };
        };
      };
    };
}
