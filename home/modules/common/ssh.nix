{ ... }:
let
  mkGithubHost = key: {
    hostname = "github.com";
    user = "git";
    identityFile = "~/.ssh/${key}";
    identitiesOnly = true;
  };
in
{
  programs.ssh = {
    enable = true;
    enableDefaultConfig = false;

    settings = {
      "*" = {
        ForwardAgent = false;
        AddKeysToAgent = "no";
        Compression = false;
        ServerAliveInterval = 0;
        ServerAliveCountMax = 3;
        HashKnownHosts = false;
        ControlMaster = "no";
        ControlPersist = "no";
      };
      blog = mkGithubHost "id_ed25519_blog";
      fracturedrefrain = mkGithubHost "id_ed25519_fracturedrefrain";
      linux = mkGithubHost "id_ed25519_linux";
      my-nix = mkGithubHost "id_ed25519";
      nixpkgs = mkGithubHost "id_ed25519_nixpkgs";
      playbox = {
        hostname = "192.168.1.180";
        user = "liuji";
        identityFile = "~/.ssh/id_ed25519";
        identitiesOnly = true;
      };
      playbox-ts = {
        hostname = "100.126.238.107";
        user = "liuji";
        identityFile = "~/.ssh/id_ed25519";
        identitiesOnly = true;
      };
    };
  };
}
