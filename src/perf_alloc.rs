//! Optional zero-dependency global allocation tracker gated behind `--features perf_alloc`.
//! When `perf_alloc` is disabled (default release builds), all functions are zero-cost no-ops.

#[cfg(feature = "perf_alloc")]
mod inner {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering};

    pub struct CountingAllocator;

    static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
    static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);
    static DEALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
    static REALLOC_COUNT: AtomicU64 = AtomicU64::new(0);

    #[global_allocator]
    static GLOBAL: CountingAllocator = CountingAllocator;

    // SAFETY: Delegates directly to `std::alloc::System` with identical layout invariants
    // and only performs lock-free Relaxed atomic counter increments.
    unsafe impl GlobalAlloc for CountingAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            unsafe { System.alloc(layout) }
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
            unsafe { System.alloc_zeroed(layout) }
        }

        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            DEALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            unsafe { System.dealloc(ptr, layout) }
        }

        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
            REALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
            unsafe { System.realloc(ptr, layout, new_size) }
        }
    }

    pub fn take_delta() -> (u64, u64) {
        let count = ALLOC_COUNT.swap(0, Ordering::Relaxed)
            + REALLOC_COUNT.swap(0, Ordering::Relaxed);
        let bytes = ALLOC_BYTES.swap(0, Ordering::Relaxed);
        let _ = DEALLOC_COUNT.swap(0, Ordering::Relaxed);
        (count, bytes)
    }

    pub const ENABLED: bool = true;
}

#[cfg(not(feature = "perf_alloc"))]
mod inner {
    #[inline]
    pub fn take_delta() -> (u64, u64) {
        (0, 0)
    }

    pub const ENABLED: bool = false;
}

pub use inner::{ENABLED, take_delta};
