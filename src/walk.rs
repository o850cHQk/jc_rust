//! Johnny's walk across the island: turning, walking, and the small special
//! case where he passes behind the palm tree.
//!
//! The animation frames live in `data/walk_data.rs`; this module replays them
//! the way `walk.c` does.

use crate::calcpath::calc_path;
use crate::data::walk_data::{BOOKMARKS, BOOKMARKS_TURNS, END_HEADINGS, START_HEADINGS, WALK_DATA};
use crate::ttm::{TtmSlot, TtmThread};
use crate::utils::{debug_msg, Rng};

pub struct Walk {
    path: Vec<i32>,
    path_index: usize,
    current_spot: i32,
    current_hdg: i32,
    next_spot: i32,
    next_hdg: i32,
    final_spot: i32,
    final_hdg: i32,
    increment: i32,
    last_turn: bool,
    has_arrived: bool,
    is_behind_tree: bool,
    /// Index in `WALK_DATA` of the frame being displayed (the original keeps a
    /// pointer here).
    data: usize,
}

impl Walk {
    pub fn new() -> Walk {
        Walk::default()
    }

    fn next_path_node(&mut self) -> i32 {
        self.path_index += 1;
        self.path.get(self.path_index).copied().unwrap_or(-1)
    }
}

impl Default for Walk {
    fn default() -> Self {
        Walk {
            path: Vec::new(),
            path_index: 0,
            current_spot: 0,
            current_hdg: 0,
            next_spot: 0,
            next_hdg: 0,
            final_spot: 0,
            final_hdg: 0,
            increment: 0,
            last_turn: false,
            has_arrived: false,
            is_behind_tree: false,
            data: 0,
        }
    }
}

fn turn_increment(from_hdg: i32, to_hdg: i32) -> i32 {
    let delta = (to_hdg - from_hdg) & 0x07;
    if delta == 0 {
        0
    } else if delta < 4 {
        1
    } else {
        -1
    }
}

/// `walkInit()`
pub fn init(
    walk: &mut Walk,
    rng: &mut Rng,
    from_spot: i32,
    from_hdg: i32,
    to_spot: i32,
    to_hdg: i32,
) {
    walk.path = calc_path(rng, from_spot, to_spot);
    walk.path_index = 0;

    walk.current_spot = from_spot;
    walk.current_hdg = from_hdg;
    walk.final_spot = to_spot;
    walk.final_hdg = to_hdg;
    walk.has_arrived = false;
    walk.is_behind_tree = false;

    if walk.current_spot == walk.final_spot {
        walk.next_spot = -1;
        walk.next_hdg = walk.final_hdg;
        walk.last_turn = true;
    } else {
        walk.next_spot = walk.next_path_node();
        walk.next_hdg = START_HEADINGS[walk.current_spot as usize][walk.next_spot as usize];
        walk.last_turn = false;
    }

    walk.increment = turn_increment(walk.current_hdg, walk.next_hdg);
}

/// `walkAnimate()`: advances the walk by one frame, returns the delay in ticks
/// (0 once Johnny has arrived).
pub fn animate(
    walk: &mut Walk,
    thread: &mut TtmThread,
    walk_slot: &TtmSlot,
    bg_slot: &TtmSlot,
    island_pos: (i32, i32),
) -> u16 {
    let delay;

    if let Some(layer) = thread.ttm_layer.as_mut() {
        layer.dx = island_pos.0;
        layer.dy = island_pos.1;
    }

    if !walk.has_arrived {
        // Are we turning?
        if walk.next_hdg != -1 {
            // More than one step of the turn left: keep turning.
            if ((walk.next_hdg - walk.current_hdg) & 0x07) % 7 > 1 {
                walk.current_hdg = (walk.current_hdg + walk.increment) & 7;
                walk.data =
                    (BOOKMARKS_TURNS[walk.current_spot as usize] + walk.current_hdg) as usize;
                if walk.last_turn {
                    walk.data += 9;
                }
            } else {
                // The turn is over.
                if walk.current_spot != walk.final_spot {
                    walk.next_hdg = -1;
                    walk.is_behind_tree = (walk.current_spot == 3 && walk.next_spot == 4)
                        || (walk.current_spot == 4 && walk.next_spot == 3);
                    walk.data =
                        BOOKMARKS[walk.current_spot as usize][walk.next_spot as usize] as usize;
                } else {
                    walk.data =
                        (BOOKMARKS_TURNS[walk.final_spot as usize] + walk.final_hdg) as usize;
                    walk.data += 9; // hands in pockets
                    walk.has_arrived = true;
                }
            }
        } else {
            // Walking forward.
            walk.data += 1;

            // Reached a spot: begin to turn.
            if WALK_DATA[walk.data][1] == 0 {
                walk.current_hdg =
                    END_HEADINGS[walk.current_spot as usize][walk.next_spot as usize];
                walk.current_spot = walk.next_spot;

                if walk.current_spot != walk.final_spot {
                    walk.next_spot = walk.next_path_node();
                    walk.next_hdg =
                        START_HEADINGS[walk.current_spot as usize][walk.next_spot as usize];
                } else {
                    walk.next_hdg = walk.final_hdg;
                    walk.last_turn = true;
                }

                walk.increment = turn_increment(walk.current_hdg, walk.next_hdg);
                walk.current_hdg = (walk.current_hdg + walk.increment) & 7;
                walk.data =
                    (BOOKMARKS_TURNS[walk.current_spot as usize] + walk.current_hdg) as usize;

                if walk.last_turn {
                    walk.data += 9; // hands in pockets
                    if walk.current_hdg == walk.final_hdg {
                        walk.has_arrived = true;
                    }
                }
            }
        }

        let frame = WALK_DATA[walk.data];

        debug_msg!(
            "WALKING:  spot={} hdg={} next={}  -  data {} {} {} {}",
            walk.current_spot,
            walk.current_hdg,
            walk.next_hdg,
            frame[0],
            frame[1],
            frame[2],
            frame[3]
        );

        if let Some(layer) = thread.ttm_layer.as_mut() {
            layer.clear_screen();

            if frame[0] != 0 {
                layer.draw_sprite_flip(
                    walk_slot,
                    frame[1] as i32 - 1,
                    frame[2] as i32,
                    frame[3],
                    0,
                );
            } else {
                layer.draw_sprite(walk_slot, frame[1] as i32 - 1, frame[2] as i32, frame[3], 0);
            }

            if walk.is_behind_tree {
                layer.draw_sprite(bg_slot, 442, 148, 13, 0); // trunk
                layer.draw_sprite(bg_slot, 365, 122, 12, 0); // leafs
            }
        }

        delay = if walk.has_arrived { 80 } else { 6 };
    } else {
        debug_msg!("WALKING: end walk");
        delay = 0;
    }

    delay
}
