//! `dump`: writes the game data as XPM images and disassembled scripts, so
//! the resources can be inspected without running the engine.
//!
//! Ported from `dump.c`.  The output is intentionally identical to the
//! original tool, which makes it easy to compare two builds.

use std::fs::File;
use std::io::Write;

use crate::resource::{AdsResource, BmpResource, PalResource, Resources, ScrResource, TtmResource};
use crate::utils::{fatal_error, peek_u16, peek_u16_block};

const DUMP_DIR: &str = "./dump";
const DUMP_ADS_DIR: &str = "ADS";
const DUMP_BMP_DIR: &str = "BMP";
const DUMP_SCR_DIR: &str = "SCR";
const DUMP_TTM_DIR: &str = "TTM";

fn safe_mkdir(dirname: &str) -> std::path::PathBuf {
    let path = std::path::PathBuf::from(dirname);

    if path.exists() {
        fatal_error!("directory {} already exists", dirname);
    }

    if let Err(error) = std::fs::create_dir_all(&path) {
        fatal_error!("couldn't create directory {}: {}", dirname, error);
    }

    path
}

fn create_dump_dirs() {
    safe_mkdir(DUMP_DIR);

    for subdir in [DUMP_ADS_DIR, DUMP_BMP_DIR, DUMP_SCR_DIR, DUMP_TTM_DIR] {
        let path = format!("{DUMP_DIR}/{subdir}");
        safe_mkdir(&path);
    }
}

fn dump_bmp(bmp: &BmpResource, pal: &PalResource) {
    println!(
        "---- Dumping BMP : {} ({} images) ",
        bmp.res_name, bmp.num_images
    );

    let mut data = 0usize;
    let pixels = &bmp.uncompressed_data;

    for image in 0..bmp.num_images as usize {
        let width = bmp.widths[image];
        let height = bmp.heights[image];

        if width % 2 == 1 {
            println!("Error : can't manage odd widths");
            return;
        }

        let filename = format!("{DUMP_DIR}/{DUMP_BMP_DIR}/{}.{image:03}.xpm", bmp.res_name);
        let mut out = File::create(&filename)
            .unwrap_or_else(|_| fatal_error!("couldn't create {}", filename));

        write!(out, "/* XPM */\n").unwrap();
        write!(out, "static char * scrantic[] = {{\n").unwrap();
        write!(out, "\"{width} {height} 16 1\",\n").unwrap();

        for i in 0..16 {
            let color = pal.colors[i];
            write!(
                out,
                "\"{:x} c #{:02x}{:02x}{:02x}\",\n",
                i,
                (color.r as u16) << 2,
                (color.g as u16) << 2,
                (color.b as u16) << 2
            )
            .unwrap();
        }

        for y in 0..height as usize {
            write!(out, "\"").unwrap();

            for _ in 0..(width as usize / 2) {
                write!(out, "{:02x}", pixels[data]).unwrap();
                data += 1;
            }

            if y == height as usize - 1 {
                write!(out, "\"}}\n").unwrap();
            } else {
                write!(out, "\",\n").unwrap();
            }
        }
    }
}

fn dump_scr(scr: &ScrResource, pal: &PalResource) {
    println!("---- Dumping SCR : {}  ", scr.res_name);

    if scr.width % 2 == 1 {
        println!("Error : can't manage odd widths");
        return;
    }

    let filename = format!("{DUMP_DIR}/{DUMP_SCR_DIR}/{}.xpm", scr.res_name);
    let mut out =
        File::create(&filename).unwrap_or_else(|_| fatal_error!("couldn't create {}", filename));

    let width = scr.width as usize;
    let height = scr.height as usize;

    write!(out, "/* XPM */\n").unwrap();
    write!(out, "static char * scrantic[] = {{\n").unwrap();
    write!(out, "\"{width} {height} 16 1\",\n").unwrap();

    for i in 0..16 {
        let color = pal.colors[i];
        write!(
            out,
            "\"{:x} c #{:02x}{:02x}{:02x}\",\n",
            i,
            (color.r as u16) << 2,
            (color.g as u16) << 2,
            (color.b as u16) << 2
        )
        .unwrap();
    }

    let mut data = 0usize;

    for y in 0..height {
        write!(out, "\"").unwrap();

        for _ in 0..(width / 2) {
            write!(out, "{:02x}", scr.uncompressed_data[data]).unwrap();
            data += 1;
        }

        if y == height - 1 {
            write!(out, "\"}}\n").unwrap();
        } else {
            write!(out, "\",\n").unwrap();
        }
    }
}

fn dump_ads(ads: &AdsResource) {
    println!("---- Dumping ADS : {}  ", ads.res_name);

    let filename = format!("{DUMP_DIR}/{DUMP_ADS_DIR}/{}.txt", ads.res_name);
    let mut out =
        File::create(&filename).unwrap_or_else(|_| fatal_error!("couldn't create {}", filename));

    write!(out, "\n ======== Resources list ========\n\n").unwrap();
    for res in ads.res.iter() {
        write!(out, "{} : {}\n", res.id, res.name).unwrap();
    }

    write!(out, "\n\n ======== Tags list ========\n\n").unwrap();
    for tag in ads.tags.iter() {
        write!(out, "{} : {}\n", tag.id, tag.description).unwrap();
    }

    write!(out, "\n\n ======== ADS script ========\n").unwrap();

    let data = &ads.uncompressed_data;
    let mut offset = 0usize;

    while offset < data.len() {
        let opcode = peek_u16(data, &mut offset);

        let (name, num_args) = match opcode {
            0x1070 => ("IF_LASTPLAYED_LOCAL", 2),
            0x1330 => ("IF_UNKNOWN_1", 2),
            0x1350 => ("IF_LASTPLAYED", 2),
            0x1360 => ("IF_NOT_RUNNING", 2),
            0x1370 => ("IF_IS_RUNNING", 2),
            0x1420 => ("AND", 0),
            0x1430 => ("OR", 0),
            0x1510 => ("PLAY_SCENE", 0),
            0x1520 => ("ADD_SCENE_LOCAL", 5),
            0x2005 => ("ADD_SCENE", 4),
            0x2010 => ("STOP_SCENE", 3),
            0x2014 => ("UNKNOWN_5", 0),
            0x3010 => ("RANDOM_START", 0),
            0x3020 => ("NOP", 1),
            0x30ff => ("RANDOM_END", 0),
            0x4000 => ("UNKNOWN_6", 3),
            0xf010 => ("FADE_OUT", 0),
            0xf200 => ("GOSUB_TAG", 1),
            0xffff => ("END", 0),
            0xfff0 => ("END_IF", 0),
            _ => ("", 0),
        };

        if name.is_empty() {
            write!(out, "\n:TAG {opcode}").unwrap();
        } else {
            write!(out, "{name}").unwrap();
        }

        for _ in 0..num_args {
            write!(out, " {}", peek_u16(data, &mut offset)).unwrap();
        }

        write!(out, "\n").unwrap();

        if offset >= data.len() {
            break;
        }
    }
}

fn dump_ttm(ttm: &TtmResource) {
    println!("---- Dumping TTM : {}  ", ttm.res_name);

    let filename = format!("{DUMP_DIR}/{DUMP_TTM_DIR}/{}.txt", ttm.res_name);
    let mut out =
        File::create(&filename).unwrap_or_else(|_| fatal_error!("couldn't create {}", filename));

    write!(out, "\n ======== Tags list ========\n").unwrap();
    for tag in ttm.tags.iter() {
        write!(out, "{} : {}\n", tag.id, tag.description).unwrap();
    }

    write!(out, "\n\n ======== TTM script ========\n").unwrap();

    let data = &ttm.uncompressed_data;
    let mut offset = 0usize;
    let mut args = [0u16; 20];

    while offset < data.len() {
        let opcode = peek_u16(data, &mut offset);
        let num_args = (opcode & 0x000f) as usize;
        let mut str_arg = String::new();

        if num_args == 0x0f {
            let mut bytes = Vec::new();
            while offset < data.len() && data[offset] != 0 {
                bytes.push(data[offset]);
                offset += 1;
            }
            let len = bytes.len();
            offset += 1;
            if (len + 1) % 2 == 1 {
                offset += 1;
            }
            str_arg = String::from_utf8_lossy(&bytes).into_owned();
        } else {
            peek_u16_block(data, &mut offset, num_args, &mut args);
        }

        match opcode {
            0x001f => write!(out, "SAVE_BACKGROUND \n"),
            0x0080 => write!(out, "DRAW_BACKGROUND\n"),
            0x0110 => write!(out, "PURGE\n"),
            0x0ff0 => write!(out, "UPDATE\n"),
            0x1021 => write!(out, "SET_DELAY {}\n", args[0]),
            0x1051 => write!(out, "SET_BMP_SLOT {}\n", args[0]),
            0x1061 => write!(out, "SET_PALETTE_SLOT {}\n", args[0]),
            0x1101 => write!(out, ":LOCAL_TAG {}\n", args[0]),
            0x1111 => write!(out, "\n:TAG {}\n", args[0]),
            0x1121 => write!(out, "TTM_UNKNOWN_1 {}\n", args[0]),
            0x1201 => write!(out, "GOTO_TAG {}\n", args[0]),
            0x2002 => write!(out, "SET_COLORS {} {}\n", args[0], args[1]),
            0x2012 => write!(out, "SET_FRAME1 {} {}\n", args[0], args[1]),
            0x2022 => write!(out, "TIMER {} {}\n", args[0], args[1]),
            0x4004 => write!(
                out,
                "SET_CLIP_ZONE {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0x4110 => write!(out, "FADE_OUT \n"),
            0x4120 => write!(out, "FADE_IN \n"),
            0x4204 => write!(
                out,
                "COPY_ZONE_TO_BG {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0x4214 => write!(
                out,
                "SAVE_IMAGE1 {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa002 => write!(out, "DRAW_PIXEL {} {}\n", args[0], args[1]),
            0xa054 => write!(
                out,
                "SAVE_ZONE {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa064 => write!(
                out,
                "RESTORE_ZONE {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa0a4 => write!(
                out,
                "DRAW_LINE {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa104 => write!(
                out,
                "DRAW_RECT {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa404 => write!(
                out,
                "DRAW_CIRCLE {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa504 => write!(
                out,
                "DRAW_SPRITE {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa510 => write!(out, "DRAW_SPRITE1 \n"),
            0xa524 => write!(
                out,
                "DRAW_SPRITE_FLIP {} {} {} {}\n",
                args[0], args[1], args[2], args[3]
            ),
            0xa530 => write!(out, "DRAW_SPRITE3 \n"),
            0xa601 => write!(out, "CLEAR_SCREEN {}\n", args[0]),
            0xb606 => write!(
                out,
                "DRAW_SCREEN {} {} {} {} {} {}\n",
                args[0], args[1], args[2], args[3], args[4], args[5]
            ),
            0xc020 => write!(out, "LOAD_SAMPLE \n"),
            0xc030 => write!(out, "SELECT_SAMPLE \n"),
            0xc040 => write!(out, "DESELECT_SAMPLE \n"),
            0xc051 => write!(out, "PLAY_SAMPLE {}\n", args[0]),
            0xc060 => write!(out, "STOP_SAMPLE \n"),
            0xf01f => write!(out, "LOAD_SCREEN {}\n", str_arg),
            0xf02f => write!(out, "LOAD_IMAGE {}\n", str_arg),
            0xf05f => write!(out, "LOAD_PALETTE {}\n", str_arg),
            _ => Ok(()),
        }
        .unwrap_or_else(|error| fatal_error!("couldn't write {}: {}", filename, error));

        if offset >= data.len() {
            break;
        }
    }
}

/// `dumpAllResources()`
pub fn all(resources: &Resources) {
    create_dump_dirs();

    let pal = resources.palette();

    for scr in resources.scr.iter() {
        dump_scr(scr, pal);
    }

    for bmp in resources.bmp.iter() {
        dump_bmp(bmp, pal);
    }

    for ads in resources.ads.iter() {
        dump_ads(ads);
    }

    for ttm in resources.ttm.iter() {
        dump_ttm(ttm);
    }
}
