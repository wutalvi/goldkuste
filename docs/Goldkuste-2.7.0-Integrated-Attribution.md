# Goldkuste 2.7.0 - Integrated Development Attribution

## Upstream reference

Suspect 1.0.0
Reference commit: a46857ea4c799c1c08e6fbfbc83bd669af99fe6f

Goldkuste remains an independent derivative compatibility project.
Existing upstream authorship, notices and licensing obligations remain applicable.

## Selectively integrated upstream work

- NVIDIA DirectStorage worker priority and yield controls.
- NVIDIA upload heap prefill.
- NVIDIA DirectStorage feed queues.
- Scoped card-copy barriers.
- NVIDIA window-culling synchronization.
- Adaptive DLSS Super Resolution residency.

## Goldkuste-specific adaptations

- Compatibility with Alpha 2 heap and allocation optimizations.
- Integration with pooled card constants.
- Preservation of AMD and Intel synchronization protections.
- Prefetch memory-pressure and foreground-priority checks.
- Experimental NVIDIA adaptive VRAM policy.
- Preservation of native FSR 1080p and profile B.

## Experimental configuration

| Switch | Default policy |
|---|---|
| BOGDY_CARD_COPY_BARRIERS | Off |
| BOGDY_NV_WINDOW_WAIT | Off |
| BOGDY_NV_UPLOAD_PREFILL | Off |
| BOGDY_NV_FEED_QUEUES | Off |
| BOGDY_NV_DSTORAGE_PRIORITY | Unset |
| BOGDY_NV_DSTORAGE_YIELD_MS | Unset |
| BOGDY_DLSS_KEEP_SR | Existing default preserved |
| GOLDKUSTE_NV_ADAPTIVE_VRAM | Off |

The adaptive VRAM flag is a direct process-environment setting.
Registry membership does not establish hardware validation.

## Validation status

Targeted regression tests completed during integrated development.
NVIDIA physical hardware validation remains pending.
Controlled gameplay performance comparisons remain pending.

No FPS improvement is claimed from unit-test results.

## Distribution

This development record supplements existing notices.
It does not replace upstream license or copyright notices.
Distribution requires a separate licensing and packaging review.
