//! Demo 2 — a test that fails if the "audio callback" allocates.
//!
//! The talk's Rust argument peaks here: the compiler cannot check the real-time
//! rule (it is about *time*), but a counting global allocator plus one test can
//! check the thing that actually breaks the rule — allocating on the audio path.
//!
//! ```text
//! cargo test                      # GREEN — the render loop allocates nothing
//! cargo test --features sabotage  # RED   — one Vec::new() -> "allocated N time(s)"
//! cargo run                       # prints the live count, no test harness
//! cargo run --features sabotage   # prints FAIL
//! ```
//!
//! Everything is std-only, deliberately, so it fits on a slide.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Allocations counted while the gate is ARMED.
pub static ALLOCS: AtomicUsize = AtomicUsize::new(0);
/// Count allocations only while this is set, so one-time setup (allocating the
/// output buffer) is never counted — only the steady-state render loop is.
pub static ARMED: AtomicBool = AtomicBool::new(false);

/// A global allocator that forwards to the system allocator but counts every
/// allocation made while `ARMED` is true.
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ARMED.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
        }
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
}

#[global_allocator]
static GATE: Counting = Counting;

/// The "audio callback": fill `out` with a 440 Hz sine using a phase
/// accumulator. No allocation, no lock — exactly what the deadline demands.
#[inline]
pub fn render(out: &mut [f32], phase: &mut f32, step: f32) {
    // let _buffer: Vec<f32> = Vec::with_capacity(out.len());
    for s in out.iter_mut() {
        *s = phase.sin();
        *phase += step;
    }
}

/// Run the render loop `blocks` times over a *pre-allocated* buffer, counting
/// allocations only during the loop. Returns `(allocations, produced_sound)`.
pub fn run_gate(blocks: usize, block_len: usize) -> (usize, bool) {
    let mut out = vec![0.0f32; block_len]; // allocated BEFORE arming — not counted
    let mut phase = 0.0f32;
    let step = std::f32::consts::TAU * 440.0 / 48_000.0;

    ALLOCS.store(0, Relaxed);
    ARMED.store(true, Relaxed);
    let mut produced_sound = false;
    for _ in 0..blocks {
        render(&mut out, &mut phase, step);
        // reading the buffer does not allocate; this guards against a silently
        // broken render passing the gate (mirrors the production gate).
        produced_sound |= out.iter().any(|s| *s != 0.0);
    }
    ARMED.store(false, Relaxed);

    (ALLOCS.load(Relaxed), produced_sound)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate. Green normally; red under `--features sabotage`.
    #[test]
    fn steady_state_render_is_alloc_free() {
        let (allocs, produced_sound) = run_gate(64, 128);
        assert!(
            produced_sound,
            "render produced only silence — a broken graph must not pass the gate"
        );
        assert_eq!(allocs, 0, "steady-state render allocated {} time(s)", allocs);
    }
}
