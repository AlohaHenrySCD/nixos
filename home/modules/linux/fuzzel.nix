{
  lib,
  theme,
  ...
}:
let
  rgba = color: lib.removePrefix "#" color + "ff";
in
{
  programs.fuzzel = {
    enable = true;
    settings = {
      main.font = "${theme.fonts.gtk.name}:size=12";
      colors = lib.mapAttrs (_: rgba) {
        background = theme.palette.bg0;
        text = theme.palette.fg;
        prompt = theme.palette.aqua;
        input = theme.palette.fg;
        match = theme.palette.green;
        selection = theme.palette.bg2;
        selection-text = theme.palette.fg;
        selection-match = theme.palette.green;
        border = theme.palette.grey0;
      };
    };
  };
}
