# Changelog

## [2.7.0-Alpha1] - 2026-12-18

### Memory Management

- FIX-003: Corrected staging arena allocation accounting.
- Writer arenas now request their configured 4 MiB capacity.
- Preserved standard 16 MiB arenas and dedicated allocations.
- Added staging allocation regression tests.

### Synchronization

- FIX-004: Wait for all active writer shards.
- Preserved generation isolation and global writer tracking.
- Added regression coverage for 8 and 32 writer queues.

### Build and Distribution

- Corrected Rust workspace membership.
- Isolated the Tauri launcher workspace.
- Built Zen5 and Universal engine editions.
- Verified engine SHA256 integrity.
- Verified all eight pinned runtime libraries.
- Preserved debugging symbols and original input bindings.

### Runtime

- Introduced an isolated 2.7.0-Alpha1 runtime profile.
- Unified initial environment configuration for play and preparation.
- Preserved previous-version data through copy-based migration.

### Validation Status

- Targeted staging and heapfeed regression tests passed.
- Zen5 and Universal builds passed.
- Gameplay and performance validation pending.
- No FPS improvements claimed before comparative testing.

---

## [2.6.6] - 2026-12-18

### Rendering Stability

- Temporarily locked RT Local Shadows to Low.
- Added UNDER INVESTIGATION status and explanatory text to F10.
- Enforced Low at runtime and in persistent settings.
- Preserved unrelated graphics settings.
- Excluded experimental Alpha 1-4 shader modifications.

### Runtime and User Data

- Introduced a dedicated 2.6.6 user profile.
- Added migration from previous supported versions.
- Added recovery of registered game directories.
- Preserved existing saves and destination data.
- Retained independent Async Compute and Submit Ahead controls.
- Retained compatibility with Goldkuste Launcher 1.0.0 Alpha 2.
- Updated runtime version identifiers.

### Validation

- HLE regression suite passed.
- Added local shadow enforcement and persistence regression tests.
- Preserved original shader sources.
- Zen 5 and Universal editions passed local gameplay validation.
- Validated on AMD Ryzen 7 9700X and Radeon RX 9070 XT.
- Verified save migration and persistent Low enforcement.
- Verified Goldkuste Launcher 1.0.0 Alpha 2 compatibility.
- Verified gameplay with Async Compute and Submit Ahead disabled.
- Both release archives passed SHA256 integrity verification.
- Extended gameplay and cross-hardware validation remain pending.

### Distribution

- Windows x64 Zen 5 edition (`znver5`).
- Windows x64 Universal edition (`x86-64-v3`).
- SHA256 package integrity verification.

---

## [2.6.5] - 2026-12-18

### Runtime Hotfix

- Added launcher-compatible performance controls.
- Preserved Async Compute and Submit Ahead defaults.
- Retained original 2.6.4 engine binaries.
- Preserved the existing 2.6.4 user profile.
- Updated release metadata and SHA256 manifests.

---

## [2.6.4] - 2026-12-17

### Graphics and GPU Synchronization

- Corrected DirectX 12 compute queue texture layout mapping.
- Used official SDK layout constants.
- Corrected texture access classification.
- Added compute barrier regression tests.

### Submit Ahead

- Hardened concurrent pending-work detection.
- Corrected completion and enqueue counter observation order.
- Preserved asynchronous submission behavior.

### Save Data and Runtime

- Added independent Async Compute and Submit Ahead controls for Goldkuste Launcher.

- Introduced version-specific 2.6.4 user data.
- Added first-launch migration from the newest available supported version.
- Preserved original saves and existing destination data.
- Updated runtime version labels and Discord Rich Presence.

### Distribution

- Windows x64 Zen 5 edition (`znver5`).
- Windows x64 Universal edition (`x86-64-v3`).
- Engine build commit: `f888a0df`.
- SHA256 integrity manifests.
- Final gameplay and cross-hardware validation pending.

---

## [2.6.3] - 2026-12-17

### Performance

- Optimized single pending recording promotion.
- Added fast paths for small priority queues and empty ready queues.
- Inlined thread-local command buffer cache storage.
- Replaced the single-entry deferred submission container with an optional value.
- Reduced temporary allocations during pipeline cache indexing, prefetch planning and texture liveness tracking.

### Graphics and Frame Generation

- Replaced ordered pending input removal with unordered removal while preserving submission order.
- Updated existing pending frame inputs in place.
- Preserved temporal reset propagation and unique pending recording entries.
- Added regression coverage for pending input updates and submission ordering.

### Save Data and Runtime

- Added independent Async Compute and Submit Ahead controls for Goldkuste Launcher.

- Moved saves and persistent settings to `%LOCALAPPDATA%\Goldkuste\2.6.3\data`.
- Added first-launch migration from `%LOCALAPPDATA%\Goldkuste\2.6.0\data` when the destination does not exist.
- Preserved original data and existing destination progress.
- Introduced dedicated 2.6.3 runtime cache and diagnostic directories.
- Updated launcher, F10 menu, F11 diagnostics and Discord Rich Presence.

### Validation

- Added regression tests for single recording promotion and pipeline index scanning.
- Validated save migration with isolated sample data.
- Preserved existing Submit Ahead notification behavior and memory slot protections.
- Extended gameplay and cross-hardware validation remain pending.

### Distribution

- Windows x64 Zen 5 edition (`znver5`).
- Windows x64 Universal edition (`x86-64-v3`).
- Engine build commit: `ff935814`.
- SHA256 integrity manifests.

---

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
