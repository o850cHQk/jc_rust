//! Build script: with the `embed` feature on, lists the sound samples present in
//! `resources/` so that `src/embedded.rs` can compile them in.
//!
//! The list is generated rather than hardcoded because the sample set is not
//! fixed: the usual data set has 23 files (no `sound11.wav` or `sound13.wav`),
//! but other copies of the game ship different ones.

use std::env;
use std::fs;
use std::path::Path;

/// Samples the engine can play (`NUM_OF_SOUNDS` in `src/sound.rs`).
const NUM_OF_SOUNDS: usize = 25;

/// Windows builds link SDL2 statically, and a static SDL2 needs the Win32
/// libraries it uses named explicitly — a DLL build records them itself, which
/// is why `sdl2-sys` leaves this to the application.
fn link_windows_system_libs() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    for lib in [
        "user32", "gdi32", "winmm", "imm32", "ole32", "oleaut32", "uuid", "advapi32", "shell32",
        "setupapi", "version", "shlwapi", "ws2_32", "bcrypt", "dinput8", "dxguid", "userenv",
    ] {
        // Appended after the static archives: `rustc-link-lib` would put
        // them before them, where nothing yet needs the symbols and the
        // linker drops them again.
        println!("cargo:rustc-link-arg=-l{lib}");
    }
}

fn main() {
    link_windows_system_libs();

    if env::var_os("CARGO_FEATURE_EMBED").is_none() {
        return;
    }

    let dir = Path::new("resources");
    println!("cargo:rerun-if-changed=resources");

    for name in ["RESOURCE.MAP", "RESOURCE.001"] {
        if !dir.join(name).is_file() {
            panic!(
                "the `embed` feature compiles the game data into the binary, but \
                 resources/{name} is missing: copy RESOURCE.MAP and RESOURCE.001 \
                 into resources/ first, or build without `--features embed`"
            );
        }
    }

    let present: Vec<String> = (0..NUM_OF_SOUNDS)
        .filter(|index| dir.join(format!("sound{index}.wav")).is_file())
        .map(|index| index.to_string())
        .collect();

    let generated = format!("sounds!({})\n", present.join(", "));
    let out = Path::new(&env::var("OUT_DIR").expect("OUT_DIR")).join("embedded_sounds.rs");
    fs::write(&out, generated).expect("write embedded_sounds.rs");
}
