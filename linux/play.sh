#!/usr/bin/env bash
# VIctory Bogdy on Linux: starts victory-amd.exe under Proton (umu-launcher) with the environment of
# scripts/PLAY_AMD.ps1 / PREPARE_AMD.ps1 (env_amd.sh). See linux/README.md.
set -euo pipefail
here=$(dirname -- "${BASH_SOURCE[0]}")
# shellcheck source=linux/common.sh
source "$here/common.sh"
# shellcheck source=linux/env_amd.sh
source "$here/env_amd.sh"

usage() {
    cat <<'TEXT'
Usage: bash linux/play.sh [options] [GAME_FOLDER]
  --prepare                    make the shaders and pipelines, without the game
  --print-env                  show the environment and command; start and write nothing
  --console series-x|series-s  (default series-x; the F10 menu's picture mode wins)
  --intro                      keep the title's intro
GAME_FOLDER holds game_scarlett_master.exe. It is remembered; VICTORY_GAME_DIR also names it.
TEXT
}

mode=play print_env=0 intro=0 console=series-x game=''
while (($#)); do
    case $1 in
        --prepare) mode=prepare ;;
        --print-env) print_env=1 ;;
        --intro) intro=1 ;;
        --console) shift; console=${1-}; [[ $console == series-x || $console == series-s ]] || die '--console: series-x or series-s' ;;
        -h|--help) usage; exit 0 ;;
        -*) die "Unknown option $1 (see --help)" ;;
        *) [[ -z $game ]] || die 'Give one game folder.'; game=$1 ;;
    esac
    shift
done

# --print-env reports what is missing and goes on.
missing() { if ((print_env)); then printf 'Missing: %s\n' "$*" >&2; else die "$@"; fi; }

layout
[[ $(uname -m) == x86_64 ]] || die 'x86-64 Linux is needed.'
if [[ -r /proc/cpuinfo ]] && ! grep -qw avx2 /proc/cpuinfo; then die 'A processor with AVX2 is needed.'; fi
for file in "$exe" "$bin/fsr/amd_fidelityfx_loader_dx12.dll" "$bin/SDL3.dll" "$root/scripts/engine-switches.txt"; do
    [[ -f $file ]] || missing "$file (extract the whole release ZIP and keep linux/ and scripts/ in it)"
done
[[ -d $bin/shader-replace-amd && -d $bin/shader-replace ]] || missing "shader-replace folders beside $exe"

if [[ -z $game ]]; then game=${VICTORY_GAME_DIR:-}; fi
if [[ -z $game && -f $folder_file ]]; then IFS= read -r game < "$folder_file" || true; fi
if [[ -z $game && -t 0 ]]; then
    read -r -p 'Folder that contains game_scarlett_master.exe: ' game || true
    game=${game#[\'\"]} game=${game%[\'\"]}
    game=${game/#\~/$HOME}
fi
[[ -n $game ]] || die 'Give the game folder.'
if [[ -f $game && ${game##*/} == game_scarlett_master.exe ]]; then game=$(dirname -- "$game"); fi
game=$(linux_path "$game")
[[ -f $game/game_scarlett_master.exe ]] || die "game_scarlett_master.exe is not in $game"

PROTONPATH_found=''
if command -v umu-run >/dev/null 2>&1; then
    PROTONPATH_found=$(find_proton) || { ((print_env)) || exit 1; PROTONPATH_found=''; }
else
    missing 'umu-run (install umu-launcher)'
fi
have_compiler || missing 'the Microsoft shader compiler: run  bash linux/setup.sh --install-compiler'
if ((!print_env)) && command -v pgrep >/dev/null 2>&1 && pgrep -f 'victory-amd\.exe' >/dev/null; then
    die 'The game is already running.'
fi

gpu_list=$(detect_gpus)
if ((print_env)); then victory_dry_run=1; else
    mkdir -p -- "$data" "$logs" "$cache" "$prefix" "$(dirname -- "$folder_file")"
    printf '%s\n' "$game" > "$folder_file"
fi

# The same default as the double-click start of the ZIP (scripts/START_PACKAGE.cmd).
export VICTORY_LAUNCHER_SWITCHES=${VICTORY_LAUNCHER_SWITCHES-REVERB_BYPASS=1}
bogdy_engine_environment "$root" "$cache" "$data" "$game"
if [[ $mode == play ]]; then
    bogdy_play_settings "$data" "$console"
    bogdy_play_args "$(engine_path "$game/game_scarlett_master.exe")" "$intro"
else
    PLAY_ARGS=(prepare)
fi

log=$logs/$(date +%Y%m%d-%H%M%S)-$([[ $mode == play ]] && echo runtime || echo prepare).log
# Proton can lose the program's stderr: the engine writes this file itself.
export BOGDY_LOG_FILE
BOGDY_LOG_FILE=$(engine_path "$log")

export WINEPREFIX=$prefix GAMEID=${GAMEID:-umu-default}
if [[ -n $PROTONPATH_found ]]; then export PROTONPATH=$PROTONPATH_found; fi
export WINEDLLOVERRIDES="${WINEDLLOVERRIDES:+$WINEDLLOVERRIDES;}d3dcompiler_47=n"
export STEAM_COMPAT_INSTALL_PATH=${STEAM_COMPAT_INSTALL_PATH:-$bin}
expose_paths "$bin" "$root" "$game" "$data" "$logs" "$cache" "$prefix"

run=(umu-run "$(engine_path "$exe")" "${PLAY_ARGS[@]}")
if ((print_env)); then
    for name in $(compgen -e | LC_ALL=C sort); do
        case $name in
            BOGDY_*|VICTORY_*|WINEPREFIX|WINEDLLOVERRIDES|PROTONPATH|GAMEID|PRESSURE_VESSEL_*) printf '%s=%s\n' "$name" "${!name}" ;;
        esac
    done
    printf '%q ' "${run[@]}"; printf '\n'
    exit 0
fi

# Reports Windows 11 to this program alone, once per prefix (Mhyster/vodka-linux-amd: AMD's FSR frame
# generation needs it). VICTORY_LINUX_WIN11=0 leaves the prefix alone.
if [[ $BOGDY_CARD_VENDOR_IS == AMD && ${VICTORY_LINUX_WIN11:-1} != 0 && ! -e $prefix/victory-win11 ]]; then
    if umu-run reg add 'HKCU\Software\Wine\AppDefaults\victory-amd.exe' /v Version /t REG_SZ /d win11 /f >/dev/null 2>&1; then
        : > "$prefix/victory-win11"
    else
        printf 'Windows 11 could not be set for victory-amd.exe (FSR frame generation may stay off).\n' >&2
    fi
fi

printf 'VIctory Bogdy (Linux, experimental): %s\nLog: %s\n' "$mode" "$log"
if [[ $mode == prepare ]]; then printf 'Preparing shaders and pipelines into %s (log: %s)\n' "$cache" "$log"; fi
printf 'The first start makes every pipeline before the game takes input: wait for the count at the top to finish.\n'
cd -- "$root"
code=0
if [[ $mode == prepare ]]; then
    "${run[@]}" 2>&1 | tee "$log.stdout.log" || code=$?
else
    "${run[@]}" > "$log.stdout.log" 2>&1 || code=$?
fi
printf '{ "ExitCode": %d, "Ended": "%s" }\n' "$code" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" > "$log.exit.json"
printf 'exit %d\n' "$code"
if ((code != 0)); then printf 'The logs: %s and %s.stdout.log\n' "$log" "$log"; fi
exit "$code"
