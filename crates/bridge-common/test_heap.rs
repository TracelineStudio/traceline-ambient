//! A single test-only allocator per bridge, with counts scoped to a caller.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counted;
thread_local! { static COUNTS: Cell<Option<[u64; 3]>> = const { Cell::new(None) }; }
#[global_allocator]
static ALLOCATOR: Counted = Counted;

fn charge(index: usize) {
    let _ = COUNTS.try_with(|counts| {
        if let Some(mut pending) = counts.get() {
            pending[index] += 1;
            counts.set(Some(pending));
        }
    });
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        charge(0);
        System.alloc(layout)
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        charge(1);
        System.realloc(ptr, layout, size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        charge(2);
        System.dealloc(ptr, layout)
    }
}

pub(crate) fn measure<T>(operation: impl FnOnce() -> T) -> (T, [u64; 3]) {
    COUNTS.set(Some([0; 3]));
    let result = operation();
    (result, COUNTS.replace(None).unwrap())
}
