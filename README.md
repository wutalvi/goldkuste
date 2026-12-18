# Goldküste

## Official Goldküste Launcher

[![Download Launcher](https://img.shields.io/badge/DOWNLOAD-GOLDKÜSTE_LAUNCHER-EF579D?style=for-the-badge)](https://git.gtahub.st/Wutal/goldkuste/releases/tag/launcher-v1.0.0-alpha.2)

**Windows x64 · Portable · Automatic engine updates**

- Automatic hardware detection.
- Zen5 and Universal engine installation.
- Package integrity verification.
- Graphics and runtime configuration.
- Existing installation discovery.

---

**Performance-oriented console-to-PC compatibility project.**

![Version](https://img.shields.io/badge/version-2.6.6-blue)
![Channel](https://img.shields.io/badge/channel-stable-success)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-blue)
![Language](https://img.shields.io/badge/language-Rust-orange)
![Architecture](https://img.shields.io/badge/architecture-x86__64-blue)

Developed and maintained by **WUTAL**.

[Official Releases](https://git.gtahub.st/Wutal/goldkuste/releases) |
[Discord Community](https://discord.gg/HVtNzWqhGq)

---

## Overview

Goldküste is an independent compatibility project based on VIctory by Bogdy.

Development focuses on CPU scheduling, graphics translation, rendering stability, memory management, hardware compatibility and frame-time consistency.

Goldküste is not an original game engine.

## Current release

| Property | Details |
| :--- | :--- |
| Version | 2.6.6 Stable |
| Channel | Stable |
| Platform | Windows x64 |
| Editions | Zen 5 / Universal |
| Engine build commit | See package build-info.json |
| Build profile | AMD optimized |
| Package integrity | SHA256 |
| Development | WUTAL |

## Upcoming release — Goldkuste 2.7.0

Goldkuste 2.7.0 introduces a redesigned runtime optimization
architecture and integrated Launcher 1.0.0.

### Engine architecture

- OPT-002: pooled card constant allocation.
- OPT-003: independent heap synchronization.
- OPT-005: fast heap capacity filtering.
- OPT-006: cache-line-isolated VRAM accounting.
- Runtime-only pipeline cache identity corrections.
- Compatibility and optimized execution profiles.

### Launcher 1.0.0

- Automatic hardware detection.
- Universal and Zen5 engine selection.
- Profile A: Compatibility.
- Profile B: Optimized, selected by default.
- Integrated frame-time diagnostics.
- Runtime telemetry.
- VRAM and DirectStorage diagnostics.
- Package integrity verification.
- Existing installation discovery.

### Validation

- Final GPU and HLE regression suites passed.
- Pipeline manifest: 19 tests passed.
- Launcher: 118 tests passed, 5 ignored.
- Windows x64 production packages pending.
- Extended gameplay and cross-vendor validation pending.
- No guaranteed gameplay FPS improvement.

The current published stable release remains 2.6.6
until final release approval.

---

## What's new in 2.6.6

Goldküste 2.6.6 Stable is a rendering stability and compatibility update based on the corrected 2.6.4 runtime.

### Ray Tracing Stability

- Temporarily locked Ray-traced Local Shadows to Low.
- Added an UNDER INVESTIGATION status to the F10 settings menu.
- Disabled changes to the affected setting while investigation continues.
- Enforced Low across previous configurations and runtime overrides.
- Preserved other Ray Tracing settings.
- Excluded experimental Alpha 1-4 shader modifications.

This restriction is a temporary workaround for dynamic local shadow rendering issues, not a definitive shader fix.

### Runtime and Compatibility

- Preserved independent Async Compute and Submit Ahead controls.
- Compatible with Goldküste Launcher 1.0.0 Alpha 2.
- Introduced an independent 2.6.6 user profile.
- Added migration from previous supported versions.
- Added recovery of previously registered game directories.
- Preserved original saves and existing destination data.
- Updated F10, F11, startup and Discord Rich Presence identifiers.

### Validation

- HLE regression suite passed.
- Added regression coverage for local shadow quality enforcement and persistence.
- Preserved the original shader sources.
- Zen 5 and Universal editions passed local gameplay validation.
- Validated on AMD Ryzen 7 9700X and Radeon RX 9070 XT.
- Verified save migration and persistent Low enforcement.
- Verified Goldkuste Launcher 1.0.0 Alpha 2 compatibility.
- Verified gameplay with Async Compute and Submit Ahead disabled.
- Both release archives passed SHA256 integrity verification.
- Extended gameplay and cross-hardware validation remain pending.
- No new performance improvement claims.

---

## What's new in 2.6.5

Goldküste 2.6.5 Stable is a runtime compatibility hotfix.

- Independent Async Compute and Submit Ahead controls.
- Compatible with Goldküste Launcher 1.0.0 Alpha 2.
- Automatic update detection from 2.6.4.
- Original 2.6.4 engine binaries retained.
- Existing saves and settings remain in the 2.6.4 user profile.
- No changes to rendering algorithms or engine performance.

## What's new in 2.6.4

Goldküste 2.6.4 is a focused GPU synchronization and stability update.

### Async Compute

- Corrected DirectX 12 queue-specific texture layout mapping.
- Replaced incorrect numeric layout assumptions with official SDK constants.
- Corrected compatible texture access classification.
- Added regression coverage for compute queue layout conversion.

### Submit Ahead

- Hardened concurrent pending-work detection.
- Improved consistency of enqueue and completion counter snapshots.
- Preserved asynchronous submission and existing worker behavior.

### Save Data and Runtime

- Dedicated 2.6.4 save, settings, cache and diagnostic directories.
- First-launch migration from the newest available supported version.
- Existing destination data and original saves are preserved.
- Updated version labels, F10 menu, F11 diagnostics and Discord Rich Presence.

Existing performance optimizations from 2.6.3 are retained.

### Runtime Performance Controls

Goldkuste Launcher 1.0.0 supports independent control of:

- Async Compute (enabled by default).
- Submit Ahead (enabled by default).

Changes take effect on the next game launch.
Existing save data and engine binaries are unaffected.

## Performance

Historical development measurements at 1080p output with Frame Generation x2 on a Ryzen 7 9700X and RX 9070 XT:

| Metric | 2.6.2 (mean of three runs) | 2.6.3 (one run) |
| :--- | ---: | ---: |
| Engine FPS | 62.76 | 62.42 |
| DXGI output FPS | 125.53 | 124.85 |
| Output 1% low | 77.54 | 84.99 |
| Output 0.1% low | 71.25 | 76.67 |

The development measurements suggest improved low-percentile output rates with similar average throughput. Each run lasted 60 seconds; scene variation and the limited sample size prevent a definitive performance comparison. DXGI output rates include generated frames and do not measure display refresh directly.

The measurements above describe earlier development builds, not 2.6.6. No new performance measurements are claimed for 2.6.6. Extended gameplay and cross-hardware validation remain pending.

## Technical features

### CPU & Worker Scheduling

- Selective worker notifications.
- Reduced redundant thread wake-ups.
- Optimized command translation.
- Reduced temporary allocation overhead.
- Fixed and adaptive worker configurations.

### Graphics & Rendering

- AMD FidelityFX Super Resolution integration.
- Frame Generation support.
- Temporal history management.
- Ray Tracing compatibility improvements.
- Hardware-aware rendering configuration.

### Memory & Streaming

- DirectStorage request processing.
- Configurable prefetching.
- Texture streaming improvements.
- Memory budget management.
- Protected memory slot reuse.
- GPU queue allocation optimizations.

## Available editions

### Zen 5 Edition

Dedicated compilation targeting AMD Zen 5 processors.

| Property | Value |
| :--- | :--- |
| CPU target | `znver5` |
| Platform | Windows x64 |
| Build profile | AMD optimized |
| Recommended hardware | AMD Zen 5 |

### Universal Edition

General-purpose compilation targeting a wider range of compatible AMD and Intel processors.

| Property | Value |
| :--- | :--- |
| CPU target | `x86-64-v3` |
| Platform | Windows x64 |
| Build profile | AMD optimized |
| CPU requirement | x86-64-v3 compatible |

Universal does not imply support for every x64 processor or graphics card.

## Hardware compatibility

| Hardware | Recommended edition | Validation |
| :--- | :--- | :--- |
| Ryzen 7 9700X + RX 9070 XT | Zen 5 | 2.6.6 Zen 5 and Universal editions locally validated |
| Ryzen 7 5800X + RX 6800 XT | Universal | Previously validated on 2.6.1 |
| AMD RDNA 3 | Universal | Pending validation |
| NVIDIA GeForce | Universal | Experimental |
| Intel Arc | Universal | Experimental |
| Linux | N/A | Not officially validated |

FSR and Frame Generation availability may vary depending on GPU architecture, graphics drivers and rendering settings.

Performance results may vary between hardware configurations.

## Requirements

- Windows x64.
- Compatible x64 processor for the selected edition.
- PowerShell 7 x64.
- Compatible graphics hardware and drivers.
- Original, legally obtained game files.

## Installation

1. Download the appropriate edition from the official Releases section.
2. Verify the SHA256 checksum.
3. Extract the complete ZIP archive into a new directory.
4. Execute `JUGAR.cmd`.
5. Select your authorized local game installation when prompted.
6. Configure graphics settings according to your hardware.

Do not mix executables or libraries from different releases.

## User data

Goldküste 2.6.6 stores saves and persistent settings in:

`%LOCALAPPDATA%\Goldkuste\2.6.6\data`

On first launch, when the destination does not exist, the launcher searches existing non-empty data directories from the following versions:

1. 2.6.5
2. 2.6.4
3. 2.6.3
4. 2.6.2
5. 2.6.1
6. 2.6.0

Goldküste 2.6.5 normally shares the 2.6.4 user profile.

After the first launch, select the new 2.6.6 user profile in Goldküste Launcher when editing graphics settings or reading diagnostics.

The original data is preserved. Existing destination data is never intentionally overwritten.

Progress is not synchronized back to older versions. Keep a backup of important saves before migration.

Version-specific caches, runtime logs and diagnostic results are stored under `%LOCALAPPDATA%\Goldkuste\2.6.6\`.

Initial shader and pipeline preparation may temporarily affect performance.

## Performance diagnostics

Start Goldküste from PowerShell with diagnostics enabled:

```powershell
pwsh.exe -NoProfile -File ".\scripts\Start-Goldkuste.ps1" -Diagnostics
```

Press F11 during gameplay to start a 60-second performance measurement.

Results are stored under:

```text
%LOCALAPPDATA%\Goldkuste\2.6.6\resultados
```

The diagnostic report includes engine frame rate, DXGI output rate, frame-time percentiles, presentation errors and pipeline activity.

Generated frames and engine-rendered frames are reported separately.

## Downloads

[Official Releases](https://git.gtahub.st/Wutal/goldkuste/releases)

### Goldküste 2.6.6 Stable

Release packages:

- `Goldkuste-2.6.6-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.6-Stable-Windows-Universal.zip`

### Goldküste 2.6.5 Stable

- `Goldkuste-2.6.5-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.5-Stable-Windows-Universal.zip`

### Goldküste 2.6.4 Stable

- `Goldkuste-2.6.4-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.4-Stable-Windows-Universal.zip`

### Goldküste 2.6.3 Stable

- `Goldkuste-2.6.3-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.3-Stable-Windows-Universal.zip`

### Goldküste 2.6.2 Stable

- `Goldkuste-2.6.2-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.2-Stable-Windows-Universal.zip`

### Goldküste 2.6.1 Stable

- `Goldkuste-2.6.1-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.1-Stable-Windows-Universal.zip`

### Goldküste 2.6.0 Stable

- `Goldkuste-2.6.0-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.0-Stable-Windows-Universal.zip`

SHA256 checksum files are provided alongside the packages.

## Integrity verification

Use PowerShell to verify the integrity of the downloaded archive.

```powershell
Get-FileHash ".\Goldkuste-2.6.6-Stable-Windows-Zen5.zip" -Algorithm SHA256
```

Alternatively, for the Universal Edition:

```powershell
Get-FileHash ".\Goldkuste-2.6.6-Stable-Windows-Universal.zip" -Algorithm SHA256
```

Compare the resulting hash against the corresponding official `.sha256` file.

## Reporting issues

Please include the following information when reporting an issue:

- Goldküste version and edition.
- CPU and GPU model.
- Graphics driver version.
- Operating system.
- Resolution and graphics settings.
- FSR and Frame Generation configuration.
- Relevant runtime logs.
- Reproduction steps.
- F11 diagnostic reports when applicable.

Review diagnostic files for personal information before sharing them.

## Community

Join the official Goldküste Discord community for development updates, troubleshooting and feedback.

[Join Goldküste Discord](https://discord.gg/HVtNzWqhGq)

## Changelog

See [CHANGELOG.md](CHANGELOG.md) for the release history.

## Official distribution

Only download Goldküste from official distribution channels.

Unofficial packages and modified executables may contain unauthorized modifications or malicious software.

[Official repository](https://git.gtahub.st/Wutal/goldkuste)

## Credits & Attribution

- **WUTAL** - Goldküste development and maintenance.
- **Bogdy** - Original VIctory project.
- **Trusted Testers** - Hardware validation and feedback.
- **Upstream contributors** - Original compatibility components.

Refer to the repository license files for applicable licensing terms and third-party attribution.

Goldküste is an independent project and is not affiliated with Rockstar Games, Take-Two Interactive, Microsoft or AMD.

No original game files are included.

---

**Goldküste - Developed by WUTAL.**
