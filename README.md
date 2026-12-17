<div align="center">

# G O L D K Ü S T E

### AMD OPTIMIZED COMPATIBILITY PROJECT

![Version](https://img.shields.io/badge/VERSION-2.6.0-FF8B85?style=for-the-badge)
![Channel](https://img.shields.io/badge/CHANNEL-STABLE-65D6A6?style=for-the-badge)
![Platform](https://img.shields.io/badge/PLATFORM-WINDOWS_x64-20202C?style=for-the-badge)

![CPU](https://img.shields.io/badge/CPU-ZEN_5-F5A66B?style=flat-square)
![GPU](https://img.shields.io/badge/GPU-RDNA_4-E879A9?style=flat-square)
![Language](https://img.shields.io/badge/LANGUAGE-RUST-20202C?style=flat-square)

**Developed by WUTAL · Based on VIctory Bogdy**

[Changelog](CHANGELOG.md) · [Architecture](docs/ARCHITECTURE.md) · [License](LICENSE)

</div>

---

## Overview

Goldküste is an independent compatibility project based on
VIctory Bogdy, focused on AMD Zen 5 and RDNA 4 hardware.

The project focuses on runtime efficiency, frame pacing,
thread scheduling, memory management and asset streaming.

## Technical specifications

| Subsystem | Configuration |
| :--- | :--- |
| CPU architecture | AMD Zen 5 |
| Compiler target | znver5 |
| GPU architecture | AMD RDNA 4 |
| Thin workers | 14 |
| DirectStorage workers | 12 |
| DirectStorage prefetch | 6144 MB |
| Async Compute | Enabled |
| Submit Ahead | Enabled |
| Frame-rate limit | Unlimited |
| Distribution | Windows x64 |
| Release channel | Stable |

## Engine optimizations

- Reduced redundant thread synchronization.
- Selective worker notification.
- Reduced temporary memory allocations.
- Improved draw-list scheduling.
- Optimized runtime configuration.
- Improved launcher environment management.

## Validation environment

| Hardware | Specification |
| :--- | :--- |
| Processor | AMD Ryzen 7 9700X |
| Graphics | AMD Radeon RX 9070 XT |
| VRAM | 16 GB |
| Memory | 32 GB |
| Operating system | Windows 11 Pro |

## Runtime controls

| Key | Function |
| :---: | :--- |
| F9 | Performance overlay |
| F10 | Engine settings |
| F11 | Performance diagnostics |

## Release integrity

Each distribution includes a SHA256 integrity manifest.
Release archives are accompanied by an external SHA256 checksum.

## Project scope

Goldküste is not the original game engine.
It is an independent, unofficial compatibility project.

No game files are included.

Performance may vary depending on hardware and configuration.

## Español

Goldküste es un proyecto independiente de compatibilidad
basado en VIctory Bogdy, orientado a procesadores AMD Zen 5
y tarjetas gráficas AMD RDNA 4.

Su desarrollo se centra en la optimización del rendimiento,
la gestión de hilos, la estabilidad y la carga de recursos.

## Credits and licensing

- Goldküste development: WUTAL
- Upstream project: VIctory Bogdy
- Third-party components: see NOTICE.md and licenses/

---

<div align="center">

**GOLDKÜSTE — 2.6.0 STABLE**

Developed by WUTAL

</div>
