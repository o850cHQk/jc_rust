//! `bench`: a rough rendering benchmark that blits the same sprite into as
//! many layers as requested and reports the frame rate.
//!
//! Ported from `bench.c`.

use crate::graphics::{load_bmp, Gfx};
use crate::resource::Resources;
use crate::ttm::{TtmSlot, TtmThread};

/// `benchInit()`
pub fn init(gfx: &mut Gfx, resources: &Resources, slot: &mut TtmSlot) {
    let scr = resources.find_scr("OCEAN00.SCR");
    gfx.load_screen(scr, 0, 0);

    let bmp = resources.find_bmp("BOAT.BMP");
    let pal = gfx.pal.clone();
    load_bmp(&pal, slot, 0, bmp);
}

/// `benchPlay()`
pub fn play(thread: &mut TtmThread, slot: &TtmSlot, x: &mut i32, thread_no: usize) {
    if let Some(layer) = thread.ttm_layer.as_mut() {
        layer.clear_screen();
        layer.draw_sprite(slot, *x, 180 + 25 * thread_no as i32, 0, 0);
    }

    *x += 5;
    *x %= 640;
}
