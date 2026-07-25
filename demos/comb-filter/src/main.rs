//! Demo 4 — a delay IS a filter (the sharpest proof of "a filter is a delay").
//!
//! Plays white noise. Toggle the comb on and the same noise gains a copy of
//! itself delayed by ~1 ms — and turns into a metallic, pitched tone. Nothing
//! was "filtered": you only added a delayed copy, and whole bands of frequency
//! cancel out. Adjust the delay and the pitch slides.
//!
//!   cargo run -p comb-filter --release
//!   cargo run -p comb-filter --release -- --wav ../slides/assets   # render noise/comb WAVs
//!
//! Live keys:  SPACE toggle comb   +/- delay length (pitch)   q quit

use std::io::{stdout, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

static COMB_ON: AtomicBool = AtomicBool::new(false);
static DELAY_SAMPLES: AtomicU32 = AtomicU32::new(48); // ~1 ms at 48 kHz

const MAX_DELAY: usize = 4800; // 100 ms — the ring buffer, allocated once up front

fn main() {
    let wav = std::env::args().skip(1).position(|a| a == "--wav");
    if wav.is_some() {
        let dir = std::env::args().skip_while(|a| a != "--wav").nth(1).unwrap_or_else(|| ".".into());
        return render_wav(&dir);
    }
    let amp = arg_f32("--amp").unwrap_or(0.15);
    if let Err(e) = play(amp) {
        eprintln!("audio error: {e}");
        std::process::exit(1);
    }
}

fn arg_f32(flag: &str) -> Option<f32> {
    let mut it = std::env::args();
    while let Some(a) = it.next() {
        if a == flag {
            return it.next().and_then(|v| v.parse().ok());
        }
    }
    None
}

fn play(amp: f32) -> Result<(), Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host.default_output_device().ok_or("no output device")?;
    let supported = device.default_output_config()?;
    if supported.sample_format() != cpal::SampleFormat::F32 {
        return Err(format!("expected f32 output, got {:?}", supported.sample_format()).into());
    }
    let channels = supported.channels() as usize;
    let config: cpal::StreamConfig = supported.into();

    // pre-allocated delay line (a "delay is a buffer") — no allocation in the callback
    let mut ring = vec![0.0f32; MAX_DELAY];
    let mut widx = 0usize;
    let mut rng: u64 = 0xDEAD_BEEF_1234_5678;

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let frames = data.len() / channels.max(1);
            let comb = COMB_ON.load(Relaxed);
            let d = (DELAY_SAMPLES.load(Relaxed) as usize).clamp(1, MAX_DELAY - 1);
            for f in 0..frames {
                // white noise in [-1, 1] from a cheap xorshift
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let n = ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0;
                ring[widx] = n;
                let out = if comb {
                    let ridx = (widx + MAX_DELAY - d) % MAX_DELAY;
                    0.5 * (n + ring[ridx]) // signal + a delayed copy of itself = a comb filter
                } else {
                    n
                };
                widx = (widx + 1) % MAX_DELAY;
                let v = out * amp;
                for ch in 0..channels {
                    data[f * channels + ch] = v;
                }
            }
        },
        |e| eprintln!("stream error: {e}"),
        None,
    )?;
    stream.play()?;

    println!("comb-filter · white noise + a delayed copy of itself");

    if stdout().is_terminal() && std::io::stdin().is_terminal() {
        interactive()?;
    } else {
        COMB_ON.store(true, Relaxed);
        println!("(no TTY — comb ON, playing 6s)");
        std::thread::sleep(Duration::from_secs(6));
    }
    Ok(())
}

fn interactive() -> Result<(), Box<dyn std::error::Error>> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

    enable_raw_mode()?;
    print!("\r\nSPACE toggle comb   +/- delay (pitch)   q quit\r\n");
    stdout().flush().ok();
    status();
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
                        COMB_ON.store(!COMB_ON.load(Relaxed), Relaxed);
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Up => {
                        let d = (DELAY_SAMPLES.load(Relaxed) + 8).min(MAX_DELAY as u32 - 1);
                        DELAY_SAMPLES.store(d, Relaxed);
                    }
                    KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::Down => {
                        let d = DELAY_SAMPLES.load(Relaxed).saturating_sub(8).max(1);
                        DELAY_SAMPLES.store(d, Relaxed);
                    }
                    _ => {}
                }
                status();
            }
        }
    }
    disable_raw_mode()?;
    println!();
    Ok(())
}

fn status() {
    let d = DELAY_SAMPLES.load(Relaxed);
    let hz = 48_000.0 / d as f32; // fundamental of the comb
    print!(
        "\r  comb: {:<3}   delay: {:>4} samples ({:.2} ms, ~{:.0} Hz)      ",
        if COMB_ON.load(Relaxed) { "ON" } else { "off" },
        d,
        d as f32 / 48.0,
        hz
    );
    stdout().flush().ok();
}

/// Render noise.wav + comb.wav (comb at ~1 ms delay) as fallback assets.
fn render_wav(dir: &str) {
    const SR: u32 = 48_000;
    let n = (SR as f32 * 3.0) as usize;
    let d = 48usize; // 1 ms
    let mut rng: u64 = 0xDEAD_BEEF_1234_5678;
    let mut ring = vec![0.0f32; MAX_DELAY];
    let mut widx = 0;
    let mut noise = Vec::with_capacity(n);
    let mut comb = Vec::with_capacity(n);
    for _ in 0..n {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        let x = ((rng >> 40) as f32 / (1u64 << 23) as f32) - 1.0;
        ring[widx] = x;
        let ridx = (widx + MAX_DELAY - d) % MAX_DELAY;
        widx = (widx + 1) % MAX_DELAY;
        noise.push(x * 0.15);
        comb.push(0.5 * (x + ring[ridx]) * 0.15);
    }
    let dd = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dd).ok();
    for (name, sig) in [("noise.wav", &noise), ("comb.wav", &comb)] {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: SR,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(dd.join(name), spec).expect("wav");
        for &s in sig {
            w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
        }
        w.finalize().unwrap();
        println!("wrote {}", dd.join(name).display());
    }
}
