# Changelog

## [2.6.2] - 2026-12-17

### Memory Management

- Prevented premature reuse of small memory slots during pending storage writes.
- Hardened memory page index validation.
- Prevented integer overflow during slot size rounding.
- Added regression tests for overlapping storage operations.
- Added tests for extreme allocation sizes and truncated indices.

### Performance

- Reduced temporary memory allocations during GPU queue processing.
- Reused waiting queue snapshots across drain passes.
- Preserved existing GPU command ordering and synchronization.

### Stability and Diagnostics

- Introduced individually named crash minidumps.
- Prevented accidental replacement of existing crash dumps.
- Added diagnostic reporting for blocked memory slot reuse.
- Preserved existing crash dump privacy filters and size limits.

### Runtime

- Updated Discord Rich Presence to 2.6.2 Stable.
- Updated the official Discord community invitation.
- Introduced a dedicated 2.6.2 cache directory.
- Preserved existing save data compatibility.

### Distribution

- Windows x64 Zen 5 edition.
- Windows x64 Universal edition.
- Engine build commit: `943f0b42`.
- SHA256 integrity manifests.

---

## [2.6.1] - 2026-12-17

### CPU and Worker Scheduling

- Improved selective worker notifications.
- Reduced redundant thread wake-ups.
- Improved command translation and queue processing.
- Reduced temporary memory allocation overhead.
- Introduced adaptive worker configuration.

### Storage and Streaming

- Improved DirectStorage request processing.
- Refined prefetch behavior.
- Improved texture streaming and memory management.

### Graphics and Rendering

- Improved temporal history handling.
- Refined FSR context management.
- Improved Frame Generation stability.
- Refined rendering synchronization and memory budget management.

### Distribution

- Windows x64 Zen 5 edition.
- Windows x64 Universal edition.
- Engine build commit: `55dada7d`.
- SHA256 integrity verification.

---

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
