# Johnny Castaway Reborn (Rust)

An open-source engine for the classic **Johnny Castaway** screensaver, which
Dynamix wrote for Windows 3.x and Sierra published in 1992.

This is a port to Rust of [Johnny Reborn](https://github.com/jno6809/jc_reborn)
by Jérémie Guillaume, which reproduces the behaviour of the original
Screen Antics engine: it reads the original data files, interprets the TTM
(scene) and ADS (sequence) scripts stored inside them, and plays Johnny's life
on his island.

The rendering pipeline is the same as the original engine's: a 640x480,
16-colour, layered software rasteriser drawn with SDL2.

## What you need

* Rust (2021 edition, 1.75 or newer) and Cargo.
- SDL2 development files (`libsdl2-dev`, `sdl2` on most distributions). The
  `sdl2` crate links against the system SDL2; SDL2-compatible shims such as
  `sdl2-compat` (SDL3) work too.
* The original data files, which are **not** part of this repository because
  they are Sierra's copyrighted artwork:

  | File | Size (bytes) | MD5 |
  | --- | --- | --- |
  | `RESOURCE.MAP` | 1461 | `8bb6c99e9129806b5089a39d24228a36` |
  | `RESOURCE.001` | 1175645 | `374e6d05c5e0acd88fb5af748948c899` |
  | `sound0.wav` … `sound24.wav` | – | see the upstream [README](https://github.com/jno6809/jc_reborn#how-to-install) |

  Put them in the `resources/` directory of this project (that is where the
  engine looks by default), or point the engine elsewhere with `--data-dir`
  or `JC_DATA_DIR`.

  The sound samples can be obtained from the
  [JCOS project](https://github.com/nivs1978/Johnny-Castaway-Open-Source/tree/master/JCOS/Resources).
  Sounds are optional; without them the engine runs silently.

## Build and run

```sh
cargo build --release
./target/release/jc_reborn
```

By default the engine runs full screen and plays the story in an endless loop,
as the original screen saver did.

```sh
jc_reborn                                  # play the whole story, full screen
jc_reborn help                             # usage
jc_reborn window                           # play in a window
jc_reborn [options] ttm <TTM name>         # play one scene, e.g. WOULDBE.TTM
jc_reborn [options] ads <ADS name> <tag>   # play one sequence, e.g. STAND.ADS 1
jc_reborn [options] dump                   # dump all resources as XPM/text
jc_reborn [options] bench                  # rendering benchmark
```

Options:

| Option | Meaning |
| --- | --- |
| `window` | play in a window instead of full screen |
| `nosound` | do not initialise audio |
| `island` | draw the island background when playing an ADS |
| `debug` | print the scripts as they are interpreted |
| `hotkeys` | enable the hot keys below |
| `-d`, `--data-dir <dir>` | directory holding `RESOURCE.MAP` (default `resources/`, then `.`) |

Hot keys, when enabled: `Esc` quits, `Alt+Return` toggles full screen,
`Space` pauses, `Return` advances one frame while paused, `M` toggles fast
forward. Without `hotkeys`, any key press ends the screen saver — that is the
behaviour of the original.

If you want a single file with nothing beside it, build with the `embed`
feature.  It compiles `resources/` into the binary, so the result runs from any
directory on any machine:

```sh
cargo build --release --features embed
cp target/release/jc_reborn ~/bin/jc_selfcontained
```

The result is about 2 MB instead of 630 KB, and it contains Sierra's data, so
keep it to yourself rather than passing it around.  An explicit `--data-dir` or
`JC_DATA_DIR` still wins over the compiled-in copy, which is handy when
comparing against the reference engine.  Building with `--features embed`
requires the data files to be in `resources/` at build time; without the
feature they are only needed at run time.

### Windows

The port cross-compiles from Linux with the mingw-w64 toolchain, and builds
natively on Windows with mingw as well:

```sh
sudo pacman -S mingw-w64-gcc ninja           # the mingw cross toolchain
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu --features embed
```

That gives `target/x86_64-pc-windows-gnu/release/jc_reborn.exe`, about 5.6 MB:
SDL2 is compiled from its own sources and linked statically, and `--features
embed` puts the game data inside, so one `.exe` runs on any 64-bit Windows 10 or
later with nothing beside it.  Only the Win32 system libraries are imported —
no `SDL2.dll`, no runtime to install.

Two notes: it is a console program, so double-clicking it opens a console window
(run it from a terminal, or add `-C link-arg=-mwindows` and lose the messages);
and the bundled SDL2 sources are older C, so `.cargo/config.toml` sets
`-std=gnu11` and a CMake policy floor for them.  32-bit Windows and the MSVC
toolchain are untested.

## How faithful is it?

The port follows the C source module by module, including its quirks: the
`+2` rounding of `COPY_ZONE_TO_BG`, the 16-bit wrap-around of sprite
coordinates (`65534` means `-2`), the colour indices above the 16-colour
palette that some scripts pass (`SET_COLORS 207 207` in `SASKDATE.TTM`, which
the original resolves by reading past its palette table into zeroed memory and
painting black), the `(min+max)/2` guess for `TIMER`, the "purge" tag-rewind,
the scene loop that re-rolls `6 + rand() % 14` on every iteration, the weighted
random choice of scenes, and the story's one-day-per-calendar-day progression
(kept in `~/.jc_reborn`, the same file and format as the original engine, so
both engines share it).

Two deliberate differences:

* Coordinates, palettes and layers are handled directly instead of through
  SDL surfaces, which keeps the original's pixel-exact behaviour while making
  the compositor easy to reason about. The finished frame is blitted to the
  SDL window once per tick.
* SDL events are polled through `SDL_PollEvent` rather than through the
  `sdl2` crate's typed event enum, because builds linked against
  `sdl2-compat` (SDL3) deliver event types the SDL2 bindings cannot represent
  and would panic on.

### Rendering fixes for the scene backdrops

The reference engine has two backdrop bugs that are visible in play, and both
come from the way the island screens are stored.  `ISLETEMP.SCR` and
`ISLAND2.SCR` — the backdrop of 38 of the 41 scenes — are only 640x350, not
640x480, and they are the island's *local* view with the island baked into
them.  The reference pastes them at the screen origin and lets the rest of the
screen keep whatever was there before, which means:

* the bottom 130 rows are left black (or holding a stale frame) instead of sea;
* whenever the story places the island away from its default position — the
  random placement in `story_calculate_island_from_scene()` — the scene's
  sprites are drawn at that offset while the island baked into the screen is
  not, so Johnny walks and sits on open water.

This port draws those two screens at the scene's offset over the sea instead,
so the island baked into them lands exactly where the sprites go, and no band
is left uncovered.  Full-size screens (the ocean, night, beach and intro
screens) and the black cut-outs (`JOFFICE.SCR`, `THEEND.SCR`) still replace the
backdrop exactly as the reference does.

`jc_reborn raw` — or `JC_RAW=1` — restores the reference behaviour verbatim;
`tools/compare.sh` uses it, so the frame-by-frame comparison below still holds
bit for bit.

### How it was verified

Against a build of the original C engine, using two harnesses on the reference
side only (a fixed RNG seed, and a per-frame hash of the presented image):

* `jc_reborn dump` output is **byte-identical** for every resource: 2,392 BMP
  images, 10 screens, 10 ADS and 41 TTM disassemblies. That covers map
  parsing, RLE and LZW decompression and tag bookmarking for the whole data
  set.
* Rendering was compared frame by frame: with a matched seed, both engines hash
  the visible 640x480 image of every presented frame and the sequences must be
  identical. All 228 frames of `ttm WOULDBE.TTM` match pixel for pixel, as does
  a 401-frame `story` run — intro, island placement, walks, scene scheduling
  and the fade-out wipes — under both the `dummy` and the `offscreen` SDL video
  drivers. `tools/compare.sh` runs the same comparison over every TTM and ADS
  in the data set.

Run the comparison yourself with `tools/compare.sh` (see its header for the
environment variables); `JC_FRAME_HASH=1` makes the engine print
`FRAME <n> <hash>` lines, and `JC_DET_SEED` pins the random scene selection so
two builds can be compared.

## Layout

```
src/
  main.rs        command line, data directory, dispatch
  resource.rs    RESOURCE.MAP / RESOURCE.001 parsing
  uncompress.rs  RLE and LZW decoders
  graphics.rs    palettes, layers, clipping, sprites, wipes, SDL output
  events.rs      event polling and tick pacing
  ttm.rs         TTM script interpreter (scenes)
  ads.rs         ADS script interpreter and scene scheduler
  island.rs      island, raft, clouds, waves, holiday decoration
  walk.rs        Johnny's walk animation
  calcpath.rs    path finding across the six walk spots
  story.rs       the eleven-day story
  config.rs      ~/.jc_reborn
  sound.rs       sample playback
  dump.rs        resource dump tool
  bench.rs       rendering benchmark
  data/          tables not stored in RESOURCE.001 (walk frames, story scenes)
tools/
  gen_data.py    regenerates src/data/*.rs from the C headers
  compare.sh     frame-by-frame comparison against a reference build
```

## Licence

GPL-3.0-or-later, like the original. See `LICENSE`.
Johnny Castaway is a trademark of its respective owners; the game data is not
distributed here.
