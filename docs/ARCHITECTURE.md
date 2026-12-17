# Goldkuste Architecture

Goldkuste is a compatibility project based on VIctory Bogdy,
focused on AMD Zen 5 processors and RDNA 4 graphics hardware.

## Runtime configuration

| Component | Configuration |
| --- | --- |
| CPU target | znver5 |
| Graphics architecture | RDNA 4 |
| Thin workers | 14 |
| DirectStorage workers | 12 |
| Prefetch | 6144 MB |
| Async Compute | Enabled |
| Submit Ahead | Enabled |
| Frame-rate limit | Unlimited |

## Validation hardware

- AMD Ryzen 7 9700X
- AMD Radeon RX 9070 XT 16 GB
- 32 GB RAM
- Windows 11 x64

## Project scope

Goldkuste is not the original game engine.
It builds upon an existing compatibility implementation.
Performance and compatibility may vary across hardware.

No game files are distributed.
