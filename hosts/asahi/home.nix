{ ... }:
{
  xdg.configFile."niri/outputs.kdl".source = ./niri-outputs.kdl;
  programs.fish.shellAliases.bd-debug = "sudo nixos-rebuild switch -L --impure --flake /etc/nixos#asahi-debug";
}
