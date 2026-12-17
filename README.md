# Goldküste

**Performance-oriented console-to-PC compatibility project.**

![Version](https://img.shields.io/badge/version-2.6.3-blue)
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
| Version | 2.6.3 Stable |
| Channel | Stable |
| Platform | Windows x64 |
| Editions | Zen 5 / Universal |
| Engine build commit | `ff935814` |
| Build profile | AMD optimized |
| Package integrity | SHA256 |
| Development | WUTAL |

## What's new in 2.6.3

Goldküste 2.6.3 focuses on reducing CPU-side processing overhead and improving frame-time consistency without reducing graphics quality.

### CPU Scheduling and Command Translation

- Optimized the promotion of individual pending recordings and avoided unnecessary priority scans.
- Reduced redundant work when translation queues are empty.
- Moved thread-local command buffer cache bookkeeping into inline storage.

### GPU Processing and Frame Generation

- Removed an unnecessary outer allocation for single deferred submissions.
- Reduced pending frame input processing overhead through unordered removal and in-place updates.
- Preserved submission ordering, temporal reset propagation and existing GPU synchronization.

### Memory, Storage and Shader Cache

- Reduced temporary allocation overhead in texture liveness tracking and storage prefetch planning.
- Streamlined disk pipeline cache indexing.
- Retained the memory slot protections and crash diagnostics introduced in 2.6.2.

### Save Data and Runtime

- Dedicated save, settings, cache and diagnostic directories for 2.6.3.
- Automatic first-launch migration of legacy saves and settings, without replacing existing destination data.
- Updated launcher, F10 menu, F11 diagnostics and Discord Rich Presence.

## Performance

Preliminary 1080p output measurements with Frame Generation x2 on a Ryzen 7 9700X and RX 9070 XT:

| Metric | 2.6.2 (mean of three runs) | 2.6.3 (one run) |
| :--- | ---: | ---: |
| Engine FPS | 62.76 | 62.42 |
| DXGI output FPS | 125.53 | 124.85 |
| Output 1% low | 77.54 | 84.99 |
| Output 0.1% low | 71.25 | 76.67 |

The development measurements suggest improved low-percentile output rates with similar average throughput. Each run lasted 60 seconds; scene variation and the limited sample size prevent a definitive performance comparison. DXGI output rates include generated frames and do not measure display refresh directly.

Both release editions were compiled from `ff935814`. Extended gameplay stability, final release gameplay and broader hardware validation remain pending.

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
| Ryzen 7 9700X + RX 9070 XT | Zen 5 | 2.6.3 development build tested; final build pending gameplay validation |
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

Starting with 2.6.3, saves and persistent settings are stored under:

```text
%LOCALAPPDATA%\Goldkuste\2.6.3\data
```

On first launch, if the new data directory does not exist, the launcher copies existing data from:

```text
%LOCALAPPDATA%\Goldkuste\2.6.0\data
```

The original data remains intact. Existing 2.6.3 data is not overwritten. Progress made in 2.6.3 is not synchronized back to older versions. Close older versions before migrating and keep a backup of important saves.

Migration behavior was tested with isolated sample files; loading real migrated saves in gameplay remains to be validated.

Version-specific runtime data:

```text
%LOCALAPPDATA%\Goldkuste\2.6.3\
```

This directory contains the version-specific cache, runtime logs and diagnostic results.

Initial shader and pipeline preparation may temporarily affect performance.

## Performance diagnostics

Start Goldküste from PowerShell with diagnostics enabled:

```powershell
pwsh.exe -NoProfile -File ".\scripts\Start-Goldkuste.ps1" -Diagnostics
```

Press F11 during gameplay to start a 60-second performance measurement.

Results are stored under:

```text
%LOCALAPPDATA%\Goldkuste\2.6.3\resultados
```

The diagnostic report includes engine frame rate, DXGI output rate, frame-time percentiles, presentation errors and pipeline activity.

Generated frames and engine-rendered frames are reported separately.

## Downloads

[Official Releases](https://git.gtahub.st/Wutal/goldkuste/releases)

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
Get-FileHash ".\Goldkuste-2.6.3-Stable-Windows-Zen5.zip" -Algorithm SHA256
```

Alternatively, for the Universal Edition:

```powershell
Get-FileHash ".\Goldkuste-2.6.3-Stable-Windows-Universal.zip" -Algorithm SHA256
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
