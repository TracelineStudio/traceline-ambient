use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct Counted;

// Only the thread making the render call is in scope, not the test runner.
thread_local! {
    static COUNTS: Cell<Option<[usize; 3]>> = const { Cell::new(None) };
}

#[global_allocator]
static ALLOC: Counted = Counted;

fn charge(index: usize) {
    let _ = COUNTS.try_with(|counts| {
        if let Some(mut tracked) = counts.get() {
            tracked[index] += 1;
            counts.set(Some(tracked));
        }
    });
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        charge(0);
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        charge(0);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        charge(1);
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        charge(2);
        unsafe { System.dealloc(ptr, layout) }
    }
}

/// Returns counts in allocation, reallocation and free order.
pub fn observe(run: impl FnOnce()) -> [usize; 3] {
    COUNTS.set(Some([0; 3]));
    run();
    COUNTS.replace(None).unwrap()
}
