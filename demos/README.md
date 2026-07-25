# Talk demos — "You are not allowed to wait"

A cargo workspace, one crate per demo. Each crate is **independent** — there are no path
dependencies between them, so any crate builds and runs on its own.

```
cargo build --workspace        # build everything
cargo test  --workspace        # runs the gate test
```

| Crate | Demo | Slide / script | Needs |
|-------|------|----------------|-------|
| [`rt-alloc-gate`](rt-alloc-gate/) | **2** — a test that fails if the audio callback allocates | 14 · §11 | std only |
| [`deadline-sine`](deadline-sine/) | **5** — hear a missed deadline, live | 5–6 · §5 | cpal, crossterm, hound |
| [`comb-filter`](comb-filter/) | **4** — a delay *is* a filter | 17 · §14 | cpal, crossterm, hound |
| [`the-click`](the-click/) | **1** — render the cold-open WAVs | 1 · §1 | hound |
| [`shepard`](shepard/) | **bonus C** — a sound that rises forever | 21 · §bx | cpal, crossterm, hound |

> Demo 3 (the parametric-EQ sweep) is an existing external project at
> `~/Code/daw/parametric-eq` — not part of this workspace.

---

## rt-alloc-gate — the live `cargo test` (demo 2)

The centerpiece. A counting `#[global_allocator]` + one test that asserts the render loop
allocates nothing.

```sh
cargo test  -p rt-alloc-gate                     # GREEN
cargo test  -p rt-alloc-gate --features sabotage # RED — "allocated 64 time(s)"
cargo run   -p rt-alloc-gate                     # prints PASS (no test harness)
cargo run   -p rt-alloc-gate --features sabotage # prints FAIL
```

**On stage:** `cargo test` → green → paste `let scratch = vec![0.0f32; 128];` into `render()`
in `src/lib.rs` → red → delete → green. (`--features sabotage` does the same without editing,
as a reliable fallback.)

> Note: `Vec::new()` does **not** allocate — an empty Vec allocates nothing until the first
> push. The sabotage must be a sized `vec![...]`. This is itself a good talk aside.

## deadline-sine — hear a missed deadline (demo 5)

Plays 440 Hz. Drop whole buffers on command → the tone crackles. The contrast (clean → toggle
→ crackle → toggle → clean) is the point.

```sh
cargo run -p deadline-sine --release                          # random drops, off until you toggle
cargo run -p deadline-sine --release -- --mode periodic --per-sec 1
cargo run -p deadline-sine --release -- --wav ../slides/assets  # render clean/glitch WAVs
```

Live keys: **SPACE** toggle dropping · **+/-** adjust rate · **q** quit.
The audio callback only reads atomics — no alloc, no lock — so the demo obeys the talk's rules.

## comb-filter — a delay is a filter (demo 4)

White noise + a copy of itself delayed ~1 ms → a metallic, pitched tone.

```sh
cargo run -p comb-filter --release                       # SPACE toggle comb, +/- delay (pitch)
cargo run -p comb-filter --release -- --wav ../slides/assets
```

## the-click — the cold-open WAVs (demo 1)

```sh
cargo run -p the-click -- ../slides/assets   # writes clean.wav + glitch.wav
```

## shepard — a sound that rises forever (bonus C)

The Shepard–Risset glissando: ten voices, each exactly one octave above the next, all
gliding upward across the whole audible band (20 Hz–20 kHz). Each voice is a small
harmonic stack (fundamental + 3rd + 5th, odd only — even harmonics would land on the
next voice's fundamental), which gives the ear a stronger pitch to follow than bare sines. A raised-cosine window shapes
each voice's **level in dB** (0 dB mid-band → −70 dB at the edges, Praat's formulation), so
a voice is buried long before it wraps from top to bottom — the rise never ends, and never
gets higher. (A cosine on *linear* amplitude leaves voices only ~17 dB down an octave from
the edge, and the ear tracks them in and out — that's the audible-trick failure mode.)

```sh
cargo run -p shepard --release                             # SPACE reverse, +/- speed, q quit
cargo run -p shepard --release -- --down                   # fall forever instead
cargo run -p shepard --release -- --wav ../slides/assets   # render shepard.wav (bonus slide)
```

---

## Rehearsal notes

- **Pre-render every clip; never synthesize live** on stage — the `--wav` modes exist for this.
- **Screen-record each live run** as a fallback video (especially `rt-alloc-gate`).
- **Confirm the OS audio output device on stage** after HDMI — it silently steals the output.
- The audio demos assume an **f32** output device (macOS default). They print the format and
  error clearly if it isn't.
