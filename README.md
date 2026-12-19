# Goldküste

### Performance-oriented console-to-PC compatibility project

![Version](https://img.shields.io/badge/ENGINE-2.7.0-EF579D?style=for-the-badge)
![Launcher](https://img.shields.io/badge/LAUNCHER-1.0.0-FF9671?style=for-the-badge)
![Channel](https://img.shields.io/badge/CHANNEL-STABLE-success?style=for-the-badge)
![Platform](https://img.shields.io/badge/PLATFORM-WINDOWS_x64-20232A?style=for-the-badge)
![Language](https://img.shields.io/badge/LANGUAGE-RUST-orange?style=for-the-badge)
![License](https://img.shields.io/badge/LICENSE-GPL--3.0-blue?style=for-the-badge)

Developed and maintained by **WUTAL**.

[![Download Launcher](https://img.shields.io/badge/DOWNLOAD-GOLDKÜSTE_LAUNCHER-EF579D?style=for-the-badge)](https://git.gtahub.st/Wutal/goldkuste/releases/tag/launcher-v1.0.0)
[![Download Engine](https://img.shields.io/badge/DOWNLOAD-ENGINE_2.7.0-FF9671?style=for-the-badge)](https://git.gtahub.st/Wutal/goldkuste/releases/tag/v2.7.0)
[![Discord](https://img.shields.io/badge/COMMUNITY-DISCORD-5865F2?style=for-the-badge)](https://discord.gg/HVtNzWqhGq)

**Windows x64 · Universal · Zen5 · Adaptive Runtime Profiles**

---

## Overview

Goldküste is an independent compatibility project based on
VIctory by Bogdy, focused on reducing overhead within the
console-to-PC compatibility layer.

Development targets CPU scheduling, graphics translation,
GPU resource management, synchronization, memory accounting,
DirectStorage, rendering stability and frame-time consistency.

Goldküste is not an original game engine.

## Current Stable Release

| Property | Details |
| :--- | :--- |
| Engine | 2.7.0 Stable |
| Launcher | 1.0.0 Stable |
| Platform | Windows x64 |
| Engine language | Rust |
| Launcher architecture | Rust / Tauri / React / TypeScript |
| Editions | Universal / Zen5 |
| Runtime profiles | Compatibility / Optimized |
| Universal compiler target | x86-64-v3 |
| Zen5 compiler target | znver5 |
| Package verification | SHA-256 |
| Engine source commit | 52cd73d8 |
| Launcher source commit | d1f6028 |
| Development | WUTAL |

---

## What's New in Goldküste 2.7.0

Goldküste 2.7.0 introduces a redesigned runtime optimization
architecture and the first stable release of the official
Goldküste Launcher.

### OPT-002 — GPU Card Constant Pooling

- Per-device resource pool isolation.
- Reusable GPU constant allocation slabs.
- Reduced temporary allocation overhead.
- Fence-aware resource recycling.
- Cross-queue resource reuse.
- Preservation of the original allocation path.

### OPT-003 — Independent Heap Synchronization

- Independent heap locking.
- Reduced contention between concurrent workers.
- Improved CPU-side resource allocation.
- Reduced unnecessary synchronization.
- Compatibility fallback through runtime profiles.

### OPT-005 — Fast Heap Capacity Filtering

- Early rejection of unsuitable heap candidates.
- Reduced unnecessary heap traversal.
- Lower allocation search overhead.
- Enabled in both runtime profiles.

### OPT-006 — Aligned VRAM Accounting

- 32 independently aligned atomic counters.
- 64-byte cache-line isolation.
- Reduced false sharing.
- Improved concurrent memory accounting.
- Compatibility fallback to compact accounting.

### Rendering & Pipeline Management

- Runtime-only pipeline cache identity corrections.
- Improved GPU resource synchronization.
- Native-resolution FSR configuration support.
- Temporal rendering history management.
- Frame Generation integration.
- Experimental NVIDIA-specific synchronization.
- Experimental adaptive NVIDIA VRAM management.

### DirectStorage & Streaming

- DirectStorage worker scheduling improvements.
- Configurable prefetching.
- Memory-pressure-aware request processing.
- Experimental upload heap prefill.
- Experimental feed queue mechanisms.
- Foreground workload prioritization.

Experimental hardware-specific mechanisms are not
universally enabled or validated.

---

## Adaptive Runtime Profiles

Goldküste 2.7.0 introduces two runtime profiles managed
directly through the official Launcher.

| Optimization | Profile A | Profile B |
| :--- | :---: | :---: |
| Heap capacity fast filter | ON | ON |
| Independent heap locking | OFF | ON |
| GPU card constant pooling | OFF | ON |
| Aligned VRAM accounting | OFF | ON |

### Profile A — Compatibility

Conservative execution path intended for troubleshooting,
compatibility testing and fallback operation.

### Profile B — Optimized

Default Launcher profile enabling the new memory allocation,
synchronization and VRAM accounting mechanisms.

Profile selection does not require recompiling the engine.

---

## Internal Performance Benchmarks

### Independent Heap Locking

| Concurrent threads | Previous | Optimized | Speedup |
| :--- | ---: | ---: | ---: |
| 4 threads | 35.565 ms | 15.277 ms | 2.33x |
| 8 threads | 119.016 ms | 37.798 ms | 3.15x |

24 million measured operations.

### Aligned VRAM Accounting

| Metric | Result |
| :--- | ---: |
| Benchmark scenario executions | 135 |
| Paired benchmark samples | 945 |
| Atomic operations | 7,812,000,000 |
| Peak Universal speedup | 8.77x |
| Peak Zen5 speedup | 9.35x |
| Peak Universal throughput | 2,646.925 Mops/s |
| Peak Zen5 throughput | 2,695.304 Mops/s |

These measurements describe isolated internal subsystems.
They are not gameplay FPS multipliers or guaranteed
performance improvements across all hardware.

### Historical Gameplay Measurements

1080p output with Frame Generation x2, measured on
AMD Ryzen 7 9700X and Radeon RX 9070 XT.

| Metric | 2.6.2 | 2.6.3 |
| :--- | ---: | ---: |
| Engine FPS | 62.76 | 62.42 |
| DXGI output FPS | 125.53 | 124.85 |
| Output 1% low | 77.54 | 84.99 |
| Output 0.1% low | 71.25 | 76.67 |

Historical development measurements only.
The 2.6.2 values represent three runs and the 2.6.3
values represent one run.

Scene variation and limited sample sizes prevent
definitive performance comparisons.

---

## Goldküste Launcher 1.0.0 Stable

The official Goldküste management platform, built with
Rust, Tauri, React and TypeScript.

### Hardware Intelligence

- Automatic CPU and GPU detection.
- CPU architecture identification.
- Universal and Zen5 edition selection.
- Hardware-aware runtime configuration.

### Installation Management

- Integrated release discovery.
- Engine download and installation management.
- Multi-installation discovery.
- Windows drive and known-folder detection.
- Quick and deep installation scanning.
- Existing installation registration and reuse.
- Package integrity verification.
- Preservation of customized input bindings.

### Runtime Management

- Compatibility and Optimized profile selection.
- Persistent configuration.
- Graphics and performance controls.
- Independent Async Compute controls.
- Independent Submit Ahead controls.

### Advanced Diagnostics

- Frame-Time Diagnostics.
- Memory & Storage Diagnostics.
- Runtime Diagnostics.
- Engine Integrity Verification.
- VRAM telemetry.
- DirectStorage diagnostics.

### Security Architecture

- SHA-256 package verification.
- Hardened ZIP extraction.
- Directory traversal protection.
- Duplicate archive entry protection.
- Unsafe archive entry rejection.
- Archive extraction size limits.
- Updated ZIP dependency addressing six reported
  security vulnerabilities.

### Launcher Specifications

| Property | Value |
| :--- | :--- |
| Version | 1.0.0 Stable |
| Distribution | Portable |
| Platform | Windows x64 |
| Executable size | 8.12 MiB |
| Backend | Rust |
| Desktop framework | Tauri |
| Frontend | React / TypeScript |

[Download Goldküste Launcher 1.0.0 Stable](https://git.gtahub.st/Wutal/goldkuste/releases/tag/launcher-v1.0.0)

---

## Available Editions

### Universal Edition

General-purpose compilation targeting compatible
modern AMD and Intel processors.

| Property | Value |
| :--- | :--- |
| CPU target | x86-64-v3 |
| Platform | Windows x64 |
| Build profile | AMD optimized |
| Package size | 145.21 MiB |

Universal does not imply compatibility with every
x64 processor or graphics card.

### Zen5 Edition

Dedicated compilation targeting AMD Zen 5 processors.

| Property | Value |
| :--- | :--- |
| CPU target | znver5 |
| Platform | Windows x64 |
| Build profile | AMD optimized |
| Package size | 145.42 MiB |

---

## Hardware Compatibility

| Hardware | Recommended edition | Validation |
| :--- | :--- | :--- |
| AMD Zen 5 | Zen5 | Primary validated CPU architecture |
| Compatible AMD CPUs | Universal | Hardware dependent |
| Compatible Intel CPUs | Universal | Extended validation pending |
| AMD RDNA 2 | CPU dependent | Historical validation on 2.6.1 |
| AMD RDNA 3 | CPU dependent | Extended validation pending |
| AMD RDNA 4 | CPU dependent | Primary validated GPU architecture |
| NVIDIA GeForce | CPU dependent | Experimental |
| Intel Arc | CPU dependent | Experimental |
| Linux | N/A | Not officially validated |

Primary production validation system:

- AMD Ryzen 7 9700X.
- AMD Radeon RX 9070 XT 16 GB.
- 32 GB RAM.
- Windows 11 Pro.

FSR and Frame Generation availability depend on
GPU architecture, drivers and rendering configuration.

---

## Quality Assurance

| Validation | Result |
| :--- | :--- |
| Launcher automated tests | 128 passed |
| Launcher failed tests | 0 |
| Launcher ignored tests | 10 |
| Manual Launcher interface checks | 12 passed |
| Pipeline manifest regression tests | 19 passed |
| GPU regression suite | Passed |
| HLE regression suite | Passed |
| Production installation lifecycle tests | 2 passed |
| Final package integrity | 820/820 |
| Universal local gameplay | Passed |
| Zen5 local gameplay | Passed |
| Production binary Defender scans | No new detections |
| Final dependency vulnerability audits | No reported vulnerabilities |

Production lifecycle tests were performed on the preceding
package revision, before the final documentation-only
package update.

Security scans do not guarantee the absence of all
vulnerabilities or malicious behavior.

---

## Requirements

- Windows x64.
- Compatible CPU for the selected edition.
- Compatible graphics hardware and drivers.
- PowerShell 7 x64 for manual engine scripts.
- Original, legally obtained game files.

## Installation

### Recommended — Official Launcher

1. Download Goldküste Launcher 1.0.0 Stable.
2. Verify its SHA-256 checksum.
3. Start the portable executable.
4. Select the appropriate engine edition.
5. Register your authorized local game installation.
6. Select a runtime profile.
7. Launch Goldküste.

### Manual Installation

1. Download the appropriate engine ZIP.
2. Verify its SHA-256 checksum.
3. Extract the complete archive into a new directory.
4. Execute JUGAR.cmd.
5. Select your authorized local game installation.
6. Configure graphics settings for your hardware.

Do not mix executables or libraries from different releases.

---

## User Data

Goldküste uses version-specific directories under:

    %LOCALAPPDATA%\Goldkuste\

Keep backups of important saves before migrating between
versions. Do not manually overwrite existing user data.

Initial shader and pipeline preparation may temporarily
affect performance.

## Performance Diagnostics

Start Goldküste with diagnostics enabled:

```powershell
pwsh.exe -NoProfile -File ".\scripts\Start-Goldkuste.ps1" -Diagnostics
```

Press F11 during gameplay to start a 60-second
performance measurement.

Diagnostic reports distinguish engine-rendered frames
from DXGI output frames, including generated frames.

Additional diagnostics are available through the
official Launcher and the included PowerShell scripts.

---

## Official Downloads

### Goldküste 2.7.0 Stable

[Engine Release](https://git.gtahub.st/Wutal/goldkuste/releases/tag/v2.7.0)

| Package | Size |
| :--- | ---: |
| Goldkuste-2.7.0-Stable-Windows-Universal.zip | 145.21 MiB |
| Goldkuste-2.7.0-Stable-Windows-Zen5.zip | 145.42 MiB |

### Goldküste Launcher 1.0.0 Stable

[Launcher Release](https://git.gtahub.st/Wutal/goldkuste/releases/tag/launcher-v1.0.0)

| Package | Size |
| :--- | ---: |
| Goldkuste-Launcher-1.0.0-Stable-Portable.exe | 8.12 MiB |

### Integrity Verification

Universal:

```powershell
Get-FileHash ".\Goldkuste-2.7.0-Stable-Windows-Universal.zip" -Algorithm SHA256
```

Zen5:

```powershell
Get-FileHash ".\Goldkuste-2.7.0-Stable-Windows-Zen5.zip" -Algorithm SHA256
```

Launcher:

```powershell
Get-FileHash ".\Goldkuste-Launcher-1.0.0-Stable-Portable.exe" -Algorithm SHA256
```

Compare the resulting hashes against the official
SHA256SUMS.txt or individual .sha256 files.

### Official SHA-256 Checksums

Universal:

    b79a38b8f24c412050f5c4345f8e38426ea595060cfc0f79202cfde4afa4dd1e

Zen5:

    6ce659f32760f0d96757c2f5fd677e19a48245929e9f895b0a23ed71afd060ad

Launcher:

    de93f4d5d4981bc8d1ddbd7306276c8a8f59ed7fe91387503fe810455ecd5aea

---

## Known Limitations

- Extended cross-vendor hardware validation remains ongoing.
- NVIDIA and Intel graphics support remains experimental.
- Remote Launcher installation flow requires validation.
- Windows symbolic-link testing is limited by permissions.
- Linux parity remains unresolved.
- Some dependency maintenance warnings remain.
- The engine and Launcher executables are not digitally signed.
- No universal gameplay FPS improvement is guaranteed.

## Reporting Issues

Please include:

- Goldküste version and edition.
- Selected runtime profile.
- CPU and GPU model.
- Graphics driver version.
- Operating system.
- Resolution and graphics settings.
- FSR and Frame Generation configuration.
- Relevant runtime logs.
- Reproduction steps.
- F11 diagnostic reports when applicable.

Review diagnostic files for personal information
before sharing them.

## Release History

Previous Stable releases remain available.

See [CHANGELOG.md](CHANGELOG.md) for the complete
development and release history.

[All Official Releases](https://git.gtahub.st/Wutal/goldkuste/releases)

## Official Distribution

GTAHub is the primary Goldküste repository.
GitHub is the official source repository mirror.

- [GTAHub — Primary Repository](https://git.gtahub.st/Wutal/goldkuste)
- [GitHub — Official Mirror](https://github.com/wutalvi/goldkuste)
- [Discord — Official Community](https://discord.gg/HVtNzWqhGq)

Only download Goldküste from official distribution channels.

## License & Attribution

Goldküste Engine is distributed under GPL-3.0-or-later.

GPL-3.0-or-later has been selected by the maintainer
for Goldküste Launcher.

- **WUTAL** — Goldküste development and maintenance.
- **Bogdy** — Original VIctory project.
- **Trusted Testers** — Hardware validation and feedback.
- **Upstream contributors** — Original compatibility components.

See:

- [LICENSE](LICENSE)
- [NOTICE.md](NOTICE.md)
- [Upstream Attribution](docs/UPSTREAM-NOTICE.md)
- [Integrated Attribution](docs/Goldkuste-2.7.0-Integrated-Attribution.md)
- [Third-party Licenses](licenses/)

Third-party components remain subject to their
respective license and redistribution terms.

Goldküste is an independent project and is not affiliated
with Rockstar Games, Take-Two Interactive, Microsoft,
AMD, NVIDIA or Intel.

Original, legally obtained game files are required.

---

**Goldküste 2.7.0 Stable — Developed by WUTAL.**

*Beyond graphical presets. Optimizing the architecture itself.*
