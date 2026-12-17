# VIctory Bogdy on Linux (experimental, AMD first)

**Not tested on Linux.** These scripts were written and checked on Windows. They follow how upstream
vodka runs under Proton, and set the same `BOGDY_` environment as the Windows start scripts. Nobody has yet
confirmed that the game starts or renders this way with this program. Reports with logs are welcome.

The Windows program runs under Proton; Direct3D 12 is translated to Vulkan by vkd3d-proton. There is no Linux
launcher: you start it from a terminal. The F10 menu in the game holds the picture options.

## What you need

- x86-64 processor with AVX2, and a recent Mesa (RADV) for a Radeon card. `vulkaninfo --summary` must list
  your real GPU. NVIDIA keeps the engine's own defaults here and is not tested either.
- [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher) (`umu-run`), and
  [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom) 11-16 or newer, or Proton Experimental.
  `PROTONPATH` picks one.
- `bash`, `curl`, `cabextract`, `sha256sum`; `vulkan-tools` or `pciutils` to name the card.
- The Windows release ZIP, extracted whole into a writable folder, and your own game files.

## Start

```bash
bash linux/setup.sh --install-compiler   # once: Microsoft's D3DCompiler_47, checked by SHA-256
bash linux/setup.sh --check
bash linux/play.sh --print-env "/path/to/game folder"   # starts and writes nothing
bash linux/play.sh --prepare "/path/to/game folder"     # optional: shaders and pipelines, without the game
bash linux/play.sh                                      # the folder is remembered
```

The shader compiler comes from the Microsoft Windows SDK; its licence terms apply.

## Where things are

| What | Folder |
|---|---|
| Saves and `settings.ini` | `~/.local/share/victory-bogdy/data` (`VICTORY_LINUX_DATA` moves the parent) |
| Logs | `~/.local/share/victory-bogdy/logs` |
| Shader and pipeline cache | `~/.cache/victory-bogdy/bogdy-cache` (`VICTORY_LINUX_CACHE` moves the parent) |
| Proton prefix | `~/.local/share/victory-bogdy/proton` (`VICTORY_LINUX_PREFIX`) |
| Remembered game folder | `~/.config/victory-bogdy/game-folder.txt` |

Each run writes `…-runtime.log` (the program's log), `.stdout.log` (Proton's and umu's output) and `.exit.json`.
Linux keeps only the low byte of a Windows exit code.

## Switches

`BOGDY_*` and `VICTORY_*` variables work as on Windows, for example
`BOGDY_RT=off bash linux/play.sh`. Variables that name a folder take Windows paths (`Z:\home\...`).

- `VICTORY_LINUX_WIN11=0`: by default, on a Radeon, the prefix reports Windows 11 to `victory-amd.exe` alone.
- On a PC with two GPUs the program uses the first one Direct3D lists; `DXVK_FILTER_DEVICE_NAME` and
  `VKD3D_FILTER_DEVICE_NAME` choose it.
- Proton's own options pass through as well (for example `PROTON_FSR4_UPGRADE=1`); none are set for you.

## Differences from Windows

Not ported: the launcher (and what only it does: updates, downloads, the save manager), the DRED diagnostics
(vkd3d-proton has no data for them; use `VKD3D_CONFIG=fault VKD3D_DEBUG=err`), and `PLAY_AMD.ps1`'s test
arguments (set the variable by hand).

## For developers

`env_amd.sh` is a port of `scripts/ENV_AMD.ps1` and part of `PLAY_AMD.ps1`. After changing the Windows
scripts, port the change and run, on Windows:

```powershell
pwsh scripts/CHECK_LINUX_PARITY.ps1 -Update
```

It runs both sides on simulated PCs and fails when the environment, the engine's arguments or the written
`settings.ini` differ.
