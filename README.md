# You are not allowed to wait

Slides and runnable demos from a short talk on **real-time audio in Rust**, given at the
Mumbai Rust Meetup.

The audio callback runs on a thread with a hard deadline: a few milliseconds to fill the next
buffer, every buffer, forever. Miss it once and everybody hears it. That single constraint
outlaws most of what we normally reach for — allocating, locking, logging, touching the disk —
and the talk walks through the four mistakes it took to learn that, with demos you can hear.

## Slides

Open [`slides/index.html`](slides/index.html) in a browser. No build step, no server — it is
plain HTML/CSS/JS.

```sh
open slides/index.html          # macOS
xdg-open slides/index.html      # Linux
```

Keys: **→ / space** next · **←** back · **f** fullscreen · **o** overview · **d** dark mode ·
**Home / End** first / last. 23 slides, plus three bonus slides at the end.

Two slides embed media from `slides/assets/`, and the web fonts load from Google Fonts — with
no network the deck still works, just with fallback typefaces.

## Demos

A cargo workspace in [`demos/`](demos/), one crate per demo, each independent — no path
dependencies, so any crate builds and runs on its own. See [`demos/README.md`](demos/README.md)
for the full notes on each.

```sh
cd demos
cargo build --workspace
```

| Crate                                   | What you hear (or see)                                                                                                                                |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`rt-alloc-gate`](demos/rt-alloc-gate/) | A counting `#[global_allocator]` plus a test that fails if the render loop allocates. `cargo test -p rt-alloc-gate --features sabotage` turns it red. |
| [`deadline-sine`](demos/deadline-sine/) | A 440 Hz sine that drops whole buffers on command — a missed deadline, live.                                                                          |
| [`comb-filter`](demos/comb-filter/)     | White noise plus a copy of itself delayed ~1 ms: a delay _is_ a filter.                                                                               |
| [`the-click`](demos/the-click/)         | Renders the clean and glitched WAVs used in the cold open.                                                                                            |
| [`shepard`](demos/shepard/)             | Bonus: a Shepard–Risset glissando, a sound that rises forever.                                                                                        |

The audio demos use [cpal](https://github.com/RustAudio/cpal) and assume an **f32** output
device (the macOS default); they print the negotiated format and fail loudly if it isn't. The
interactive ones share the same keys: **SPACE** toggle · **+/-** adjust · **q** quit.

Each demo also has a `--wav` mode that renders its sound to a file instead of playing it —
handy on a stage where the audio output is not to be trusted:

```sh
cargo run -p shepard --release -- --wav ../slides/assets
```

## Layout

```
slides/     the deck — index.html, theme/deck CSS & JS, assets/
demos/      cargo workspace, one crate per demo
```
