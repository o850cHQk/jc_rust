//! The island: background picture, raft, clouds, palm tree, animated waves
//! and the optional holiday decoration.
//!
//! Ported from `island.c`.

use crate::ads::AdsRuntime;
use crate::graphics::{load_bmp, release_bmp, Gfx};
use crate::resource::Resources;

#[derive(Clone, Copy)]
pub struct IslandState {
    pub low_tide: bool,
    pub raft: i32,
    /// 0 = none, 1 = Halloween, 2 = St Patrick, 3 = Christmas, 4 = New Year
    pub holiday: i32,
    pub night: bool,
    pub x_pos: i32,
    pub y_pos: i32,
    counter1: i32,
    counter2: i32,
}

impl IslandState {
    pub fn new() -> IslandState {
        IslandState {
            low_tide: false,
            raft: 0,
            holiday: 0,
            night: false,
            x_pos: 0,
            y_pos: 0,
            counter1: 0,
            counter2: 0,
        }
    }
}

impl Default for IslandState {
    fn default() -> Self {
        IslandState::new()
    }
}

/// Draws the sea, the raft, the clouds and the island itself, then starts the
/// wave animation.
pub fn init(gfx: &mut Gfx, rt: &mut AdsRuntime, resources: &Resources) {
    let slot_no = rt.background_thread.ttm_slot;

    if rt.island.night {
        let scr = resources.find_scr("NIGHT.SCR");
        gfx.load_screen(scr, 0, 0);
    } else {
        let name = format!("OCEAN0{}.SCR", rt.rng.below(3));
        let scr = resources.find_scr(&name);
        gfx.load_screen(scr, 0, 0);
    }

    let (x_pos, y_pos) = (rt.island.x_pos, rt.island.y_pos);

    // Raft
    {
        let bmp = resources.find_bmp("MRAFT.BMP");
        let pal = gfx.pal.clone();
        load_bmp(&pal, &mut rt.slots[slot_no], 0, bmp);
    }

    let background = gfx.background.as_mut().expect("background loaded");
    background.dx = x_pos;
    background.dy = y_pos;

    let x_raft = if rt.island.low_tide { 529 } else { 512 };
    let y_raft = if rt.island.low_tide { 281 } else { 266 };

    match rt.island.raft {
        1 => background.draw_sprite(&rt.slots[slot_no], x_raft, y_raft, 0, 0),
        2 => background.draw_sprite(&rt.slots[slot_no], x_raft, y_raft, 1, 0),
        3 => background.draw_sprite(&rt.slots[slot_no], x_raft, y_raft, 2, 0),
        4 => background.draw_sprite(&rt.slots[slot_no], x_raft, y_raft, 3, 0),
        5 => background.draw_sprite(&rt.slots[slot_no], x_raft, y_raft, 4, 0),
        _ => {}
    }

    // Background sprites (island, tree, clouds, waves) live in slot 0 too.
    {
        let bmp = resources.find_bmp("BACKGRND.BMP");
        let pal = gfx.pal.clone();
        load_bmp(&pal, &mut rt.slots[slot_no], 0, bmp);
    }

    // Clouds.  The original tests these `rand() % n` results for non-zero, so
    // the exact chain (and thus the number of random draws) has to match.
    let wind_direction = rt.rng.below(2) != 0;

    let num_clouds = if rt.rng.below(2) != 0 {
        1
    } else if rt.rng.below(2) != 0 {
        0
    } else if rt.rng.below(4) != 0 {
        2
    } else if rt.rng.below(4) != 0 {
        3
    } else if rt.rng.below(4) != 0 {
        4
    } else {
        5
    };

    let background = gfx.background.as_mut().expect("background loaded");
    background.dx = 0;
    background.dy = 0;

    for _ in 0..num_clouds {
        let cloud_no = rt.rng.below(3) as u16;

        let (cloud_x, cloud_y) = match cloud_no {
            0 => (
                rt.rng.below(640 - 129) as i32,
                rt.rng.below(135 - 36) as i32,
            ),
            1 => (
                rt.rng.below(640 - 192) as i32,
                rt.rng.below(135 - 57) as i32,
            ),
            _ => (
                rt.rng.below(640 - 264) as i32,
                rt.rng.below(135 - 76) as i32,
            ),
        };

        if wind_direction {
            background.draw_sprite(&rt.slots[slot_no], cloud_x, cloud_y, 15 + cloud_no, 0);
        } else {
            background.draw_sprite_flip(&rt.slots[slot_no], cloud_x, cloud_y, 15 + cloud_no, 0);
        }
    }

    let background = gfx.background.as_mut().expect("background loaded");
    background.dx = x_pos;
    background.dy = y_pos;

    // The island itself
    background.draw_sprite(&rt.slots[slot_no], 288, 279, 0, 0); // island
    background.draw_sprite(&rt.slots[slot_no], 442, 148, 13, 0); // trunk
    background.draw_sprite(&rt.slots[slot_no], 365, 122, 12, 0); // leafs
    background.draw_sprite(&rt.slots[slot_no], 396, 279, 14, 0); // palmtree shadow

    if rt.island.low_tide {
        background.draw_sprite(&rt.slots[slot_no], 249, 303, 1, 0); // low tide shore
        background.draw_sprite(&rt.slots[slot_no], 150, 328, 2, 0); // rock
    }

    // Initial waves on the shore
    for _ in 0..4 {
        animate(gfx, &mut rt.island, &rt.slots[slot_no]);
    }

    // Wave animation thread
    rt.background_thread.delay = 8;
    rt.background_thread.timer = 8;
}

/// `islandAnimate()`: one step of the shore wave animation.
pub fn animate(gfx: &mut Gfx, island: &mut IslandState, slot: &crate::ttm::TtmSlot) {
    let (x_pos, y_pos) = (island.x_pos, island.y_pos);

    let background = match gfx.background.as_mut() {
        Some(background) => background,
        None => return,
    };

    background.dx = x_pos;
    background.dy = y_pos;

    if island.low_tide {
        island.counter2 = (island.counter2 + 1) % 4;

        match island.counter2 {
            0 => background.draw_sprite(slot, 129, 340, (39 + island.counter1) as u16, 0), // rock waves
            1 => background.draw_sprite(slot, 233, 323, (30 + island.counter1) as u16, 0),
            2 => background.draw_sprite(slot, 367, 356, (33 + island.counter1) as u16, 0),
            _ => background.draw_sprite(slot, 558, 323, (36 + island.counter1) as u16, 0),
        }
    } else {
        island.counter2 = (island.counter2 + 1) % 3;

        match island.counter2 {
            0 => background.draw_sprite(slot, 270, 306, (3 + island.counter1) as u16, 0),
            1 => background.draw_sprite(slot, 364, 319, (6 + island.counter1) as u16, 0),
            _ => background.draw_sprite(slot, 518, 303, (9 + island.counter1) as u16, 0),
        }
    }

    if island.counter2 == 0 {
        island.counter1 = (island.counter1 + 1) % 3;
    }
}

/// `islandInitHoliday()`: draws the seasonal decoration on its own layer.
pub fn init_holiday(gfx: &mut Gfx, rt: &mut AdsRuntime, resources: &Resources) {
    let slot_no = rt.holiday_thread.ttm_slot;

    if rt.island.holiday == 0 {
        rt.holiday_thread.is_running = 0;
        return;
    }

    rt.holiday_thread.ttm_layer = Some(gfx.new_layer());
    rt.holiday_thread.is_running = 3;

    let (x_pos, y_pos) = (rt.island.x_pos, rt.island.y_pos);

    {
        let bmp = resources.find_bmp("HOLIDAY.BMP");
        let pal = gfx.pal.clone();
        load_bmp(&pal, &mut rt.slots[slot_no], 0, bmp);
    }

    let holiday = rt.island.holiday;

    if let Some(layer) = rt.holiday_thread.ttm_layer.as_mut() {
        layer.dx = x_pos;
        layer.dy = y_pos;

        match holiday {
            1 => layer.draw_sprite(&rt.slots[slot_no], 410, 298, 0, 0), // Halloween
            2 => layer.draw_sprite(&rt.slots[slot_no], 333, 286, 1, 0), // St Patrick
            3 => layer.draw_sprite(&rt.slots[slot_no], 404, 267, 2, 0), // Christmas
            4 => layer.draw_sprite(&rt.slots[slot_no], 361, 155, 3, 0), // New year
            _ => {}
        }
    }

    release_bmp(&mut rt.slots[slot_no], 0);
}
