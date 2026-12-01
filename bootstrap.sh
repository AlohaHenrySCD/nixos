#!/usr/bin/env bash
set -eo pipefail

usage() {
    cat <<'HELP'
Usage: ./bootstrap.sh [--minimal | --host NAME] [--dry-run]
  (default)   Switch NixOS, nix-darwin or the Linux Home Manager profile.
  --minimal   Switch just the current user's minimal Home Manager profile.
  --host NAME Select a NixOS host (asahi, asahi-debug, x86_64) or macOS host.
  --dry-run   Print config additions, daemon restart and switch command.
  -h, --help  Show this help.
HELP
}

die() { printf '%s\n' "$*" >&2; exit 1; }

tuna='https://mirrors.tuna.tsinghua.edu.cn/nix-channels/store?priority=30'
numtide='https://cache.numtide.com'
numtide_key='niks3.numtide.com-1:DTx8wZduET09hRmMtKdQDxNNthLQETkc/yaX7M4qK0g='

minimal=false
dry_run=false
host=
while (($#)); do
    case $1 in
        --minimal) minimal=true ;;
        --host)
            [[ -n ${2:-} && $2 != -* ]] || die '--host requires a name.'
            host=$2
            shift ;;
        --dry-run) dry_run=true ;;
        -h|--help) usage; exit 0 ;;
        *) die "Unknown option: $1 (see --help)." ;;
    esac
    shift
done
if "$minimal" && [[ -n $host ]]; then die 'Choose either --host or --minimal.'; fi
REPO_DIR=$(CDPATH='' cd -P -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)

daemon_profile=/nix/var/nix/profiles/default/etc/profile.d/nix-daemon.sh
for profile in "$daemon_profile" "$HOME/.nix-profile/etc/profile.d/nix.sh"; do
    command -v nix >/dev/null && break
    if [[ -r $profile ]]; then
        unset __ETC_PROFILE_NIX_SOURCED
        # shellcheck disable=SC1090
        source "$profile" || continue
    fi
done
command -v nix >/dev/null || die 'Install Nix from https://nixos.org/download/ and rerun ./bootstrap.sh.'

os=$(uname -s)
arch=$(uname -m)
case "$os/$arch" in
    Linux/aarch64|Linux/x86_64) system="$arch-linux" ;;
    Darwin/arm64|Darwin/aarch64) system=aarch64-darwin ;;
    *) die "Unsupported platform: $os $arch." ;;
esac

nixos=false
home_profile=
if [[ $os == Linux && -e /etc/NIXOS ]]; then nixos=true; fi
if "$minimal"; then
    home_profile="minimal-$system"
elif "$nixos"; then
    if [[ -z $host ]]; then
        if [[ $arch == aarch64 ]]; then host=asahi; else host=x86_64; fi
    fi
    case $host in
        asahi|asahi-debug) hardware_host=asahi ;;
        x86_64) hardware_host=x86_64 ;;
        *) die "Unknown NixOS host: $host." ;;
    esac
    hardware="hosts/$hardware_host/hardware-configuration.nix"
    if [[ ! -f $REPO_DIR/$hardware ]]; then
        printf 'Missing %s. Run:\n  nixos-generate-config --show-hardware-config > %q\n  git -C %q add -N %q\n' \
            "$hardware" "$REPO_DIR/$hardware" "$REPO_DIR" "$hardware" >&2
        exit 1
    fi
    switch=(sudo nixos-rebuild switch -L)
    if [[ $host == asahi-debug ]]; then switch+=(--impure); fi
    switch+=(--flake "$REPO_DIR#$host")
elif [[ $os == Darwin ]]; then
    host=${host:-macbook}
    if [[ $host == macbook && -e /usr/local/bin/determinate-nixd ]]; then
        die 'The macbook target requires nix-darwin to manage Nix. Use upstream multi-user Nix for macbook, or run ./bootstrap.sh --minimal with Determinate Nix.'
    fi
    # nix-darwin validates installer file hashes before adopting the system configuration.
    darwin_config=$(printf 'extra-experimental-features = nix-command flakes\nextra-substituters = %s %s\nextra-trusted-public-keys = %s' "$tuna" "$numtide" "$numtide_key")
    switch=(sudo env "NIX_CONFIG=$darwin_config")
    if command -v darwin-rebuild >/dev/null; then
        switch+=("$(command -v darwin-rebuild)")
    else
        switch+=("$(command -v nix)" run nix-darwin --)
    fi
    switch+=(switch --impure --flake "$REPO_DIR#$host")
else
    [[ -z $host ]] || die '--host applies only to NixOS and macOS.'
    home_profile="linux-$system"
fi
if [[ -n $home_profile ]]; then
    switch=(nix)
    if "$nixos"; then switch+=(--extra-experimental-features 'nix-command flakes'); fi
    switch+=(run "$REPO_DIR#homeConfigurations.$home_profile.config.programs.home-manager.package"
             -- switch --impure --flake "$REPO_DIR#$home_profile")
fi

run() {
    printf ' %q' "$@"
    printf '\n'
    if ! "$dry_run"; then "$@"; fi
}

# Compare list entries individually so partial installations keep their other caches and features.
missing_settings() {
    awk -v tuna="$tuna" -v numtide="$numtide" -v key="$numtide_key" '
        function ensure(setting, values,    n, i, words, missing, prefix) {
            n = split(values, words, " ")
            for (i = 1; i <= n; i++)
                if (!seen[setting, words[i]]) missing = missing " " words[i]
            prefix = (setting == "experimental-features" && !present[setting]) ? "" : "extra-"
            if (missing != "") print prefix setting " =" missing
        }
        {
            sub(/#.*/, "")
            equals = index($0, "=")
            if (!equals) next
            name = substr($0, 1, equals - 1)
            gsub(/[[:space:]]/, "", name)
            sub(/^extra-/, "", name)
            $0 = substr($0, equals + 1)
            for (i = 1; i <= NF; i++) {
                seen[name, $i] = 1
                present[name] = 1
            }
        }
        END {
            ensure("experimental-features", "nix-command flakes")
            ensure("substituters", tuna " " numtide)
            ensure("trusted-public-keys", key)
        }'
}

append_config() {
    local path=$1 lines=$2 origin=existing block
    if [[ ! -e $path ]]; then origin=created; fi
    block=$(printf '# BEGIN bootstrap.sh (%s)\n%s\n# END bootstrap.sh' "$origin" "$lines")
    printf 'Append to %s:\n\n%s\n' "$path" "$block"
    if ! "$dry_run"; then
        "${privilege[@]}" mkdir -p "$(dirname -- "$path")"
        printf '\n%s\n' "$block" | "${privilege[@]}" tee -a "$path" >/dev/null
    fi
}

# Remove only our additions, including their separator newline. nix-darwin compares exact bytes.
restore_installer_config() {
    local path=$1
    local -a edit=()
    if ! "$dry_run"; then edit=(sudo); fi
    # shellcheck disable=SC2016 # The variables in this program belong to Perl.
    "${edit[@]}" perl -MCwd=abs_path -MFile::Temp=tempfile -e '
        my ($path, $preview) = @ARGV;
        open my $src, "<", $path or die "$path: $!";
        local $/;
        my $text = <$src>;
        my ($mode, $uid, $gid) = (stat $src)[2,4,5];
        my $created = 0;
        $text =~ s{\n(# BEGIN bootstrap\.sh \((created|existing)\)\n(?:[^#\n]*\n)+# END bootstrap\.sh\n)}{
            $created ||= $2 eq "created";
            print "Remove from $path:\n$1";
            "";
        }ge;
        die "Incomplete bootstrap block in $path; inspect it before switching.\n"
            if $text =~ /^# (?:BEGIN|END) bootstrap\.sh/m;
        if ($created && $text eq "") {
            print "Remove empty bootstrap-created file $path\n";
            unlink($path) or die "$path: $!" unless $preview eq "true";
        } elsif ($preview ne "true") {
            my $dest = abs_path($path);
            my ($dir) = $dest =~ m{^(.*)/};
            my ($out, $tmp) = tempfile(DIR => $dir, UNLINK => 1);
            print {$out} $text or die "$tmp: $!";
            close $out or die "$tmp: $!";
            chown $uid, $gid, $tmp or die "$tmp: $!";
            chmod $mode & 07777, $tmp or die "$tmp: $!";
            rename $tmp, $dest or die "$dest: $!";
        }
    ' "$path" "$dry_run"
}

configure_nix() {
    local main=/etc/nix/nix.conf custom=/etc/nix/nix.custom.conf target effective additions label
    local include=false link_custom=false needs_custom=false
    local -a restart=() privilege=()

    if [[ $os == Linux ]] && command -v systemctl >/dev/null &&
        [[ $(systemctl show -p LoadState --value nix-daemon.service 2>/dev/null) == loaded ]]; then
        restart=(sudo systemctl restart nix-daemon)
    elif [[ $os == Darwin ]]; then
        for label in systems.determinate.nix-daemon org.nixos.nix-daemon; do
            if launchctl print "system/$label" >/dev/null 2>&1; then
                restart=(sudo launchctl kickstart -k "system/$label")
                break
            fi
        done
        if ! "$minimal"; then
            if [[ ! -e /run/current-system/darwin-version ]]; then
                local restored=false path
                for path in "$main" "$custom"; do
                    if [[ -f $path ]] && grep -q '^# BEGIN bootstrap\.sh (' "$path"; then
                        restore_installer_config "$path"
                        restored=true
                    fi
                done
                if "$restored" && ((${#restart[@]})); then run "${restart[@]}"; fi
            fi
            return 0
        fi
    fi
    local directive='include[[:space:]]+(/etc/nix/|\./)?nix\.custom\.conf[[:space:]]*(#.*)?$'
    if [[ -f $main ]]; then
        if grep -Eq "^[[:space:]]*$directive" "$main"; then
            include=true
            if [[ ! -e $custom ]]; then needs_custom=true; fi
        elif grep -Eq "^[[:space:]]*!$directive" "$main"; then
            include=true
        fi
    fi
    if ((${#restart[@]})) || [[ -S /nix/var/nix/daemon-socket/socket || -f $daemon_profile || -f $custom ]] || "$include"; then
        privilege=(sudo)
        target=$main
        if "$include" || [[ -f $custom ]]; then
            target=$custom
            if ! "$include"; then link_custom=true; fi
        fi
    else
        target=${XDG_CONFIG_HOME:-$HOME/.config}/nix/nix.conf
    fi

    # Daemon trust must come from persistent system config, even if the caller has user overrides.
    effective=$(
        unset NIX_CONFIG
        if ((${#privilege[@]})); then export NIX_USER_CONF_FILES=/dev/null; fi
        if nix config show 2>/dev/null || nix show-config 2>/dev/null; then
            if "$link_custom"; then cat "$custom"; fi
        elif settings=$(nix --extra-experimental-features nix-command config show 2>/dev/null ||
                        nix --extra-experimental-features nix-command show-config 2>/dev/null); then
            # The command-line hint was needed only to read settings. It is still missing on disk.
            sed -E '/^experimental-features =/s/ nix-command([[:space:]]|$)/\1/' <<< "$settings"
            if "$link_custom"; then cat "$custom"; fi
        else
            # A required but not-yet-created nix.custom.conf can prevent Nix from parsing the file.
            if [[ -f $main ]]; then cat "$main"; fi
            if [[ $target != "$main" && -f $target ]]; then cat "$target"; fi
        fi
    )
    additions=$(missing_settings <<< "$effective")
    if [[ -z $additions ]] && ! "$link_custom" && ! "$needs_custom"; then return; fi
    if [[ -n $additions ]] || "$needs_custom"; then append_config "$target" "$additions"; fi
    if "$link_custom"; then append_config "$main" 'include nix.custom.conf'; fi
    if ((${#restart[@]})); then run "${restart[@]}"; fi
}

if ! "$nixos"; then configure_nix; fi
run "${switch[@]}"
