//! Demo 5 — hear a missed deadline, live.
//!
//! Plays a 440 Hz sine. On command it starts *dropping buffers* — writing silence
//! for a whole audio quantum, exactly as if the callback were late. A gap in a
//! pure tone is a sharp, obvious click. The point is the contrast: clean tone →
//! toggle → crackle → toggle → clean again. That is a missed deadline, in the room.
//!
//!   cargo run -p deadline-sine --release                     # random drops, off until you toggle
//!   cargo run -p deadline-sine --release -- --mode periodic --per-sec 1
//!   cargo run -p deadline-sine --release -- --wav ../slides/assets   # render clean/glitch WAVs
//!
//! Live keys:  SPACE toggle dropping   +/- adjust rate   q quit
//!
//! Note: the drop knob is set from the main thread via atomics; the audio
//! callback only *reads* atomics and never allocates or locks — the very
//! pattern the talk is about.

use std::f32::consts::TAU;
use std::io::{stdout, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

// ---- the control knob, shared main-thread -> audio-thread (lock-free) ----
static DROPPING: AtomicBool = AtomicBool::new(false);
static DROP_PERMILLE: AtomicU32 = AtomicU32::new(150); // random: P(drop a buffer) = 0.150
static DROPS_PER_SEC: AtomicU32 = AtomicU32::new(1); // periodic: buffers dropped per second

struct Args {
    freq: f32,
    periodic: bool,
    amp: f32,
    secs: f32,
    wav: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { freq: 440.0, periodic: false, amp: 0.2, secs: 15.0, wav: None };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--freq" => a.freq = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.freq),
            "--mode" => a.periodic = it.next().as_deref() == Some("periodic"),
            "--prob" => {
                if let Some(p) = it.next().and_then(|v| v.parse::<f32>().ok()) {
                    DROP_PERMILLE.store((p.clamp(0.0, 1.0) * 1000.0) as u32, Relaxed);
                }
            }
            "--per-sec" => {
                if let Some(n) = it.next().and_then(|v| v.parse::<u32>().ok()) {
                    DROPS_PER_SEC.store(n.max(1), Relaxed);
                }
            }
            "--amp" => a.amp = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.amp),
            "--secs" => a.secs = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.secs),
            "--wav" => a.wav = it.next(),
            other => eprintln!("ignoring unknown arg: {other}"),
        }
    }
    a
}

fn main() {
    let args = parse_args();
    if let Some(dir) = &args.wav {
        return render_wav(dir, &args);
    }
    if let Err(e) = play(&args) {
        eprintln!("audio error: {e}");
        std::process::exit(1);
    }
}

fn play(args: &Args) -> Result<(), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no output device")?;
    let supported = device.default_output_config()?;
    if supported.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("expected f32 output, got {:?}", supported.sample_format()).into());
    }
    let config: cpal::StreamConfig = supported.into();
    let sr = config.sample_rate as f32;
    let channels = config.channels as usize;

    let periodic = args.periodic;
    let amp = args.amp;
    let step = TAU * args.freq / sr;

    // state owned by the callback — no allocation, no lock
    let mut phase = 0.0f32;
    let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut frame_accum: u64 = 0;

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let frames = data.len() / channels.max(1);
            // decide ONCE per buffer whether this quantum is a missed deadline
            let drop_this = if !DROPPING.load(Relaxed) {
                false
            } else if periodic {
                let dps = DROPS_PER_SEC.load(Relaxed).max(1) as u64;
                let threshold = (sr as u64) / dps;
                frame_accum += frames as u64;
                if frame_accum >= threshold {
                    frame_accum -= threshold;
                    true
                } else {
                    false
                }
            } else {
                // xorshift, then compare to the drop probability
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let r = (rng >> 40) as f32 / (1u64 << 24) as f32; // 0..1
                r < DROP_PERMILLE.load(Relaxed) as f32 / 1000.0
            };

            for f in 0..frames {
                let s = phase.sin() * amp;
                phase += step; // advance even on a drop, so the tone resumes in phase
                if phase >= TAU {
                    phase -= TAU;
                }
                let v = if drop_this { 0.0 } else { s };
                for ch in 0..channels {
                    data[f * channels + ch] = v;
                }
            }
        },
        |e| eprintln!("stream error: {e}"),
        None,
    )?;
    stream.play()?;

    println!("deadline-sine · {} Hz · {} · {:.0} Hz sample rate · {} ch",
        args.freq, if periodic { "periodic" } else { "random" }, sr, channels);

    if stdout().is_terminal() && std::io::stdin().is_terminal() {
        interactive(periodic)?;
    } else {
        // non-interactive (piped/CI): turn dropping on and play for --secs
        DROPPING.store(true, Relaxed);
        println!("(no TTY — dropping ON, playing {:.0}s)", args.secs);
        std::thread::sleep(Duration::from_secs_f32(args.secs));
    }
    Ok(())
}

fn interactive(periodic: bool) -> Result<(), Box<dyn std::error::Error>> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

    enable_raw_mode()?;
    banner(periodic);
    loop {
        if event::poll(Duration::from_millis(150))? {
            if let Event::Key(k) = event::read()? {
                if k.kind != KeyEventKind::Press {
                    continue;
                }
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
                    KeyCode::Char(' ') => {
                        let now = !DROPPING.load(Relaxed);
                        DROPPING.store(now, Relaxed);
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Up => bump(periodic, true),
                    KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::Down => bump(periodic, false),
                    _ => {}
                }
                status(periodic);
            }
        }
    }
    disable_raw_mode()?;
    println!();
    Ok(())
}

fn bump(periodic: bool, up: bool) {
    if periodic {
        let cur = DROPS_PER_SEC.load(Relaxed);
        let next = if up { (cur + 1).min(50) } else { cur.saturating_sub(1).max(1) };
        DROPS_PER_SEC.store(next, Relaxed);
    } else {
        let cur = DROP_PERMILLE.load(Relaxed);
        let next = if up { (cur + 50).min(1000) } else { cur.saturating_sub(50) };
        DROP_PERMILLE.store(next, Relaxed);
    }
}

fn banner(periodic: bool) {
    print!("\r\nSPACE toggle dropping   +/- adjust   q quit\r\n");
    stdout().flush().ok();
    status(periodic);
}

fn status(periodic: bool) {
    let on = DROPPING.load(Relaxed);
    let rate = if periodic {
        format!("{} drops/s", DROPS_PER_SEC.load(Relaxed))
    } else {
        format!("P(drop)={:.2}", DROP_PERMILLE.load(Relaxed) as f32 / 1000.0)
    };
    print!(
        "\r  dropping: {:<3}   {:<16}          ",
        if on { "ON" } else { "off" },
        rate
    );
    stdout().flush().ok();
}

/// Render clean.wav + glitch.wav (glitch = 30 ms gaps, 2/s) so the same tool
/// produces the slide-1 assets.
fn render_wav(dir: &str, args: &Args) {
    const SR: u32 = 48_000;
    let n = (SR as f32 * 3.0) as usize;
    let step = TAU * args.freq / SR as f32;
    let mut clean = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    let fade = 0.02 * SR as f32;
    for i in 0..n {
        let env = (i as f32 / fade).min((n - i) as f32 / fade).clamp(0.0, 1.0);
        clean.push((phase).sin() * args.amp * env);
        phase += step;
        if phase >= TAU {
            phase -= TAU;
        }
    }
    let mut glitch = clean.clone();
    let gap = (SR as f32 * 0.030) as usize;
    let period = (SR as f32 * 0.5) as usize;
    let mut start = period;
    while start + gap < glitch.len() {
        for x in &mut glitch[start..start + gap] {
            *x = 0.0;
        }
        start += period;
    }
    let d = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&d).ok();
    for (name, sig) in [("clean.wav", &clean), ("glitch.wav", &glitch)] {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: SR,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(d.join(name), spec).expect("wav");
        for &s in sig {
            w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
        }
        w.finalize().unwrap();
        println!("wrote {}", d.join(name).display());
    }
}
