# Goldküste

**Performance-oriented console-to-PC compatibility project.**

![Version](https://img.shields.io/badge/version-2.6.1-blue)
![Channel](https://img.shields.io/badge/channel-stable-success)
![Platform](https://img.shields.io/badge/platform-Windows%20x64-blue)
![Language](https://img.shields.io/badge/language-Rust-orange)
![Architecture](https://img.shields.io/badge/architecture-x86__64-blue)

Developed and maintained by **WUTAL**.

---

## Overview

Goldküste is a performance-oriented compatibility project based on VIctory by Bogdy.

Development focuses on CPU scheduling, graphics translation, rendering stability, memory management, hardware compatibility and frame-time consistency.

Goldküste is not an original game engine.

## Current release

| Property | Details |
| :--- | :--- |
| Version | 2.6.1 Stable |
| Channel | Stable |
| Release date | December 17, 2026 |
| Platform | Windows x64 |
| Editions | Zen 5 / Universal |
| Release commit | `55dada7` |
| Package integrity | SHA256 verified |
| Development | WUTAL |

## Technical improvements

### CPU & Worker Scheduling

- Selective worker notifications.
- Reduced redundant thread wake-ups.
- Optimized command translation.
- Reduced allocation overhead.
- Improved queue processing.
- Adaptive worker configuration.

### Graphics & Rendering

- AMD FidelityFX Super Resolution integration.
- Frame Generation support.
- Temporal history corrections.
- Ray Tracing stability improvements.
- Hardware-aware rendering configuration.

### Memory & Streaming

- DirectStorage request processing improvements.
- Optimized prefetching.
- Texture streaming improvements.
- Memory management optimizations.
- Reduced synchronization overhead.
- Frame-time consistency improvements.

## Available editions

### Zen 5 Edition

Dedicated build targeting AMD Zen 5 processors.

Recommended for compatible AMD Ryzen Zen 5 systems.

### Universal Edition

General-purpose build targeting a wider range of compatible AMD and Intel processors.

Universal does not imply support for every x64 processor or graphics card.

## Hardware compatibility

| Hardware | Edition | Status |
| :--- | :--- | :--- |
| Ryzen 7 9700X + RX 9070 XT | Zen 5 | Validated |
| Ryzen 7 5800X + RX 6800 XT | Universal | Validated |
| AMD RDNA 3 | Universal | Pending validation |
| NVIDIA GeForce | Universal | Experimental |
| Intel Arc | Universal | Experimental |
| Linux | N/A | Not officially validated |

FSR and Frame Generation availability may vary depending on GPU architecture, graphics drivers and rendering settings.

Performance results may vary between hardware configurations.

## Requirements

- Compatible Windows x64 installation.
- Compatible x64 processor.
- PowerShell 7 x64.
- Compatible graphics hardware and drivers.
- Original, legally obtained game files.

## Installation

1. Download the appropriate edition from the official Releases section.
2. Extract the complete ZIP archive.
3. Install any required dependencies.
4. Configure the location of your game files if requested.
5. Execute `JUGAR.cmd`.
6. Configure graphics settings according to your hardware.

Do not mix executables or libraries from different releases.

## Downloads

[Official Releases](https://git.gtahub.st/Wutal/goldkuste/releases)

### Goldküste 2.6.1 Stable

- `Goldkuste-2.6.1-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.1-Stable-Windows-Universal.zip`

### Goldküste 2.6.0 Stable

- `Goldkuste-2.6.0-Stable-Windows-Zen5.zip`
- `Goldkuste-2.6.0-Stable-Windows-Universal.zip`

SHA256 checksum files are provided alongside the packages.

## Integrity verification

Use PowerShell to verify the integrity of your downloaded package:

```powershell
Get-FileHash ".\Goldkuste-2.6.1-Stable-Windows-Zen5.zip" -Algorithm SHA256
```

Compare the resulting hash against the corresponding `.sha256` file provided with the official release.

Both Goldküste 2.6.1 Stable packages passed SHA256 verification.

## Development lifecycle

| Milestone | Focus | Status |
| :--- | :--- | :--- |
| Alpha 1 | Worker Scheduling | Completed |
| Alpha 2 | CPU & Command Translation | Completed |
| Alpha 3 | DirectStorage & Prefetch | Completed |
| Alpha 4 | Adaptive Hardware & FSR | Completed |
| Beta 1 | Rendering Stability | Completed |
| Beta 2 | Memory & Frame-Time Optimization | Completed |
| Stable | Release Validation | Completed |

## Reporting issues

Please include the following information when reporting an issue:

- Goldküste version and edition.
- CPU and GPU model.
- Graphics driver version.
- Operating system.
- Resolution and graphics settings.
- FSR and Frame Generation configuration.
- Relevant logs and reproduction steps.

## Official distribution

Only download Goldküste from official distribution channels.

Unofficial packages and modified executables may contain unauthorized modifications or malicious software.

Official repository:

https://git.gtahub.st/Wutal/goldkuste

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
