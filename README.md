# Goldküste

**Performance-oriented console-to-PC compatibility project.**

![Version](https://img.shields.io/badge/version-2.6.2-blue)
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
| Version | 2.6.2 Stable |
| Channel | Stable |
| Platform | Windows x64 |
| Editions | Zen 5 / Universal |
| Engine build commit | `943f0b42` |
| Build profile | AMD optimized |
| Package integrity | SHA256 |
| Development | WUTAL |

## What's new in 2.6.2

### Memory Management

- Prevents premature reuse of small memory slots while storage writes are still pending.
- Improves address validation before narrowing page indices.
- Prevents integer overflow during memory slot rounding.
- Adds regression tests for overlapping storage operations and extreme allocation sizes.

### GPU Command Processing

- Reuses temporary queue snapshots across processing passes.
- Reduces dynamic memory allocations for small waiting queues.
- Preserves command ordering and existing synchronization behavior.

### Stability and Diagnostics

- Generates individually named crash minidumps.
- Prevents existing crash dumps from being overwritten.
- Adds diagnostics for blocked memory slot reuse.
- Preserves existing minidump privacy filtering and size limits.

### Runtime and Integration

- Updated Discord Rich Presence.
- Updated official Discord invitation.
- Dedicated 2.6.2 cache and diagnostic directories.
- Preserved existing save data location.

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
| Ryzen 7 9700X + RX 9070 XT | Zen 5 | 2.6.2 development build tested |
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

Existing save data is preserved under:

```text
%LOCALAPPDATA%\Goldkuste\2.6.0\data
```

Version-specific runtime data:

```text
%LOCALAPPDATA%\Goldkuste\2.6.2\
```

This directory contains the version-specific cache, runtime logs and diagnostic results.

Initial shader and pipeline preparation may temporarily affect performance.

## Performance diagnostics

Start Goldküste from PowerShell with diagnostics enabled:

```powershell
.\JUGAR.cmd -Diagnostics
```

Press F11 during gameplay to start a 60-second performance measurement.

Results are stored under:

```text
%LOCALAPPDATA%\Goldkuste\2.6.2\resultados
```

The diagnostic report includes engine frame rate, DXGI output rate, frame-time percentiles, presentation errors and pipeline activity.

Generated frames and engine-rendered frames are reported separately.

## Downloads

[Official Releases](https://git.gtahub.st/Wutal/goldkuste/releases)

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
Get-FileHash ".\Goldkuste-2.6.2-Stable-Windows-Zen5.zip" -Algorithm SHA256
```

Alternatively, for the Universal Edition:

```powershell
Get-FileHash ".\Goldkuste-2.6.2-Stable-Windows-Universal.zip" -Algorithm SHA256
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
