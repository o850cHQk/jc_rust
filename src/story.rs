//! The story: Johnny's eleven-day narrative.
//!
//! Every "sequence" plays a handful of random scenes from the island and ends
//! with a "final" scene that advances the story (building the raft, meeting
//! Mary, being rescued...).  One day of the story passes per calendar day, as
//! recorded in `~/.jc_reborn`.
//!
//! Ported from `story.c`.

use crate::ads::{self, AdsRuntime};
use crate::config;
use crate::data::story_data::{
    FINAL, FIRST, HOLIDAY_NOK, ISLAND, LEFT_ISLAND, LOWTIDE_OK, SCENES, VARPOS_OK,
};
use crate::graphics::Gfx;
use crate::sound::Sound;
use crate::utils::{day_of_year, debug_msg, hour, month_and_day};

/// Picks a random scene matching the requested flags.
fn pick_scene(
    rt: &mut AdsRuntime,
    wanted_flags: u16,
    unwanted_flags: u16,
    current_day: i32,
) -> usize {
    let candidates: Vec<usize> = SCENES
        .iter()
        .enumerate()
        .filter(|(_, scene)| {
            (scene.flags & wanted_flags) == wanted_flags
                && scene.flags & unwanted_flags == 0
                && (scene.day_no == 0 || scene.day_no == current_day)
        })
        .map(|(index, _)| index)
        .collect();

    if candidates.is_empty() {
        // Cannot happen with the shipped data; fall back to the first scene.
        return 0;
    }

    candidates[rt.rng.below(candidates.len())]
}

/// `storyUpdateCurrentDay()`
fn update_current_day(rt: &mut AdsRuntime) {
    let mut config = config::file_read();
    let today = day_of_year();
    let mut has_changed = false;

    if today != config.date {
        debug_msg!("System date has changed since last sequence -> next day of the story");
        config.date = today;
        config.current_day += 1;
        has_changed = true;
    }

    if !(1..=11).contains(&config.current_day) {
        config.current_day = 1;
        has_changed = true;
    }

    if has_changed {
        config::file_write(&config);
    }

    rt.story_current_day = config.current_day;
    debug_msg!("The day of the story is: {}", rt.story_current_day);
}

/// `adsPlay`, `adsPlayIntro` and friends are wrapped here so the story code
/// reads like the original.
fn play(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &crate::resource::Resources,
    sound: &mut Sound,
    name: &str,
    tag: u16,
) {
    ads::ads_play(gfx, rt, resources, sound, name, tag);
}

/// `storyCalculateIslandFromDateAndTime()`
fn calculate_island_from_date_and_time(rt: &mut AdsRuntime) {
    // Night?
    let hour = hour() % 8;
    rt.island.night = hour == 0 || hour == 7;

    // Holidays?
    rt.island.holiday = 0;
    let today = month_and_day();

    if today.as_str() > "1028" && today.as_str() < "1101" {
        rt.island.holiday = 1; // Halloween: 29/10 to 31/10
    } else if today.as_str() > "0314" && today.as_str() < "0318" {
        rt.island.holiday = 2; // St Patrick: 15/03 to 17/03
    } else if today.as_str() > "1222" && today.as_str() < "1226" {
        rt.island.holiday = 3; // Christmas: 23/12 to 25/12
    } else if today.as_str() > "1228" || today.as_str() < "0102" {
        rt.island.holiday = 4; // New Year: 29/12 to 01/01
    }
}

/// `storyCalculateIslandFromScene()`
fn calculate_island_from_scene(rt: &mut AdsRuntime, scene: &crate::data::story_data::StoryScene) {
    // Low tide?
    rt.island.low_tide = scene.flags & LOWTIDE_OK != 0 && rt.rng.below(2) == 1;

    // Randomize the position of the island.
    if scene.flags & VARPOS_OK != 0 {
        if rt.rng.below(2) == 1 {
            rt.island.x_pos = -222 + rt.rng.below(109) as i32;
            rt.island.y_pos = -44 + rt.rng.below(128) as i32;
        } else if rt.rng.below(2) == 1 {
            rt.island.x_pos = -114 + rt.rng.below(134) as i32;
            rt.island.y_pos = -14 + rt.rng.below(99) as i32;
        } else {
            rt.island.x_pos = -114 + rt.rng.below(119) as i32;
            rt.island.y_pos = -73 + rt.rng.below(60) as i32;
        }
    } else if scene.flags & LEFT_ISLAND != 0 {
        rt.island.x_pos = -272;
        rt.island.y_pos = 0;
    } else {
        rt.island.x_pos = 0;
        rt.island.y_pos = 0;
    }

    // How much of the raft was John able to build?
    if scene.flags & crate::data::story_data::NORAFT != 0 {
        rt.island.raft = 0;
    } else {
        rt.island.raft = match rt.story_current_day {
            0 | 1 | 2 => 1,
            3 | 4 | 5 => rt.story_current_day - 1,
            _ => 5,
        };
    }

    // Scene VISITOR.ADS#3 (the cargo) must not show holiday items, or they
    // would be drawn over the hull when it fills the screen at the end.
    if scene.flags & HOLIDAY_NOK != 0 {
        rt.island.holiday = 0;
    }

    // `JC_ISLAND_POS=x,y` pins the island for testing the scenes that use the
    // random placement.
    if let Ok(pos) = std::env::var("JC_ISLAND_POS") {
        if let Some((x, y)) = pos.split_once(',') {
            if let (Ok(x), Ok(y)) = (x.trim().parse(), y.trim().parse()) {
                rt.island.x_pos = x;
                rt.island.y_pos = y;
            }
        }
    }
}

/// `storyPlay()`: the main screensaver loop.
pub fn play_story(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &crate::resource::Resources,
    sound: &mut Sound,
) {
    rt.init(gfx);
    ads::ads_play_intro(gfx, rt, resources);

    loop {
        update_current_day(rt);
        calculate_island_from_date_and_time(rt);

        let mut unwanted_flags = 0u16;

        let final_scene_index = pick_scene(rt, FINAL, unwanted_flags, rt.story_current_day);
        let final_scene = SCENES[final_scene_index];

        if final_scene.flags & ISLAND != 0 {
            calculate_island_from_scene(rt, &final_scene);
            ads::ads_init_island(gfx, rt, resources);
        } else {
            ads::ads_no_island(gfx);
        }

        let mut prev_spot = -1;
        let mut prev_hdg = -1;

        if final_scene.flags & FIRST == 0 {
            let mut wanted_flags = 0u16;
            unwanted_flags |= FINAL;

            if rt.island.low_tide {
                wanted_flags |= LOWTIDE_OK;
            }

            if rt.island.x_pos != 0 || rt.island.y_pos != 0 {
                wanted_flags |= VARPOS_OK;
            }

            // Note: the original evaluates `6 + (rand() % 14)` on *every* loop
            // check, so each iteration consumes a random number and the loop
            // length is re-rolled as it goes.  Reproduced deliberately.
            let mut iteration = 0;

            while iteration < 6 + rt.rng.below(14) {
                let scene_index =
                    pick_scene(rt, wanted_flags, unwanted_flags, rt.story_current_day);
                let scene = SCENES[scene_index];
                if prev_spot != -1 {
                    ads::ads_play_walk(
                        gfx,
                        rt,
                        resources,
                        prev_spot,
                        prev_hdg,
                        scene.spot_start,
                        scene.hdg_start,
                    );
                }

                rt.ttm_dx = rt.island.x_pos
                    + if scene.flags & LEFT_ISLAND != 0 {
                        272
                    } else {
                        0
                    };
                rt.ttm_dy = rt.island.y_pos;

                if scene.day_no != 0 {
                    sound.play(0);
                }

                play(
                    gfx,
                    rt,
                    resources,
                    sound,
                    scene.ads_name,
                    scene.ads_tag_no as u16,
                );

                unwanted_flags |= FIRST;
                prev_spot = scene.spot_end;
                prev_hdg = scene.hdg_end;
                iteration += 1;
            }
        }

        if prev_spot != -1 {
            ads::ads_play_walk(
                gfx,
                rt,
                resources,
                prev_spot,
                prev_hdg,
                final_scene.spot_start,
                final_scene.hdg_start,
            );
        }

        if final_scene.flags & ISLAND != 0 {
            rt.ttm_dx = rt.island.x_pos
                + if final_scene.flags & LEFT_ISLAND != 0 {
                    272
                } else {
                    0
                };
            rt.ttm_dy = rt.island.y_pos;
        } else {
            rt.ttm_dx = 0;
            rt.ttm_dy = 0;
        }

        if final_scene.day_no != 0 {
            sound.play(0);
        }

        play(
            gfx,
            rt,
            resources,
            sound,
            final_scene.ads_name,
            final_scene.ads_tag_no as u16,
        );

        gfx.fade_out();

        if final_scene.flags & ISLAND != 0 {
            ads::ads_release_island(rt);
        }
    }
}
