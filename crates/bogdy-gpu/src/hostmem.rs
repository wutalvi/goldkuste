//! The memory the layer takes on the host device, by pool: what each pool
//! holds now, in every build, for a log line ([`second`]) and the
//! performance panel (`crate::overlay::perf`).
//!
//! A pool is a purpose, as one tuning memory names it ([`Pool`]); the
//! maker of a resource names the pool, as a parameter of the function that
//! makes it (`Host::uav_buffer` and its kin, `crate::heaps::buffer`). Each
//! count says where the memory lies ([`Place`], from the heap's
//! properties): the card's own memory (heap types DEFAULT and GPU_UPLOAD,
//! a custom heap in pool L1) or the PC's (UPLOAD, READBACK, the custom
//! write-back heap of `Host::shared_buffer`).
//!
//! What is counted, and its bytes:
//! - A committed resource ([`committed`]): a buffer's width on 64 KiB (the
//!   step D3D12 places a buffer on), a texture's `GetResourceAllocationInfo`
//!   size.
//! - A heap used whole by one maker ([`heap`]): its size. A resource placed
//!   in it takes nothing more (`Host::uav_buffer_from`).
//! - A piece of a heap of `crate::heaps`' ([`piece`]): the piece's length,
//!   in the maker's pool; the heaps themselves ([`heap_of_pieces`]) are
//!   counted apart, and what pieces do not take of them is their free
//!   space.
//! - The textures the title places (`crate::texheap`): D3D12 Memory
//!   Allocator's own counts of its heaps and of the pieces taken, read when
//!   the account is read; the pieces are [`Pool::Streamed`], the rest of
//!   those heaps is free space.
//!
//! What is done with the account, the card's budget and what each pool
//! gives up for it, is `crate::cardmem`; its figures end the line.
//!
//! So the pools on the card and the free space of the layer's heaps there
//! are the card's memory the layer took. The system's count of the card's
//! memory in use (`Host::video_memory_groups`) less that is memory nothing
//! here names: the runtime's and the driver's own, DLSS's, the swap chain,
//! pipelines, descriptor and query heaps (not counted: small, and their
//! memory is the host's to lay out).
//!
//! A count ends when the host destroys the object: a private-data object of
//! the resource's or the heap's ([`Tag`]), which the host releases then, as
//! `crate::host`'s `Gone` and `crate::heaps`' pieces are; no release path
//! has to know of the account. A piece of `crate::heaps` is taken out by
//! that module's own private data, so a piece costs two atomic adds and
//! nothing else. The counts are atomics, read without a lock of the
//! layer's by the panel four times a second ([`now`]).

use std::ffi::c_void;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D12::*;
use windows::core::{GUID, HRESULT, IUnknown, Interface};

/// What memory is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Pool {
    /// The textures the title places in its memory and streams: pieces of
    /// D3D12 Memory Allocator's heaps (`crate::texheap`), the kept mip
    /// textures among them (`crate::mips`).
    Streamed = 0,
    /// The title's texture objects (its render targets and the other
    /// textures it makes as objects, `crate::resource` `host_texture`),
    /// their depth twins and the buffers copies between twins and aliased
    /// textures go through.
    Textures,
    /// Host copies of title memory (`crate::shadow`): buffers on the card,
    /// windows mapped on the card or in the PC's memory, buffer objects'
    /// copies, the hashes of copies' pieces on the card.
    Copies,
    /// The title's graphics heap fed on the card (`crate::heapfeed`,
    /// `Host::uav_buffer_in_heap`).
    FedHeap,
    /// The buffers streamed geometry is cut from (`crate::pieces`).
    Geometry,
    /// Ray tracing (`crate::rt`): structures, scratch, the positions' pool,
    /// decoded inputs, instance arrays, counts.
    RayTracing,
    /// What binding takes: the lists' scratch chunks and constants on the
    /// card, indirect work's budget and arguments, the shift table
    /// (`crate::descriptor::host`), the walks' directory and tables
    /// (`crate::memory`), buffers a list's copy goes through.
    Bind,
    /// Frame generation's own textures (`crate::dlssfg`).
    FrameGen,
    /// The sharpening pass's copy of the upscaled picture (`crate::sharpen`).
    Sharpen,
    /// Ray Reconstruction's guide textures (`crate::rr`).
    RayReconstruction,
    /// Upload and staging memory the CPU fills for the card to read.
    Upload,
    /// Memory the card writes for the CPU to read: read-back buffers,
    /// textures' read-back buffers (`crate::copyback`), what shaders wrote
    /// to copies fetched back, occlusion query results.
    ReadBack,
    /// Diagnostics and timing: time stamps, the pass recorder, captures.
    Diagnostics,
    /// The heaps the title's alias pool's host copies share
    /// (`crate::poolheap`); without sharing those copies are with the
    /// texture objects and the title memory copies.
    AliasPool,
}

/// Every pool, in [`Pool`]'s order.
pub(crate) const POOLS: [Pool; 14] = [
    Pool::Streamed,
    Pool::Textures,
    Pool::Copies,
    Pool::FedHeap,
    Pool::Geometry,
    Pool::RayTracing,
    Pool::Bind,
    Pool::FrameGen,
    Pool::Sharpen,
    Pool::RayReconstruction,
    Pool::Upload,
    Pool::ReadBack,
    Pool::Diagnostics,
    Pool::AliasPool,
];
const N: usize = POOLS.len();

impl Pool {
    /// Its name in the log line and on the panel (20 characters at most).
    pub(crate) fn name(self) -> &'static str {
        match self {
            Pool::Streamed => "streamed textures",
            Pool::Textures => "texture objects",
            Pool::Copies => "title memory copies",
            Pool::FedHeap => "fed graphics heap",
            Pool::Geometry => "geometry pieces",
            Pool::RayTracing => "ray tracing",
            Pool::Bind => "bind scratch, tables",
            Pool::FrameGen => "frame generation",
            Pool::Sharpen => "sharpening",
            Pool::RayReconstruction => "ray reconstruction",
            Pool::Upload => "upload, staging",
            Pool::ReadBack => "read-backs",
            Pool::Diagnostics => "diagnostics",
            Pool::AliasPool => "alias pool, shared",
        }
    }
}

/// Where memory lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum Place {
    /// The card's own memory.
    Card = 0,
    /// The PC's memory.
    Pc = 1,
}

/// Where a heap of `heap`'s properties lies.
pub(crate) fn place_of(heap: &D3D12_HEAP_PROPERTIES) -> Place {
    match heap.Type {
        D3D12_HEAP_TYPE_DEFAULT | D3D12_HEAP_TYPE_GPU_UPLOAD => Place::Card,
        D3D12_HEAP_TYPE_CUSTOM if heap.MemoryPoolPreference == D3D12_MEMORY_POOL_L1 => Place::Card,
        _ => Place::Pc,
    }
}

/// Bytes alive by pool and place: committed resources, heaps used whole,
/// pieces of `crate::heaps`' heaps (not `crate::texheap`'s, read at
/// [`now`]).
static BYTES: [[AtomicU64; 2]; N] = [const { [const { AtomicU64::new(0) }; 2] }; N];
/// `crate::heaps`' heaps by place, and the bytes of their pieces taken.
static HEAPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static IN_HEAPS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Objects that took no private data, so are not counted (said once).
static UNTAGGED: AtomicU64 = AtomicU64::new(0);

// Goldkuste OPT-006: experimental cache-line-isolated accounting.
// Backend selection is immutable for the lifetime of the process.
#[repr(align(64))]
struct AlignedCounter(AtomicU64);

impl AlignedCounter {
    const fn new() -> Self {
        Self(AtomicU64::new(0))
    }
}

static ALIGNED_BYTES: [[AlignedCounter; 2]; N] =
    [const { [const { AlignedCounter::new() }; 2] }; N];

static ALIGNED_HEAPS: [AlignedCounter; 2] =
    [const { AlignedCounter::new() }; 2];

static ALIGNED_IN_HEAPS: [AlignedCounter; 2] =
    [const { AlignedCounter::new() }; 2];

#[inline]
fn aligned_accounting() -> bool {
    crate::perf_flags::vram_accounting_aligned()
}

#[inline]
fn bytes_counter(pool: usize, place: usize) -> &'static AtomicU64 {
    if aligned_accounting() {
        &ALIGNED_BYTES[pool][place].0
    } else {
        &BYTES[pool][place]
    }
}

#[inline]
fn heaps_counter(place: usize) -> &'static AtomicU64 {
    if aligned_accounting() {
        &ALIGNED_HEAPS[place].0
    } else {
        &HEAPS[place]
    }
}

#[inline]
fn in_heaps_counter(place: usize) -> &'static AtomicU64 {
    if aligned_accounting() {
        &ALIGNED_IN_HEAPS[place].0
    } else {
        &IN_HEAPS[place]
    }
}

fn add(pool: Pool, place: Place, bytes: u64) {
    bytes_counter(pool as usize, place as usize).fetch_add(bytes, Ordering::Relaxed);
}

fn sub(pool: usize, place: usize, bytes: u64) {
    bytes_counter(pool, place).fetch_sub(bytes, Ordering::Relaxed);
}

/// `resource`, made committed in a heap of `heap`'s properties, is counted
/// into `pool` until the host destroys it.
pub(crate) fn committed(pool: Pool, heap: &D3D12_HEAP_PROPERTIES, resource: &ID3D12Resource) {
    // SAFETY: a plain query of a live resource.
    let desc = unsafe { resource.GetDesc() };
    let bytes = if desc.Dimension == D3D12_RESOURCE_DIMENSION_BUFFER {
        desc.Width.next_multiple_of(64 << 10)
    } else {
        let Some(host) = crate::host::host() else { return };
        // SAFETY: a plain query on a live device.
        unsafe { host.device.GetResourceAllocationInfo(0, &[desc]).SizeInBytes }
    };
    tag(resource, pool, place_of(heap), bytes);
    if let Ok(object) = windows::core::Interface::cast::<ID3D12Object>(resource) {
        crate::prio::set(&object, pool, place_of(heap));
    }
}

/// `heap`, made for `pool` and used whole by it, is counted into it until
/// the host destroys it.
pub(crate) fn heap(pool: Pool, heap: &ID3D12Heap) {
    // SAFETY: a plain query of a live heap.
    let desc = unsafe { heap.GetDesc() };
    tag(heap, pool, place_of(&desc.Properties), desc.SizeInBytes);
    if let Ok(object) = windows::core::Interface::cast::<ID3D12Object>(heap) {
        crate::prio::set(&object, pool, place_of(&desc.Properties));
    }
}

/// A heap of `crate::heaps`' of `bytes` was made at `place`;
/// [`heap_of_pieces_gone`] when it is released.
pub(crate) fn heap_of_pieces(place: Place, bytes: u64) {
    heaps_counter(place as usize).fetch_add(bytes, Ordering::Relaxed);
}

/// A heap [`heap_of_pieces`] counted was released.
pub(crate) fn heap_of_pieces_gone(place: Place, bytes: u64) {
    heaps_counter(place as usize).fetch_sub(bytes, Ordering::Relaxed);
}

/// A piece of `bytes` of a heap of `crate::heaps`' at `place` was taken for
/// `pool`; [`piece_back`] when it is given back.
pub(crate) fn piece(pool: Pool, place: Place, bytes: u64) {
    add(pool, place, bytes);
    in_heaps_counter(place as usize).fetch_add(bytes, Ordering::Relaxed);
}

/// A piece [`piece`] counted was given back.
pub(crate) fn piece_back(pool: Pool, place: Place, bytes: u64) {
    sub(pool as usize, place as usize, bytes);
    in_heaps_counter(place as usize).fetch_sub(bytes, Ordering::Relaxed);
}

/// Counts `bytes` at `place` into `pool` until the host destroys `object`.
fn tag(object: &ID3D12Object, pool: Pool, place: Place, bytes: u64) {
    let tag = Box::into_raw(Box::new(Tag { methods: &METHODS, refs: AtomicU32::new(1), pool, place, bytes }));
    // SAFETY: a COM object of ours, its first field its method table; the
    // `IUnknown` made here owns the reference it was made with.
    let unknown = unsafe { IUnknown::from_raw(tag.cast()) };
    // Counted first: the host may release the tag at once on a refusal.
    add(pool, place, bytes);
    // SAFETY: a plain call on a live object; the host takes a reference of
    // its own and releases it when it destroys the object.
    if let Err(e) = unsafe { object.SetPrivateDataInterface(&KEY, &unknown) } {
        // `unknown` goes here and takes the bytes out again.
        if UNTAGGED.fetch_add(1, Ordering::Relaxed) == 0 {
            tracing::warn!(error = %e, pool = pool.name(), bytes, "memory account: a host object takes no private data and is not counted (said once; counted)");
        }
    }
}

/// A counted object's pool, place and bytes: private data of the object, a
/// minimal COM object (its first field the table of `IUnknown`'s three
/// methods) whose last release takes the bytes out.
#[repr(C)]
struct Tag {
    methods: &'static Methods,
    refs: AtomicU32,
    pool: Pool,
    place: Place,
    bytes: u64,
}

#[repr(C)]
struct Methods {
    query: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}

static METHODS: Methods = Methods { query: Tag::query, add_ref: Tag::add_ref, release: Tag::release };

/// The key of a [`Tag`] in an object's private data.
const KEY: GUID = GUID::from_u128(0x2b7e_41c9_d305_4a86_b1f2_6c0e_93a5_d71b);

impl Tag {
    unsafe extern "system" fn query(this: *mut c_void, iid: *const GUID, out: *mut *mut c_void) -> HRESULT {
        if out.is_null() {
            return windows::Win32::Foundation::E_POINTER;
        }
        // SAFETY: the caller's pointers; `this` is a live `Tag`.
        unsafe {
            if !iid.is_null() && *iid == IUnknown::IID {
                Tag::add_ref(this);
                *out = this;
                return windows::Win32::Foundation::S_OK;
            }
            *out = std::ptr::null_mut();
        }
        windows::Win32::Foundation::E_NOINTERFACE
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: a live `Tag`.
        unsafe { &*this.cast::<Tag>() }.refs.fetch_add(1, Ordering::Relaxed) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: a live `Tag`.
        let left = unsafe { &*this.cast::<Tag>() }.refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if left == 0 {
            // SAFETY: the last reference: made by `Box::into_raw` in `tag`.
            let tag = unsafe { Box::from_raw(this.cast::<Tag>()) };
            sub(tag.pool as usize, tag.place as usize, tag.bytes);
        }
        left
    }
}

/// The account as it stands.
pub(crate) struct Account {
    /// Bytes by pool and place.
    pub(crate) pools: [[u64; 2]; N],
    /// The free space of the layer's heaps by place, and of it what is in
    /// the streamed textures' heaps (on the card).
    pub(crate) free: [u64; 2],
    pub(crate) streamed_free: u64,
}

impl Account {
    /// What the layer took at `place`: its pools and its heaps' free space.
    pub(crate) fn total(&self, place: Place) -> u64 {
        self.pools.iter().map(|p| p[place as usize]).sum::<u64>() + self.free[place as usize]
    }

    /// The pools at `place` with bytes, largest first.
    pub(crate) fn largest(&self, place: Place) -> Vec<(Pool, u64)> {
        let mut pools: Vec<(Pool, u64)> =
            POOLS.iter().map(|&p| (p, self.pools[p as usize][place as usize])).filter(|&(_, b)| b > 0).collect();
        pools.sort_by_key(|&(_, b)| std::cmp::Reverse(b));
        pools
    }
}

/// Reads the account: atomics, and D3D12 Memory Allocator's own counts
/// (`crate::texheap::bytes`, under the allocator's budget lock, which it
/// writes only when it asks the system for the budget; no lock of the
/// layer's).
pub(crate) fn now() -> Account {
    let mut pools = [[0u64; 2]; N];
    for (pool, p) in pools.iter_mut().enumerate() {
        *p = [0, 1].map(|i| bytes_counter(pool, i).load(Ordering::Relaxed));
    }
    let free_of = |i: usize| {
        heaps_counter(i)
            .load(Ordering::Relaxed)
            .saturating_sub(in_heaps_counter(i).load(Ordering::Relaxed))
    };
    let mut free = [free_of(0), free_of(1)];
    let [heaps, taken] = crate::texheap::bytes().unwrap_or_default();
    let streamed_free = heaps.saturating_sub(taken);
    pools[Pool::Streamed as usize][Place::Card as usize] += taken;
    free[Place::Card as usize] += streamed_free;
    Account { pools, free, streamed_free }
}

/// The title's write-combined heap's allocator object, 0 until named
/// ([`title_wc_heap`]).
static TITLE_WC_HEAP: AtomicU64 = AtomicU64::new(0);

/// Names the title's write-combined heap's allocator (the object's address;
/// `bogdy_game::hooks::Capacities::wc_heap_allocator`), for the line's
/// reading of how full that heap is: the title stops at a break when an
/// allocation finds no room in it.
pub fn title_wc_heap(allocator: usize) {
    TITLE_WC_HEAP.store(allocator as u64, Ordering::Relaxed);
}

/// The title's write-combined heap as its allocator counts it: bytes
/// handed out, the heap's size, and the largest allocation made so far.
/// Zeros before the title made the heap.
fn title_wc_heap_use() -> Option<[u64; 3]> {
    let allocator = TITLE_WC_HEAP.load(Ordering::Relaxed) as usize;
    if allocator == 0 {
        return None;
    }
    // SAFETY: a static object of the title's image, named by the build's
    // table; three aligned u64 fields the title writes under its own lock,
    // read here as figures for a log line.
    Some([88, 48, 128].map(|at| unsafe { ((allocator + at) as *const u64).read_volatile() }))
}

/// How often the line is written.
const EVERY: Duration = Duration::from_secs(30);
/// How often the line is written when `BOGDY_MEM_LOG=1` is set in release builds.
const EVERY_MEM_LOG: Duration = Duration::from_secs(10);

fn mem_log_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("BOGDY_MEM_LOG").as_deref() == Ok("1"))
}

/// When the line was last written, in milliseconds from [`START`]; whether
/// the card's use was above its budget at the last look.
static START: OnceLock<Instant> = OnceLock::new();
static WRITTEN: AtomicU64 = AtomicU64::new(0);
static OVER: AtomicBool = AtomicBool::new(false);

/// Once a second (the frame line's): writes the account's line every
/// [`EVERY`], and at once when the card's use first passes its budget.
pub(crate) fn second() {
    let force_info = mem_log_enabled();
    if !force_info && !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    let start = *START.get_or_init(Instant::now);
    let now = start.elapsed().as_millis() as u64;
    let groups = crate::host::host().and_then(|h| h.video_memory_groups());
    let over = groups.is_some_and(|[own, _]| own[1] > own[0]);
    let was_over = OVER.swap(over, Ordering::Relaxed);
    let passed = over && !was_over;
    let every = if force_info { EVERY_MEM_LOG } else { EVERY };
    if !passed && now < WRITTEN.load(Ordering::Relaxed) + every.as_millis() as u64 {
        return;
    }
    WRITTEN.store(now, Ordering::Relaxed);
    line(groups, passed, force_info);
}

/// The account's line. The kept mip textures' bytes in it are read under
/// the mip handles' lock (`crate::mips::kept_bytes`): once a line, not by
/// the panel.
fn line(groups: Option<[[u64; 4]; 2]>, passed: bool, as_info: bool) {
    let mb = |b: u64| b >> 20;
    let a = now();
    let kept = crate::mips::kept_bytes();
    let list = |place: Place| {
        a.largest(place)
            .iter()
            .map(|&(p, b)| {
                if p == Pool::Streamed {
                    format!("{} {} (kept mip textures {})", p.name(), mb(b), mb(kept))
                } else {
                    format!("{} {}", p.name(), mb(b))
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let card = a.total(Place::Card);
    let system = groups.map_or_else(
        || "the system reports no figures".to_owned(),
        |[own, shared]| {
            format!(
                "the system's count: the card's own memory in use {} of a budget of {}, the PC's shared with the card in \
                 use {} of {}; on the card and in no pool (the runtime's and the driver's, DLSS's, the swap chain, \
                 pipelines, descriptor heaps): {}",
                mb(own[1]),
                mb(own[0]),
                mb(shared[1]),
                mb(shared[0]),
                (own[1] as i64 - card as i64) / (1 << 20)
            )
        },
    );
    let msg = format!(
        "the layer's memory on the host device, MB{}: on the card {}: {}; free in the layer's heaps there {} (of it in the \
         streamed textures' heaps {}); in the PC's memory {}: {}; free in the layer's heaps there {}; {}{}{}{}",
        if passed { ", as the card's use passes its budget" } else { "" },
        mb(card),
        list(Place::Card),
        mb(a.free[0]),
        mb(a.streamed_free),
        mb(a.total(Place::Pc)),
        list(Place::Pc),
        mb(a.free[1]),
        system,
        match title_wc_heap_use() {
            Some([used, size, largest]) if size > 0 => format!(
                "; the title's write-combined heap: {} of {} handed out, its largest allocation {}{}",
                mb(used),
                mb(size),
                mb(largest),
                match crate::wcdemand::figures() {
                    Some(([now, most, outside, refused], [commits, commit_ms, decommits, decommit_ms])) => format!(
                        ", committed for it {} (at most {}), {outside} pages committed for an access outside an \
                         allocation, {refused} commits refused, {commits:.1} commits ({commit_ms:.3} ms) and \
                         {decommits:.1} decommits ({decommit_ms:.3} ms) a frame",
                        mb(now),
                        mb(most)
                    ),
                    None => ", committed whole".to_owned(),
                }
            ),
            _ => String::new(),
        },
        match UNTAGGED.load(Ordering::Relaxed) {
            0 => String::new(),
            n => format!("; {n} objects not counted (they took no private data)"),
        },
        crate::cardmem::line(&a, kept)
    );
    if as_info {
        tracing::info!("{msg}");
    } else {
        tracing::debug!("{msg}");
    }
}

#[cfg(test)]
mod opt006_tests {
    use super::*;

    fn assert_empty() {
        for pool in 0..N {
            for place in 0..2 {
                assert_eq!(
                    BYTES[pool][place].load(Ordering::Relaxed),
                    0
                );
                assert_eq!(
                    ALIGNED_BYTES[pool][place].0.load(Ordering::Relaxed),
                    0
                );
            }
        }

        for place in 0..2 {
            assert_eq!(HEAPS[place].load(Ordering::Relaxed), 0);
            assert_eq!(IN_HEAPS[place].load(Ordering::Relaxed), 0);
            assert_eq!(ALIGNED_HEAPS[place].0.load(Ordering::Relaxed), 0);
            assert_eq!(ALIGNED_IN_HEAPS[place].0.load(Ordering::Relaxed), 0);
        }
    }

    #[test]
    fn production_accounting_lifecycle() {
        const UNIT: u64 = 4096;
        const CAPACITY: u64 = 1024 * 1024;

        let expected = std::env::var(
            "BOGDY_VRAM_ACCOUNTING_ALIGNED"
        ).as_deref() == Ok("1");

        assert_eq!(aligned_accounting(), expected);

        println!(
            "[PASS] Selected backend: {}",
            if expected { "Aligned64" } else { "Original" }
        );

        assert_eq!(std::mem::size_of::<AlignedCounter>(), 64);
        assert_eq!(std::mem::align_of::<AlignedCounter>(), 64);

        for pool in 0..N {
            for place in 0..2 {
                let address = &ALIGNED_BYTES[pool][place].0
                    as *const AtomicU64 as usize;

                assert_eq!(address % 64, 0);
            }
        }

        for place in 0..2 {
            assert_eq!(
                (&ALIGNED_HEAPS[place].0 as *const AtomicU64 as usize) % 64,
                0
            );
            assert_eq!(
                (&ALIGNED_IN_HEAPS[place].0 as *const AtomicU64 as usize) % 64,
                0
            );
        }

        println!("[PASS] Cache-line alignment");

        assert_empty();

        let baseline = now();

        for place in [Place::Card, Place::Pc] {
            heap_of_pieces(place, CAPACITY);

            for pool in POOLS {
                add(pool, place, UNIT);
                piece(pool, place, UNIT * 2);
            }
        }

        let account = now();

        for place in 0..2 {
            for pool in 0..N {
                assert_eq!(
                    bytes_counter(pool, place).load(Ordering::Relaxed),
                    UNIT * 3
                );

                assert_eq!(
                    account.pools[pool][place],
                    baseline.pools[pool][place] + UNIT * 3
                );

                let inactive = if expected {
                    &BYTES[pool][place]
                } else {
                    &ALIGNED_BYTES[pool][place].0
                };

                assert_eq!(inactive.load(Ordering::Relaxed), 0);
            }

            assert_eq!(
                heaps_counter(place).load(Ordering::Relaxed),
                CAPACITY
            );

            assert_eq!(
                in_heaps_counter(place).load(Ordering::Relaxed),
                N as u64 * UNIT * 2
            );

            assert_eq!(
                account.free[place],
                baseline.free[place] + CAPACITY - N as u64 * UNIT * 2
            );

            let inactive_heap = if expected {
                &HEAPS[place]
            } else {
                &ALIGNED_HEAPS[place].0
            };

            let inactive_pieces = if expected {
                &IN_HEAPS[place]
            } else {
                &ALIGNED_IN_HEAPS[place].0
            };

            assert_eq!(inactive_heap.load(Ordering::Relaxed), 0);
            assert_eq!(inactive_pieces.load(Ordering::Relaxed), 0);
        }

        assert_eq!(
            account.total(Place::Card),
            baseline.total(Place::Card) + CAPACITY + N as u64 * UNIT
        );

        assert_eq!(
            account.total(Place::Pc),
            baseline.total(Place::Pc) + CAPACITY + N as u64 * UNIT
        );

        println!("[PASS] All 28 pool/place combinations");
        println!("[PASS] Heap capacity and occupied bytes");
        println!("[PASS] Account snapshot and total");
        println!("[PASS] Inactive backend isolation");

        std::thread::scope(|scope| {
            for place in [Place::Card, Place::Pc] {
                for pool in POOLS {
                    scope.spawn(move || {
                        piece_back(pool, place, UNIT * 2);
                        sub(pool as usize, place as usize, UNIT);
                    });
                }
            }
        });

        for place in [Place::Card, Place::Pc] {
            heap_of_pieces_gone(place, CAPACITY);
        }

        assert_empty();

        let restored = now();

        assert_eq!(restored.pools, baseline.pools);
        assert_eq!(restored.free, baseline.free);
        assert_eq!(restored.streamed_free, baseline.streamed_free);

        println!("[PASS] Cross-thread release");
        println!("[PASS] All accounting balances restored");

        const THREADS: usize = 16;
        const ROUNDS: usize = 20_000;

        let barrier = std::sync::Barrier::new(THREADS);

        std::thread::scope(|scope| {
            for id in 0..THREADS {
                let barrier = &barrier;

                scope.spawn(move || {
                    let pool = POOLS[id % N];

                    let place = if id % 2 == 0 {
                        Place::Card
                    } else {
                        Place::Pc
                    };

                    barrier.wait();

                    for _ in 0..ROUNDS {
                        add(pool, place, UNIT);
                        piece(pool, place, UNIT);
                        piece_back(pool, place, UNIT);
                        sub(pool as usize, place as usize, UNIT);
                    }
                });
            }
        });

        assert_empty();

        let restored = now();

        assert_eq!(restored.pools, baseline.pools);
        assert_eq!(restored.free, baseline.free);

        println!(
            "[PASS] Concurrent lifecycle: {} threads, {} rounds",
            THREADS,
            THREADS * ROUNDS
        );

        println!(
            "[PASS] Atomic accounting operations: {}",
            THREADS * ROUNDS * 6
        );

        println!("[PASS] OPT-006 production accounting lifecycle");
    }
}

#[cfg(all(test, windows))]
mod opt006_hardware_tests {
    use super::*;
    use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;

    #[test]
    #[ignore = "requires an isolated AMD D3D12 hardware device"]
    fn committed_resource_accounting() {
        let expected = std::env::var(
            "BOGDY_VRAM_ACCOUNTING_ALIGNED"
        ).as_deref() == Ok("1");

        assert_eq!(aligned_accounting(), expected);

        let device = crate::host::amd_test_device()
            .expect("AMD D3D12 hardware device");

        println!("[PASS] AMD hardware device created");
        println!(
            "[PASS] Backend: {}",
            if expected { "Aligned64" } else { "Original" }
        );

        let pool = Pool::Diagnostics;
        let baseline = now();
        let untagged = UNTAGGED.load(Ordering::Relaxed);

        let cases = [
            (
                "DEFAULT",
                D3D12_HEAP_TYPE_DEFAULT,
                D3D12_RESOURCE_STATE_COMMON,
                Place::Card,
            ),
            (
                "UPLOAD",
                D3D12_HEAP_TYPE_UPLOAD,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                Place::Pc,
            ),
            (
                "READBACK",
                D3D12_HEAP_TYPE_READBACK,
                D3D12_RESOURCE_STATE_COPY_DEST,
                Place::Pc,
            ),
        ];

        let sizes = [
            4096u64,
            65536,
            65537,
            262144,
            1048576,
        ];

        let mut resources = Vec::new();
        let mut totals = [0u64; 2];

        for (name, kind, state, place) in cases {
            let properties = D3D12_HEAP_PROPERTIES {
                Type: kind,
                CreationNodeMask: 1,
                VisibleNodeMask: 1,
                ..Default::default()
            };

            for width in sizes {
                let desc = D3D12_RESOURCE_DESC {
                    Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                    Width: width,
                    Height: 1,
                    DepthOrArraySize: 1,
                    MipLevels: 1,
                    SampleDesc: DXGI_SAMPLE_DESC {
                        Count: 1,
                        Quality: 0,
                    },
                    Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                    Flags: D3D12_RESOURCE_FLAG_NONE,
                    ..Default::default()
                };

                let mut resource: Option<ID3D12Resource> = None;

                // SAFETY: valid heap properties, buffer description
                // and output slot on an isolated live D3D12 device.
                unsafe {
                    device.CreateCommittedResource(
                        &properties,
                        D3D12_HEAP_FLAG_NONE,
                        &desc,
                        state,
                        None,
                        &mut resource,
                    )
                }.expect("CreateCommittedResource");

                let resource = resource.expect("resource");
                let bytes = width.next_multiple_of(64 << 10);
                let index = place as usize;

                committed(pool, &properties, &resource);

                totals[index] += bytes;

                let account = now();

                for p in 0..2 {
                    assert_eq!(
                        account.pools[pool as usize][p],
                        baseline.pools[pool as usize][p] + totals[p]
                    );
                }

                assert_eq!(
                    UNTAGGED.load(Ordering::Relaxed),
                    untagged
                );

                println!(
                    "[PASS] {}: width={}, accounted={}",
                    name, width, bytes
                );

                resources.push((resource, index, bytes));
            }
        }

        assert_eq!(resources.len(), 15);

        println!(
            "[PASS] Live resources: {}",
            resources.len()
        );

        println!(
            "[PASS] Card accounted bytes: {}",
            totals[Place::Card as usize]
        );

        println!(
            "[PASS] Pc accounted bytes: {}",
            totals[Place::Pc as usize]
        );

        while let Some((resource, index, bytes)) = resources.pop() {
            drop(resource);

            totals[index] -= bytes;

            let account = now();

            for p in 0..2 {
                assert_eq!(
                    account.pools[pool as usize][p],
                    baseline.pools[pool as usize][p] + totals[p]
                );
            }
        }

        assert_eq!(totals, [0, 0]);

        let restored = now();

        assert_eq!(restored.pools, baseline.pools);
        assert_eq!(restored.free, baseline.free);
        assert_eq!(restored.streamed_free, baseline.streamed_free);

        assert_eq!(
            UNTAGGED.load(Ordering::Relaxed),
            untagged
        );

        for p in 0..N {
            for location in 0..2 {
                let inactive = if expected {
                    &BYTES[p][location]
                } else {
                    &ALIGNED_BYTES[p][location].0
                };

                assert_eq!(
                    inactive.load(Ordering::Relaxed),
                    0
                );
            }
        }

        println!("[PASS] All 15 resources released");
        println!("[PASS] COM accounting restored");
        println!("[PASS] No failed accounting tags");
        println!("[PASS] Inactive backend isolation");
        println!("[PASS] OPT-006 committed resource accounting");
    }

    #[test]
    #[ignore = "requires an isolated AMD D3D12 hardware device"]
    fn physical_heap_accounting() {
        let expected = std::env::var(
            "BOGDY_VRAM_ACCOUNTING_ALIGNED"
        ).as_deref() == Ok("1");

        assert_eq!(aligned_accounting(), expected);

        let device = crate::host::amd_test_device()
            .expect("AMD D3D12 hardware device");

        let baseline = now();
        let untagged = UNTAGGED.load(Ordering::Relaxed);
        let pool = Pool::Diagnostics;

        let cases = [
            ("DEFAULT", D3D12_HEAP_TYPE_DEFAULT, Place::Card),
            ("UPLOAD", D3D12_HEAP_TYPE_UPLOAD, Place::Pc),
            ("READBACK", D3D12_HEAP_TYPE_READBACK, Place::Pc),
        ];

        let sizes = [
            64u64 << 10,
            256u64 << 10,
            1u64 << 20,
            4u64 << 20,
        ];

        let mut heaps = Vec::new();
        let mut totals = [0u64; 2];

        for (name, kind, place) in cases {
            for bytes in sizes {
                let desc = D3D12_HEAP_DESC {
                    SizeInBytes: bytes,
                    Properties: D3D12_HEAP_PROPERTIES {
                        Type: kind,
                        CreationNodeMask: 1,
                        VisibleNodeMask: 1,
                        ..Default::default()
                    },
                    Alignment: 64 << 10,
                    Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
                };

                let mut object: Option<ID3D12Heap> = None;

                // SAFETY: valid heap description and output
                // slot on an isolated live D3D12 device.
                unsafe {
                    device.CreateHeap(&desc, &mut object)
                }.expect("CreateHeap");

                let object = object.expect("heap");
                let actual = unsafe { object.GetDesc() };

                assert_eq!(actual.SizeInBytes, bytes);

                let index = place as usize;

                heap(pool, &object);
                totals[index] += bytes;

                let account = now();

                for p in 0..2 {
                    assert_eq!(
                        account.pools[pool as usize][p],
                        baseline.pools[pool as usize][p] + totals[p]
                    );
                }

                assert_eq!(account.free, baseline.free);
                assert_eq!(
                    account.streamed_free,
                    baseline.streamed_free
                );

                assert_eq!(
                    UNTAGGED.load(Ordering::Relaxed),
                    untagged
                );

                println!(
                    "[PASS] {} physical heap: {} bytes",
                    name, bytes
                );

                heaps.push((object, index, bytes));
            }
        }

        assert_eq!(heaps.len(), 12);

        println!("[PASS] Live physical heaps: {}", heaps.len());
        println!("[PASS] Card accounted bytes: {}", totals[0]);
        println!("[PASS] Pc accounted bytes: {}", totals[1]);

        while let Some((object, index, bytes)) = heaps.pop() {
            drop(object);
            totals[index] -= bytes;

            let account = now();

            for p in 0..2 {
                assert_eq!(
                    account.pools[pool as usize][p],
                    baseline.pools[pool as usize][p] + totals[p]
                );
            }
        }

        assert_eq!(totals, [0, 0]);

        let restored = now();

        assert_eq!(restored.pools, baseline.pools);
        assert_eq!(restored.free, baseline.free);
        assert_eq!(restored.streamed_free, baseline.streamed_free);

        assert_eq!(
            UNTAGGED.load(Ordering::Relaxed),
            untagged
        );

        for p in 0..N {
            for location in 0..2 {
                let inactive = if expected {
                    &BYTES[p][location]
                } else {
                    &ALIGNED_BYTES[p][location].0
                };

                assert_eq!(inactive.load(Ordering::Relaxed), 0);
            }
        }

        println!("[PASS] All 12 physical heaps released");
        println!("[PASS] Original accounting restored");
        println!("[PASS] No failed accounting tags");
        println!("[PASS] Inactive backend isolation");
        println!("[PASS] OPT-006 physical heap accounting");
    }

    #[test]
    #[ignore = "requires an isolated AMD D3D12 hardware device"]
    fn com_reference_lifecycle() {
        let expected = std::env::var(
            "BOGDY_VRAM_ACCOUNTING_ALIGNED"
        ).as_deref() == Ok("1");

        assert_eq!(aligned_accounting(), expected);

        let device = crate::host::amd_test_device()
            .expect("AMD D3D12 hardware device");

        let baseline = now();
        let untagged = UNTAGGED.load(Ordering::Relaxed);
        let pool = Pool::Diagnostics;

        const BYTES_PER_OBJECT: u64 = 256 << 10;
        const REFERENCES: usize = 64;

        let cases = [
            (
                "DEFAULT",
                D3D12_HEAP_TYPE_DEFAULT,
                D3D12_RESOURCE_STATE_COMMON,
                Place::Card,
            ),
            (
                "UPLOAD",
                D3D12_HEAP_TYPE_UPLOAD,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                Place::Pc,
            ),
            (
                "READBACK",
                D3D12_HEAP_TYPE_READBACK,
                D3D12_RESOURCE_STATE_COPY_DEST,
                Place::Pc,
            ),
        ];

        for (name, kind, state, place) in cases {
            let properties = D3D12_HEAP_PROPERTIES {
                Type: kind,
                CreationNodeMask: 1,
                VisibleNodeMask: 1,
                ..Default::default()
            };

            let index = place as usize;

            let verify = |live_bytes: u64| {
                let account = now();

                for p in 0..N {
                    for location in 0..2 {
                        let delta = if p == pool as usize
                            && location == index
                        {
                            live_bytes
                        } else {
                            0
                        };

                        assert_eq!(
                            account.pools[p][location],
                            baseline.pools[p][location] + delta
                        );

                        let inactive = if expected {
                            &BYTES[p][location]
                        } else {
                            &ALIGNED_BYTES[p][location].0
                        };

                        assert_eq!(
                            inactive.load(Ordering::Relaxed),
                            0
                        );
                    }
                }

                assert_eq!(account.free, baseline.free);
                assert_eq!(
                    account.streamed_free,
                    baseline.streamed_free
                );

                assert_eq!(
                    UNTAGGED.load(Ordering::Relaxed),
                    untagged
                );
            };

            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: BYTES_PER_OBJECT,
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                Flags: D3D12_RESOURCE_FLAG_NONE,
                ..Default::default()
            };

            let mut resource: Option<ID3D12Resource> = None;

            // SAFETY: valid buffer description and output slot.
            unsafe {
                device.CreateCommittedResource(
                    &properties,
                    D3D12_HEAP_FLAG_NONE,
                    &desc,
                    state,
                    None,
                    &mut resource,
                )
            }.expect("CreateCommittedResource");

            let resource = resource.expect("resource");

            committed(pool, &properties, &resource);
            verify(BYTES_PER_OBJECT);

            let mut references = Vec::new();

            for _ in 0..REFERENCES {
                references.push(resource.clone());
                verify(BYTES_PER_OBJECT);
            }

            let interface =
                windows::core::Interface::cast::<ID3D12Object>(
                    &resource
                ).expect("ID3D12Object");

            let unknown =
                windows::core::Interface::cast::<IUnknown>(
                    &resource
                ).expect("IUnknown");

            verify(BYTES_PER_OBJECT);

            drop(resource);
            verify(BYTES_PER_OBJECT);

            while let Some(reference) = references.pop() {
                drop(reference);
                verify(BYTES_PER_OBJECT);
            }

            drop(interface);
            verify(BYTES_PER_OBJECT);

            drop(unknown);
            verify(0);

            println!(
                "[PASS] {} resource: {} cloned references, final release",
                name, REFERENCES
            );

            let heap_desc = D3D12_HEAP_DESC {
                SizeInBytes: BYTES_PER_OBJECT,
                Properties: properties,
                Alignment: 64 << 10,
                Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
            };

            let mut object: Option<ID3D12Heap> = None;

            // SAFETY: valid heap description and output slot.
            unsafe {
                device.CreateHeap(&heap_desc, &mut object)
            }.expect("CreateHeap");

            let object = object.expect("heap");

            heap(pool, &object);
            verify(BYTES_PER_OBJECT);

            let mut references = Vec::new();

            for _ in 0..REFERENCES {
                references.push(object.clone());
                verify(BYTES_PER_OBJECT);
            }

            let interface =
                windows::core::Interface::cast::<ID3D12Object>(
                    &object
                ).expect("ID3D12Object");

            let unknown =
                windows::core::Interface::cast::<IUnknown>(
                    &object
                ).expect("IUnknown");

            verify(BYTES_PER_OBJECT);

            drop(object);
            verify(BYTES_PER_OBJECT);

            while let Some(reference) = references.pop() {
                drop(reference);
                verify(BYTES_PER_OBJECT);
            }

            drop(unknown);
            verify(BYTES_PER_OBJECT);

            drop(interface);
            verify(0);

            println!(
                "[PASS] {} heap: {} cloned references, final release",
                name, REFERENCES
            );
        }

        let restored = now();

        assert_eq!(restored.pools, baseline.pools);
        assert_eq!(restored.free, baseline.free);
        assert_eq!(restored.streamed_free, baseline.streamed_free);

        assert_eq!(
            UNTAGGED.load(Ordering::Relaxed),
            untagged
        );

        println!("[PASS] Six physical D3D12 objects");
        println!("[PASS] 384 cloned COM references");
        println!("[PASS] 12 COM interface conversions");
        println!("[PASS] No duplicate accounting");
        println!("[PASS] No premature accounting release");
        println!("[PASS] Final accounting restored");
        println!("[PASS] OPT-006 COM reference lifecycle");
    }

    #[test]
    #[ignore = "requires an isolated AMD D3D12 hardware device"]
    fn cross_thread_resource_destruction() {
        const THREADS: usize = 8;
        const ROUNDS: usize = 4;
        const BYTES_PER_OBJECT: u64 = 64 << 10;

        let expected = std::env::var(
            "BOGDY_VRAM_ACCOUNTING_ALIGNED"
        ).as_deref() == Ok("1");

        assert_eq!(aligned_accounting(), expected);

        let device = crate::host::amd_test_device()
            .expect("AMD D3D12 hardware device");

        let baseline = now();
        let untagged = UNTAGGED.load(Ordering::Relaxed);
        let pool = Pool::Diagnostics;

        let cases = [
            (
                D3D12_HEAP_TYPE_DEFAULT,
                D3D12_RESOURCE_STATE_COMMON,
                Place::Card,
            ),
            (
                D3D12_HEAP_TYPE_UPLOAD,
                D3D12_RESOURCE_STATE_GENERIC_READ,
                Place::Pc,
            ),
            (
                D3D12_HEAP_TYPE_READBACK,
                D3D12_RESOURCE_STATE_COPY_DEST,
                Place::Pc,
            ),
        ];

        let verify = |totals: [u64; 2]| {
            let account = now();

            for p in 0..N {
                for location in 0..2 {
                    let delta = if p == pool as usize {
                        totals[location]
                    } else {
                        0
                    };

                    assert_eq!(
                        account.pools[p][location],
                        baseline.pools[p][location] + delta
                    );

                    let inactive = if expected {
                        &BYTES[p][location]
                    } else {
                        &ALIGNED_BYTES[p][location].0
                    };

                    assert_eq!(
                        inactive.load(Ordering::Relaxed),
                        0
                    );
                }
            }

            assert_eq!(account.free, baseline.free);
            assert_eq!(
                account.streamed_free,
                baseline.streamed_free
            );

            assert_eq!(
                UNTAGGED.load(Ordering::Relaxed),
                untagged
            );
        };

        verify([0, 0]);

        for round in 0..ROUNDS {
            let mut owners = Vec::new();
            let mut batches = Vec::new();
            let mut totals = [0u64; 2];

            for _ in 0..THREADS {
                let mut batch = Vec::new();

                for (kind, state, place) in cases {
                    let properties = D3D12_HEAP_PROPERTIES {
                        Type: kind,
                        CreationNodeMask: 1,
                        VisibleNodeMask: 1,
                        ..Default::default()
                    };

                    let desc = D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: BYTES_PER_OBJECT,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        Flags: D3D12_RESOURCE_FLAG_NONE,
                        ..Default::default()
                    };

                    let mut resource: Option<ID3D12Resource> = None;

                    // SAFETY: valid buffer description and output slot.
                    unsafe {
                        device.CreateCommittedResource(
                            &properties,
                            D3D12_HEAP_FLAG_NONE,
                            &desc,
                            state,
                            None,
                            &mut resource,
                        )
                    }.expect("CreateCommittedResource");

                    let resource = resource.expect("resource");

                    committed(pool, &properties, &resource);

                    let heap_desc = D3D12_HEAP_DESC {
                        SizeInBytes: BYTES_PER_OBJECT,
                        Properties: properties,
                        Alignment: 64 << 10,
                        Flags: D3D12_HEAP_FLAG_ALLOW_ONLY_BUFFERS,
                    };

                    let mut object: Option<ID3D12Heap> = None;

                    // SAFETY: valid heap description and output slot.
                    unsafe {
                        device.CreateHeap(
                            &heap_desc,
                            &mut object
                        )
                    }.expect("CreateHeap");

                    let object = object.expect("heap");

                    heap(pool, &object);

                    owners.push((
                        resource.clone(),
                        object.clone()
                    ));

                    batch.push((resource, object));

                    totals[place as usize] +=
                        BYTES_PER_OBJECT * 2;
                }

                batches.push(batch);
            }

            assert_eq!(owners.len(), THREADS * 3);
            verify(totals);

            // Workers release secondary references first.
            // Main-thread ownership must preserve accounting.
            let barrier = std::sync::Barrier::new(THREADS);

            std::thread::scope(|scope| {
                for batch in batches {
                    let barrier = &barrier;

                    scope.spawn(move || {
                        barrier.wait();
                        drop(batch);
                    });
                }
            });

            verify(totals);

            println!(
                "[PASS] Round {}: secondary references released; accounting preserved",
                round + 1
            );

            // Transfer final ownership to independent workers.
            let mut final_batches: Vec<Vec<_>> =
                (0..THREADS).map(|_| Vec::new()).collect();

            for (index, object) in owners.into_iter().enumerate() {
                final_batches[index % THREADS].push(object);
            }

            let barrier = std::sync::Barrier::new(THREADS);

            std::thread::scope(|scope| {
                for batch in final_batches {
                    let barrier = &barrier;

                    scope.spawn(move || {
                        barrier.wait();
                        drop(batch);
                    });
                }
            });

            verify([0, 0]);

            println!(
                "[PASS] Round {}: {} physical objects destroyed across {} threads",
                round + 1,
                THREADS * 6,
                THREADS
            );
        }

        verify([0, 0]);

        println!("[PASS] Concurrent destruction rounds: {}", ROUNDS);
        println!("[PASS] Physical objects released: {}", ROUNDS * THREADS * 6);
        println!("[PASS] No premature accounting release");
        println!("[PASS] No failed accounting tags");
        println!("[PASS] Inactive backend isolation");
        println!("[PASS] Final accounting restored");
        println!("[PASS] OPT-006 cross-thread resource destruction");
    }
}

#[cfg(test)]
mod opt006_benchmark {
    use super::*;
    use std::sync::Barrier;
    use std::time::Instant;

    const UNIT: u64 = 4096;

    #[derive(Clone, Copy)]
    enum Workload {
        Independent,
        Shared,
        HeapLifecycle,
    }

    impl Workload {
        fn name(self) -> &'static str {
            match self {
                Self::Independent => "Independent",
                Self::Shared => "Shared",
                Self::HeapLifecycle => "HeapLifecycle",
            }
        }

        fn operations(self) -> usize {
            match self {
                Self::Independent | Self::Shared => 2,
                Self::HeapLifecycle => 6,
            }
        }
    }

    // Reference implementation of the original accounting
    // operations, without the runtime backend selector.
    #[inline]
    fn legacy_add(pool: Pool, place: Place, bytes: u64) {
        BYTES[pool as usize][place as usize]
            .fetch_add(bytes, Ordering::Relaxed);
    }

    #[inline]
    fn legacy_sub(pool: Pool, place: Place, bytes: u64) {
        BYTES[pool as usize][place as usize]
            .fetch_sub(bytes, Ordering::Relaxed);
    }

    #[inline]
    fn legacy_piece(pool: Pool, place: Place, bytes: u64) {
        legacy_add(pool, place, bytes);
        IN_HEAPS[place as usize]
            .fetch_add(bytes, Ordering::Relaxed);
    }

    #[inline]
    fn legacy_piece_back(pool: Pool, place: Place, bytes: u64) {
        legacy_sub(pool, place, bytes);
        IN_HEAPS[place as usize]
            .fetch_sub(bytes, Ordering::Relaxed);
    }

    fn assert_balanced() {
        for pool in 0..N {
            for place in 0..2 {
                assert_eq!(
                    BYTES[pool][place].load(Ordering::Relaxed),
                    0
                );

                assert_eq!(
                    ALIGNED_BYTES[pool][place].0
                        .load(Ordering::Relaxed),
                    0
                );
            }
        }

        for place in 0..2 {
            assert_eq!(HEAPS[place].load(Ordering::Relaxed), 0);
            assert_eq!(IN_HEAPS[place].load(Ordering::Relaxed), 0);

            assert_eq!(
                ALIGNED_HEAPS[place].0.load(Ordering::Relaxed),
                0
            );

            assert_eq!(
                ALIGNED_IN_HEAPS[place].0.load(Ordering::Relaxed),
                0
            );
        }
    }

    fn measure<const LEGACY: bool>(
        workload: Workload,
        threads: usize,
        rounds: usize,
    ) -> f64 {
        assert_balanced();

        let capacity = threads as u64 * UNIT;

        if matches!(workload, Workload::HeapLifecycle) {
            for place in [Place::Card, Place::Pc] {
                if LEGACY {
                    HEAPS[place as usize]
                        .fetch_add(capacity, Ordering::Relaxed);
                } else {
                    heap_of_pieces(place, capacity);
                }
            }
        }

        let ready = Barrier::new(threads + 1);
        let start = Barrier::new(threads + 1);
        let finished = Barrier::new(threads + 1);

        let elapsed = std::thread::scope(|scope| {
            for id in 0..threads {
                let ready = &ready;
                let start = &start;
                let finished = &finished;

                scope.spawn(move || {
                    let (pool, place) = match workload {
                        Workload::Shared => (
                            POOLS[0],
                            Place::Card,
                        ),
                        _ => (
                            POOLS[id / 2],
                            if id % 2 == 0 {
                                Place::Card
                            } else {
                                Place::Pc
                            },
                        ),
                    };

                    let pool = std::hint::black_box(pool);
                    let place = std::hint::black_box(place);
                    let bytes = std::hint::black_box(UNIT);

                    ready.wait();
                    start.wait();

                    match workload {
                        Workload::Independent | Workload::Shared => {
                            for _ in 0..rounds {
                                if LEGACY {
                                    legacy_add(pool, place, bytes);
                                    legacy_sub(pool, place, bytes);
                                } else {
                                    add(pool, place, bytes);
                                    sub(
                                        pool as usize,
                                        place as usize,
                                        bytes,
                                    );
                                }
                            }
                        }

                        Workload::HeapLifecycle => {
                            for _ in 0..rounds {
                                if LEGACY {
                                    legacy_add(pool, place, bytes);
                                    legacy_piece(pool, place, bytes);
                                    legacy_piece_back(pool, place, bytes);
                                    legacy_sub(pool, place, bytes);
                                } else {
                                    add(pool, place, bytes);
                                    piece(pool, place, bytes);
                                    piece_back(pool, place, bytes);
                                    sub(
                                        pool as usize,
                                        place as usize,
                                        bytes,
                                    );
                                }
                            }
                        }
                    }

                    finished.wait();
                });
            }

            ready.wait();

            let began = Instant::now();

            start.wait();
            finished.wait();

            began.elapsed().as_secs_f64() * 1000.0
        });

        if matches!(workload, Workload::HeapLifecycle) {
            for place in [Place::Card, Place::Pc] {
                if LEGACY {
                    HEAPS[place as usize]
                        .fetch_sub(capacity, Ordering::Relaxed);
                } else {
                    heap_of_pieces_gone(place, capacity);
                }
            }
        }

        assert_balanced();

        assert!(elapsed.is_finite() && elapsed > 0.0);

        elapsed
    }

    fn statistics(samples: &mut [f64]) -> (f64, f64, f64) {
        samples.sort_by(f64::total_cmp);

        (
            samples[samples.len() / 2],
            samples[0],
            samples[samples.len() - 1],
        )
    }

    #[test]
    #[ignore = "production accounting performance benchmark"]
    fn production_accounting_benchmark() {
        let smoke = std::env::var("GOLDKUSTE_BENCH_SMOKE")
            .as_deref() == Ok("1");

        let rounds = if smoke { 2_000 } else { 200_000 };
        let samples = if smoke { 3 } else { 7 };

        let expected = std::env::var(
            "BOGDY_VRAM_ACCOUNTING_ALIGNED"
        ).as_deref() == Ok("1");

        assert_eq!(aligned_accounting(), expected);

        let backend = if expected {
            "Aligned64"
        } else {
            "Compact"
        };

        let baseline = now();

        assert_balanced();

        println!("[BENCH] Backend: {}", backend);
        println!("[BENCH] Rounds: {}", rounds);
        println!("[BENCH] Samples: {}", samples);
        println!("[BENCH] Smoke: {}", smoke);

        let mut measured_operations = 0u64;
        let mut scenarios = 0usize;

        for workload in [
            Workload::Independent,
            Workload::Shared,
            Workload::HeapLifecycle,
        ] {
            for threads in [1usize, 2, 4, 8, 16] {
                let mut legacy_samples = Vec::new();
                let mut production_samples = Vec::new();

                // Warm-up excluded from measured samples.
                measure::<true>(workload, threads, rounds);
                measure::<false>(workload, threads, rounds);

                for sample in 0..samples {
                    // Alternate execution order to reduce bias.
                    if sample % 2 == 0 {
                        legacy_samples.push(
                            measure::<true>(
                                workload, threads, rounds
                            )
                        );

                        production_samples.push(
                            measure::<false>(
                                workload, threads, rounds
                            )
                        );
                    } else {
                        production_samples.push(
                            measure::<false>(
                                workload, threads, rounds
                            )
                        );

                        legacy_samples.push(
                            measure::<true>(
                                workload, threads, rounds
                            )
                        );
                    }
                }

                for (index, (legacy, production)) in
                    legacy_samples.iter()
                        .zip(&production_samples)
                        .enumerate()
                {
                    println!(
                        "[SAMPLE] workload={} threads={} sample={} legacy_ms={:.6} production_ms={:.6}",
                        workload.name(),
                        threads,
                        index + 1,
                        legacy,
                        production
                    );
                }

                let (legacy, legacy_min, legacy_max) =
                    statistics(&mut legacy_samples);

                let (production, production_min, production_max) =
                    statistics(&mut production_samples);

                let operations =
                    threads * rounds * workload.operations();

                let throughput =
                    operations as f64 / (production * 1000.0);

                measured_operations +=
                    (operations * samples * 2) as u64;

                scenarios += 1;

                println!(
                    "[RESULT] backend={} workload={} threads={} legacy_ms={:.6} production_ms={:.6} speedup={:.4} legacy_min={:.6} legacy_max={:.6} production_min={:.6} production_max={:.6} mops={:.3}",
                    backend,
                    workload.name(),
                    threads,
                    legacy,
                    production,
                    legacy / production,
                    legacy_min,
                    legacy_max,
                    production_min,
                    production_max,
                    throughput
                );
            }
        }

        assert_balanced();

        let restored = now();

        assert_eq!(restored.pools, baseline.pools);
        assert_eq!(restored.free, baseline.free);
        assert_eq!(restored.streamed_free, baseline.streamed_free);

        assert_eq!(scenarios, 15);

        println!("[PASS] Scenarios: {}", scenarios);
        println!("[PASS] Measured atomic operations: {}", measured_operations);
        println!("[PASS] Final accounting balance");
        println!("[PASS] OPT-006 production accounting benchmark");
    }
}
