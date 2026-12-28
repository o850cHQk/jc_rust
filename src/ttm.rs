//! The TTM (scene) script interpreter.
//!
//! A `.TTM` resource is a byte-code program: 16-bit opcodes, the low nibble
//! giving the argument count (15 meaning "one NUL-terminated string"), drawn
//! onto the layer of the thread that runs it.  Instructions are executed until
//! an `UPDATE` is met, which is where the engine renders a frame.
//!
//! Ported from `ttm.c`.

use crate::graphics::{load_bmp, release_bmp, Canvas, Gfx};
use crate::resource::Resources;
use crate::sound::Sound;
use crate::utils::{debug_msg, peek_u16, peek_u16_block};

pub const MAX_BMP_SLOTS: usize = 6;
/// Sprites are stored per slot in a `Vec`, so no fixed ceiling is needed;
/// the original used a 120-entry array.
#[allow(dead_code)]
pub const MAX_SPRITES_PER_BMP: usize = 120;
pub const MAX_TTM_SLOTS: usize = 10;
pub const MAX_TTM_THREADS: usize = 10;

/// A jump target inside a TTM or ADS script.
#[derive(Clone, Copy, Default)]
pub struct ScriptTag {
    pub id: u16,
    pub offset: u32,
}

/// The loaded script and bitmaps of one TTM slot.
pub struct TtmSlot {
    pub data: Vec<u8>,
    pub tags: Vec<ScriptTag>,
    pub num_sprites: [usize; MAX_BMP_SLOTS],
    pub sprites: [Vec<Canvas>; MAX_BMP_SLOTS],
}

impl TtmSlot {
    pub fn new() -> TtmSlot {
        TtmSlot {
            data: Vec::new(),
            tags: Vec::new(),
            num_sprites: [0; MAX_BMP_SLOTS],
            sprites: std::array::from_fn(|_| Vec::new()),
        }
    }

    pub fn data_size(&self) -> usize {
        self.data.len()
    }

    /// `ttmResetSlot()`
    pub fn reset(&mut self) {
        self.data.clear();
        self.tags.clear();

        for slot in 0..MAX_BMP_SLOTS {
            if self.num_sprites[slot] > 0 {
                release_bmp(self, slot);
            }
        }
    }
}

impl Default for TtmSlot {
    fn default() -> Self {
        TtmSlot::new()
    }
}

/// One interpreter thread, playing one scene of one TTM slot.
pub struct TtmThread {
    pub ttm_slot: usize,
    /// 0 = stopped, 1 = running, 2 = finished (to be reaped), 3 = background
    pub is_running: u8,
    pub scene_slot: u16,
    pub scene_tag: u16,
    pub scene_timer: i16,
    pub scene_iterations: u16,
    pub ip: u32,
    pub delay: u16,
    pub timer: u16,
    pub next_goto_offset: u32,
    pub selected_bmp_slot: u8,
    pub fg_color: u8,
    pub bg_color: u8,
    pub ttm_layer: Option<Canvas>,
    /// Set for the background (island) thread, whose "layer" is the global
    /// background image itself — the original aliases the pointer.
    pub layer_is_background: bool,
}

impl TtmThread {
    pub fn new(ttm_slot: usize) -> TtmThread {
        TtmThread {
            ttm_slot,
            is_running: 0,
            scene_slot: 0,
            scene_tag: 0,
            scene_timer: 0,
            scene_iterations: 0,
            ip: 0,
            delay: 0,
            timer: 0,
            next_goto_offset: 0,
            selected_bmp_slot: 0,
            fg_color: 0,
            bg_color: 0,
            ttm_layer: None,
            layer_is_background: false,
        }
    }
}

/// `ttmFindPreviousTag()`: the last tag located before `offset`.
fn find_previous_tag(slot: &TtmSlot, offset: u32) -> u32 {
    let mut result = 0;

    for tag in &slot.tags {
        if tag.offset < offset {
            result = tag.offset;
        } else {
            break;
        }
    }

    result
}

/// `ttmFindTag()`
pub fn find_tag(slot: &TtmSlot, wanted: u16) -> u32 {
    match slot.tags.iter().find(|tag| tag.id == wanted) {
        Some(tag) => tag.offset,
        None => {
            eprintln!("Warning : TTM tag #{wanted} not found, returning offset 0000");
            0
        }
    }
}

/// `ttmLoadTtm()`: loads a TTM resource and bookmarks every tag of its script.
pub fn load_ttm(slot: &mut TtmSlot, ttm: &crate::resource::TtmResource) {
    debug_msg!("---- Loading {}", ttm.res_name);

    slot.data = ttm.uncompressed_data.clone();
    slot.tags.clear();

    let data = &slot.data;
    let data_size = data.len();
    let mut offset = 0usize;

    while offset < data_size {
        let opcode = peek_u16(data, &mut offset);

        if opcode == 0x1111 || opcode == 0x1101 {
            let arg = peek_u16(data, &mut offset);
            slot.tags.push(ScriptTag {
                id: arg,
                offset: offset as u32,
            });
        } else {
            let num_args = (opcode & 0x000f) as usize;

            if num_args == 0x0f {
                // A string argument: step over it two bytes at a time, while
                // *both* bytes are non-zero — that is the loop condition the
                // original uses here, and it stops one pair earlier than a
                // "both are zero" test would.  Getting this wrong skips past
                // the following `:TAG` and silently loses jump targets.
                while offset + 1 < data_size && data[offset] != 0 && data[offset + 1] != 0 {
                    offset += 2;
                }
                offset += 2;
            } else {
                offset += num_args << 1;
            }
        }
    }

    // In some resources (e.g. SASKDATE.TTM) the TAG section declares more
    // tags than the script actually contains.
    while slot.tags.len() < ttm.tags.len() {
        slot.tags.push(ScriptTag::default());
    }
}

/// Converts one coordinate argument.
///
/// The original passes drawing coordinates through `sint16` parameters, so a
/// u16 script argument such as 65374 means -162.  That sign extension is
/// essential: it is how a sprite leaves the screen on the left.
fn coord(arg: u16) -> i32 {
    arg as i16 as i32
}

/// Reads the string argument of an opcode, returning it and the new offset.
fn read_string_arg(data: &[u8], offset: &mut usize) -> String {
    let mut bytes = Vec::new();

    while *offset < data.len() && data[*offset] != 0 {
        bytes.push(data[*offset]);
        *offset += 1;
    }

    let len = bytes.len();
    // Consume the NUL, then pad to an even number of bytes.
    *offset += 1;
    if (len + 1) % 2 == 1 {
        *offset += 1;
    }

    String::from_utf8_lossy(&bytes).into_owned()
}

/// `ttmPlay()`: executes script instructions until the next `UPDATE`.
pub fn play(
    thread: &mut TtmThread,
    slot: &mut TtmSlot,
    gfx: &mut Gfx,
    resources: &Resources,
    sound: &mut Sound,
    origin: (i32, i32),
) {
    if let Some(layer) = thread.ttm_layer.as_mut() {
        layer.dx = origin.0;
        layer.dy = origin.1;
    }

    let data = std::mem::take(&mut slot.data);
    let data_size = data.len();
    let mut offset = thread.ip as usize;
    let mut args = [0u16; 10];
    let mut continue_loop = true;

    while continue_loop {
        let opcode = peek_u16(&data, &mut offset);
        let num_args = (opcode & 0x000f) as usize;
        let mut str_arg = String::new();

        if num_args == 0x0f {
            str_arg = read_string_arg(&data, &mut offset);
        } else {
            peek_u16_block(&data, &mut offset, num_args, &mut args);
        }

        match opcode {
            0x0080 => {
                debug_msg!("    DRAW_BACKGROUND");
                // Frees the image slots of the scene; nothing to do here.
            }

            0x0110 => {
                debug_msg!("    PURGE");
                if thread.scene_timer != 0 {
                    thread.next_goto_offset = find_previous_tag(slot, offset as u32);
                } else {
                    thread.is_running = 2;
                }
            }

            0x0ff0 => {
                debug_msg!("    UPDATE");
                continue_loop = false;
            }

            0x1021 => {
                debug_msg!("    SET_DELAY {}", args[0]);
                let delay = if args[0] > 4 { args[0] } else { 4 };
                thread.timer = delay;
                thread.delay = delay;
            }

            0x1051 => {
                debug_msg!("    SET_BMP_SLOT {}", args[0]);
                thread.selected_bmp_slot = args[0] as u8;
            }

            0x1061 => debug_msg!("    SET_PALETTE_SLOT {}", args[0]),

            0x1101 => debug_msg!("    :LOCAL_TAG {}", args[0]),

            0x1111 => debug_msg!("\n    :TAG {} ------------------------", args[0]),

            0x1121 => {
                // Called before SAVE_IMAGE1; gives the region an id for later
                // use by CLEAR_SCREEN (see WOULDBE.TTM).
                debug_msg!("    TTM_UNKNOWN_1 {}", args[0]);
            }

            0x1201 => {
                debug_msg!("    GOTO_TAG {}", args[0]);
                thread.next_goto_offset = find_tag(slot, args[0]);
            }

            0x2002 => {
                debug_msg!("    SET_COLORS {} {}", args[0], args[1]);
                thread.fg_color = args[0] as u8;
                thread.bg_color = args[1] as u8;
            }

            0x2012 => debug_msg!("    SET_FRAME1 {} {}", args[0], args[1]),

            0x2022 => {
                debug_msg!("    TIMER {} {}", args[0], args[1]);
                let delay = (args[0] as u32 + args[1] as u32) as u16 / 2;
                thread.delay = delay;
                thread.timer = delay;
            }

            0x4004 => {
                debug_msg!(
                    "    SET_CLIP_ZONE {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.set_clip(
                        coord(args[0]),
                        coord(args[1]),
                        coord(args[2]),
                        coord(args[3]),
                    );
                }
            }

            0x4204 => {
                debug_msg!(
                    "    COPY_ZONE_TO_BG {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                if let Some(layer) = thread.ttm_layer.as_ref() {
                    let (x, y, w, h) = (
                        args[0] as i32,
                        args[1] as i32,
                        args[2] as usize,
                        args[3] as usize,
                    );
                    gfx.copy_zone_to_bg(x, y, w, h, layer);
                }
            }

            0x4214 => debug_msg!(
                "    SAVE_IMAGE1 {} {} {} {}",
                args[0],
                args[1],
                args[2],
                args[3]
            ),

            0xa002 => {
                debug_msg!("    DRAW_PIXEL {} {}", args[0], args[1]);
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.draw_pixel(&gfx.pal, coord(args[0]), coord(args[1]), thread.fg_color);
                }
            }

            0xa054 => debug_msg!(
                "    SAVE_ZONE {} {} {} {}",
                args[0],
                args[1],
                args[2],
                args[3]
            ),

            0xa064 => {
                // Only used once, in GJGULIVR.TTM.
                debug_msg!(
                    "    RESTORE_ZONE {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                gfx.release_saved_layer();
            }

            0xa0a4 => {
                debug_msg!(
                    "    DRAW_LINE {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                let pal = gfx.pal.clone();
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.draw_line(
                        &pal,
                        coord(args[0]),
                        coord(args[1]),
                        coord(args[2]),
                        coord(args[3]),
                        thread.fg_color,
                    );
                }
            }

            0xa104 => {
                debug_msg!(
                    "    DRAW_RECT {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                let pal = gfx.pal.clone();
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.draw_rect(
                        &pal,
                        coord(args[0]),
                        coord(args[1]),
                        args[2],
                        args[3],
                        thread.fg_color,
                    );
                }
            }

            0xa404 => {
                debug_msg!(
                    "    DRAW_CIRCLE {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                let pal = gfx.pal.clone();
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.draw_circle(
                        &pal,
                        coord(args[0]),
                        coord(args[1]),
                        args[2],
                        args[3],
                        thread.fg_color,
                        thread.bg_color,
                    );
                }
            }

            0xa504 => {
                debug_msg!(
                    "    DRAW_SPRITE {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.draw_sprite(slot, coord(args[0]), coord(args[1]), args[2], args[3]);
                }
            }

            0xa524 => {
                debug_msg!(
                    "    DRAW_SPRITE_FLIP {} {} {} {}",
                    args[0],
                    args[1],
                    args[2],
                    args[3]
                );
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.draw_sprite_flip(slot, coord(args[0]), coord(args[1]), args[2], args[3]);
                }
            }

            0xa601 => {
                debug_msg!("    CLEAR_SCREEN {}", args[0]);
                if let Some(layer) = thread.ttm_layer.as_mut() {
                    layer.clear_screen();
                }
            }

            0xb606 => debug_msg!(
                "    DRAW_SCREEN {} {} {} {} {} {}",
                args[0],
                args[1],
                args[2],
                args[3],
                args[4],
                args[5]
            ),

            0xc051 => {
                debug_msg!("    PLAY_SAMPLE {}", args[0]);
                sound.play(args[0] as i32);
            }

            0xf01f => {
                debug_msg!("    LOAD_SCREEN {}", str_arg);
                let scr = resources.find_scr(&str_arg);
                // The island templates are the island's local view: draw them
                // at this thread's offset so the island baked into them lands
                // where the sprites go.
                gfx.load_screen(scr, origin.0, origin.1);
            }

            0xf02f => {
                debug_msg!("    LOAD_IMAGE {}", str_arg);
                let bmp = resources.find_bmp(&str_arg);
                let pal = gfx.pal.clone();
                load_bmp(&pal, slot, thread.selected_bmp_slot as usize, bmp);
            }

            0xf05f => debug_msg!("    LOAD_PALETTE {}", str_arg),

            _ => {}
        }

        if offset >= data_size {
            thread.is_running = 2;
            continue_loop = false;
        }
    }

    slot.data = data;
    thread.ip = offset as u32;
}
