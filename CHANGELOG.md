# Changelog

## [2.7.0] - Unreleased

### Final Regression Validation

- Corrected NVIDIA Window Wait runtime-only cache classification.
- Pipeline manifest regression suite: 19 passed.
- Final GPU and HLE release regression suites passed.
- Launcher regression suite: 118 passed, 5 ignored.
- Updated Launcher HTTP identification to version 1.0.0.
- Preserved existing optimization profile compatibility identifiers.
- Final package, gameplay and distribution validation remain pending.


### Heap and Allocation Optimization

- OPT-005: reject heaps with insufficient aggregate free capacity
  before traversing their free ranges.
- Preserved first-fit range selection and fragmentation checks.
- Added allocation selection equivalence tests.
- OPT-003: introduced an experimental independent heap lock backend.
- Preserved the original global mutex as the engine-level default backend.
- Added six independent heap kind mutexes.
- Preserved AMD heap sizing and memory pressure policies.
- Added BOGDY_HEAP_KIND_LOCKS as an opt-in runtime switch.
- Excluded the switch from pipeline cache identity.

### Card Constant Allocation

- OPT-002: introduced experimental pooled card constant allocation.
- Added device-local shared resource retention.
- Preserved the original allocation backend as the engine-level default.
- Added BOGDY_CARD_CONST_POOL as an opt-in runtime switch.
- Kept the experimental backend vendor-independent.
- Initial pooled slab capacity: 256 KiB.
- Subsequent pooled slab capacity: 1 MiB.
- Bounded spare resource retention to 32 MiB per device.
- Preserved command list resource lifetime and recycling semantics.
- Added device ownership validation.
- Excluded the runtime switch from pipeline cache identity.

### Card Constant Validation

- Real D3D12 graphics and compute readback tests passed.
- Cross-queue resource reuse and overwrite validation passed.
- Same-slab allocation and readback validation passed.
- Asynchronous fence and resource recycling tests passed.
- Simulated foreign pool ownership rejection passed.
- Release-profile allocation benchmark completed.
- Hardware validation performed on AMD Radeon RX 9070 XT.
- Physical multi-device and cross-vendor validation pending.
- Gameplay performance validation pending.
- No gameplay FPS improvements claimed.

### Validation

- Heap allocation regression tests passed.
- Real D3D12 allocation and reuse tests passed in both modes.
- Completed 320,000 concurrent backend accesses without failures.
- Production backend lock scope tests passed in both modes.
- Pipeline manifest regression tests: 18 passed.
- Optimized production backend contention benchmark passed.
- Tested on AMD Ryzen 7 9700X using the Rust release profile.
- Completed 24 million measured lock acquisitions.
- Completed 4.8 million warm-up acquisitions.
- Four threads: median reduced from 35.565 ms to 15.277 ms.
- Eight threads: median reduced from 119.016 ms to 37.798 ms.
- Four-thread throughput increased from 22.49M to 52.37M ops/s.
- Eight-thread throughput increased from 13.44M to 42.33M ops/s.
- Synthetic synchronization throughput improved by 2.33x and 3.15x.
- Independent locking remains experimental and opt-in.
- Synthetic benchmark results do not represent gameplay FPS.
- Gameplay and cross-hardware validation pending.
- No FPS improvements claimed.

### OPT-006 - Cache-line-isolated accounting

- Added 32 independently aligned 64-byte atomic counters.
- Preserved the original Compact accounting backend.
- Added the experimental Aligned64 backend.
- Added process-lifetime backend selection.
- Preserved existing atomic memory ordering and accounting semantics.
- Preserved allocation policies, resource priorities and VRAM budgets.
- Available in Universal and Zen5 builds without vendor restriction.

### Runtime configuration

- BOGDY_VRAM_ACCOUNTING_ALIGNED=1 enables Aligned64.
- Unset, 0 and all other values retain Compact.
- Disabled by default.
- Requires a process restart to change backend.
- Registered as a runtime-only pipeline manifest switch.
- Registered in the engine switch inventory.
- Windows switch inventory validated: 495/495.

### Accounting and hardware validation

- Validated all 28 memory pool and placement combinations.
- Validated backend isolation and concurrent accounting.
- Validated committed D3D12 buffers and physical heaps.
- Validated COM reference retention and final release.
- Validated cross-thread resource destruction.
- Hardware validation performed on AMD Radeon RX 9070 XT.
- Initial hardware regression matrix: 15/15 tests passed.
- Centralized selector matrix: 6/6 tests passed.
- Pipeline manifest regression matrix: 6/6 tests passed.

### Initial CPU accounting benchmarks

Measured on AMD Ryzen 7 9700X using optimized builds,
before centralized runtime selector integration.

| Metric | Universal | Zen5 |
|---|---:|---:|
| Peak speedup versus legacy reference | 8.77x | 9.35x |
| Peak speedup versus Compact | 8.62x | 8.64x |
| Peak accounting throughput (Mops/s) | 2646.925 | 2695.304 |

- 135 benchmark scenario executions.
- 945 paired measurement samples.
- 7,812,000,000 measured atomic operations.
- Compact regression candidates revalidated.
- All measured final accounting balances restored.
- Both compiler targets were measured on the same physical CPU.
- These CPU accounting results do not represent gameplay FPS gains.

### Known limitations and pending validation

- Final optimized benchmarks after runtime integration are pending.
- Gameplay performance and frame-time validation are pending.
- Cross-vendor hardware validation is pending.
- Physical multi-device validation is pending.
- Full texture and placed-resource lifecycle coverage is pending.
- Real startup pipeline cache reuse remains pending.

### Known inherited Linux parity issue

Tracking reference: GK270-LINUX-PARITY-001.

The official switch validator reports existing Windows/Linux
script parity differences. The Windows engine switch inventory
passes, but the complete official validator returns exit code 1.

The VICTORY_RT_PRESET_OFF_FROM_FILE discrepancy originated
in commit 2f7cee1 and is present at Alpha 1 checkpoint e026dbf.

Windows and Linux scripts remain unchanged by the current
Alpha 2 optimization work. No parity fingerprints were updated.

Proposed resolution phase: Beta 3 - Hardware Compatibility.

### Optimization Profiles

- Profile B is the default Windows launcher optimization profile.
- Profile A remains available as a compatibility fallback.
- OPT-005 remains active in both profiles.
- Profile B enables:
  - BOGDY_HEAP_KIND_LOCKS=1 (OPT-003).
  - BOGDY_CARD_CONST_POOL=1 (OPT-002).
  - BOGDY_VRAM_ACCOUNTING_ALIGNED=1 (OPT-006).
- Profile A explicitly disables these three experimental backends.
- Engine-level opt-in defaults remain unchanged.
- Optimization settings are scoped to the launcher process and
  its children, without persistent User or Machine overrides.

### Production and Packaging

- Universal edition: x86-64-v3.
- Zen5 edition: znver5.
- Preserved the existing production executable identities.
- Verified 403 files per edition, 806 files in total.
- Passed six packaged optimization profile diagnostics.
- Passed nine environment isolation checks.
- Verified AMD64 PE32+ executable format and ASLR, DEP and
  HighEntropyVA flags for both editions.
- Excluded private PDB files and local game-folder.txt files.
- Preserved Alpha 1 and previous Stable installations.

### Consolidated Validation

- 5,618 functional test executions completed successfully.
- Zero current functional failures.
- Existing OPT-006 benchmark evidence preserved.
- Independent heap locking microbenchmark:
  - Four threads: 35.565 ms to 15.277 ms (2.33x).
  - Eight threads: 119.016 ms to 37.798 ms (3.15x).
- OPT-006 repeated independent-counter benchmarks demonstrated
  substantial reductions in contention.
- These microbenchmarks measure isolated CPU operations,
  not equivalent improvements in gameplay FPS.

### Observed Gameplay - Zen5 / RDNA 4

Hardware: AMD Ryzen 7 9700X and Radeon RX 9070 XT.
Configuration: 1920x1080 native rendering, FSR frame generation
2x, VSync disabled and unlimited frame rate.

| Metric | Profile A | Profile B |
| --- | ---: | ---: |
| Mean base FPS | 123.11 | 110.04 |
| Median base FPS | 60.30 | 53.50 |
| Mean shown FPS with FG | 104.01 | 94.21 |
| Peak shown FPS with FG | 130.40 | 159.00 |
| Mean draw calls per frame | 3703.70 | 5241.31 |
| Mean hitch duration (ms) | 233.50 | 188.54 |
| Maximum hitch duration (ms) | 1028.70 | 801.80 |
| VRAM guard events | 1 | 4 |
| Critical diagnostic matches | 0 | 0 |

Profile B processed 41.52% more draw calls per frame on average.
Its observed peak shown FPS was 21.93% higher, while its mean
and median FPS were lower.

The sessions used different gameplay workloads and durations.
These observations do not establish a causal FPS improvement
or regression. Profile B was selected based on the combined
functional evidence and satisfactory observed gameplay.

### Remaining Validation

- Runtime activation through the new default launcher has not
  yet been independently confirmed.
- OPT-002 has functional validation, but effective activation
  during the recorded gameplay sessions remains unconfirmed.
- Profile B engine exit metadata was absent.
- Universal gameplay and cross-vendor validation remain pending.
- Physical multi-device validation remains pending.
- Controlled gameplay performance comparisons remain pending.
- The 200 FPS target is not a validated performance claim.
- Existing Linux switch parity debt remains unresolved.
- Stable publication remains subject to final distribution validation.
- Distribution approval is not implied by package integrity.

---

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
