//! Environment-variable feature flags for GPU CPU-overhead optimizations.
//! Optimizations default to ON; set `<FLAG>=0` or `<FLAG>=off` to
//! disable them for A/B testing without rebuilding. Switches read with
//! [`opt_in`] are the opposite: OFF unless asked for.

use std::sync::OnceLock;

#[inline]
pub(crate) fn env_bool(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    *cell.get_or_init(|| {
        let on = flag_on(std::env::var_os(var).as_deref());
        tracing::info!(on, "perf: {label} ({var})");
        on
    })
}

/// Whether a flag's value leaves its optimization on: unset, or anything but
/// `0` / `off`. The value is trimmed first: `set BOGDY_UPLOAD_ARENA_SHARED=0 ` in a
/// `.cmd` keeps the space, and the switch must still turn the path off.
fn flag_on(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(|v| v.to_str())
        .map(str::trim)
        .is_none_or(|v| v != "0" && !v.eq_ignore_ascii_case("off"))
}

/// Whether an opt-in switch is asked for: only `1`, `on`, `true` or `yes`
/// (trimmed, any case). Unset, empty, `0`, `off` and anything else leave the
/// switch OFF: the opposite default of [`flag_on`], for performance and memory
/// work that is not measured yet.
pub(crate) fn opt_in(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|v| {
        v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes")
    })
}

/// [`opt_in`] of the environment variable `var`.
pub(crate) fn opt_in_env(var: &str) -> bool {
    opt_in(std::env::var(var).ok().as_deref())
}

/// A switch that is on by itself only on a small AMD card: `0` / `off` turn it
/// off, `1` / `on` turn it on whatever the card, anything else (unset) follows
/// `auto` (the card's own answer). The value is trimmed.
pub(crate) fn flag_auto(value: Option<&std::ffi::OsStr>, auto: bool) -> bool {
    match value.and_then(|v| v.to_str()).map(str::trim) {
        Some(v) if v == "0" || v.eq_ignore_ascii_case("off") => false,
        Some(v) if v == "1" || v.eq_ignore_ascii_case("on") => true,
        _ => auto,
    }
}

/// The most dedicated video memory a card has to count as small for the
/// memory switches that are on by themselves there (8 GiB).
pub(crate) const SMALL_CARD_MOST: u64 = 8 << 30;

/// Whether a host adapter is AMD's with `dedicated` bytes of its own memory
/// (0: unknown, not small) at most [`SMALL_CARD_MOST`].
pub(crate) fn small_amd(is_amd: bool, dedicated: u64) -> bool {
    is_amd && dedicated != 0 && dedicated <= SMALL_CARD_MOST
}

/// Whether the host is a small AMD card ([`small_amd`]). False before the host exists.
pub(crate) fn small_amd_host() -> bool {
    crate::host::host().is_some_and(|h| small_amd(h.is_amd(), h.adapter_memory()))
}

/// A memory switch read once: `var` per [`flag_auto`], automatic on a small AMD card.
pub(crate) fn env_small_card(cell: &OnceLock<bool>, var: &str, label: &str) -> bool {
    if let Some(on) = cell.get() {
        return *on;
    }
    // Not kept while the host does not exist yet: the card is not known.
    let value = std::env::var_os(var);
    let explicit = value.as_deref().and_then(|v| v.to_str()).map(str::trim).is_some_and(|v| {
        v == "0" || v == "1" || v.eq_ignore_ascii_case("on") || v.eq_ignore_ascii_case("off")
    });
    if !explicit && crate::host::host().is_none() {
        return false;
    }
    *cell.get_or_init(|| {
        let on = flag_auto(value.as_deref(), small_amd_host());
        tracing::info!(on, "memory: {label} ({var}; by itself on an AMD card of 8 GiB or less)");
        on
    })
}

/// Texture events' upload arenas (`crate::texevents`): one thread makes the
/// next arena while the others wait for it, arenas made and not needed are
/// kept as spares, and the next is made in the background while the current
/// one is in use (`BOGDY_UPLOAD_ARENA_SHARED`, default on). Off: every
/// thread short of room makes an arena of its own and all but one are let go.
#[inline]
pub(crate) fn upload_arena_shared() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_UPLOAD_ARENA_SHARED", "shared texture upload arenas")
}

/// Heaps of placed buffers (`crate::heaps`): one thread at a time makes a
/// heap of a kind and the others short of room wait for it; upload heaps are
/// made ahead in the background when their room runs low
/// (`BOGDY_HEAP_GROW_ONE`, default on).
#[inline]
pub(crate) fn heap_grow_one() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(
        &ON,
        "BOGDY_HEAP_GROW_ONE",
        "one heap creation per kind at a time, upload heaps ahead",
    )
}

/// Read-only title textures committed not resident and made resident by the
/// paging queue, the host queues waiting for it (`crate::residency`,
/// `BOGDY_ASYNC_RESIDENT`, default on).
#[inline]
pub(crate) fn async_resident() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_ASYNC_RESIDENT", "asynchronous residency of new read-only textures")
}

/// Refill spares in the background once a quarter of the arena is used.
#[inline]
pub(crate) fn upload_arena_ahead() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_UPLOAD_ARENA_AHEAD", "background texture upload arena refill")
}

/// A root view the title never set or whose address has no host copy, and the
/// tables of a view heap that is not set, read zeros instead of being left
/// unbound (`BOGDY_ZERO_UNSET_VIEWS`, opt-in, default off; a view left unbound is
/// undefined on the host). Off: as before.
#[inline]
pub(crate) fn zero_unset_views() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = opt_in_env("BOGDY_ZERO_UNSET_VIEWS");
        tracing::info!(on, "perf: zeros for root views and heap tables left unset (BOGDY_ZERO_UNSET_VIEWS, opt-in)");
        on
    })
}

/// A vertex or index buffer view longer than its host copy is cut to the
/// bytes the copy has from the view's address (`BOGDY_CUT_INPUT_VIEWS`, opt-in,
/// default off; a longer view is invalid on the host). A valid view is not changed.
#[inline]
pub(crate) fn cut_input_views() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = opt_in_env("BOGDY_CUT_INPUT_VIEWS");
        tracing::info!(on, "perf: vertex and index views cut to their host copy (BOGDY_CUT_INPUT_VIEWS, opt-in)");
        on
    })
}

/// Independent locks for placed-buffer heap kinds.
/// Experimental: disabled unless explicitly requested.
/// The policy remains fixed for the lifetime of the process.
#[inline]
pub(crate) fn heap_kind_locks() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();

    *ON.get_or_init(|| {
        let on = opt_in_env("BOGDY_HEAP_KIND_LOCKS");
        tracing::info!(
            on,
            "perf: independent heap kind locks (BOGDY_HEAP_KIND_LOCKS, opt-in)"
        );
        on
    })
}

/// Retain bounded upload capacity across bursts, subject to memory pressure.
#[inline]
pub(crate) fn upload_heap_retain() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    env_bool(&ON, "BOGDY_UPLOAD_HEAP_RETAIN", "bounded upload heap reserve")
}

#[cfg(test)]
mod tests {
    use super::{flag_auto, flag_on, opt_in, small_amd};
    use std::ffi::OsStr;

    #[test]
    fn the_view_switches_are_off_until_asked_for() {
        // BOGDY_ZERO_UNSET_VIEWS and BOGDY_CUT_INPUT_VIEWS read with opt_in_env.
        assert!(!opt_in(None));
        assert!(!opt_in(Some("")));
        assert!(!opt_in(Some("off")));
        assert!(opt_in(Some("1")));
        assert!(opt_in(Some(" on ")));
        assert!(flag_on(None));
    }

    #[test]
    fn small_card_switches_follow_the_card_unless_told() {
        for auto in [false, true] {
            assert!(!flag_auto(Some(OsStr::new("0")), auto));
            assert!(!flag_auto(Some(OsStr::new(" off ")), auto));
            assert!(flag_auto(Some(OsStr::new("1")), auto));
            assert!(flag_auto(Some(OsStr::new("ON")), auto));
            assert_eq!(flag_auto(None, auto), auto);
            assert_eq!(flag_auto(Some(OsStr::new("")), auto), auto);
        }
    }

    #[test]
    fn only_an_amd_card_of_8_gib_or_less_is_small() {
        assert!(small_amd(true, 8 << 30));
        assert!(small_amd(true, (8 << 30) - (16 << 20)));
        assert!(!small_amd(true, (8 << 30) + 1));
        assert!(!small_amd(true, 0));
        assert!(!small_amd(false, 4 << 30));
    }

    #[test]
    fn opt_in_switches_are_off_unless_asked_for() {
        assert!(!opt_in(None));
        for v in ["", " ", "0", "off", "false", "no", "2", "all", "x"] {
            assert!(!opt_in(Some(v)), "{v:?} must leave an opt-in switch off");
        }
        for v in ["1", " 1 ", "on", "ON", "true", "True", "yes", "\ton\r\n"] {
            assert!(opt_in(Some(v)), "{v:?} must turn an opt-in switch on");
        }
        // The two readers disagree on an unset variable: that is the point.
        assert!(flag_on(None) && !opt_in(None));
    }

    #[test]
    fn unset_or_other_values_leave_the_optimization_on() {
        assert!(flag_on(None));
        assert!(flag_on(Some(OsStr::new("1"))));
        assert!(flag_on(Some(OsStr::new("on"))));
        assert!(flag_on(Some(OsStr::new(""))));
    }

    #[test]
    fn zero_or_off_turn_it_off_even_with_spaces() {
        for v in ["0", "off", "OFF", "Off", "0 ", " 0", "off ", "\t0\r\n"] {
            assert!(!flag_on(Some(OsStr::new(v))), "{v:?} should turn the flag off");
        }
    }
}


/// Shared device-local constant buffer pool.
/// Experimental on all GPU vendors.
/// Disabled unless explicitly requested.
/// The policy remains fixed for the lifetime of the process.
#[inline]
pub(crate) fn card_const_pool() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();

    *ON.get_or_init(|| {
        let on = opt_in_env("BOGDY_CARD_CONST_POOL");

        tracing::info!(
            on,
            "perf: shared card constant pool (BOGDY_CARD_CONST_POOL, opt-in)"
        );

        on
    })
}

/// Cache-line-isolated host memory accounting (Goldkuste OPT-006).
/// Experimental on all GPU vendors.
/// Disabled unless explicitly requested with the value `1`.
/// The accounting backend is fixed for the lifetime of the process.
#[inline]
pub(crate) fn vram_accounting_aligned() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();

    *ON.get_or_init(|| {
        let on = std::env::var("BOGDY_VRAM_ACCOUNTING_ALIGNED").as_deref() == Ok("1");

        tracing::info!(
            on,
            "perf: cache-line-isolated VRAM accounting (BOGDY_VRAM_ACCOUNTING_ALIGNED, opt-in)"
        );

        on
    })
}
