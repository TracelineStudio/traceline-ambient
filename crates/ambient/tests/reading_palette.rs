use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use traceline_ambient::{AmbientConfig, AmbientEngine, Atmosphere, Heard};

struct Counted;

thread_local! {
    static HEAP_CALLS: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count() {
    let _ = HEAP_CALLS.try_with(|calls| {
        if let Some(n) = calls.get() {
            calls.set(Some(n + 1));
        }
    });
}

// Track only the render thread, including frees and reallocations.
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count();
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        count();
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count();
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOC: Counted = Counted;

fn checked_render(engine: &mut AmbientEngine, out: &mut [f32]) {
    HEAP_CALLS.with(|calls| calls.set(Some(0)));
    engine.render(out);
    assert_eq!(HEAP_CALLS.with(|calls| calls.replace(None)), Some(0));
}

fn render(config: AmbientConfig, blocks: &[usize], heard: Heard, seconds: usize) -> Vec<f32> {
    let mut engine = AmbientEngine::new(config);
    engine.set_heard(heard);
    let mut out = vec![0.0; config.sample_rate as usize * 2 * seconds];
    let mut frames = out.as_mut_slice();
    for block in blocks.iter().cycle() {
        if frames.is_empty() {
            break;
        }
        let (next, rest) = frames.split_at_mut((2 * block).min(frames.len()));
        checked_render(&mut engine, next);
        frames = rest;
    }
    out
}

#[test]
fn action_adds_a_drum_grid_under_free_ambient_but_tavern_does_not() {
    // The reading plan asks for Action rhythm even in ambient, and a
    // diffuse, unmetered tavern. Solo the added instrument, not the mood.
    let drums = Heard::only(None, &["drums"]).unwrap();
    let place = Heard::only(None, &["place"]).unwrap();
    for rate in [44_100, 48_000] {
        let config = AmbientConfig {
            seed: 7,
            sample_rate: rate,
            atmosphere: Atmosphere::ACTION,
            ..AmbientConfig::default()
        };
        let action = render(config, &[512], drums, 4);
        assert!(action.iter().any(|sample| sample.abs() > 0.01));
        assert_eq!(action, render(config, &[1, 257, 1024, 63], drums, 4));
        let tavern = AmbientConfig {
            atmosphere: Atmosphere::TAVERN,
            ..config
        };
        assert_eq!(
            render(tavern, &[512], drums, 4),
            render(tavern, &[512], Heard::NONE, 4)
        );
        assert_eq!(
            render(tavern, &[512], place, 4),
            render(tavern, &[19, 256, 511], place, 4)
        );
    }
}
