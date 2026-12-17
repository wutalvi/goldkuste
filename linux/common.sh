# shellcheck shell=bash
# Paths, hardware and Proton for play.sh and setup.sh. Sourced, not run.
# The Proton choice, the Wine path rules, the pressure-vessel paths and the compiler download follow upstream
# vodka's linux/ scripts (XiRIseven, LarpCity, HadesX23; GPL-3.0): see NOTICE.md.

die() { printf 'VIctory Bogdy: %s\n' "$*" >&2; exit 1; }

# Microsoft's D3DCompiler_47 (Windows SDK, x64). Wine's own does not compile every shader of the engine.
compiler_sha=3e56c1a0867aa04cbca948b3664fcac5d51275865cd044a45a3fd6ce636ee914
matches_hash() {
    local digest
    [[ -f $1 && -r $1 ]] || return 1
    digest=$(sha256sum < "$1") || return 1
    [[ ${digest%% *} == "$2" ]]
}

# An absolute Linux path that Wine can name (no colon, backslash or newline).
linux_path() {
    local path
    path=$(realpath -m -- "$1") || die "Cannot resolve: $1"
    [[ $path != *:* && $path != *\\* && $path != *$'\n'* && $path != *$'\r'* ]] ||
        die "Wine cannot name a path with colons, backslashes or newlines: $1"
    printf '%s' "$path"
}
engine_path() {
    local path
    path=$(linux_path "$1") || return 1
    printf 'Z:%s' "${path//\//\\}"
}

# The release folder and the folders this player's files live in.
layout() {
    local base
    [[ ${HOME:-} == /* ]] || die 'HOME is not set.'
    root=$(linux_path "$(dirname -- "${BASH_SOURCE[0]}")/..")
    exe=$(linux_path "${VICTORY_EXE:-$root/victory-amd.exe}")
    bin=$(dirname -- "$exe")
    base=$(linux_path "${VICTORY_LINUX_DATA:-${XDG_DATA_HOME:-$HOME/.local/share}/victory-bogdy}")
    data=$base/data
    logs=$(linux_path "${VICTORY_LINUX_LOGS:-$base/logs}")
    prefix=$(linux_path "${VICTORY_LINUX_PREFIX:-$base/proton}")
    cache=$(linux_path "${VICTORY_LINUX_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/victory-bogdy}")/bogdy-cache
    folder_file=${XDG_CONFIG_HOME:-$HOME/.config}/victory-bogdy/game-folder.txt
}

prefix_system32() {
    if [[ -d $prefix/pfx/drive_c ]]; then printf '%s' "$prefix/pfx/drive_c/windows/system32"
    else printf '%s' "$prefix/drive_c/windows/system32"; fi
}
have_compiler() {
    matches_hash "$bin/d3dcompiler_47.dll" "$compiler_sha" ||
        matches_hash "$(prefix_system32)/d3dcompiler_47.dll" "$compiler_sha"
}

# PROTONPATH, else the newest GE-Proton from 11-16 on, else Proton Experimental, else the newest GE-Proton.
find_proton() {
    local steam candidate name major minor best_major=-1 best_minor=-1 best='' experimental=''
    if [[ -n ${PROTONPATH:-} ]]; then
        [[ -x $PROTONPATH/proton ]] || die "PROTONPATH has no executable proton: $PROTONPATH"
        linux_path "$PROTONPATH"
        return
    fi
    for steam in "$HOME/.local/share/Steam" "$HOME/.steam/root" \
        "$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam" /usr/share/steam; do
        for candidate in "$steam"/compatibilitytools.d/GE-Proton*; do
            [[ -x $candidate/proton ]] || continue
            name=${candidate##*/}
            [[ $name =~ ^GE-Proton([0-9]+)-([0-9]+)($|[-.]) ]] || continue
            major=$((10#${BASH_REMATCH[1]})) minor=$((10#${BASH_REMATCH[2]}))
            if ((major > best_major || (major == best_major && minor > best_minor))); then
                best=$candidate best_major=$major best_minor=$minor
            fi
        done
        candidate="$steam/steamapps/common/Proton - Experimental"
        if [[ -z $experimental && -x $candidate/proton ]]; then experimental=$candidate; fi
    done
    if ((best_major > 11 || (best_major == 11 && best_minor >= 16))); then linux_path "$best"
    elif [[ -n $experimental ]]; then linux_path "$experimental"
    elif [[ -n $best ]]; then
        printf 'VIctory Bogdy: using %s; GE-Proton 11-16 or newer is advised.\n' "${best##*/}" >&2
        linux_path "$best"
    else
        die 'Install GE-Proton or Proton Experimental (or set PROTONPATH).'
    fi
}

# Folders outside the home folder have to be named to see them inside Steam's runtime container.
expose_paths() {
    local path
    for path in "$@"; do
        case $path in
            /run/media/*) ;;
            /|/home/*|/usr/*|/run/*|/tmp/*|/nix/*|/etc/*|/dev/*|/sys/*|/proc/*) continue ;;
        esac
        case ":${PRESSURE_VESSEL_FILESYSTEMS_RW:-}:" in *":$path:"*) continue ;; esac
        export PRESSURE_VESSEL_FILESYSTEMS_RW="${PRESSURE_VESSEL_FILESYSTEMS_RW:+$PRESSURE_VESSEL_FILESYSTEMS_RW:}$path"
    done
}

# What env_amd.sh asks about this PC. Names: Vulkan's, else lspci's, else only the vendor ids.
detect_gpus() {
    local out='' card id name
    if command -v vulkaninfo >/dev/null 2>&1; then
        out=$(vulkaninfo --summary 2>/dev/null | awk -F'= *' '
            /vendorID/ { id = tolower($2); sub(/^0x/, "", id); sub(/[[:space:]]+$/, "", id) }
            /deviceName/ { if (id == "1002" || id == "10de" || id == "8086") print id "|" $2 }') || out=''
    fi
    if [[ -z $out ]] && command -v lspci >/dev/null 2>&1; then
        out=$(lspci -nn 2>/dev/null |
            sed -n -E 's/^.*\[03[0-9a-f]{2}\]: (.*) \[([0-9a-f]{4}):[0-9a-f]{4}\].*$/\2|\1/p') || out=''
    fi
    if [[ -z $out ]]; then
        for card in /sys/class/drm/card[0-9]*; do
            [[ ${card##*/} != *-* && -r $card/device/vendor ]] || continue
            id=$(< "$card/device/vendor")
            id=${id#0x} name=''
            # Without a name: an AMD adapter with 3.5 GB or more of its own is taken for a Radeon card.
            if [[ $id == 1002 && -r $card/device/mem_info_vram_total ]] &&
                (($(< "$card/device/mem_info_vram_total") >= 3758096384)); then name='AMD Radeon RX (name unknown)'; fi
            out+="$id|$name"$'\n'
        done
    fi
    printf '%s' "$out"
}
hw_gpus() { printf '%s\n' "$gpu_list"; }
hw_vram_bytes() {
    local file value best=0
    for file in /sys/class/drm/card[0-9]*/device/mem_info_vram_total; do
        [[ -r $file ]] || continue
        value=$(< "$file")
        if ((value > best)); then best=$value; fi
    done
    printf '%s' "$best"
}
# Linux reports a little less than the fitted memory (31.2 GiB for 32): rounded up to whole GiB, so that the
# 16 and 32 GB thresholds mean what they mean on Windows.
hw_ram_bytes() { awk '/^MemTotal:/ { g = int($2 / 1048576); if ($2 > g * 1048576) g++; printf "%.0f", g * 1073741824 }' /proc/meminfo; }
hw_cpus() { nproc; }
# The tallest mode of a connected screen (its first listed mode is the native one).
hw_screen_height() {
    local dir mode height best=0
    for dir in /sys/class/drm/card*-*; do
        [[ -r $dir/status && -r $dir/modes && $(< "$dir/status") == connected ]] || continue
        mode=''
        IFS= read -r mode < "$dir/modes" || true
        height=${mode#*x} height=${height%%[!0-9]*}
        if [[ -n $height ]] && ((height > best)); then best=$height; fi
    done
    printf '%s' "$best"
}
