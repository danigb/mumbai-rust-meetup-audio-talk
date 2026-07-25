//! Demo 1 — render the cold-open audio: `clean.wav` and `glitch.wav`.
//!
//! The talk opens on eight buggy lines, then plays a dropout so the room *hears*
//! a missed deadline. This renders both clips (a sustained A-major chord, clean
//! vs. punched with silent gaps). Play them back-to-back on slide 1.
//!
//!   cargo run -p the-click            # writes ./clean.wav and ./glitch.wav
//!   cargo run -p the-click -- ../slides/assets
//!
//! (For the LIVE version of this idea, see the `deadline-sine` crate.)

use std::path::PathBuf;
use std::f32::consts::TAU;

const SR: u32 = 48_000;

/// A sustained A-major triad with a short fade in/out (so the *clean* file has
/// no boundary clicks — every click you hear in `glitch.wav` is a punched gap).
fn chord(secs: f32) -> Vec<f32> {
    let n = (SR as f32 * secs) as usize;
    let freqs = [440.0f32, 554.37, 659.25]; // A · C# · E
    let fade = 0.02 * SR as f32; // 20 ms
    (0..n)
        .map(|i| {
            let t = i as f32 / SR as f32;
            let mut v = 0.0;
            for f in freqs {
                v += (TAU * f * t).sin();
            }
            v /= freqs.len() as f32;
            let env = (i as f32 / fade).min((n - i) as f32 / fade).clamp(0.0, 1.0);
            v * 0.6 * env
        })
        .collect()
}

/// Punch `gap_ms` of silence every `every_s` seconds — each edge is an audible
/// click, which is exactly what a missed deadline sounds like.
fn punch_gaps(sig: &mut [f32], gap_ms: f32, every_s: f32) {
    let gap = (SR as f32 * gap_ms / 1000.0) as usize;
    let period = (SR as f32 * every_s) as usize;
    let mut start = period;
    while start + gap < sig.len() {
        for x in &mut sig[start..start + gap] {
            *x = 0.0;
        }
        start += period;
    }
}

fn write_wav(path: &PathBuf, sig: &[f32]) -> hound::Result<()> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SR,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)?;
    for &s in sig {
        w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16)?;
    }
    w.finalize()
}

fn main() {
    let dir: PathBuf = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).ok();

    let clean = chord(3.0);
    let mut glitch = clean.clone();
    punch_gaps(&mut glitch, 30.0, 0.6); // 30 ms gap every 0.6 s — obvious clicks

    let cp = dir.join("clean.wav");
    let gp = dir.join("glitch.wav");
    write_wav(&cp, &clean).expect("write clean.wav");
    write_wav(&gp, &glitch).expect("write glitch.wav");

    println!("wrote {}", cp.display());
    println!("wrote {}", gp.display());
    println!("Play them back-to-back on slide 1: clean is click-free; glitch drops 30 ms every 0.6 s.");
}
