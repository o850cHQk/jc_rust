//! The scenes of Johnny's eleven-day story.
//!
//! Generated from the original C sources (jc_reborn) by `tools/gen_data.py`.
//! Kept as plain tables so the Rust port behaves exactly like the reference.

#![allow(dead_code)]

// Spot indices
pub const SPOT_A: i32 = 0;
pub const SPOT_B: i32 = 1;
pub const SPOT_C: i32 = 2;
pub const SPOT_D: i32 = 3;
pub const SPOT_E: i32 = 4;
pub const SPOT_F: i32 = 5;

// Headings
pub const HDG_S: i32 = 0;
pub const HDG_SW: i32 = 1;
pub const HDG_W: i32 = 2;
pub const HDG_NW: i32 = 3;
pub const HDG_N: i32 = 4;
pub const HDG_NE: i32 = 5;
pub const HDG_E: i32 = 6;
pub const HDG_SE: i32 = 7;

// Scene flags
pub const FINAL: u16 = 0x01;
pub const FIRST: u16 = 0x02;
pub const ISLAND: u16 = 0x04;
pub const LEFT_ISLAND: u16 = 0x08;
pub const VARPOS_OK: u16 = 0x10;
pub const LOWTIDE_OK: u16 = 0x20;
pub const NORAFT: u16 = 0x40;
pub const HOLIDAY_NOK: u16 = 0x80;

#[derive(Clone, Copy)]
pub struct StoryScene {
    pub ads_name: &'static str,
    pub ads_tag_no: i32,
    pub spot_start: i32,
    pub hdg_start: i32,
    pub spot_end: i32,
    pub hdg_end: i32,
    pub day_no: i32,
    pub flags: u16,
}

pub const SCENES: [StoryScene; 63] = [
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 1, spot_start: SPOT_E, hdg_start: HDG_SE, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 12, spot_start: SPOT_D, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 11, spot_start: 0, hdg_start: 0, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | FIRST | VARPOS_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 10, spot_start: SPOT_D, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 4, spot_start: SPOT_E, hdg_start: HDG_SE, spot_end: SPOT_E, hdg_end: HDG_SE, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 5, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 6, spot_start: SPOT_D, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 7, spot_start: SPOT_D, hdg_start: HDG_SW, spot_end: SPOT_F, hdg_end: HDG_SW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 8, spot_start: 0, hdg_start: 0, spot_end: SPOT_D, hdg_end: HDG_SE, day_no: 0, flags: ISLAND | FIRST | VARPOS_OK },
    StoryScene { ads_name: "ACTIVITY.ADS", ads_tag_no: 9, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | LOWTIDE_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 1, spot_start: SPOT_F, hdg_start: HDG_W, spot_end: SPOT_A, hdg_end: HDG_W, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 4, spot_start: SPOT_A, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 3, spot_start: SPOT_A, hdg_start: HDG_E, spot_end: SPOT_C, hdg_end: HDG_SE, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 2, spot_start: SPOT_F, hdg_start: HDG_W, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 5, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: SPOT_D, hdg_end: HDG_E, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 7, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: SPOT_D, hdg_end: HDG_E, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "BUILDING.ADS", ads_tag_no: 6, spot_start: SPOT_A, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 1, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: SPOT_D, hdg_end: HDG_E, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 2, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: SPOT_D, hdg_end: HDG_E, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 3, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 4, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | LEFT_ISLAND | LOWTIDE_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 5, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 6, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | LOWTIDE_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 7, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: SPOT_E, hdg_end: HDG_W, day_no: 0, flags: ISLAND | LEFT_ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "FISHING.ADS", ads_tag_no: 8, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: SPOT_E, hdg_end: HDG_W, day_no: 0, flags: ISLAND | LEFT_ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "JOHNNY.ADS", ads_tag_no: 1, spot_start: 0, hdg_start: 0, spot_end: 0, hdg_end: 0, day_no: 11, flags: FINAL | FIRST },
    StoryScene { ads_name: "JOHNNY.ADS", ads_tag_no: 2, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: SPOT_F, hdg_end: 0, day_no: 2, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "JOHNNY.ADS", ads_tag_no: 3, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: SPOT_F, hdg_end: HDG_NE, day_no: 6, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "JOHNNY.ADS", ads_tag_no: 4, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: SPOT_F, hdg_end: HDG_NE, day_no: 0, flags: ISLAND | VARPOS_OK },
    StoryScene { ads_name: "JOHNNY.ADS", ads_tag_no: 5, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: SPOT_F, hdg_end: HDG_NE, day_no: 0, flags: ISLAND | VARPOS_OK },
    StoryScene { ads_name: "JOHNNY.ADS", ads_tag_no: 6, spot_start: 0, hdg_start: 0, spot_end: 0, hdg_end: 0, day_no: 10, flags: FINAL | FIRST },
    StoryScene { ads_name: "MARY.ADS", ads_tag_no: 1, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 5, flags: ISLAND | FINAL | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "MARY.ADS", ads_tag_no: 3, spot_start: SPOT_F, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 4, flags: ISLAND | FINAL | FIRST | VARPOS_OK },
    StoryScene { ads_name: "MARY.ADS", ads_tag_no: 2, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 1, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "MARY.ADS", ads_tag_no: 4, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: 0, hdg_end: 0, day_no: 7, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "MARY.ADS", ads_tag_no: 5, spot_start: SPOT_E, hdg_start: HDG_NW, spot_end: 0, hdg_end: 0, day_no: 8, flags: ISLAND | LEFT_ISLAND | FINAL | FIRST | NORAFT | VARPOS_OK },
    StoryScene { ads_name: "MISCGAG.ADS", ads_tag_no: 1, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "MISCGAG.ADS", ads_tag_no: 2, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | VARPOS_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 1, spot_start: SPOT_A, hdg_start: HDG_SW, spot_end: SPOT_A, hdg_end: HDG_SW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 2, spot_start: SPOT_A, hdg_start: HDG_W, spot_end: SPOT_A, hdg_end: HDG_W, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 3, spot_start: SPOT_A, hdg_start: HDG_NW, spot_end: SPOT_A, hdg_end: HDG_NW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 4, spot_start: SPOT_B, hdg_start: HDG_SW, spot_end: SPOT_B, hdg_end: HDG_SW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 5, spot_start: SPOT_B, hdg_start: HDG_S, spot_end: SPOT_B, hdg_end: HDG_S, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 6, spot_start: SPOT_B, hdg_start: HDG_SE, spot_end: SPOT_B, hdg_end: HDG_SE, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 7, spot_start: SPOT_C, hdg_start: HDG_NE, spot_end: SPOT_C, hdg_end: HDG_NE, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 8, spot_start: SPOT_C, hdg_start: HDG_E, spot_end: SPOT_C, hdg_end: HDG_E, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 9, spot_start: SPOT_D, hdg_start: HDG_NW, spot_end: SPOT_D, hdg_end: HDG_NW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 10, spot_start: SPOT_D, hdg_start: HDG_NE, spot_end: SPOT_D, hdg_end: HDG_NE, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 11, spot_start: SPOT_E, hdg_start: HDG_NW, spot_end: SPOT_E, hdg_end: HDG_NW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 12, spot_start: SPOT_F, hdg_start: HDG_S, spot_end: SPOT_F, hdg_end: HDG_S, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 15, spot_start: SPOT_A, hdg_start: HDG_S, spot_end: SPOT_A, hdg_end: HDG_S, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "STAND.ADS", ads_tag_no: 16, spot_start: SPOT_C, hdg_start: HDG_S, spot_end: SPOT_C, hdg_end: HDG_S, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "SUZY.ADS", ads_tag_no: 1, spot_start: 0, hdg_start: 0, spot_end: 0, hdg_end: 0, day_no: 3, flags: FINAL | FIRST },
    StoryScene { ads_name: "SUZY.ADS", ads_tag_no: 2, spot_start: 0, hdg_start: 0, spot_end: 0, hdg_end: 0, day_no: 9, flags: FINAL | FIRST },
    StoryScene { ads_name: "VISITOR.ADS", ads_tag_no: 1, spot_start: SPOT_A, hdg_start: HDG_S, spot_end: SPOT_A, hdg_end: HDG_S, day_no: 0, flags: ISLAND | LOWTIDE_OK },
    StoryScene { ads_name: "VISITOR.ADS", ads_tag_no: 3, spot_start: SPOT_B, hdg_start: HDG_NW, spot_end: SPOT_D, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | HOLIDAY_NOK },
    StoryScene { ads_name: "VISITOR.ADS", ads_tag_no: 4, spot_start: SPOT_D, hdg_start: HDG_S, spot_end: SPOT_D, hdg_end: HDG_W, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "VISITOR.ADS", ads_tag_no: 6, spot_start: SPOT_D, hdg_start: HDG_S, spot_end: SPOT_D, hdg_end: HDG_SW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "VISITOR.ADS", ads_tag_no: 7, spot_start: SPOT_D, hdg_start: HDG_S, spot_end: SPOT_D, hdg_end: HDG_SW, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "VISITOR.ADS", ads_tag_no: 5, spot_start: SPOT_E, hdg_start: HDG_SW, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | LEFT_ISLAND | VARPOS_OK | LOWTIDE_OK },
    StoryScene { ads_name: "WALKSTUF.ADS", ads_tag_no: 1, spot_start: SPOT_A, hdg_start: HDG_NE, spot_end: 0, hdg_end: 0, day_no: 0, flags: ISLAND | FINAL | LOWTIDE_OK },
    StoryScene { ads_name: "WALKSTUF.ADS", ads_tag_no: 2, spot_start: SPOT_E, hdg_start: HDG_E, spot_end: SPOT_D, hdg_end: HDG_SE, day_no: 0, flags: ISLAND | VARPOS_OK },
    StoryScene { ads_name: "WALKSTUF.ADS", ads_tag_no: 3, spot_start: SPOT_D, hdg_start: HDG_W, spot_end: SPOT_E, hdg_end: HDG_W, day_no: 0, flags: ISLAND | VARPOS_OK | LOWTIDE_OK },
];
