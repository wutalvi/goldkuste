# Changelog

## [2.6.0] - 2026-12-17

### Performance
- AMD Zen 5 optimized compilation.
- RDNA 4 oriented runtime configuration.
- Optimized draw-list worker scheduling.
- Reduced redundant thread synchronization.
- Reduced temporary memory allocations.
- Configured DirectStorage workers and prefetch.

### Runtime
- Async Compute enabled.
- Submit Ahead enabled.
- Unlimited frame-rate initialization.
- Fixed nominal 60 Hz clock override.

### Launcher
- Improved environment variable management.
- Preserved persistent user configuration.
- Improved compatibility with upstream runtime settings.

### Distribution
- Independent Goldkuste launcher.
- SHA256 integrity manifest.
- Stable Windows x64 distribution.
- Validated launch from extracted release archive.

### Credits
Developed by WUTAL.
Based on VIctory Bogdy.
