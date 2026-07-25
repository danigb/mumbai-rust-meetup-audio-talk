//! Live view of the gate, without the test harness — handy on stage.
//!   cargo run                     -> PASS
//!   cargo run --features sabotage -> FAIL, "allocated N time(s)"

fn main() {
    let (allocs, produced_sound) = rt_alloc_gate::run_gate(64, 128);

    println!("render: 64 blocks x 128 frames, 440 Hz sine");
    println!("produced sound : {produced_sound}");
    println!("allocations    : {allocs}");
    println!();

    if allocs == 0 && produced_sound {
        println!("\x1b[32m  PASS — 0 allocations on the audio path\x1b[0m");
    } else {
        println!("\x1b[31m  FAIL — allocated {allocs} time(s) on the audio path\x1b[0m");
        std::process::exit(1);
    }
}
