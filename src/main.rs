//! Johnny Castaway Reborn — an open-source engine for the classic
//! `Johnny Castaway` screensaver by Dynamix / Sierra (1992), written in Rust.
//!
//! The engine reads the original data files (`RESOURCE.MAP`, `RESOURCE.001`
//! and the `soundN.wav` samples), interprets the TTM/ADS scripts they contain
//! and renders the island and its scenes at 640x480 with SDL2.

mod ads;
mod bench;
mod calcpath;
mod config;
mod data;
mod dump;
#[cfg(feature = "embed")]
mod embedded;
mod events;
mod graphics;
mod island;
mod resource;
mod sound;
mod story;
mod ttm;
mod uncompress;
mod utils;

mod walk;

use std::path::PathBuf;

use ads::AdsRuntime;
use graphics::Gfx;
use resource::Resources;
use sound::Sound;
use utils::{debug_msg, fatal_error};

/// What the user asked the engine to do.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    PlayAll,
    Dump,
    Bench,
    Ttm,
    Ads,
}

struct Options {
    mode: Mode,
    windowed: bool,
    sound_disabled: bool,
    debug: bool,
    /// `raw` / `JC_RAW=1`: keep the reference engine's glitches.
    raw: bool,
    island: bool,
    hotkeys: bool,
    data_dir: Option<String>,
    args: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            mode: Mode::PlayAll,
            windowed: false,
            sound_disabled: false,
            debug: false,
            raw: false,
            island: false,
            hotkeys: false,
            data_dir: None,
            args: Vec::new(),
        }
    }
}

fn usage() -> ! {
    println!();
    println!(" Usage :");
    println!("         jc_reborn");
    println!("         jc_reborn help");
    println!("         jc_reborn version");
    println!("         jc_reborn dump");
    println!("         jc_reborn [<options>] bench");
    println!("         jc_reborn [<options>] ttm <TTM name>");
    println!("         jc_reborn [<options>] ads <ADS name> <ADS tag no>");
    println!();
    println!(" Available options are:");
    println!("         window                - play in windowed mode");
    println!("         nosound               - quiet mode");
    println!("         island                - display the island as background for ADS play");
    println!("         debug                 - print some debug info on stdout");
    println!("         hotkeys               - enable hot keys");
    println!(
        "         -d, --data-dir <dir>  - directory holding RESOURCE.MAP (default: ./resources)"
    );
    println!();
    println!(" While-playing hot-keys (if enabled):");
    println!("         Esc        - Terminate immediately");
    println!("         Alt+Return - Toggle full screen / windowed mode");
    println!("         Space      - Toggle pause / unpause");
    println!("         m          - Toggle fast forward");
    println!();
    std::process::exit(1);
}

fn version() {
    println!();
    println!("  Johnny Castaway Reborn -- a Rust engine for the classic");
    println!("  Johnny Castaway screensaver by Dynamo/Dynamix & Sierra (1992).");
    println!("  Based on 'Johnny Reborn' by Jeremie Guillaume (GPL-3.0).");
    let data = if cfg!(feature = "embed") {
        "game data compiled into this binary"
    } else {
        "game data read from the data directory"
    };
    println!("  Rust port, {data}.");
    println!();
}

/// Parses the command line, mirroring the original `jc_reborn` command set.
fn parse_args(args: impl Iterator<Item = String>) -> Options {
    let mut options = Options::default();
    let mut expected_args = 0;
    let mut pending_data_dir = false;

    for arg in args {
        if pending_data_dir {
            options.data_dir = Some(arg);
            pending_data_dir = false;
            continue;
        }

        if expected_args > 0 {
            options.args.push(arg);
            expected_args -= 1;
            continue;
        }

        match arg.as_str() {
            "help" | "--help" | "-h" => usage(),
            "version" | "--version" | "-V" => {
                version();
                std::process::exit(0);
            }
            "dump" => options.mode = Mode::Dump,
            "bench" => options.mode = Mode::Bench,
            "ttm" => {
                options.mode = Mode::Ttm;
                expected_args = 1;
            }
            "ads" => {
                options.mode = Mode::Ads;
                expected_args = 2;
            }
            "window" => options.windowed = true,
            "nosound" => options.sound_disabled = true,
            "island" => options.island = true,
            "debug" => options.debug = true,
            "raw" => options.raw = true,
            "hotkeys" => options.hotkeys = true,
            "-d" | "--data-dir" => pending_data_dir = true,
            _ => eprintln!("Unknown argument: {arg}"),
        }
    }

    if pending_data_dir {
        fatal_error!("--data-dir needs a directory argument");
    }

    if expected_args > 0 {
        usage();
    }

    options
}

/// Locates the game data: `--data-dir`, then `JC_DATA_DIR`, then
/// `./resources`, then the current directory.
/// True when the game data should come from the binary itself: built with the
/// `embed` feature, and the user asked for no particular directory.
fn prefer_embedded(explicit: Option<&str>) -> bool {
    if !cfg!(feature = "embed") || explicit.is_some() {
        return false;
    }
    !std::env::var("JC_DATA_DIR")
        .map(|dir| !dir.is_empty())
        .unwrap_or(false)
}

fn resolve_data_dir(explicit: Option<&str>) -> PathBuf {
    if let Some(dir) = explicit {
        return PathBuf::from(dir);
    }

    if let Ok(dir) = std::env::var("JC_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }

    let bundled = PathBuf::from("resources");
    if bundled.join("RESOURCE.MAP").is_file() {
        return bundled;
    }

    PathBuf::from(".")
}

/// `JC_ISLAND_POS=x,y` pins the island for testing: it makes a single scene run
/// as if the story had picked a scene with that placement (the scene's sprites
/// and the island template are drawn at that offset).
fn apply_island_pos(runtime: &mut AdsRuntime) -> bool {
    let pos = match std::env::var("JC_ISLAND_POS") {
        Ok(pos) => pos,
        Err(_) => return false,
    };
    let (x, y) = match pos.split_once(',') {
        Some((x, y)) => (x.trim().parse::<i32>(), y.trim().parse::<i32>()),
        None => return false,
    };
    match (x, y) {
        (Ok(x), Ok(y)) => {
            runtime.island.x_pos = x;
            runtime.island.y_pos = y;
            runtime.ttm_dx = x;
            runtime.ttm_dy = y;
            true
        }
        _ => false,
    }
}

fn main() {
    let mut options = parse_args(std::env::args().skip(1));

    if std::env::var("JC_RAW").map(|v| v == "1").unwrap_or(false) {
        options.raw = true;
    }

    if options.debug {
        utils::set_debug_mode(true);
    }

    // An explicit directory always wins; otherwise a binary built with the
    // `embed` feature carries the data it needs.
    let embedded = prefer_embedded(options.data_dir.as_deref());
    let data_dir = resolve_data_dir(options.data_dir.as_deref());

    if !embedded && !data_dir.join("RESOURCE.MAP").is_file() {
        fatal_error!(
            "Resources map file not found: {} (use --data-dir or JC_DATA_DIR)",
            data_dir.display()
        );
    }

    debug_msg!(
        "Data files: {}",
        if embedded {
            "compiled in".to_owned()
        } else {
            data_dir.display().to_string()
        }
    );

    let resources = Resources::load_embedded_or_not(&data_dir, embedded);

    match options.mode {
        Mode::Dump => {
            utils::set_debug_mode(true);
            dump::all(&resources);
        }

        Mode::PlayAll => {
            let mut gfx = {
                let mut gfx = Gfx::init(options.windowed, resources.palette());
                gfx.raw_fidelity = options.raw;
                gfx
            };
            gfx.events.hotkeys = options.hotkeys;
            let mut sound = Sound::new(options.sound_disabled);
            sound.init(gfx.sdl(), &data_dir);
            let mut runtime = AdsRuntime::new();

            story::play_story(&mut gfx, &mut runtime, &resources, &mut sound);
        }

        Mode::Bench => {
            let mut gfx = {
                let mut gfx = Gfx::init(options.windowed, resources.palette());
                gfx.raw_fidelity = options.raw;
                gfx
            };
            gfx.events.hotkeys = options.hotkeys;
            ads::ads_play_bench(&mut gfx, &resources);
        }

        Mode::Ttm => {
            let name = match options.args.first() {
                Some(name) => name.clone(),
                None => usage(),
            };

            let mut gfx = {
                let mut gfx = Gfx::init(options.windowed, resources.palette());
                gfx.raw_fidelity = options.raw;
                gfx
            };
            gfx.events.hotkeys = options.hotkeys;
            let mut sound = Sound::new(options.sound_disabled);
            sound.init(gfx.sdl(), &data_dir);
            let mut runtime = AdsRuntime::new();
            apply_island_pos(&mut runtime);

            ads::ads_play_single_ttm(&mut gfx, &mut runtime, &resources, &mut sound, &name);
        }

        Mode::Ads => {
            if options.args.len() < 2 {
                usage();
            }

            let name = options.args[0].clone();
            let tag = match options.args[1].parse::<u16>() {
                Ok(tag) => tag,
                Err(_) => fatal_error!("'{}' is not a valid ADS tag number", options.args[1]),
            };

            let mut gfx = {
                let mut gfx = Gfx::init(options.windowed, resources.palette());
                gfx.raw_fidelity = options.raw;
                gfx
            };
            gfx.events.hotkeys = options.hotkeys;
            let mut sound = Sound::new(options.sound_disabled);
            sound.init(gfx.sdl(), &data_dir);
            let mut runtime = AdsRuntime::new();

            if options.island {
                apply_island_pos(&mut runtime);
                ads::ads_init_island(&mut gfx, &mut runtime, &resources);
            } else {
                ads::ads_no_island(&mut gfx);
            }

            ads::ads_play(&mut gfx, &mut runtime, &resources, &mut sound, &name, tag);
        }
    }
}
