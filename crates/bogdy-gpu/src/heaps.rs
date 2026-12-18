//! Host buffers cut from heaps of ours, for the buffers a frame makes and
//! lets go.
//!
//! A committed buffer is an allocation of the graphics kernel's on
//! Microsoft's runtime (`crate::made`): made and freed every frame by the
//! hundred, they keep the card at paging work. A placed buffer is a piece of
//! a heap that stays: making one maps nothing, and letting it go gives its
//! piece back for the next. vkd3d-proton cuts its buffers so by itself.
//!
//! A piece is whole multiples of 64 KiB, the alignment D3D12 places a
//! buffer on; it is given back when the host destroys the buffer, by a
//! private-data object of the buffer's that the host releases then (as
//! `crate::host`'s `Gone`). The layer lets a buffer go only once the
//! submissions that name it have finished (`crate::host::retire`, a list's
//! reset), so a piece is never taken again while the card may use it.
//!
//! What a piece holds when it is taken again is what the buffer before it
//! held: a committed buffer starts zeroed, a placed one does not. So only
//! buffers whose taker writes every byte it reads later are cut here: upload
//! memory the CPU fills, read-back buffers a copy fills, ray tracing's
//! structures, scratch, decoded inputs, instance arrays and compacted sizes
//! (zeroed by their maker), and a list's indirect arguments. Host copies of
//! title memory, which are read where nothing was written, stay committed
//! (the fed graphics heap's is placed over a heap of its own, new and
//! zeroed: `Host::uav_buffer_in_heap`).
//!
//! A piece may also be taken with no buffer in it ([`Tiles`]): the memory
//! that tiles of a reserved buffer are mapped to, ray tracing's structure
//! memory and positions' pool (`crate::sparse`), whose takers write every
//! byte before it is read too. Those two never move and lie in small card
//! heaps of their own ([`Kind::CardTilesFixed`], [`FIXED_TILE_HEAP`]).
//!
//! **Heaps go back.** A piece is taken from the fullest heap that has room
//! for it, so that pieces gather in few heaps and the others empty. A heap
//! with every piece free is released, but for one spare of each kind kept
//! empty for the next buffers (uploads keep a bounded burst reserve): made and let go every frame, they would
//! otherwise make and release a heap at the boundary. When memory use
//! reaches the target on a tight-budget card, the sweep can release a card
//! spare that has stayed empty for several seconds. A heap's number stays
//! its own while it lives (pieces name it); a released
//! one's number is taken by the next heap made. Releasing is safe once every
//! piece is free: a buffer's piece is given back when the host destroys the
//! buffer, and a [`Tiles`] only once no tile is mapped to it and no
//! submission may use it.
//!
//! **The lock.** `POOLS` protects the table of heaps and their free pieces.
//! The driver call that makes a heap is made outside the pool lock; the heap is
//! installed under the lock afterwards, its number looked for again there
//! ([`take`]). A heap is released after the lock is let go ([`put_back`]).

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// A heap's size, and the largest buffer cut from one (larger ones are
/// committed, as before).
const HEAP: u64 = 128 << 20;
const MOST: u64 = 32 << 20;
/// What a buffer is placed on (`D3D12_DEFAULT_RESOURCE_PLACEMENT_ALIGNMENT`).
const STEP: u64 = 64 << 10;
/// Let buffers made every frame keep reusing the spare under pressure.
const SPARE_IDLE_MS: u64 = 5_000;

/// A heap's size for [`Kind::CardTilesFixed`]. Port of the standalone
/// fixed-heap sizing of upstream PR #5692 (commit `15e0c686`), without the
/// PR's chunk moves. Its chunks are the ray tracing structures' single
/// tiles (`crate::rt` `BLOCK_CHUNK`, 64 KiB) and the positions' pool's
/// 1 MiB (`crate::rt` `POOL_CHUNK`), let go in no order and never moved, so
/// a heap goes back only once its last chunk does. Among the frame's
/// buffers in the card's [`HEAP`]s they kept those from emptying; in heaps
/// of 16 MiB of their own a 6 GB card still kept 13 of them with 125-145 MB
/// free after the world loaded. In 4 MiB heaps: 39 heaps holding 15-38 MB
/// free, about 90 MB back to the texture streamer, fps unchanged (#5692).
const FIXED_TILE_HEAP: u64 = 4 << 20;

/// Where a buffer's memory is and how it is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Kind {
    /// The card's memory; shaders may write it.
    Card = 0,
    /// Upload memory, mapped for writing.
    Upload = 1,
    /// Read-back memory.
    ReadBack = 2,
    /// System memory the CPU maps (write-back) and shaders read and write
    /// (`Host::shared_buffer`'s).
    Shared = 3,
    /// The card's memory for [`Tiles`] of chunks that never move: ray
    /// tracing's structures and positions' pool (`crate::sparse`), in heaps
    /// of [`FIXED_TILE_HEAP`] apart from the buffers a frame makes (upstream
    /// #5692). Chosen by [`tiles`] only; callers ask for [`Kind::Card`].
    CardTilesFixed = 4,
    /// The card's memory the CPU can also write (a GPU upload heap, with
    /// resizable BAR): pieces for buffers that must start zeroed
    /// ([`zeroed_buffer`]), cleared through the heap's mapping as they are
    /// taken. Chosen by [`zeroed_buffer`] only.
    Zeroed = 5,
}

/// How many [`Kind`]s there are.
const KINDS: usize = 6;

/// Independent heap locks, experimental runtime policy.
#[cfg(test)]
struct HeapKindLocks<T> {
    pools: [Mutex<T>; KINDS],
    global: Mutex<()>,
}

#[cfg(test)]
impl<T> HeapKindLocks<T> {
    fn new(mut make: impl FnMut(usize) -> T) -> Self {
        Self {
            pools: std::array::from_fn(|i| Mutex::new(make(i))),
            global: Mutex::new(()),
        }
    }

    fn lock(&self, kind: Kind, independent: bool) -> HeapKindGuard<'_, T> {
        let global = (!independent).then(|| {
            self.global.lock().unwrap_or_else(|e| e.into_inner())
        });

        let pool = self.pools[kind as usize]
            .lock()
            .unwrap_or_else(|e| e.into_inner());

        HeapKindGuard {
            pool,
            _global: global,
        }
    }
}

#[cfg(test)]
struct HeapKindGuard<'a, T> {
    pool: std::sync::MutexGuard<'a, T>,
    _global: Option<std::sync::MutexGuard<'a, ()>>,
}

#[cfg(test)]
impl<T> std::ops::Deref for HeapKindGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.pool
    }
}

#[cfg(test)]
impl<T> std::ops::DerefMut for HeapKindGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.pool
    }
}


/// A heap's size on a card with under [`SMALL_CARD`] of its own memory. A
/// heap goes back only when every piece of it is free, and the buffers a
/// frame makes come and go a few megabytes at a time: half the size lets a
/// heap empty sooner, and the spare kept empty is half as large.
/// (upstream PR #5691.)
const SMALL_CARD_HEAP: u64 = 64 << 20;
const SMALL_CARD: u64 = 10 << 30;

/// The heap size for a card of `dedicated` bytes of its own memory (0:
/// unknown).
/// (upstream PR #5691.)
fn heap_size_for(dedicated: u64) -> u64 {
    if dedicated != 0 && dedicated < SMALL_CARD { SMALL_CARD_HEAP } else { HEAP }
}

/// The heaps' size for the run, by the adapter's memory at the first heap.
/// (upstream PR #5691.)
fn heap_size() -> u64 {
    static SIZE: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    if let Some(&size) = SIZE.get() {
        return size;
    }
    // Before the host is made the default, not kept: each heap keeps its own size.
    let Some(host) = crate::host::host() else { return HEAP };
    *SIZE.get_or_init(|| heap_size_for(host.adapter_memory()))
}

// Isolate the buffer part of iguessrob's upstream #4574, following Fr4nzz's
// #5100. Preserve MOST even with a 32 MiB heap so the same buffers stay
// placed in both runs. Smaller heaps could not fit the largest piece.
fn card_heap_override(raw: &str) -> Option<u64> {
    match raw.trim() {
        "32" => Some(32 << 20),
        "64" => Some(64 << 20),
        "128" => Some(128 << 20),
        _ => None,
    }
}

fn selected_heap_size(kind: Kind, automatic: impl FnOnce() -> u64, card: Option<u64>) -> u64 {
    match kind {
        Kind::CardTilesFixed => FIXED_TILE_HEAP,
        Kind::Zeroed => ZEROED_HEAP,
        Kind::Card => card.unwrap_or_else(automatic),
        Kind::Upload | Kind::ReadBack | Kind::Shared => automatic(),
    }
}

fn heap_size_of(kind: Kind) -> u64 {
    static CARD: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
    let card = if kind == Kind::Card {
        *CARD.get_or_init(|| {
            let raw = std::env::var("BOGDY_CARD_HEAP_MB").ok()?;
            let size = card_heap_override(&raw);
            if let Some(bytes) = size {
                tracing::info!("card buffer heap override: {} MiB", bytes >> 20);
            } else {
                tracing::warn!("BOGDY_CARD_HEAP_MB expects 32, 64 or 128, using automatic sizing");
            }
            size
        })
    } else {
        None
    };
    selected_heap_size(kind, heap_size, card)
}

impl Kind {
    /// Where its heaps lie, for `crate::hostmem`.
    fn place(self) -> crate::hostmem::Place {
        if self.on_card() { crate::hostmem::Place::Card } else { crate::hostmem::Place::Pc }
    }

    /// Whether its heaps are in the card's own memory.
    fn on_card(self) -> bool {
        matches!(self, Kind::Card | Kind::CardTilesFixed | Kind::Zeroed)
    }
}

struct Heap {
    /// [`Kind::Zeroed`]: a buffer over the whole heap, mapped for writing,
    /// that pieces are cleared through; nothing on the card uses it.
    /// Declared before `heap` so the placed resource drops before its heap.
    span: Option<(ID3D12Resource, *mut u8)>,
    heap: ID3D12Heap,
    /// Its size ([`heap_size_of`] its kind).
    size: u64,
    /// Free pieces: offset to length, none touching another.
    free: BTreeMap<u64, u64>,
    /// Their bytes.
    free_bytes: u64,
    /// When a DEFAULT or upload heap became completely free, cleared on reuse.
    empty_since: Option<u64>,
}

impl Heap {
    fn empty(&self) -> bool {
        self.free_bytes == self.size
    }
}

#[derive(Default)]
struct Pool {
    /// By number; `None`: released, the number free for the next heap made.
    heaps: Vec<Option<Heap>>,
    growth: Growth,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
enum Growth {
    #[default]
    Ready,
    RetryAfter(u64),
    Unsupported,
}

impl Growth {
    fn allowed(self, now: u64) -> bool {
        match self {
            Self::Ready => true,
            Self::RetryAfter(deadline) => now >= deadline,
            Self::Unsupported => false,
        }
    }

    fn failed(self, error: Option<HRESULT>, now: u64) -> Self {
        if self != Self::Unsupported && error == Some(HRESULT(crate::object::E_OUTOFMEMORY)) {
            Self::RetryAfter(now.saturating_add(1_000))
        } else {
            Self::Unsupported
        }
    }
}

// SAFETY: D3D12 heaps are free-threaded. A released heap has every piece free,
// so nothing writes through `span`'s mapping any more.
unsafe impl Send for Heap {}
// SAFETY: D3D12 heaps are free-threaded.
unsafe impl Send for Pool {}

static POOLS: Mutex<[Pool; KINDS]> = Mutex::new([const { Pool { heaps: Vec::new(), growth: Growth::Ready } }; KINDS]);

/// Experimental per-kind backend. Only selected at process startup
/// through the immutable heap_kind_locks runtime policy.
static KIND_POOLS: [Mutex<Pool>; KINDS] = [
    const {
        Mutex::new(Pool {
            heaps: Vec::new(),
            growth: Growth::Ready,
        })
    };
    KINDS
];

/// A single pool held through either synchronization backend.
enum PoolGuard {
    Global {
        pools: std::sync::MutexGuard<'static, [Pool; KINDS]>,
        index: usize,
    },
    Independent(std::sync::MutexGuard<'static, Pool>),
}

impl std::ops::Deref for PoolGuard {
    type Target = Pool;

    fn deref(&self) -> &Pool {
        match self {
            Self::Global { pools, index } => &pools[*index],
            Self::Independent(pool) => pool,
        }
    }
}

impl std::ops::DerefMut for PoolGuard {
    fn deref_mut(&mut self) -> &mut Pool {
        match self {
            Self::Global { pools, index } => &mut pools[*index],
            Self::Independent(pool) => pool,
        }
    }
}

#[inline]
fn lock_pool(kind: Kind) -> PoolGuard {
    let index = kind as usize;

    if crate::perf_flags::heap_kind_locks() {
        PoolGuard::Independent(
            KIND_POOLS[index]
                .lock()
                .unwrap_or_else(|e| e.into_inner()),
        )
    } else {
        PoolGuard::Global {
            pools: pools(),
            index,
        }
    }
}


/// Buffers placed, buffers given back, pieces lost (a buffer that took no
/// private data), heaps released.
static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

fn pools() -> std::sync::MutexGuard<'static, [Pool; KINDS]> {
    POOLS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Visit selected pools while preserving the original global lock scope
/// in conservative mode. Independent mode holds one pool at a time.
fn visit_pools(kinds: &[Kind], mut visit: impl FnMut(Kind, &mut Pool)) {
    if crate::perf_flags::heap_kind_locks() {
        for &kind in kinds {
            let mut pool = lock_pool(kind);
            visit(kind, &mut pool);
        }
    } else {
        let mut all = pools();

        for &kind in kinds {
            visit(kind, &mut all[kind as usize]);
        }
    }
}


// Adapted from iPixzl/bogdy's upload burst handling. Keep BOGDY's
// five independent heap kinds, variable sizes and card pressure policy.
static GROWTH: [Mutex<()>; KINDS] = [const { Mutex::new(()) }; KINDS];
// Foreground uploads and the speculative worker share one bounded gate.
// It is independent of the texture arena, which itself needs upload heaps.
static UPLOAD_GROWTH: crate::refill::Refill = crate::refill::Refill::new();
const UPLOAD_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
const UPLOAD_LIMIT: usize = 8;
const UPLOAD_IDLE_MS: u64 = 10_000;
static PRESSURE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn needs_room(pool: &Pool) -> bool {
    pool.growth == Growth::Ready && !PRESSURE.load(Ordering::Relaxed)
        && pool.heaps.iter().flatten().flat_map(|h| h.free.values()).map(|n| n / MOST).sum::<u64>() < 2
}

/// NVIDIA upload prefill policy, adapted from Suspect 1.0.0.
/// Upstream origin: VODKA v0.7.3 (8ae22b0), GPL-3.0.
/// Goldkuste retains its independent heap locks and growth policy.
fn gk270_nv_prefill_rule(
    vendor: Option<u32>,
    value: Option<&str>,
) -> bool {
    vendor == Some(crate::vendor::NVIDIA)
        && value.is_some_and(|v| matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "on" | "true" | "yes"
        ))
}

fn gk270_nv_upload_prefill() -> bool {
    static ON: std::sync::OnceLock<bool> =
        std::sync::OnceLock::new();

    *ON.get_or_init(|| {
        let vendor = crate::vendor::card_vendor();

        if vendor != Some(crate::vendor::NVIDIA) {
            return false;
        }

        let asked = std::env::var("BOGDY_NV_UPLOAD_PREFILL").ok();
        let on = gk270_nv_prefill_rule(vendor, asked.as_deref());

        tracing::info!(
            on,
            "Goldkuste: NVIDIA upload prefill (experimental)"
        );

        on
    })
}

fn request_growth(device: &ID3D12Device) {
    use std::sync::{OnceLock, mpsc};
    static WORKER: OnceLock<Option<mpsc::SyncSender<()>>> = OnceLock::new();
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel(1);
        let device = device.clone();
        let work = move || {
            while rx.recv().is_ok() {
                let Some(_growth) = UPLOAD_GROWTH.begin(UPLOAD_WAIT) else { continue };
                let needed = needs_room(&lock_pool(Kind::Upload));
                if needed {
                    let _ = grow(&device, Kind::Upload, 0);
                }
            }
        };
        std::thread::Builder::new().name("bogdy-upload-heaps".into()).spawn(work).ok().map(|_| tx)
    });
    if let Some(tx) = worker {
        let _ = tx.try_send(());
    }
}

fn trim_upload(empty: usize, since: Option<u64>, now: u64, pressure: bool) -> bool {
    pressure || (empty > 2 && since.is_some_and(|t| now.saturating_sub(t) >= UPLOAD_IDLE_MS))
}

/// Trim one cold spare per tick, or all empty uploads under memory pressure.
/// Freeing a heap can enter the driver, so release after unlocking the table.
pub(crate) fn second() {
    crate::detile_gpu::trim_idle();
    trim_spare_secs();
    if !crate::perf_flags::upload_heap_retain() && !crate::perf_flags::heap_grow_one() {
        return;
    }
    let pressure = crate::host::host().and_then(|h| h.video_memory())
        .is_some_and(|[_, _, budget, used]| budget > 0 && used > budget / 4 * 3);
    PRESSURE.store(pressure, Ordering::Relaxed);
    if !crate::perf_flags::upload_heap_retain() {
        return;
    }
    let now = crate::host::now_ms();
    let mut retired = Vec::new();
    {
        let mut guard = lock_pool(Kind::Upload);
        let pool = &mut *guard;
        let empty = pool.heaps.iter().flatten().filter(|h| h.empty()).count();
        for slot in &mut pool.heaps {
            if slot.as_ref().is_some_and(|h| h.empty() && trim_upload(empty, h.empty_since, now, pressure)) {
                retired.extend(slot.take());
                if !pressure {
                    break;
                }
            }
        }
    }
    if !retired.is_empty() {
        retire_uploads(retired);
    }
}

/// Releasing a 128 MiB heap may block in the driver. Keep the sweep off the
/// presentation thread, with a bounded backlog and a synchronous fallback.
fn retire_uploads(heaps: Vec<Heap>) {
    reap(ReleaseBatch { heaps: heaps.into_iter().map(|h| (Kind::Upload, h)).collect(), charged: 0 });
}

/// The most bytes of card heaps that may wait for the release thread.
const MAX_DEFERRED_BYTES: u64 = 256 << 20;
/// Card bytes waiting for the release thread or inside its driver call.
static DEFERRED: AtomicU64 = AtomicU64::new(0);

/// Whether an emptied card heap is released on the release thread
/// (upstream vodka 0.7.3); `BOGDY_HEAP_RELEASE_THREAD=0`: at once, as before.
fn release_thread() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("BOGDY_HEAP_RELEASE_THREAD").is_ok_and(|v| v.trim() == "0"))
}

/// Charges `bytes` to `pending` if a release may wait: not at or past the
/// card's target, and not beyond [`MAX_DEFERRED_BYTES`] in all.
fn defer_card(bytes: u64, pending: &AtomicU64, card: Option<crate::cardmem::Figures>) -> bool {
    if card.is_some_and(|f| f.budget != 0 && f.used >= f.target()) {
        return false;
    }
    pending
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
            used.checked_add(bytes).filter(|&total| total <= MAX_DEFERRED_BYTES)
        })
        .is_ok()
}

struct ReleaseBatch {
    heaps: Vec<(Kind, Heap)>,
    /// Bytes to take off [`DEFERRED`] once they are gone.
    charged: u64,
}

impl Drop for ReleaseBatch {
    fn drop(&mut self) {
        for (kind, heap) in self.heaps.drain(..) {
            release(kind, Some(heap));
        }
        DEFERRED.fetch_sub(self.charged, Ordering::Relaxed);
    }
}

/// Hands `batch` to the release thread; released here if there is no thread
/// or its queue is full.
fn reap(batch: ReleaseBatch) {
    use std::sync::{OnceLock, mpsc};
    static REAPER: OnceLock<Option<mpsc::SyncSender<ReleaseBatch>>> = OnceLock::new();
    let worker = REAPER.get_or_init(|| {
        let (tx, rx) = mpsc::sync_channel::<ReleaseBatch>(8);
        std::thread::Builder::new()
            .name("bogdy-heap-release".into())
            .spawn(move || {
                // SAFETY: lowers only this thread's priority, so that driver
                // teardown never preempts the title's or the translators'.
                // With the switch off the thread only takes uploads, at the
                // priority it had before.
                if release_thread() {
                    unsafe {
                    use windows::Win32::System::Threading::{
                        GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
                    };
                    let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
                    }
                }
                rx.into_iter().for_each(drop);
            })
            .ok()
            .map(|_| tx)
    });
    match worker {
        // A batch that is not taken is dropped, which releases it.
        Some(tx) => drop(tx.try_send(batch)),
        None => drop(batch),
    }
}

/// An emptied heap, released without holding the pools' lock: a card heap on
/// the release thread while there is headroom.
fn retire_returned(kind: Kind, released: Option<Heap>) {
    let Some(heap) = released else { return };
    let size = heap.size;
    if kind.on_card() && release_thread() && defer_card(size, &DEFERRED, crate::cardmem::figures()) {
        reap(ReleaseBatch { heaps: vec![(kind, heap)], charged: size });
    } else {
        release(kind, Some(heap));
    }
}

/// Reject heaps without enough total free space before scanning ranges.
#[inline]
fn first_free_piece(
    free: &BTreeMap<u64, u64>,
    free_bytes: u64,
    len: u64,
) -> Option<(u64, u64)> {
    if free_bytes < len {
        return None;
    }

    free.iter()
        .find(|&(_, &n)| n >= len)
        .map(|(&at, &n)| (at, n))
}

/// A piece of `len` bytes of a heap of `kind`: the heap, its number and the
/// offset. Taken from the fullest heap with a free piece that long (module
/// comment, "Heaps go back"), first fit within it; a heap is made when none
/// has room.
///
/// `POOLS` protects the table only: the heap is made outside the pool lock, so
/// that a creation (a driver call of 128 MiB) never holds up the buffers the
/// host gives back ([`put_back`]) or another take that finds room. The made
/// heap is then installed under the lock, in a free number looked for again
/// (one may have been released meanwhile), with its first piece cut from it.
/// A heap is in `POOLS` only once installed, so nothing cuts from it or
/// releases it before. Only misses serialize, and only within the same kind.
#[track_caller]
fn take(device: &ID3D12Device, kind: Kind, len: u64) -> Option<(ID3D12Heap, usize, u64)> {
    let one = crate::perf_flags::heap_grow_one();
    let any_size = one && kind == Kind::Upload && gk270_nv_upload_prefill();
    // Some(None) is a refusal, not a request for more space.
    let available = || {
        let mut guard = lock_pool(kind);
        let pool = &mut *guard;
        let fullest = pool
            .heaps
            .iter()
            .enumerate()
            .filter_map(|(i, h)| {
                let h = h.as_ref()?;
                let (at, n) = first_free_piece(&h.free, h.free_bytes, len)?;
                Some((h.free_bytes, i, at, n))
            })
            .min_by_key(|&(free, ..)| free);
        if let Some((_, i, at, n)) = fullest
            && let Some(h) = pool.heaps[i].as_mut()
        {
            h.free.remove(&at);
            if n > len {
                h.free.insert(at + len, n - len);
            }
            h.free_bytes -= len;
            h.empty_since = None;
            let result = (h.heap.clone(), i, at);
            let ahead = one && kind == Kind::Upload && (any_size || len >= MOST / 2) && needs_room(pool);
            return Some(Some((result, ahead)));
        }
        (pool.growth != Growth::Ready && !pool.growth.allowed(crate::host::now_ms())).then_some(None)
    };
    let make = || {
        let made = grow(device, kind, len)?;
        let ahead = one && kind == Kind::Upload && (any_size || len >= MOST / 2) && heap_size_of(kind) - len < 2 * MOST;
        Some((made, ahead))
    };
    let (piece, ahead) = take_or_grow(kind, one, available, make)?;
    if ahead {
        request_growth(device);
    }
    Some(piece)
}

fn take_or_grow<T>(
    kind: Kind,
    one: bool,
    available: impl Fn() -> Option<Option<T>>,
    make: impl FnOnce() -> Option<T>,
) -> Option<T> {
    if !one {
        available().unwrap_or_else(make)
    } else if kind == Kind::Upload {
        UPLOAD_GROWTH.get_or_grow(UPLOAD_WAIT, available, make)
    } else {
        available().unwrap_or_else(|| {
            let _growth = GROWTH[kind as usize].lock().unwrap_or_else(|e| e.into_inner());
            available().unwrap_or_else(make)
        })
    }
}

// DRED can report released heaps alongside live ones. Pool slots are reused,
// so give each named heap a generation shared across all kinds and devices.
fn heap_name(kind: Kind, size: u64) -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let generation = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("placed buffer heap {kind:?} gen={generation} bytes={size}")
}

// A zero reservation installs a whole spare. Failure to make a speculative
// heap must never blacklist normal allocations.
fn grow(device: &ID3D12Device, kind: Kind, len: u64) -> Option<(ID3D12Heap, usize, u64)> {
    let size = heap_size_of(kind);
    let free_bytes = size.checked_sub(len)?;
    let desc = D3D12_HEAP_DESC {
        SizeInBytes: size,
        Properties: match kind {
            Kind::Card | Kind::CardTilesFixed => {
                D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() }
            }
            Kind::Zeroed => D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_GPU_UPLOAD, ..Default::default() },
            Kind::Upload => D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_UPLOAD, ..Default::default() },
            Kind::ReadBack => D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_READBACK, ..Default::default() },
            Kind::Shared => D3D12_HEAP_PROPERTIES {
                Type: D3D12_HEAP_TYPE_CUSTOM,
                CPUPageProperty: D3D12_CPU_PAGE_PROPERTY_WRITE_BACK,
                MemoryPoolPreference: D3D12_MEMORY_POOL_L0,
                ..Default::default()
            },
        },
        Alignment: 0,
        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
    };
    let mut heap: Option<ID3D12Heap> = None;
    // SAFETY: plain creation.
    let made = unsafe { device.CreateHeap(&desc, &mut heap) };
    let error = made.as_ref().err().map(|e| e.code());
    let Some(heap) = made.ok().and(heap) else {
        if len == 0 {
            return None;
        }
        let mut guard = lock_pool(kind);
        let pool = &mut *guard;
        let previous = pool.growth;
        pool.growth = previous.failed(error, crate::host::now_ms());
        let state = pool.growth;
        drop(guard);
        if previous == Growth::Ready || (previous != state && state == Growth::Unsupported) {
            tracing::warn!(kind = kind as usize, ?error, ?state, "heap growth failed, falling back to committed buffers");
        }
        return None;
    };
    crate::made::at("heap of placed buffers", size);
    crate::hostmem::heap_of_pieces(kind.place(), size);
    crate::host::name(&heap, || heap_name(kind, size));
    let span = if kind == Kind::Zeroed {
        let Some(span) = span_of(device, &heap, size) else {
            crate::hostmem::heap_of_pieces_gone(kind.place(), size);
            if len != 0 {
                lock_pool(kind).growth = Growth::Unsupported;
                tracing::warn!("zeroed placed buffers: a heap could not be mapped: committed from now on");
            }
            return None;
        };
        Some(span)
    } else {
        None
    };
    let mut free = BTreeMap::new();
    if free_bytes > 0 {
        free.insert(len, free_bytes);
    }
    let made = Heap { span, heap: heap.clone(), size, free, free_bytes, empty_since: (len == 0).then(crate::host::now_ms) };
    let mut guard = lock_pool(kind);
    let pool = &mut *guard;
    if len != 0 && matches!(pool.growth, Growth::RetryAfter(_)) {
        pool.growth = Growth::Ready;
    }
    let number = match pool.heaps.iter().position(Option::is_none) {
        Some(i) => {
            pool.heaps[i] = Some(made);
            i
        }
        None => {
            pool.heaps.push(Some(made));
            pool.heaps.len() - 1
        }
    };
    Some((heap, number, 0))
}

/// Gives a placed buffer's piece back ([`put_back`]), counted.
fn give(kind: Kind, heap: usize, at: u64, len: u64) {
    put_back(kind, heap, at, len);
    COUNT[1].fetch_add(1, Ordering::Relaxed);
}

/// A piece free again: joined with the free pieces beside it. A heap it
/// leaves empty is released unless it is its kind's spare (module comment,
/// "Heaps go back").
fn put_back(kind: Kind, heap: usize, mut at: u64, mut len: u64) {
    let retain = kind == Kind::Upload && crate::perf_flags::upload_heap_retain();
    let released = {
        let mut guard = lock_pool(kind);
        let pool = &mut *guard;
        let Some(Some(h)) = pool.heaps.get_mut(heap) else { return };
        h.free_bytes += len;
        if let Some((&before, &n)) = h.free.range(..at).next_back()
            && before + n == at
        {
            h.free.remove(&before);
            at = before;
            len += n;
        }
        if let Some(&n) = h.free.get(&(at + len)) {
            h.free.remove(&(at + len));
            len += n;
        }
        h.free.insert(at, len);
        if !h.empty() {
            return;
        }
        if kind.on_card() || retain {
            h.empty_since = Some(crate::host::now_ms());
        }
        if retain && pool.heaps.iter().flatten().filter(|h| h.empty()).count() <= UPLOAD_LIMIT {
            return;
        }
        if pool.heaps.iter().enumerate().any(|(i, h)| i != heap && h.as_ref().is_some_and(Heap::empty)) {
            pool.heaps[heap].take()
        } else {
            None
        }
    };
    // Dropped outside the lock: the host's release of the heap.
    retire_returned(kind, released);
}

fn release(kind: Kind, released: Option<Heap>) {
    if let Some(h) = released {
        crate::hostmem::heap_of_pieces_gone(kind.place(), h.size);
        COUNT[3].fetch_add(1, Ordering::Relaxed);
        drop(h);
    }
}

/// Shorter idle threshold for empty card heaps once VRAM exceeds the OS budget.
const OVER_BUDGET_IDLE_MS: u64 = 1_000;

fn spare_idle_for(empty_since: Option<u64>, now: u64, idle_ms: u64) -> bool {
    empty_since.is_some_and(|since| now.saturating_sub(since) >= idle_ms)
}

#[cfg(test)]
fn spare_idle(empty_since: Option<u64>, now: u64) -> bool {
    spare_idle_for(empty_since, now, SPARE_IDLE_MS)
}

/// Releases cold, fully empty DEFAULT heaps (`Card` and `CardTilesFixed`)
/// under local memory pressure. The pool lock covers the age check and
/// removal, so a racing allocation either gets the heap and clears its age
/// or searches for another one.
pub(crate) fn trim_idle_card_spare() {
    let Some(f) = crate::cardmem::figures() else { return };
    let over_budget = f.used > f.budget;
    if !over_budget && (!crate::cardmem::tight_budget() || f.used < f.target()) {
        return;
    }
    let now = crate::host::now_ms();
    let idle_ms = if over_budget { OVER_BUDGET_IDLE_MS } else { SPARE_IDLE_MS };
    let mut released: Vec<(Kind, Heap)> = Vec::new();
    {
        visit_pools(&[Kind::Card, Kind::CardTilesFixed, Kind::Zeroed], |kind, pool| {
            for slot in &mut pool.heaps {
                if slot.as_ref().is_some_and(|h| spare_idle_for(h.empty_since, now, idle_ms))
                    && let Some(h) = slot.take()
                {
                    released.push((kind, h));
                    if !over_budget {
                        break;
                    }
                }
            }
        });
    }
    for (kind, h) in released {
        release(kind, Some(h));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "production backend contention benchmark"]
    fn production_backend_contention_benchmark() {
        use std::sync::Barrier;
        use std::time::Instant;

        const ROUNDS: usize = 200_000;
        const SAMPLES: usize = 5;

        let kinds = [
            Kind::Card,
            Kind::Upload,
            Kind::ReadBack,
            Kind::Shared,
            Kind::CardTilesFixed,
            Kind::Zeroed,
            Kind::Card,
            Kind::Upload,
        ];

        let independent = crate::perf_flags::heap_kind_locks();

        println!(
            "BACKEND={}",
            if independent { "INDEPENDENT" } else { "CONSERVATIVE" }
        );

        for threads in [4usize, 8] {
            let mut samples = Vec::with_capacity(SAMPLES);

            for sample in 0..=SAMPLES {
                let ready = Barrier::new(threads + 1);
                let start = Barrier::new(threads + 1);
                let finished = Barrier::new(threads + 1);

                let elapsed = std::thread::scope(|scope| {
                    for &kind in &kinds[..threads] {
                        let ready = &ready;
                        let start = &start;
                        let finished = &finished;

                        scope.spawn(move || {
                            ready.wait();
                            start.wait();

                            for _ in 0..ROUNDS {
                                let pool = lock_pool(kind);
                                std::hint::black_box(pool.heaps.len());
                            }

                            finished.wait();
                        });
                    }

                    ready.wait();

                    let began = Instant::now();

                    start.wait();
                    finished.wait();

                    began.elapsed()
                });

                if sample == 0 {
                    continue;
                }

                let ns = elapsed.as_nanos() as f64;
                let operations = (threads * ROUNDS) as f64;

                samples.push(ns);

                println!(
                    "THREADS={} SAMPLE={} TIME_MS={:.3} OPS_SEC={:.0}",
                    threads,
                    sample,
                    ns / 1_000_000.0,
                    operations * 1_000_000_000.0 / ns
                );
            }

            samples.sort_by(|a, b| a.total_cmp(b));

            let median = samples[SAMPLES / 2];
            let operations = (threads * ROUNDS) as f64;

            println!(
                "RESULT THREADS={} MEDIAN_MS={:.3} MIN_MS={:.3} MAX_MS={:.3} OPS_SEC={:.0} AMORTIZED_NS_OP={:.2}",
                threads,
                median / 1_000_000.0,
                samples[0] / 1_000_000.0,
                samples[SAMPLES - 1] / 1_000_000.0,
                operations * 1_000_000_000.0 / median,
                median / operations
            );
        }
    }


    #[test]
    fn production_backend_lock_scope() {
        let independent = crate::perf_flags::heap_kind_locks();
        let card = lock_pool(Kind::Card);

        if independent {
            assert!(matches!(&card, PoolGuard::Independent(_)));
            assert!(KIND_POOLS[Kind::Card as usize].try_lock().is_err());
            assert!(KIND_POOLS[Kind::Upload as usize].try_lock().is_ok());
            assert!(POOLS.try_lock().is_ok());
        } else {
            assert!(matches!(&card, PoolGuard::Global { .. }));
            assert!(POOLS.try_lock().is_err());
        }

        drop(card);

        assert!(POOLS.try_lock().is_ok());
        assert!(KIND_POOLS[Kind::Card as usize].try_lock().is_ok());
    }

    #[test]
    fn production_backend_visits_all_kinds() {
        let kinds = [
            Kind::Card,
            Kind::Upload,
            Kind::ReadBack,
            Kind::Shared,
            Kind::CardTilesFixed,
            Kind::Zeroed,
        ];

        let mut visited = Vec::new();

        visit_pools(&kinds, |kind, _pool| {
            visited.push(kind as usize);
        });

        assert_eq!(visited, vec![0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn production_backend_concurrent_access() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let completed = AtomicUsize::new(0);

        std::thread::scope(|scope| {
            for kind in [
                Kind::Card,
                Kind::Card,
                Kind::Upload,
                Kind::Upload,
                Kind::ReadBack,
                Kind::Shared,
                Kind::CardTilesFixed,
                Kind::Zeroed,
            ] {
                let completed = &completed;

                scope.spawn(move || {
                    for _ in 0..20_000 {
                        let pool = lock_pool(kind);
                        std::hint::black_box(pool.heaps.len());
                        completed.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
        });

        assert_eq!(completed.load(Ordering::Relaxed), 160_000);
    }


    #[test]
    fn heap_kind_locks_initialize_all_pools() {
        let locks = HeapKindLocks::new(|i| i);

        for kind in [
            Kind::Card,
            Kind::Upload,
            Kind::ReadBack,
            Kind::Shared,
            Kind::CardTilesFixed,
            Kind::Zeroed,
        ] {
            assert_eq!(*locks.lock(kind, true), kind as usize);
        }
    }

    #[test]
    fn heap_kind_locks_conservative_holds_global_lock() {
        let locks = HeapKindLocks::new(|_| 0u64);
        let guard = locks.lock(Kind::Card, false);

        assert!(locks.global.try_lock().is_err());
        assert!(locks.pools[Kind::Card as usize].try_lock().is_err());

        drop(guard);

        assert!(locks.global.try_lock().is_ok());
        assert!(locks.pools[Kind::Card as usize].try_lock().is_ok());
    }

    #[test]
    fn heap_kind_locks_independent_allows_other_pools() {
        let locks = HeapKindLocks::new(|_| 0u64);
        let card = locks.lock(Kind::Card, true);

        assert!(locks.global.try_lock().is_ok());
        assert!(locks.pools[Kind::Card as usize].try_lock().is_err());

        let mut upload = locks.lock(Kind::Upload, true);
        *upload = 42;

        assert_eq!(*card, 0);
        assert_eq!(*upload, 42);
    }

    #[test]
    fn heap_kind_locks_preserve_parallel_updates() {
        let locks = HeapKindLocks::new(|_| 0u64);

        std::thread::scope(|scope| {
            for kind in [
                Kind::Card,
                Kind::Card,
                Kind::Upload,
                Kind::ReadBack,
            ] {
                let locks = &locks;

                scope.spawn(move || {
                    for _ in 0..10_000 {
                        *locks.lock(kind, true) += 1;
                    }
                });
            }
        });

        assert_eq!(*locks.lock(Kind::Card, true), 20_000);
        assert_eq!(*locks.lock(Kind::Upload, true), 10_000);
        assert_eq!(*locks.lock(Kind::ReadBack, true), 10_000);
    }

    #[test]
    fn heap_kind_locks_preserve_conservative_updates() {
        let locks = HeapKindLocks::new(|_| 0u64);

        std::thread::scope(|scope| {
            for kind in [
                Kind::Card,
                Kind::Card,
                Kind::Upload,
                Kind::ReadBack,
            ] {
                let locks = &locks;

                scope.spawn(move || {
                    for _ in 0..10_000 {
                        *locks.lock(kind, false) += 1;
                    }
                });
            }
        });

        assert_eq!(*locks.lock(Kind::Card, false), 20_000);
        assert_eq!(*locks.lock(Kind::Upload, false), 10_000);
        assert_eq!(*locks.lock(Kind::ReadBack, false), 10_000);
    }


    #[test]
    fn fast_filter_rejects_full_heap() {
        let free = BTreeMap::new();
        assert_eq!(first_free_piece(&free, 0, 64), None);
    }

    #[test]
    fn fast_filter_rejects_insufficient_capacity() {
        let free = BTreeMap::from([(0, 32), (128, 16)]);
        assert_eq!(first_free_piece(&free, 48, 64), None);
    }

    #[test]
    fn fast_filter_accepts_exact_capacity() {
        let free = BTreeMap::from([(128, 64)]);
        assert_eq!(
            first_free_piece(&free, 64, 64),
            Some((128, 64))
        );
    }

    #[test]
    fn fast_filter_preserves_fragmentation_check() {
        let free = BTreeMap::from([(0, 32), (128, 32)]);
        assert_eq!(first_free_piece(&free, 64, 64), None);
    }

    #[test]
    fn fast_filter_preserves_first_fit_order() {
        let free = BTreeMap::from([
            (0, 16),
            (64, 128),
            (256, 64),
        ]);

        assert_eq!(
            first_free_piece(&free, 208, 64),
            Some((64, 128))
        );
    }

    #[test]
    fn fast_filter_matches_original_range_selection() {
        let layouts = [
            BTreeMap::new(),
            BTreeMap::from([(0, 64)]),
            BTreeMap::from([(0, 16), (64, 32)]),
            BTreeMap::from([(0, 32), (128, 128), (512, 64)]),
        ];

        for free in layouts {
            let total: u64 = free.values().copied().sum();

            for len in 0..=256 {
                let original = free.iter()
                    .find(|&(_, &n)| n >= len)
                    .map(|(&at, &n)| (at, n));

                assert_eq!(
                    first_free_piece(&free, total, len),
                    original
                );
            }
        }
    }


    #[test]
    fn deferred_card_releases_stop_at_256_mib_and_under_pressure() {
        use crate::cardmem::Figures;
        let pending = AtomicU64::new(0);
        let f = Figures { budget: 8 << 30, system: 12 << 30, used: 0 };
        assert!(defer_card(128 << 20, &pending, Some(f)));
        assert!(defer_card(128 << 20, &pending, None));
        assert!(!defer_card(1, &pending, Some(f)));
        assert!(!defer_card(u64::MAX, &pending, None));
        pending.store(0, Ordering::Relaxed);
        assert!(!defer_card(1, &pending, Some(Figures { used: f.target(), ..f })));
        assert_eq!(pending.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn heap_names_distinguish_kinds_and_reused_slots() {
        let mut generations = std::collections::HashSet::new();
        for (kind, label, size) in [
            (Kind::Card, "Card", HEAP),
            (Kind::Upload, "Upload", HEAP),
            (Kind::ReadBack, "ReadBack", HEAP),
            (Kind::Shared, "Shared", HEAP),
            (Kind::CardTilesFixed, "CardTilesFixed", FIXED_TILE_HEAP),
            (Kind::Zeroed, "Zeroed", ZEROED_HEAP),
            (Kind::Card, "Card", HEAP), // A replacement in the same slot.
        ] {
            let name = heap_name(kind, size);
            let (prefix, rest) = name.split_once(" gen=").unwrap();
            assert_eq!(prefix, format!("placed buffer heap {label}"));
            let (generation, bytes) = rest.split_once(" bytes=").unwrap();
            assert_eq!(bytes.parse::<u64>().unwrap(), size);
            assert!(generations.insert(generation.parse::<u64>().unwrap()));
        }
    }

    #[test]
    fn upload_growth_does_not_gate_other_heap_kinds_or_uncoordinated_requests() {
        let result = take_or_grow(Kind::Upload, true, || None, || {
            // Simulate a driver callback while the upload heap is being created.
            assert_eq!(take_or_grow(Kind::Upload, true, || None, || Some(0)), None);
            assert_eq!(take_or_grow(Kind::Upload, false, || None, || Some(1)), Some(1));
            for kind in [Kind::ReadBack, Kind::Card, Kind::Shared, Kind::CardTilesFixed, Kind::Zeroed] {
                assert_eq!(take_or_grow(kind, true, || None, || Some(2)), Some(2));
            }
            Some(3)
        });
        assert_eq!(result, Some(3));
    }

    #[test]
    fn transient_memory_pressure_does_not_disable_a_pool_for_the_session() {
        let oom = Some(HRESULT(crate::object::E_OUTOFMEMORY));
        let cooling = Growth::Ready.failed(oom, 100);
        assert!(!cooling.allowed(1099));
        assert!(cooling.allowed(1100));
        let unsupported = cooling.failed(None, 1100);
        assert!(!unsupported.allowed(u64::MAX));
        assert_eq!(unsupported.failed(oom, 1200), Growth::Unsupported);
    }

    #[test]
    fn upload_bursts_hold_spares_only_while_useful() {
        assert!(!trim_upload(3, Some(20), UPLOAD_IDLE_MS + 19, false));
        assert!(trim_upload(3, Some(20), UPLOAD_IDLE_MS + 20, false));
        assert!(!trim_upload(2, Some(20), UPLOAD_IDLE_MS + 20, false));
        assert!(trim_upload(1, Some(20), 20, true));
    }

    #[test]
    fn zeroed_buffers_are_small_unprioritised_and_zero_sized_heaps_hold_them() {
        assert!(zeroed_fits(64 << 10, false));
        assert!(zeroed_fits(ZEROED_MOST, false));
        assert!(!zeroed_fits(ZEROED_MOST + STEP, false));
        assert!(!zeroed_fits(64 << 10, true));
        assert!(ZEROED_HEAP >= ZEROED_MOST && ZEROED_HEAP.is_multiple_of(STEP));
        assert!(Kind::Zeroed.on_card());
        assert!(matches!(Kind::Zeroed.place(), crate::hostmem::Place::Card));
        assert_eq!(heap_size_of(Kind::Zeroed), ZEROED_HEAP);
    }

    #[test]
    fn spare_heaps_go_after_five_seconds_only_on_a_small_card_unless_told() {
        assert_eq!(spare_secs_for(None, true), 5);
        assert_eq!(spare_secs_for(None, false), 0);
        assert_eq!(spare_secs_for(Some("0"), true), 0);
        assert_eq!(spare_secs_for(Some(" 12 "), false), 12);
        assert_eq!(spare_secs_for(Some("x"), true), 5);
    }

    #[test]
    fn trim_requires_a_continuously_empty_spare() {
        assert!(!spare_idle(None, 20_000));
        assert!(!spare_idle(Some(1_000), 999));
        assert!(!spare_idle(Some(1_000), 1_000 + SPARE_IDLE_MS - 1));
        assert!(spare_idle(Some(1_000), 1_000 + SPARE_IDLE_MS));
        assert!(!spare_idle(Some(6_001), 6_001));
        assert!(!spare_idle_for(Some(1_000), 1_000 + OVER_BUDGET_IDLE_MS - 1, OVER_BUDGET_IDLE_MS));
        assert!(spare_idle_for(Some(1_000), 1_000 + OVER_BUDGET_IDLE_MS, OVER_BUDGET_IDLE_MS));
    }

    #[test]
    fn fixed_chunks_have_small_card_heaps_of_their_own() {
        assert!(Kind::CardTilesFixed.on_card() && Kind::Card.on_card());
        assert!(!Kind::Upload.on_card() && !Kind::ReadBack.on_card() && !Kind::Shared.on_card());
        assert!(matches!(Kind::CardTilesFixed.place(), crate::hostmem::Place::Card));
        assert_eq!(Kind::Zeroed as usize, KINDS - 1);
        assert_eq!(heap_size_of(Kind::CardTilesFixed), FIXED_TILE_HEAP);
        assert_eq!(selected_heap_size(Kind::Card, heap_size, None), heap_size());
        // (upstream #5691: HEAP on a large card, SMALL_CARD_HEAP under 10 GiB.)
        assert!(heap_size() == HEAP || heap_size() == SMALL_CARD_HEAP);
        // The fixed chunks (a structure's 64 KiB tile, the positions' pool's 1 MiB) fit,
        // several of the largest to a heap.
        assert!(FIXED_TILE_HEAP < HEAP && FIXED_TILE_HEAP.is_multiple_of(STEP));
        assert!(FIXED_TILE_HEAP >= 4 * (1 << 20));
        assert_eq!(fixed_kind(Kind::Card, crate::hostmem::Pool::RayTracing, 1 << 20), Kind::CardTilesFixed);
        assert_eq!(fixed_kind(Kind::Card, crate::hostmem::Pool::RayTracing, 64 << 10), Kind::CardTilesFixed);
        // Geometry's chunks keep the card's buffer heaps (they are not fixed upstream either),
        // and so does anything larger than a fixed heap.
        assert_eq!(fixed_kind(Kind::Card, crate::hostmem::Pool::Geometry, 4 << 20), Kind::Card);
        assert_eq!(fixed_kind(Kind::Card, crate::hostmem::Pool::RayTracing, 8 << 20), Kind::Card);
        assert_eq!(fixed_kind(Kind::Upload, crate::hostmem::Pool::RayTracing, 1 << 20), Kind::Upload);
    }

    #[test]
    fn buffer_heap_override_preserves_placement_and_other_pools() {
        for automatic in [heap_size_for(0), heap_size_for(6 << 30), heap_size_for(12 << 30)] {
            for (raw, mb) in [(" 32 ", 32), ("64", 64), ("128", 128)] {
                let card = card_heap_override(raw);
                assert_eq!(card, Some(mb << 20));
                let size = selected_heap_size(Kind::Card, || panic!("no adapter query needed"), card);
                assert_eq!(size, mb << 20);
                assert!(size >= MOST && size.is_multiple_of(STEP));
                assert_eq!(selected_heap_size(Kind::CardTilesFixed, || unreachable!(), card), FIXED_TILE_HEAP);
                for kind in [Kind::Upload, Kind::ReadBack, Kind::Shared] {
                    assert_eq!(selected_heap_size(kind, || automatic, card), automatic);
                }
            }
        }
        assert_eq!(card_heap_override("32"), Some(MOST));
    }

    #[test]
    #[ignore = "requires a D3D12 device and a fresh process for the global heap pool"]
    fn card_heap_places_largest_buffer_and_reuses_its_space() {
        use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
        let mut device: Option<ID3D12Device> = None;
        // SAFETY: create the default device with a live output slot.
        unsafe { D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device) }.expect("D3D12 device");
        let device = device.expect("device");
        let place = |bytes| {
            buffer(
                &device, Kind::Card, crate::hostmem::Pool::Geometry, bytes,
                D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_NONE,
            )
        };
        let snapshot = || {
            let pool = lock_pool(Kind::Card);
            let mut heaps = pool.heaps.iter().flatten();
            let h = heaps.next().expect("one card heap");
            assert!(heaps.next().is_none());
            (h.heap.clone(), h.size, h.free_bytes, h.free.clone())
        };
        let size = heap_size_of(Kind::Card);
        eprintln!("card heap {} MiB, placement {} MiB", size >> 20, MOST >> 20);
        assert!(place(MOST + 1).is_none());
        let first = place(MOST).expect("largest placed buffer");
        let occupied = snapshot();
        assert_eq!((occupied.1, occupied.2), (size, size - MOST));
        if size == MOST {
            assert!(occupied.3.is_empty());
        }
        drop(first);
        let free = snapshot();
        assert_eq!(free.2, size);
        assert_eq!(free.3, BTreeMap::from([(0, size)]));
        let second = place(MOST).expect("reuse");
        assert_eq!(snapshot(), occupied);
        drop(second);
        assert_eq!(snapshot(), free);
    }

    #[test]
    fn unsafe_or_invalid_buffer_heap_sizes_keep_automatic_sizing() {
        for raw in ["", "0", "16", "31", "33", "129", "-32", "32MB", "18446744073709551616"] {
            let card = card_heap_override(raw);
            assert_eq!(card, None);
            for dedicated in [0, 6 << 30, 12 << 30] {
                let auto = heap_size_for(dedicated);
                assert_eq!(selected_heap_size(Kind::Card, || auto, card), auto);
            }
        }
    }

    #[test]
    fn small_cards_get_smaller_buffer_heaps_that_still_hold_the_largest_buffer() {
        // (upstream PR #5691.)
        assert_eq!(heap_size_for(6 << 30), SMALL_CARD_HEAP);
        assert_eq!(heap_size_for(12 << 30), HEAP);
        assert_eq!(heap_size_for(0), HEAP);
        assert!(SMALL_CARD_HEAP >= 2 * MOST);
        assert_eq!(SMALL_CARD_HEAP % STEP, 0);
    }
}

/// The piece a placed buffer lies in, given back when the host destroys the
/// buffer: private data of the buffer, a minimal COM object (its first
/// field the table of `IUnknown`'s three methods). Its bytes are counted in
/// `pool` (`crate::hostmem`) while it is taken.
#[repr(C)]
struct Piece {
    methods: &'static Methods,
    refs: AtomicU32,
    pool: crate::hostmem::Pool,
    kind: Kind,
    heap: usize,
    at: u64,
    len: u64,
}

#[repr(C)]
struct Methods {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

static METHODS: Methods = Methods { query: Piece::query, add_ref: Piece::add_ref, release: Piece::release };

/// The key of a [`Piece`] in a buffer's private data.
const KEY: GUID = GUID::from_u128(0x8f3a_2c51_6d0b_4e7a_9c14_5b2e_71d8_a6f3);

impl Piece {
    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        if out.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        // SAFETY: the caller's pointers; `this` is a live `Piece`.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Piece::add_ref(this);
                *out = this;
                return windows::Win32::Foundation::S_OK;
            }
            *out = std::ptr::null_mut();
        }
        windows::Win32::Foundation::E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live `Piece`.
        unsafe { &*this.cast::<Piece>() }.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: a live `Piece`.
        let left = unsafe { &*this.cast::<Piece>() }.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            // SAFETY: the last reference: made by `Box::into_raw` in `buffer`.
            let piece = unsafe { Box::from_raw(this.cast::<Piece>()) };
            crate::hostmem::piece_back(piece.pool, piece.kind.place(), piece.len);
            give(piece.kind, piece.heap, piece.at, piece.len);
        }
        left
    }
}

/// A buffer of `size` bytes of `kind` for `pool`, placed in a heap of ours,
/// starting in `state` with `flags`; `None` where it is too large for one
/// or no heap can be made (the caller makes a committed one, as before).
/// Its bytes are not zeroed.
#[track_caller]
pub(crate) fn buffer(
    device: &ID3D12Device,
    kind: Kind,
    pool: crate::hostmem::Pool,
    size: u64,
    state: D3D12_RESOURCE_STATES,
    flags: D3D12_RESOURCE_FLAGS,
) -> Option<ID3D12Resource> {
    let len = size.max(1).next_multiple_of(STEP);
    if len > MOST {
        return None;
    }
    let (heap, number, at) = take(device, kind, len)?;
    place_in(device, kind, pool, size, len, heap, number, at, state, flags)
}

/// Places a buffer of `size` in the piece `at`, `len` long, of heap `number`
/// of `kind`, with its [`Piece`]; the piece is given back where it cannot be.
#[allow(clippy::too_many_arguments)]
fn place_in(
    device: &ID3D12Device,
    kind: Kind,
    pool: crate::hostmem::Pool,
    size: u64,
    len: u64,
    heap: ID3D12Heap,
    number: usize,
    at: u64,
    state: D3D12_RESOURCE_STATES,
    flags: D3D12_RESOURCE_FLAGS,
) -> Option<ID3D12Resource> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size.max(1),
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: flags,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    // SAFETY: a heap of ours and a piece of it nothing else lies in.
    let placed = unsafe { device.CreatePlacedResource(&heap, at, &desc, state, None, &mut made) };
    let Some(buffer) = placed.as_ref().ok().and(made) else {
        give(kind, number, at, len);
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::warn!(
                error = ?placed.err(),
                size,
                kind = kind as usize,
                "a buffer could not be placed in a heap of ours: committed instead (said once)"
            );
        });
        return None;
    };
    let piece = Box::into_raw(Box::new(Piece {
        methods: &METHODS,
        refs: AtomicU32::new(1),
        pool,
        kind,
        heap: number,
        at,
        len,
    }));
    // SAFETY: a COM object of ours, its first field its method table; the
    // `IUnknown` made here owns the reference it was made with.
    let unknown = unsafe { IUnknown::from_raw(piece.cast()) };
    // SAFETY: a plain call on a live buffer; the host takes a reference of
    // its own, and releases it when it destroys the buffer.
    if unsafe { buffer.SetPrivateDataInterface(&KEY, &unknown) }.is_err() {
        // The piece is given back when `unknown` goes, right here: keep it
        // out of the heap instead, so that nothing else is placed in it
        // while this buffer lives.
        std::mem::forget(unknown);
        COUNT[2].fetch_add(1, Ordering::Relaxed);
    }
    // Counted while taken; a lost piece stays counted, as it stays taken.
    crate::hostmem::piece(pool, kind.place(), len);
    COUNT[0].fetch_add(1, Ordering::Relaxed);
    Some(buffer)
}

/// A heap's size for [`Kind::Zeroed`]: small, as its pieces are at most
/// [`ZEROED_MOST`] and many live long, so one left in a heap holds little.
const ZEROED_HEAP: u64 = 16 << 20;

/// The sizes [`zeroed_buffer`] takes: on an RDNA card the driver gives a
/// committed buffer of over 60 and up to 256 KiB 256 KiB of the card's
/// memory, and one up to 512 KiB 512; placed, it takes its size on 64 KiB.
/// Larger ones cost their size committed.
const ZEROED_MOST: u64 = 512 << 10;

/// A buffer over the whole of `heap` (a GPU upload heap), mapped for
/// writing: what [`Kind::Zeroed`] pieces are cleared through.
fn span_of(device: &ID3D12Device, heap: &ID3D12Heap, size: u64) -> Option<(ID3D12Resource, *mut u8)> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut made: Option<ID3D12Resource> = None;
    let mut data = std::ptr::null_mut();
    // SAFETY: a heap of ours; the buffer is only mapped, never used on the card.
    unsafe {
        device.CreatePlacedResource(heap, 0, &desc, D3D12_RESOURCE_STATE_COMMON, None, &mut made).ok()?;
        let span = made?;
        // An empty read range: the CPU only writes through it.
        span.Map(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }), Some(&mut data)).ok()?;
        (!data.is_null()).then_some((span, data.cast()))
    }
}

/// Whether a buffer of `len` bytes (whole 64 KiB) of a pool that keeps a
/// residency priority only committed (`prio`) is placed in a zeroed heap:
/// not where it would lose that priority.
fn zeroed_fits(len: u64, prioritised: bool) -> bool {
    len <= ZEROED_MOST && !prioritised
}

/// Whether [`zeroed_buffer`] places (`BOGDY_ZEROED_HEAPS`): on by itself on
/// an AMD card of 8 GiB or less, `1` on any AMD card, `0`/`off` never;
/// and the host has GPU upload heaps.
fn zeroed_on(host: &crate::host::Host) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let asked = crate::perf_flags::env_small_card(&ON, "BOGDY_ZEROED_HEAPS", "buffers of 64 to 512 KiB that start zeroed placed in GPU upload heaps");
    asked && host.is_amd() && host.card_mapped_supported()
}

/// A buffer of `size` bytes in the card's memory for `pool`, unordered
/// access, starting in the common state and zeroed as a committed one is:
/// placed in a [`Kind::Zeroed`] heap, its piece cleared through the heap's
/// mapping before it is placed. `None` outside [`ZEROED_MOST`], where the
/// switch is off, or where no heap can be made (the caller makes a committed
/// one). Its piece was a buffer's that the host destroyed, so no submission
/// uses it; a later one sees the cleared bytes (`ExecuteCommandLists` orders
/// what the CPU wrote before it). The same image as the committed buffer: only
/// the 256 KiB alignment of a committed one is saved.
#[track_caller]
pub(crate) fn zeroed_buffer(host: &crate::host::Host, pool: crate::hostmem::Pool, size: u64) -> Option<ID3D12Resource> {
    let len = size.max(1).next_multiple_of(STEP);
    if !zeroed_fits(len, crate::prio::wants(pool)) || !zeroed_on(host) {
        return None;
    }
    let device = &host.device;
    let (heap, number, at) = take(device, Kind::Zeroed, len)?;
    let data = {
        let pool = lock_pool(Kind::Zeroed);
        pool.heaps.get(number).and_then(Option::as_ref).and_then(|h| h.span.as_ref()).map(|&(_, d)| d)
    };
    let Some(data) = data else {
        give(Kind::Zeroed, number, at, len);
        return None;
    };
    // SAFETY: the piece's bytes in the heap's mapping, ours alone now.
    unsafe { std::ptr::write_bytes(data.add(at as usize), 0, len as usize) };
    // The write-combined stores done before the buffer is handed out.
    std::sync::atomic::fence(Ordering::SeqCst);
    place_in(device, Kind::Zeroed, pool, size, len, heap, number, at, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS)
}

/// How long an empty heap may stay empty before `second` releases it
/// (`BOGDY_HEAP_SPARE_SECS`; 0: not, as before). On a small AMD card
/// 5 s by itself: the spare of each kind then does not hold card memory the
/// streamed textures could use.
fn spare_secs() -> u64 {
    static SECS: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    *SECS.get_or_init(|| {
        let value = std::env::var("BOGDY_HEAP_SPARE_SECS").ok();
        spare_secs_for(value.as_deref(), crate::perf_flags::small_amd_host())
    })
}

fn spare_secs_for(value: Option<&str>, small: bool) -> u64 {
    match value.and_then(|v| v.trim().parse::<u64>().ok()) {
        Some(secs) => secs,
        None if small => 5,
        None => 0,
    }
}

/// Releases the card heaps (every on-card kind) that have stayed completely
/// empty for [`spare_secs`]. The pool lock covers the age check and the
/// removal, so a racing take either gets the heap and clears its age or
/// looks for another.
fn trim_spare_secs() {
    if crate::host::host().is_none() {
        return;
    }
    let secs = spare_secs();
    if secs == 0 {
        return;
    }
    let now = crate::host::now_ms();
    let mut released: Vec<(Kind, Heap)> = Vec::new();
    {
        visit_pools(&[Kind::Card, Kind::CardTilesFixed, Kind::Zeroed], |kind, pool| {
            for slot in &mut pool.heaps {
                if slot.as_ref().is_some_and(|h| h.empty() && spare_idle_for(h.empty_since, now, secs * 1000))
                    && let Some(h) = slot.take()
                {
                    released.push((kind, h));
                }
            }
        });
    }
    for (kind, h) in released {
        retire_returned(kind, Some(h));
    }
}

/// A piece of a heap of ours with no buffer placed in it: memory that tiles of a reserved
/// resource are mapped to (`crate::sparse`). Counted in its pool (`crate::hostmem`) while it is
/// held, and given back when it is dropped: its holder drops it only once no tile is mapped to
/// it and no submission that may use it is running, so a piece is never another buffer's while
/// the card may reach it through a mapping.
/// A piece that was one buffer's is another's only in a later submission: D3D12 needs no
/// aliasing barrier there ("the synchronization definition of ExecuteCommandLists is equivalent
/// to an aliasing barrier", `CreatePlacedResource`), and a buffer needs no initialization.
pub(crate) struct Tiles {
    heap: ID3D12Heap,
    number: usize,
    at: u64,
    len: u64,
    kind: Kind,
    pool: crate::hostmem::Pool,
}

// SAFETY: D3D12 heaps are free-threaded.
unsafe impl Send for Tiles {}
// SAFETY: as above.
unsafe impl Sync for Tiles {}

impl Tiles {
    /// The heap it lies in.
    pub(crate) fn heap(&self) -> &ID3D12Heap {
        &self.heap
    }

    /// Its offset in the heap, in bytes (on 64 KiB, a tile's size).
    pub(crate) fn at(&self) -> u64 {
        self.at
    }
}

impl Drop for Tiles {
    fn drop(&mut self) {
        crate::hostmem::piece_back(self.pool, self.kind.place(), self.len);
        put_back(self.kind, self.number, self.at, self.len);
    }
}

/// A piece of `len` bytes (whole 64 KiB tiles, at most the largest piece a buffer is cut from)
/// of a heap of `kind` for `pool`, with no buffer in it; `None` where it is larger or no heap
/// has room and none can be made.
pub(crate) fn tiles(device: &ID3D12Device, kind: Kind, pool: crate::hostmem::Pool, len: u64) -> Option<Tiles> {
    if len == 0 || !len.is_multiple_of(STEP) || len > MOST {
        return None;
    }
    let kind = fixed_kind(kind, pool, len);
    let (heap, number, at) = take(device, kind, len)?;
    crate::hostmem::piece(pool, kind.place(), len);
    Some(Tiles { heap, number, at, len, kind, pool })
}

/// The kind a chunk of `len` bytes for `pool` asked of `kind` is taken from: the card's
/// chunks of ray tracing (the structures' and positions' pool's, `crate::sparse`, which never
/// move) go to heaps of their own of [`FIXED_TILE_HEAP`] (upstream #5692, `15e0c686`); the
/// rest as asked.
fn fixed_kind(kind: Kind, pool: crate::hostmem::Pool, len: u64) -> Kind {
    match kind {
        Kind::Card if matches!(pool, crate::hostmem::Pool::RayTracing) && len <= FIXED_TILE_HEAP => {
            Kind::CardTilesFixed
        }
        kind => kind,
    }
}

/// For the line of `crate::made`: buffers placed and given back since the
/// start, pieces lost, heaps held, heaps released since the start.
pub(crate) fn counts() -> [u64; 5] {
    let mut heaps = 0u64;
    visit_pools(
        &[
            Kind::Card,
            Kind::Upload,
            Kind::ReadBack,
            Kind::Shared,
            Kind::CardTilesFixed,
            Kind::Zeroed,
        ],
        |_, pool| {
            heaps += pool.heaps.iter().flatten().count() as u64;
        },
    );
    [
        COUNT[0].load(Ordering::Relaxed),
        COUNT[1].load(Ordering::Relaxed),
        COUNT[2].load(Ordering::Relaxed),
        heaps,
        COUNT[3].load(Ordering::Relaxed),
    ]
}


#[cfg(test)]
mod gk270_nv_prefill_tests {
    use super::*;
    use crate::vendor::{AMD, NVIDIA};

    #[test]
    fn disabled_by_default() {
        assert!(!gk270_nv_prefill_rule(Some(NVIDIA), None));
    }

    #[test]
    fn accepts_explicit_opt_in() {
        for value in ["1", "on", "true", "yes", " ON "] {
            assert!(gk270_nv_prefill_rule(
                Some(NVIDIA), Some(value)
            ));
        }
    }

    #[test]
    fn rejects_invalid_and_disabled_values() {
        for value in ["0", "off", "false", "", "invalid"] {
            assert!(!gk270_nv_prefill_rule(
                Some(NVIDIA), Some(value)
            ));
        }
    }

    #[test]
    fn amd_policy_is_unchanged() {
        assert!(!gk270_nv_prefill_rule(
            Some(AMD), Some("1")
        ));
    }

    #[test]
    fn other_vendors_are_unchanged() {
        for vendor in [Some(0x8086), Some(0), None] {
            assert!(!gk270_nv_prefill_rule(
                vendor, Some("1")
            ));
        }
    }

    #[test]
    fn default_size_threshold_is_preserved() {
        let any_size = gk270_nv_prefill_rule(Some(NVIDIA), None);

        for len in [0, 1, MOST / 2 - 1, MOST / 2, MOST] {
            assert_eq!(
                any_size || len >= MOST / 2,
                len >= MOST / 2
            );
        }
    }
}
