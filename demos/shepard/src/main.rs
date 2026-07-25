//! Bonus C — a sound that rises forever (and never gets higher).
//!
//! The Shepard–Risset glissando: ten voices, each exactly one octave above
//! the next, all gliding upward together. Each voice is a small harmonic
//! stack (fundamental + 3rd + 5th) rather than a bare sine — a richer timbre
//! gives the ear a stronger pitch to follow. A raised-cosine window over the
//! (log-frequency) band fades every partial in at the bottom and out at the
//! top, so when a voice falls off the top it re-enters silently at the bottom.
//! The ear follows the rising motion and never notices the hand-off — an
//! auditory barber pole.
//!
//! Two details make the seam inaudible (both straight from the literature):
//! the window shapes LEVEL IN DECIBELS, not linear amplitude (Praat's
//! formulation — a linear cosine leaves voices only ~17 dB down one octave
//! from the edge, and listeners can track them), and the band spans the full
//! audible range so the edges land where the ear is least sensitive — a top
//! edge near 5 kHz would wrap right at peak hearing sensitivity.
//!
//!   cargo run -p shepard --release                        # play it, rising
//!   cargo run -p shepard --release -- --down              # fall forever instead
//!   cargo run -p shepard --release -- --wav ../slides/assets   # render shepard.wav
//!
//! Live keys:  SPACE reverse direction   +/- speed   q quit
//!
//! Same rules as every demo in this talk: the audio callback owns plain
//! arrays, reads two atomics, and never allocates or locks.

use std::f32::consts::TAU;
use std::io::{stdout, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

/// Ten voices spanning ten octaves — adjacent voices are always exactly one
/// octave apart (the classic Shepard spacing), and the band covers the whole
/// audible range so both edges sit where hearing is dull.
const VOICES: usize = 10;
const F_LOW: f32 = 20.0; // band: 20 Hz .. 20 * 2^10 = 20480 Hz
const DEPTH_DB: f32 = 70.0; // window floor at the band edges — "subthreshold"

/// Each voice is a small harmonic stack: fundamental + 3rd + 5th harmonic,
/// 1/n amplitude — odd harmonics only, because even ones land exactly on the
/// next voice's fundamental. Entries are (multiple, amplitude, log2(multiple)).
const HARMONICS: [(f32, f32, f32); 3] = [
    (1.0, 1.0, 0.0),
    (3.0, 1.0 / 3.0, 1.584_962_5),
    (5.0, 1.0 / 5.0, 2.321_928_1),
];

// ---- the control knobs, shared main-thread -> audio-thread (lock-free) ----
static RISING: AtomicBool = AtomicBool::new(true);
static OCT_PER_SEC_CENTI: AtomicU32 = AtomicU32::new(50); // glide speed, 0.50 oct/s

struct Args {
    amp: f32,
    secs: f32,
    wav: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { amp: 0.7, secs: 30.0, wav: None };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--down" => RISING.store(false, Relaxed),
            "--speed" => {
                if let Some(s) = it.next().and_then(|v| v.parse::<f32>().ok()) {
                    OCT_PER_SEC_CENTI.store((s.clamp(0.1, 3.0) * 100.0) as u32, Relaxed);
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

/// The loudness window: a raised cosine over band position `u`, applied to
/// LEVEL IN DECIBELS — 0 dB mid-band, −DEPTH_DB at both edges. In dB the
/// curve is flat near the edges, so a voice spends a long stretch buried
/// (−63 dB one octave in) before it wraps; that silence hides the seam.
#[inline]
fn window_gain(u: f32) -> f32 {
    if u >= 1.0 {
        return 0.0; // a harmonic pushed past the band top is silent, not wrapped
    }
    let bell = 0.5 - 0.5 * (TAU * u).cos(); // 0 at edges, 1 mid-band
    10.0f32.powf(DEPTH_DB * (bell - 1.0) / 20.0)
}

/// One voice, one sample. `u` is the voice's position in the band, 0..1:
/// frequency is F_LOW * 2^(VOICES·u). Every partial — fundamental and
/// harmonics — is weighted by the window at ITS OWN band position, so the
/// spectral envelope stays fixed in frequency (Shepard's rule) and harmonics
/// fade away before they reach the band top. Frequency and loudness both
/// derive from the same `u`, so they can never drift out of sync.
#[inline]
fn voice_sample(phase: &mut f32, u: f32, sr: f32) -> f32 {
    let freq = F_LOW * (VOICES as f32 * u).exp2();
    *phase += TAU * freq / sr;
    if *phase >= TAU {
        *phase -= TAU;
    }
    let mut v = 0.0;
    for (mult, roll, log2n) in HARMONICS {
        let gain = roll * window_gain(u + log2n / VOICES as f32);
        v += (*phase * mult).sin() * gain;
    }
    v
}

/// Worst-case sum of the window gains over all voice spacings — the constant
/// that normalizes total output level (the dB-domain windows no longer sum to
/// a closed-form value the way linear ones do).
fn peak_window_sum() -> f32 {
    let mut peak = 0.0f32;
    for step in 0..1024 {
        let phi = step as f32 / 1024.0;
        let sum: f32 = (0..VOICES)
            .map(|i| {
                let u = wrap01(phi + i as f32 / VOICES as f32);
                HARMONICS
                    .iter()
                    .map(|&(_, roll, log2n)| roll * window_gain(u + log2n / VOICES as f32))
                    .sum::<f32>()
            })
            .sum();
        peak = peak.max(sum);
    }
    peak
}

/// Advance a band position by `du`, wrapping in 0..1 (both directions).
#[inline]
fn wrap01(u: f32) -> f32 {
    if u >= 1.0 {
        u - 1.0
    } else if u < 0.0 {
        u + 1.0
    } else {
        u
    }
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
    let scale = args.amp / peak_window_sum();

    // state owned by the callback — plain arrays, no allocation, no lock
    let mut phases = [0.0f32; VOICES];
    let mut positions = [0.0f32; VOICES];
    for (i, u) in positions.iter_mut().enumerate() {
        *u = i as f32 / VOICES as f32;
    }

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            // read the knobs ONCE per buffer
            let oct_per_sec = OCT_PER_SEC_CENTI.load(Relaxed) as f32 / 100.0;
            let mut du = oct_per_sec / VOICES as f32 / sr;
            if !RISING.load(Relaxed) {
                du = -du;
            }
            for frame in data.chunks_mut(channels.max(1)) {
                let mut v = 0.0;
                for i in 0..VOICES {
                    positions[i] = wrap01(positions[i] + du);
                    v += voice_sample(&mut phases[i], positions[i], sr);
                }
                v *= scale;
                for s in frame {
                    *s = v;
                }
            }
        },
        |e| eprintln!("stream error: {e}"),
        None,
    )?;
    stream.play()?;

    println!(
        "shepard · {VOICES} voices · {F_LOW:.0} Hz .. {:.0} Hz · {sr:.0} Hz sample rate · {channels} ch",
        F_LOW * (VOICES as f32).exp2()
    );

    if stdout().is_terminal() && std::io::stdin().is_terminal() {
        interactive()?;
    } else {
        println!("(no TTY — playing {:.0}s)", args.secs);
        std::thread::sleep(Duration::from_secs_f32(args.secs));
    }
    Ok(())
}

fn interactive() -> Result<(), Box<dyn std::error::Error>> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

    enable_raw_mode()?;
    print!("\r\nSPACE reverse direction   +/- speed   q quit\r\n");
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
                        let now = !RISING.load(Relaxed);
                        RISING.store(now, Relaxed);
                    }
                    KeyCode::Char('+') | KeyCode::Char('=') | KeyCode::Up => bump(true),
                    KeyCode::Char('-') | KeyCode::Char('_') | KeyCode::Down => bump(false),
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

fn bump(up: bool) {
    let cur = OCT_PER_SEC_CENTI.load(Relaxed);
    let next = if up { (cur + 10).min(300) } else { cur.saturating_sub(10).max(10) };
    OCT_PER_SEC_CENTI.store(next, Relaxed);
}

fn status() {
    print!(
        "\r  direction: {:<7}   speed: {:.1} oct/s          ",
        if RISING.load(Relaxed) { "RISING" } else { "falling" },
        OCT_PER_SEC_CENTI.load(Relaxed) as f32 / 100.0
    );
    stdout().flush().ok();
}

/// Render `shepard.wav` for the bonus slide — the same synth, offline.
fn render_wav(dir: &str, args: &Args) {
    const SR: u32 = 48_000;
    let oct_per_sec = OCT_PER_SEC_CENTI.load(Relaxed) as f32 / 100.0;
    let mut du = oct_per_sec / VOICES as f32 / SR as f32;
    if !RISING.load(Relaxed) {
        du = -du;
    }

    let mut phases = [0.0f32; VOICES];
    let mut positions = [0.0f32; VOICES];
    for (i, u) in positions.iter_mut().enumerate() {
        *u = i as f32 / VOICES as f32;
    }

    let scale = args.amp / peak_window_sum();
    let n = (SR as f32 * args.secs) as usize;
    let fade = 0.05 * SR as f32; // 50 ms edges, so the file itself never clicks
    let mut sig = Vec::with_capacity(n);
    for i in 0..n {
        let mut v = 0.0;
        for j in 0..VOICES {
            positions[j] = wrap01(positions[j] + du);
            v += voice_sample(&mut phases[j], positions[j], SR as f32);
        }
        let env = (i as f32 / fade).min((n - i) as f32 / fade).clamp(0.0, 1.0);
        sig.push(v * scale * env);
    }

    let d = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&d).ok();
    let path = d.join("shepard.wav");
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SR,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&path, spec).expect("wav");
    for &s in &sig {
        w.write_sample((s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16).unwrap();
    }
    w.finalize().unwrap();
    println!("wrote {} ({:.0}s, {} oct/s)", path.display(), args.secs, oct_per_sec);
}
