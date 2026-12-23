{
  config,
  constants,
  lib,
  pkgs,
  theme,
  ...
}:
{
  imports = [
    ./modules/common/broot.nix
    ./modules/common/btop.nix
    ./modules/common/clash-hkmo.nix
    ./modules/common/claude.nix
    ./modules/common/codex.nix
    ./modules/common/fish.nix
    ./modules/common/git.nix
    ./modules/common/helix.nix
    ./modules/common/kitty.nix
    ./modules/common/lazygit.nix
    ./modules/common/packages.nix
    ./modules/common/qbittorrent.nix
    ./modules/common/sops.nix
    ./modules/common/ssh.nix
    ./modules/common/starship.nix
    ./modules/common/yazi.nix
    ./modules/common/zed.nix
  ];

  home.stateVersion = "26.05";
  home.enableNixpkgsReleaseCheck = false;
  home.username = constants.username;
  home.sessionPath = [ "${config.home.homeDirectory}/.dotnet/tools" ];
  home.sessionVariables = {
    EDITOR = "ms";
    VISUAL = "ms";
    SUDO_EDITOR = "ms";
    RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";
    # dotnet 全局工具（如 ilspycmd）的 apphost 需靠 DOTNET_ROOT 定位 Nix store 中的 libhostfxr。
    DOTNET_ROOT = "${pkgs.dotnet-sdk_8}/share/dotnet";
    RUSTUP_DIST_SERVER = "https://rsproxy.cn";
    RUSTUP_UPDATE_ROOT = "https://rsproxy.cn/rustup";
    # T3 Code spawns cloudflared without --grace-period (default 30s) or forceKillAfter,
    # blocking systemd user shutdown. Remove once T3 Code handles shutdown grace period itself.
    TUNNEL_GRACE_PERIOD = "2s";
  };

  home.file.".gemini/config/AGENTS.md".source = ./antigravity-agents.md;

  # Antigravity 的 read_file 拒绝指向 /nix/store 的技能软链，解除限制后可改回 home.file。
  # linkGeneration 先清理旧软链，之后只替换带本技能名标记的副本，保留手动安装的技能。
  home.activation.antigravitySkills =
    let
      skills = import ./skill-sources.nix { inherit lib; };
      bin = "${pkgs.coreutils}/bin";
    in
    lib.hm.dag.entryAfter [ "linkGeneration" ] ''
      syncAntigravitySkills() (
        shared="$HOME/.gemini/config/skills"
        if [[ -L "$shared" || "$(${bin}/realpath -m "$shared")" != "$(${bin}/realpath "$HOME")"/* ]]; then
          printf 'Expected a local Antigravity skills directory under HOME at %s\n' "$shared" >&2
          exit 1
        fi
        ${bin}/mkdir -p "$shared"

        stage=$(${bin}/mktemp -d "$HOME/.gemini/config/.skills.XXXXXXXX")
        trap '${bin}/rm -rf -- "$stage"' EXIT
        ${lib.concatStringsSep "\n" (
          lib.mapAttrsToList (
            name: source:
            let
              dest = ''"$stage"/${lib.escapeShellArg name}'';
            in
            if
              builtins.elem name [
                ""
                "."
                ".."
              ]
            then
              throw "Invalid Antigravity skill name '${name}'"
            else if lib.pathIsDirectory source then
              "${bin}/cp -RL -- ${lib.escapeShellArg "${source}"} ${dest}"
            else
              "${bin}/install -Dm644 -- ${lib.escapeShellArg "${source}"} ${dest}/SKILL.md"
          ) skills
        )}
        ${bin}/chmod -R u+w "$stage"

        shopt -s nullglob dotglob
        for target in "$shared"/*; do
          [[ -d "$target" && ! -L "$target" ]] || continue
          marker="$target/.nix-managed-skill"
          if [[ -f "$marker" && ! -L "$marker" && "$(<"$marker")" == "''${target##*/}" ]]; then
            ${bin}/rm -rf -- "$target"
          fi
        done
        for skill in "$stage"/*; do
          name="''${skill##*/}"
          if [[ -e "$shared/$name" || -L "$shared/$name" ]]; then
            printf 'Warning: keeping unmanaged Antigravity skill at %s\n' "$shared/$name" >&2
            continue
          fi
          printf '%s\n' "$name" > "$skill/.nix-managed-skill"
          ${bin}/mv -T -- "$skill" "$shared/$name"
        done
      )
      run syncAntigravitySkills
    '';

  # T3 为每个 Antigravity 实例指定独立的 --gemini-dir。
  # 激活时为已有实例链接共享规则和技能；实例已有技能目录时保留其本地内容。
  home.activation.t3AntigravityAgents = lib.hm.dag.entryAfter [ "antigravitySkills" ] ''
    shared_skills="$HOME/.gemini/config/skills"
    for instance in "$HOME"/.t3/userdata/providers/antigravity/*; do
      [[ -d "$instance" ]] || continue
      run ${pkgs.coreutils}/bin/mkdir -p "$instance/config"
      run ${pkgs.coreutils}/bin/ln -sfnT "$HOME/.gemini/config/AGENTS.md" "$instance/config/AGENTS.md"

      instance_skills="$instance/config/skills"
      if [[ -L "$instance_skills" || ! -e "$instance_skills" ]]; then
        run ${pkgs.coreutils}/bin/ln -sfnT "$shared_skills" "$instance_skills"
      elif [[ -d "$instance_skills" ]]; then
        for target in "$instance_skills"/*; do
          [[ -L "$target" && ! -e "$target" ]] || continue
          if [[ "$(${pkgs.coreutils}/bin/readlink "$target")" == "$shared_skills/''${target##*/}" ]]; then
            run ${pkgs.coreutils}/bin/rm -- "$target"
          fi
        done
        for s in "$shared_skills"/*/; do
          [[ -d "$s" ]] || continue
          target="$instance_skills/$(${pkgs.coreutils}/bin/basename "$s")"
          if [[ -e "$target" && ! -L "$target" ]]; then
            printf 'Warning: keeping existing Antigravity skill at %s\n' "$target" >&2
            continue
          fi
          run ${pkgs.coreutils}/bin/ln -sfnT "''${s%/}" "$target"
        done
      else
        printf 'Warning: expected an Antigravity skills directory at %s, skipping\n' "$instance_skills" >&2
      fi
    done
  '';

  xdg.configFile."tlrc/config.toml".source = ./tlrc.toml;

  # Euporie writes settings and recent files back to this file. Keep a writable
  # copy and reset it to the declarative template on each activation.
  home.activation.euporieConfig = lib.hm.dag.entryAfter [ "linkGeneration" ] ''
    run ${pkgs.coreutils}/bin/mkdir -p ${lib.escapeShellArg "${config.xdg.configHome}/euporie"}
    run ${pkgs.coreutils}/bin/install -m 600 ${./euporie.json} ${lib.escapeShellArg "${config.xdg.configHome}/euporie/config.json"}
  '';

  programs.zoxide.enable = true;

  programs.bash.enable = true;
}
