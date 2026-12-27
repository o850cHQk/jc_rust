//! The ADS (scene sequencer) interpreter and the scene scheduler.
//!
//! An `.ADS` resource is a small program that lists the TTMs it may play and
//! the conditions under which they are started or stopped.  The engine keeps
//! up to ten TTM threads alive at once, each with its own layer, and ticks
//! them independently.
//!
//! Ported from `ads.c`.

use crate::graphics::{load_bmp, Canvas, Gfx};
use crate::island::{self, IslandState};
use crate::resource::{AdsResource, Resources};
use crate::sound::Sound;
use crate::ttm::{
    find_tag, load_ttm, play as ttm_play, ScriptTag, TtmSlot, TtmThread, MAX_TTM_SLOTS,
    MAX_TTM_THREADS,
};
use crate::utils::{debug_msg, peek_u16, peek_u16_block, Rng};
use crate::walk::{self, Walk};

/// Sprite slot used by the island background thread (the original keeps a
/// separate `ttmBackgroundSlot` that is not part of `ttmSlots[]`).
pub const BG_SLOT: usize = MAX_TTM_SLOTS;
/// Sprite slot used by the holiday decoration thread.
pub const HOLIDAY_SLOT: usize = MAX_TTM_SLOTS + 1;

const NUM_SLOTS: usize = MAX_TTM_SLOTS + 2;

const MAX_ADS_CHUNKS: usize = 100;
const MAX_RANDOM_OPS: usize = 10;

/// Instruction types accepted by the random block.
const OP_ADD_SCENE: u8 = 0;
const OP_STOP_SCENE: u8 = 1;
const OP_NOP: u8 = 2;

/// A block of the ADS script that runs once the scene `(slot, tag)` finishes.
#[derive(Clone, Copy)]
struct Chunk {
    scene_slot: u16,
    scene_tag: u16,
    offset: u32,
}

#[derive(Clone, Copy)]
struct RandOp {
    kind: u8,
    slot: u16,
    tag: u16,
    num_plays: u16,
    weight: u16,
}

/// Every piece of state the ADS interpreter and the scene scheduler need.
pub struct AdsRuntime {
    pub slots: Vec<TtmSlot>,
    pub threads: Vec<TtmThread>,
    pub background_thread: TtmThread,
    pub holiday_thread: TtmThread,
    pub island: IslandState,
    /// `ttmDx` / `ttmDy`: origin of the scene currently being played.
    pub ttm_dx: i32,
    pub ttm_dy: i32,
    pub rng: Rng,
    pub walk: Walk,
    /// The day of the story (1..=11), see `story.rs`.
    pub story_current_day: i32,
    chunks: Vec<Chunk>,
    chunks_local: Vec<Chunk>,
    ads_tags: Vec<ScriptTag>,
    rand_ops: Vec<RandOp>,
    num_threads: usize,
    stop_requested: bool,
}

impl AdsRuntime {
    pub fn new() -> AdsRuntime {
        AdsRuntime {
            slots: (0..NUM_SLOTS).map(|_| TtmSlot::new()).collect(),
            threads: (0..MAX_TTM_SLOTS).map(TtmThread::new).collect(),
            background_thread: TtmThread::new(0),
            holiday_thread: TtmThread::new(0),
            island: IslandState::new(),
            ttm_dx: 0,
            ttm_dy: 0,
            rng: Rng::new(),
            walk: Walk::new(),
            story_current_day: 1,
            chunks: Vec::with_capacity(MAX_ADS_CHUNKS),
            chunks_local: Vec::with_capacity(1),
            ads_tags: Vec::new(),
            rand_ops: Vec::with_capacity(MAX_RANDOM_OPS),
            num_threads: 0,
            stop_requested: false,
        }
    }

    /// `adsInit()`
    pub fn init(&mut self, gfx: &mut Gfx) {
        for slot in self.slots.iter_mut() {
            slot.reset();
        }

        for thread in self.threads.iter_mut() {
            thread.is_running = 0;
            thread.timer = 0;
        }

        gfx.update_delay = 0;
        self.background_thread.is_running = 0;
        self.holiday_thread.is_running = 0;
        self.num_threads = 0;
        self.stop_requested = false;
    }
}

impl Default for AdsRuntime {
    fn default() -> Self {
        AdsRuntime::new()
    }
}

fn thread_layers(rt: &AdsRuntime) -> Vec<&Canvas> {
    rt.threads
        .iter()
        .filter(|thread| thread.is_running != 0)
        .filter_map(|thread| thread.ttm_layer.as_ref())
        .collect()
}

fn holiday_layer(rt: &AdsRuntime) -> Option<&Canvas> {
    if rt.holiday_thread.is_running != 0 {
        rt.holiday_thread.ttm_layer.as_ref()
    } else {
        None
    }
}

/// `adsLoad()`: bookmarks every tag of the ADS script and collects the blocks
/// that must run when a scene ends.
fn ads_load(rt: &mut AdsRuntime, data: &[u8], num_tags: u16, tag: u16) -> u32 {
    let mut offset = 0usize;
    let mut args = [0u16; 10];
    let mut tag_offset = 0u32;
    let mut bookmarking_chunks = false;
    let mut bookmarking_if_not_runnings = false;

    rt.chunks.clear();
    rt.chunks_local.clear();
    rt.ads_tags.clear();

    while offset < data.len() {
        let opcode = peek_u16(data, &mut offset);

        match opcode {
            0x1350 => {
                // IF_LASTPLAYED
                if bookmarking_chunks {
                    bookmarking_if_not_runnings = false;
                    peek_u16_block(data, &mut offset, 2, &mut args);
                    rt.chunks.push(Chunk {
                        scene_slot: args[0],
                        scene_tag: args[1],
                        offset: offset as u32,
                    });
                } else {
                    offset += 2 << 1;
                }
            }

            0x1360 => {
                // IF_NOT_RUNNING: only the ones preceding the first
                // IF_LASTPLAYED / IF_IS_RUNNING of a block are bookmarked.
                if bookmarking_chunks && bookmarking_if_not_runnings {
                    peek_u16_block(data, &mut offset, 2, &mut args);
                    rt.chunks.push(Chunk {
                        scene_slot: args[0],
                        scene_tag: args[1],
                        offset: offset as u32,
                    });
                } else {
                    offset += 2 << 1;
                }
            }

            0x1370 => {
                // IF_IS_RUNNING
                bookmarking_if_not_runnings = false;
                offset += 2 << 1;
            }

            0x1070 => offset += 2 << 1,
            0x1330 => offset += 2 << 1,
            0x1420 => {}
            0x1430 => {} // OR
            0x1510 => {}
            0x1520 => offset += 5 << 1,
            0x2005 => offset += 4 << 1,
            0x2010 => offset += 3 << 1,
            0x2014 => {}
            0x3010 => {}
            0x3020 => offset += 1 << 1,
            0x30ff => {}
            0x4000 => offset += 3 << 1,
            0xf010 => {}
            0xf200 => offset += 1 << 1,
            0xffff => {}
            0xfff0 => {}

            _ => {
                rt.ads_tags.push(ScriptTag {
                    id: opcode,
                    offset: offset as u32,
                });

                if opcode == tag {
                    tag_offset = offset as u32;
                    bookmarking_chunks = true;
                    bookmarking_if_not_runnings = true;
                } else {
                    bookmarking_chunks = false;
                    bookmarking_if_not_runnings = false;
                }
            }
        }
    }

    if rt.ads_tags.len() != num_tags as usize {
        debug_msg!("Warning : didn't find every tag in ADS data");
    }

    if tag_offset == 0 {
        debug_msg!(
            "Warning : ADS tag #{} not found, starting from offset 0",
            tag
        );
    }

    tag_offset
}

/// `adsFindTag()`
fn ads_find_tag(rt: &AdsRuntime, wanted: u16) -> u32 {
    match rt.ads_tags.iter().find(|tag| tag.id == wanted) {
        Some(tag) => tag.offset,
        None => {
            eprintln!("Warning : ADS tag #{wanted} not found, returning offset 0000");
            0
        }
    }
}

/// `adsAddScene()`: starts a new TTM thread on the requested scene.
fn ads_add_scene(gfx: &mut Gfx, rt: &mut AdsRuntime, slot_no: u16, tag: u16, arg3: u16) {
    for thread in rt.threads.iter() {
        if thread.is_running == 1 && thread.scene_slot == slot_no && thread.scene_tag == tag {
            debug_msg!(
                "({},{}) thread is already running - didn't add extra one",
                slot_no,
                tag
            );
            return;
        }
    }

    let index = match rt.threads.iter().position(|thread| thread.is_running == 0) {
        Some(index) => index,
        None => {
            eprintln!("Warning : no free TTM thread available (MAX_TTM_THREADS reached)");
            return;
        }
    };

    let layer = gfx.new_layer();
    let ip = if slot_no != 0 {
        find_tag(&rt.slots[slot_no as usize], tag)
    } else {
        0
    };

    let thread = &mut rt.threads[index];
    thread.ttm_slot = slot_no as usize;
    thread.is_running = 1;
    thread.scene_slot = slot_no;
    thread.scene_tag = tag;
    thread.scene_timer = 0;
    thread.scene_iterations = 0;
    thread.delay = 4;
    thread.timer = 0;
    thread.next_goto_offset = 0;
    thread.selected_bmp_slot = 0;
    thread.fg_color = 0x0f;
    thread.bg_color = 0x0f;
    thread.ip = ip;
    thread.layer_is_background = false;
    thread.ttm_layer = Some(layer);

    let signed = arg3 as i16;
    if signed < 0 {
        thread.scene_timer = -signed;
    } else if signed > 0 {
        thread.scene_iterations = arg3 - 1;
    }

    rt.num_threads += 1;
}

/// `adsStopScene()`
fn ads_stop_scene(rt: &mut AdsRuntime, scene_no: usize) {
    rt.threads[scene_no].ttm_layer = None;
    rt.threads[scene_no].is_running = 0;
    rt.num_threads -= 1;
}

/// `adsStopSceneByTtmTag()`
fn ads_stop_scene_by_ttm_tag(rt: &mut AdsRuntime, slot_no: u16, tag: u16) {
    for index in 0..MAX_TTM_THREADS {
        if rt.threads[index].is_running != 0
            && rt.threads[index].scene_slot == slot_no
            && rt.threads[index].scene_tag == tag
        {
            ads_stop_scene(rt, index);
        }
    }
}

/// `isSceneRunning()`
fn is_scene_running(rt: &AdsRuntime, slot_no: u16, tag: u16) -> bool {
    rt.threads.iter().any(|thread| {
        thread.is_running == 1 && thread.scene_slot == slot_no && thread.scene_tag == tag
    })
}

fn random_start(rt: &mut AdsRuntime) {
    rt.rand_ops.clear();
}

fn random_add_scene(rt: &mut AdsRuntime, slot: u16, tag: u16, num_plays: u16, weight: u16) {
    rt.rand_ops.push(RandOp {
        kind: OP_ADD_SCENE,
        slot,
        tag,
        num_plays,
        weight,
    });
}

fn random_stop_scene(rt: &mut AdsRuntime, slot: u16, tag: u16, weight: u16) {
    rt.rand_ops.push(RandOp {
        kind: OP_STOP_SCENE,
        slot,
        tag,
        num_plays: 0,
        weight,
    });
}

fn random_nop(rt: &mut AdsRuntime, weight: u16) {
    rt.rand_ops.push(RandOp {
        kind: OP_NOP,
        slot: 0,
        tag: 0,
        num_plays: 0,
        weight,
    });
}

/// `adsRandomPickOp()`: weighted pick inside a `RANDOM` block.
fn random_pick_op(rt: &mut AdsRuntime) -> usize {
    let total_weight: u32 = rt.rand_ops.iter().map(|op| op.weight as u32).sum();

    if total_weight == 0 {
        return 0;
    }

    let pick = rt.rng.below(total_weight as usize) as u32;
    let mut partial = 0u32;

    for (index, op) in rt.rand_ops.iter().enumerate() {
        partial += op.weight as u32;
        if pick < partial {
            return index;
        }
    }

    rt.rand_ops.len() - 1
}

fn random_end(gfx: &mut Gfx, rt: &mut AdsRuntime) {
    if rt.rand_ops.is_empty() {
        debug_msg!("RANDOM : no operation to choose from");
        return;
    }

    let index = random_pick_op(rt);
    let op = rt.rand_ops[index];

    match op.kind {
        OP_ADD_SCENE => {
            debug_msg!("RANDOM: chose ADD_SCENE {} {}", op.slot, op.tag);
            ads_add_scene(gfx, rt, op.slot, op.tag, op.num_plays);
        }
        OP_STOP_SCENE => {
            debug_msg!("RANDOM: chose STOP_SCENE {} {}", op.slot, op.tag);
            ads_stop_scene_by_ttm_tag(rt, op.slot, op.tag);
        }
        _ => debug_msg!("RANDOM: chose NOP"),
    }
}

/// `adsPlayChunk()`: runs one block of the ADS script.
fn ads_play_chunk(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &Resources,
    data: &[u8],
    start: u32,
) {
    let mut offset = start as usize;
    let mut args = [0u16; 10];
    let mut in_rand_block = false;
    let mut in_or_block = false;
    let mut in_skip_block = false;
    let mut in_if_lastplayed_local = false;
    let mut continue_loop = true;

    while continue_loop && offset < data.len() {
        let opcode = peek_u16(data, &mut offset);

        match opcode {
            0x1070 => {
                // Local IF_LASTPLAYED, inside a chunk: it overrides the global
                // ones (only in ACTIVITY.ADS tag 7).
                peek_u16_block(data, &mut offset, 2, &mut args);
                debug_msg!("IF_LASTPLAYED_LOCAL");
                in_if_lastplayed_local = true;
                rt.chunks_local.push(Chunk {
                    scene_slot: args[0],
                    scene_tag: args[1],
                    offset: offset as u32,
                });
            }

            0x1330 => {
                // Always right before an ADD_SCENE with the same (ttm, tag);
                // seems to be a synonym of IF_NOT_RUNNING.
                peek_u16_block(data, &mut offset, 2, &mut args);
                debug_msg!("IF_UNKNOWN_1 {} {}", args[0], args[1]);
            }

            0x1350 => {
                peek_u16_block(data, &mut offset, 2, &mut args);
                debug_msg!("IF_LASTPLAYED {} {}", args[0], args[1]);

                if !in_or_block {
                    continue_loop = false;
                }

                in_or_block = false;
            }

            0x1360 => {
                peek_u16_block(data, &mut offset, 2, &mut args);
                debug_msg!("IF_NOT_RUNNING {} {}", args[0], args[1]);
                if is_scene_running(rt, args[0], args[1]) {
                    in_skip_block = true;
                }
            }

            0x1370 => {
                peek_u16_block(data, &mut offset, 2, &mut args);
                debug_msg!("IF_IS_RUNNING {} {}", args[0], args[1]);
                in_skip_block = !is_scene_running(rt, args[0], args[1]);
            }

            0x1420 => debug_msg!("AND"),

            0x1430 => {
                debug_msg!("OR");
                in_or_block = true;
            }

            0x1510 => {
                // PLAY_SCENE: in fact a sort of closing brace for a block.
                debug_msg!("PLAY_SCENE");
                if in_skip_block {
                    in_skip_block = false;
                } else {
                    continue_loop = false;
                }
            }

            0x1520 => {
                // ADD_SCENE_LOCAL
                peek_u16_block(data, &mut offset, 5, &mut args);
                debug_msg!("ADD_SCENE_LOCAL");

                if in_if_lastplayed_local {
                    // First pass: the scene was queued by IF_LASTPLAYED_LOCAL,
                    // nothing more to do for now.
                    in_if_lastplayed_local = false;
                } else {
                    // Second pass, called directly from the scheduler.
                    ads_add_scene(gfx, rt, args[1], args[2], args[3]);
                }
            }

            0x2005 => {
                peek_u16_block(data, &mut offset, 4, &mut args);
                debug_msg!("ADD_SCENE {} {} {} {}", args[0], args[1], args[2], args[3]);

                if !in_skip_block {
                    if in_rand_block {
                        random_add_scene(rt, args[0], args[1], args[2], args[3]);
                    } else {
                        ads_add_scene(gfx, rt, args[0], args[1], args[2]);
                    }
                }
            }

            0x2010 => {
                peek_u16_block(data, &mut offset, 3, &mut args);
                debug_msg!("STOP_SCENE {} {} {}", args[0], args[1], args[2]);

                if !in_skip_block {
                    if in_rand_block {
                        random_stop_scene(rt, args[0], args[1], args[2]);
                    } else {
                        ads_stop_scene_by_ttm_tag(rt, args[0], args[1]);
                    }
                }
            }

            0x3010 => {
                debug_msg!("RANDOM_START");
                random_start(rt);
                in_rand_block = true;
            }

            0x3020 => {
                peek_u16_block(data, &mut offset, 1, &mut args);
                debug_msg!("NOP");
                if in_rand_block {
                    random_nop(rt, args[0]);
                }
            }

            0x30ff => {
                debug_msg!("RANDOM_END");
                random_end(gfx, rt);
                in_rand_block = false;
            }

            0x4000 => {
                peek_u16_block(data, &mut offset, 3, &mut args);
                debug_msg!("UNKNOWN_6");
            }

            0xf010 => debug_msg!("FADE_OUT"),

            0xf200 => {
                peek_u16_block(data, &mut offset, 1, &mut args);
                debug_msg!("GOSUB_TAG {}", args[0]);
                // Only used by STAND.ADS to reach tag 14, which holds a
                // single scene.
                let sub_offset = ads_find_tag(rt, args[0]);
                ads_play_chunk(gfx, rt, resources, data, sub_offset);
            }

            0xffff => {
                debug_msg!("END");
                if in_skip_block {
                    in_skip_block = false;
                } else {
                    rt.stop_requested = true;
                }
            }

            0xfff0 => debug_msg!("END_IF"),

            _ => debug_msg!(":TAG {}\n", opcode),
        }
    }
}

/// `adsPlayTriggeredChunks()`
fn ads_play_triggered_chunks(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &Resources,
    data: &[u8],
    slot_no: u16,
    tag: u16,
) {
    if !rt.chunks_local.is_empty() {
        for index in 0..rt.chunks_local.len() {
            if rt.chunks_local[index].scene_slot == slot_no
                && rt.chunks_local[index].scene_tag == tag
            {
                let offset = rt.chunks_local[index].offset;
                ads_play_chunk(gfx, rt, resources, data, offset);
                rt.chunks_local.remove(index);
                break;
            }
        }
    } else {
        for index in 0..rt.chunks.len() {
            if rt.chunks[index].scene_slot == slot_no && rt.chunks[index].scene_tag == tag {
                let offset = rt.chunks[index].offset;
                ads_play_chunk(gfx, rt, resources, data, offset);
            }
        }
    }
}

/// `adsPlay()`: plays one ADS script from the requested tag to its end.
pub fn ads_play(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &Resources,
    sound: &mut Sound,
    ads_name: &str,
    ads_tag: u16,
) {
    let ads: &AdsResource = resources.find_ads(ads_name);

    debug_msg!(
        "\n\n========== Playing ADS: {}:{} ==========",
        ads.res_name,
        ads_tag
    );

    let data = ads.uncompressed_data.clone();

    for res in ads.res.iter() {
        let ttm = resources.find_ttm(&res.name);
        load_ttm(&mut rt.slots[res.id as usize], ttm);
    }

    let offset = ads_load(rt, &data, ads.tags.len() as u16, ads_tag);

    rt.stop_requested = false;
    gfx.update_delay = 0;

    // Play the first ADS chunk of the sequence.
    ads_play_chunk(gfx, rt, resources, &data, offset);

    // Main ADS loop.
    while rt.num_threads > 0 {
        if rt.background_thread.is_running != 0 && rt.background_thread.timer == 0 {
            debug_msg!("    ------> Animate bg");
            rt.background_thread.timer = rt.background_thread.delay;
            let bg_slot = rt.background_thread.ttm_slot;
            let island = &mut rt.island;
            let slot = &rt.slots[bg_slot];
            island::animate(gfx, island, slot);
        }

        for index in 0..MAX_TTM_THREADS {
            // Call ttm_play() for each thread whose timer reached 0.
            if rt.threads[index].is_running != 0 && rt.threads[index].timer == 0 {
                debug_msg!("    ------> Thread #{}", index);
                rt.threads[index].timer = rt.threads[index].delay;
                let slot_no = rt.threads[index].ttm_slot;
                let origin = (rt.ttm_dx, rt.ttm_dy);
                ttm_play(
                    &mut rt.threads[index],
                    &mut rt.slots[slot_no],
                    gfx,
                    resources,
                    sound,
                    origin,
                );
            }
        }

        debug_threads(rt);

        let layers = thread_layers(rt);
        let holiday = holiday_layer(rt);
        gfx.update_display(&layers, holiday);

        // Determine the shortest timer of all threads.
        let mut mini: u16 = 300;

        if rt.background_thread.is_running != 0 {
            mini = rt.background_thread.timer;
        }

        for thread in rt.threads.iter() {
            if thread.is_running != 0 {
                if thread.delay < mini {
                    mini = thread.delay;
                }
                if thread.timer < mini {
                    mini = thread.timer;
                }
            }
        }

        // Decrease every timer by the shortest one, and wait that long.
        rt.background_thread.timer = rt.background_thread.timer.wrapping_sub(mini);

        for thread in rt.threads.iter_mut() {
            if thread.is_running != 0 {
                thread.timer = thread.timer.wrapping_sub(mini);
            }
        }

        debug_msg!(" ******* WAIT: {} ticks *******\n", mini);
        gfx.update_delay = mini;

        // Housekeeping: jumps, scene timers and thread reaping.
        for index in 0..MAX_TTM_THREADS {
            if rt.threads[index].is_running != 0 && rt.threads[index].timer == 0 {
                if rt.threads[index].next_goto_offset != 0 {
                    rt.threads[index].ip = rt.threads[index].next_goto_offset;
                    rt.threads[index].next_goto_offset = 0;
                }

                if rt.threads[index].scene_timer > 0 {
                    rt.threads[index].scene_timer -= rt.threads[index].delay as i16;
                    if rt.threads[index].scene_timer <= 0 {
                        rt.threads[index].is_running = 2;
                    }
                }

                if rt.threads[index].is_running == 2 {
                    if rt.threads[index].scene_iterations != 0 {
                        rt.threads[index].scene_iterations -= 1;
                        rt.threads[index].is_running = 1;
                        let slot_no = rt.threads[index].scene_slot as usize;
                        let tag = rt.threads[index].scene_tag;
                        rt.threads[index].ip = find_tag(&rt.slots[slot_no], tag);
                    } else {
                        let slot_no = rt.threads[index].scene_slot;
                        let tag = rt.threads[index].scene_tag;
                        ads_stop_scene(rt, index);

                        if !rt.stop_requested {
                            ads_play_triggered_chunks(gfx, rt, resources, &data, slot_no, tag);
                        }
                    }
                }
            }
        }
    }

    for slot in rt.slots[..MAX_TTM_SLOTS].iter_mut() {
        slot.reset();
    }

    gfx.release_saved_layer();
}

fn debug_threads(rt: &AdsRuntime) {
    if !crate::utils::debug_mode() {
        return;
    }

    debug_msg!("\n  +------ THREADS: {} -------", rt.num_threads);

    if rt.background_thread.is_running != 0 {
        debug_msg!("  |");
        debug_msg!("  | #bg:");
        debug_msg!("  |   delay........... {}", rt.background_thread.delay);
        debug_msg!("  |   timer........... {}", rt.background_thread.timer);
    }

    for (index, thread) in rt.threads.iter().enumerate() {
        if thread.is_running != 0 {
            debug_msg!("  |");
            debug_msg!(
                "  | #{}: ({},{})",
                index,
                thread.scene_slot,
                thread.scene_tag
            );
            debug_msg!("  |   sceneTimer...... {}", thread.scene_timer);
            debug_msg!("  |   isRunning....... {}", thread.is_running);
            debug_msg!("  |   offset.......... {}", thread.ip);
            debug_msg!("  |   nextGotoOffset.. {}", thread.next_goto_offset);
            debug_msg!("  |   delay........... {}", thread.delay);
            debug_msg!("  |   timer........... {}", thread.timer);
        }
    }

    debug_msg!("  +-------------------------\n");
}

/// `adsPlaySingleTtm()`: plays one whole TTM scene, ignoring the ADS layer.
pub fn ads_play_single_ttm(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &Resources,
    sound: &mut Sound,
    ttm_name: &str,
) {
    rt.init(gfx);

    let ttm = resources.find_ttm(ttm_name);
    load_ttm(&mut rt.slots[0], ttm);
    ads_add_scene(gfx, rt, 0, 0, 0);
    rt.threads[0].ip = 0;

    while (rt.threads[0].ip as usize) < rt.slots[0].data_size() {
        let origin = (rt.ttm_dx, rt.ttm_dy);
        ttm_play(
            &mut rt.threads[0],
            &mut rt.slots[0],
            gfx,
            resources,
            sound,
            origin,
        );
        rt.threads[0].is_running = 1;

        let layers = thread_layers(rt);
        gfx.update_display(&layers, None);
        gfx.update_delay = rt.threads[0].delay;
    }

    ads_stop_scene(rt, 0);
    rt.slots[0].reset();
}

/// `adsPlayIntro()`
pub fn ads_play_intro(gfx: &mut Gfx, rt: &mut AdsRuntime, resources: &Resources) {
    let scr = resources.find_scr("INTRO.SCR");
    gfx.load_screen(scr);
    gfx.update_delay = 100;
    let layers = thread_layers(rt);
    gfx.update_display(&layers, None);
    gfx.fade_out();
    rt.slots[0].reset();
}

/// `adsInitIsland()`: builds the island background and its animation thread.
pub fn ads_init_island(gfx: &mut Gfx, rt: &mut AdsRuntime, resources: &Resources) {
    rt.background_thread = TtmThread::new(BG_SLOT);
    rt.background_thread.is_running = 3;
    rt.background_thread.delay = 40;
    rt.background_thread.timer = 0;
    rt.background_thread.layer_is_background = true;

    island::init(gfx, rt, resources);

    rt.holiday_thread = TtmThread::new(HOLIDAY_SLOT);
    rt.holiday_thread.is_running = 0;
    rt.holiday_thread.delay = 0;
    rt.holiday_thread.timer = 0;

    island::init_holiday(gfx, rt, resources);
}

/// `adsReleaseIsland()`
pub fn ads_release_island(gfx: &mut Gfx, rt: &mut AdsRuntime) {
    rt.background_thread.is_running = 0;
    rt.background_thread.ttm_layer = None;
    let bg_slot = rt.background_thread.ttm_slot;
    rt.slots[bg_slot].reset();

    if rt.holiday_thread.is_running != 0 {
        rt.holiday_thread.is_running = 0;
        rt.holiday_thread.ttm_layer = None;
    }

    let _ = gfx;
}

/// `adsNoIsland()`
pub fn ads_no_island(gfx: &mut Gfx) {
    gfx.update_delay = 0;
    gfx.init_empty_background();
}

/// `adsPlayWalk()`: makes Johnny walk from one spot of the island to another.
pub fn ads_play_walk(
    gfx: &mut Gfx,
    rt: &mut AdsRuntime,
    resources: &Resources,
    from_spot: i32,
    from_hdg: i32,
    to_spot: i32,
    to_hdg: i32,
) {
    ads_add_scene(gfx, rt, 0, 0, 0);

    let bmp = resources.find_bmp("JOHNWALK.BMP");
    let pal = gfx.pal.clone();
    load_bmp(&pal, &mut rt.slots[0], 0, bmp);

    rt.threads[0].timer = 6;
    rt.threads[0].delay = 6;

    walk::init(
        &mut rt.walk,
        &mut rt.rng,
        from_spot,
        from_hdg,
        to_spot,
        to_hdg,
    );

    let bg_slot = rt.background_thread.ttm_slot;
    let island_pos = (rt.island.x_pos, rt.island.y_pos);

    let delay = walk::animate(
        &mut rt.walk,
        &mut rt.threads[0],
        &rt.slots[0],
        &rt.slots[bg_slot],
        island_pos,
    );
    rt.threads[0].delay = delay;

    while rt.threads[0].delay != 0 {
        if rt.background_thread.timer == 0 {
            debug_msg!("    ------> Animate bg");
            rt.background_thread.timer = rt.background_thread.delay;
            let island = &mut rt.island;
            let slot = &rt.slots[bg_slot];
            island::animate(gfx, island, slot);
        }

        if rt.threads[0].timer == 0 {
            debug_msg!("    ------> Animate walking");
            let delay = walk::animate(
                &mut rt.walk,
                &mut rt.threads[0],
                &rt.slots[0],
                &rt.slots[bg_slot],
                island_pos,
            );
            rt.threads[0].timer = delay;
            rt.threads[0].delay = delay;
        }

        let layers = thread_layers(rt);
        let holiday = holiday_layer(rt);
        gfx.update_display(&layers, holiday);

        let mini = rt.background_thread.timer.min(rt.threads[0].timer);

        rt.background_thread.timer = rt.background_thread.timer.wrapping_sub(mini);
        rt.threads[0].timer = rt.threads[0].timer.wrapping_sub(mini);

        debug_msg!(" ******* WAIT: {} ticks *******\n", mini);
        gfx.update_delay = mini;
    }

    ads_stop_scene(rt, 0);
}

/// `adsPlayBench()`: renders the same sprite on 1, 4 and 8 layers and reports
/// the frame rate of each.
pub fn ads_play_bench(gfx: &mut Gfx, resources: &Resources) {
    use crate::bench;

    let nums_layers = [1usize, 4, 8];
    let mut rt = AdsRuntime::new();

    rt.init(gfx);

    for index in 0..8 {
        rt.threads[index].ttm_slot = 0;
        rt.threads[index].is_running = 1;
        rt.threads[index].selected_bmp_slot = 0;
        rt.threads[index].ttm_layer = Some(gfx.new_layer());
    }

    bench::init(gfx, resources, &mut rt.slots[0]);
    gfx.update_delay = 0;

    let timer = gfx.sdl().timer().ok();

    for num_layers in nums_layers {
        for (index, thread) in rt.threads.iter_mut().enumerate() {
            thread.is_running = if index < num_layers { 1 } else { 0 };
        }

        let start = timer.as_ref().map(|timer| timer.ticks()).unwrap_or(0);
        let mut counter = 0u32;
        let mut x = 10;

        while timer
            .as_ref()
            .map(|timer| timer.ticks())
            .unwrap_or(0)
            .wrapping_sub(start)
            <= 3000
        {
            for index in 0..num_layers {
                let slot = &rt.slots[0];
                bench::play(&mut rt.threads[index], slot, &mut x, index);
            }

            let layers = thread_layers(&rt);
            gfx.update_display(&layers, None);

            counter += 1;
        }

        println!(" {num_layers}-layers test --> {} fps", counter / 3);
    }

    for index in 0..8 {
        ads_stop_scene(&mut rt, index);
    }

    rt.slots[0].reset();
}
