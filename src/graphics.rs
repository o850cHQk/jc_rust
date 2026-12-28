//! Software rendering: layers, palette and the drawing primitives used by the
//! TTM scripts.
//!
//! The original draws on SDL2 surfaces (one per TTM thread, plus the
//! background and an optional "saved zones" layer) and blits them onto the
//! window surface, in order.  This port keeps the same layered model but
//! composites on 32-bit RGB canvases itself, then copies the finished image
//! into the SDL window surface.  Pixel behaviour — colour keying, clip zones,
//! the Bresenham routines, the `+2` in `COPY_ZONE_TO_BG` — follows
//! `graphics.c`.

use sdl2::pixels::PixelMasks;
use sdl2::video::Window;
use sdl2::Sdl;

use crate::events;
use crate::resource::{BmpResource, PalResource, ScrResource};
use crate::ttm::{TtmSlot, MAX_BMP_SLOTS};
use crate::utils::{fatal_error, FrameHasher};

pub const SCREEN_W: usize = 640;
pub const SCREEN_H: usize = 480;

/// Colour used as the transparency key on every layer and sprite.
pub const MAGIC: u32 = 0x00a8_00a8;

/// The 16 colours of `JOHNCAST.PAL`, expanded from 6 to 8 bits per channel.
#[derive(Clone)]
pub struct Palette {
    pub rgb: [u32; 16],
}

impl Palette {
    pub fn from_resource(pal: &PalResource) -> Palette {
        let mut rgb = [0u32; 16];
        for (dest, color) in rgb.iter_mut().zip(pal.colors.iter()) {
            let r = (color.r as u32) << 2;
            let g = (color.g as u32) << 2;
            let b = (color.b as u32) << 2;
            *dest = (r << 16) | (g << 8) | b;
        }
        Palette { rgb }
    }

    /// Colour of a script's palette index.
    ///
    /// TTM scripts may pass indices above 15 (e.g. `SET_COLORS 207 207` in
    /// SASKDATE.TTM): the original indexes a 16-entry `uint8 [16][4]` table
    /// with that byte, reading past the array into zeroed static memory, so
    /// such colours come out black.  Reproduced here deliberately, instead of
    /// wrapping the index, so the rendering matches.
    pub fn color(&self, index: u8) -> u32 {
        match self.rgb.get(index as usize) {
            Some(&color) => color,
            None => 0,
        }
    }
}

/// A drawing surface with a clip zone and a drawing origin.
///
/// The origin reproduces the global `grDx` / `grDy` of the original engine,
/// which shifted every coordinate so a scene could be drawn anywhere on
/// screen (that is how the island ends up in a random place).
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u32>,
    pub clip: Option<(i32, i32, i32, i32)>,
    pub dx: i32,
    pub dy: i32,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas {
            w,
            h,
            pixels: vec![0; w * h],
            clip: None,
            dx: 0,
            dy: 0,
        }
    }

    pub fn new_transparent(w: usize, h: usize) -> Canvas {
        let mut canvas = Canvas::new(w, h);
        canvas.fill_all(MAGIC);
        canvas
    }

    pub fn fill_all(&mut self, color: u32) {
        self.pixels.iter_mut().for_each(|px| *px = color);
    }

    fn clip_bounds(&self) -> (i32, i32, i32, i32) {
        self.clip.unwrap_or((0, 0, self.w as i32, self.h as i32))
    }

    /// `grSetClipZone()`
    pub fn set_clip(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let x1 = ((x1 + self.dx) as i16 as i32).clamp(0, self.w as i32);
        let y1 = ((y1 + self.dy) as i16 as i32).clamp(0, self.h as i32);
        let x2 = ((x2 + self.dx) as i16 as i32).clamp(0, self.w as i32);
        let y2 = ((y2 + self.dy) as i16 as i32).clamp(0, self.h as i32);
        self.clip = Some((x1, y1, x2, y2));
    }

    /// Writes one pixel.  Like `grPutPixel()` this ignores the clip zone; only
    /// blits and rectangle fills are clipped.
    pub fn put(&mut self, x: i32, y: i32, color: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.pixels[y as usize * self.w + x as usize] = color;
        }
    }

    /// `SDL_FillRect`: honours the clip zone.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: usize, h: usize, color: u32) {
        let (cx1, cy1, cx2, cy2) = self.clip_bounds();

        let x0 = x.max(cx1);
        let y0 = y.max(cy1);
        let x1 = (x.saturating_add(w as i32)).min(cx2);
        let y1 = (y.saturating_add(h as i32)).min(cy2);

        for yy in y0..y1 {
            for xx in x0..x1 {
                self.put(xx, yy, color);
            }
        }
    }

    /// `SDL_BlitSurface` with an optional colour key.
    pub fn blit(&mut self, src: &Canvas, dx: i32, dy: i32, colorkey: Option<u32>) {
        self.blit_rect(src, 0, 0, src.w, src.h, dx, dy, colorkey);
    }

    pub fn blit_rect(
        &mut self,
        src: &Canvas,
        sx: i32,
        sy: i32,
        sw: usize,
        sh: usize,
        dx: i32,
        dy: i32,
        colorkey: Option<u32>,
    ) {
        let (cx1, cy1, cx2, cy2) = self.clip_bounds();

        let src_x0 = sx.max(0);
        let src_y0 = sy.max(0);
        let src_x1 = sx.saturating_add(sw as i32).min(src.w as i32);
        let src_y1 = sy.saturating_add(sh as i32).min(src.h as i32);

        if src_x0 >= src_x1 || src_y0 >= src_y1 {
            return;
        }

        let off_x = dx - sx;
        let off_y = dy - sy;

        let x0 = (src_x0 + off_x).max(cx1);
        let y0 = (src_y0 + off_y).max(cy1);
        let x1 = (src_x1 + off_x).min(cx2);
        let y1 = (src_y1 + off_y).min(cy2);

        for y in y0..y1 {
            for x in x0..x1 {
                let pixel = src.pixels[(y - off_y) as usize * src.w + (x - off_x) as usize];
                if colorkey == Some(pixel) {
                    continue;
                }
                self.put(x, y, pixel);
            }
        }
    }

    // ----------------------------------------------------------------- draw --

    /// `grDrawPixel()`
    pub fn draw_pixel(&mut self, pal: &Palette, x: i32, y: i32, color: u8) {
        let x = (x + self.dx) as i16 as i32;
        let y = (y + self.dy) as i16 as i32;
        self.put(x, y, pal.color(color));
    }

    /// `grDrawHorizontalLine()`: unbounded in x, clipped to the screen in y.
    fn draw_horizontal_line(&mut self, pal: &Palette, x1: i32, x2: i32, y: i32, color: u8) {
        if y < 0 || y > SCREEN_H as i32 - 1 {
            return;
        }

        let x1 = x1.max(0);
        let x2 = x2.min(SCREEN_W as i32 - 1);

        for x in x1..=x2 {
            self.put(x, y, pal.color(color));
        }
    }

    /// `grDrawLine()`, a pixel-perfect Bresenham port (including its 16-bit
    /// arithmetic, so that out-of-range coordinates behave like the original).
    pub fn draw_line(&mut self, pal: &Palette, x1: i32, y1: i32, x2: i32, y2: i32, color: u8) {
        let x1 = (x1 + self.dx) as i16 as i32;
        let y1 = (y1 + self.dy) as i16 as i32;
        let x2 = (x2 + self.dx) as i16 as i32;
        let y2 = (y2 + self.dy) as i16 as i32;

        let mut x = x1 as u16;
        let mut y = y1 as u16;
        let dx = (x2 - x1).unsigned_abs() as u16;
        let dy = (y2 - y1).unsigned_abs() as u16;
        let xinc: i32 = if x2 > x1 { 1 } else { -1 };
        let yinc: i32 = if y2 > y1 { 1 } else { -1 };

        if dy < dx {
            let mut cumul: u16 = (dx + 1) >> 1;

            for _ in 0..dx {
                self.put(x as i32, y as i32, pal.color(color));

                x = x.wrapping_add(xinc as u16);
                cumul = cumul.wrapping_add(dy);

                if cumul > dx {
                    cumul -= dx;
                    y = y.wrapping_add(yinc as u16);
                }
            }
        } else {
            let mut cumul: u16 = (dy + 1) >> 1;

            for _ in 0..dy {
                self.put(x as i32, y as i32, pal.color(color));

                y = y.wrapping_add(yinc as u16);
                cumul = cumul.wrapping_add(dx);

                if cumul > dy {
                    cumul -= dy;
                    x = x.wrapping_add(xinc as u16);
                }
            }
        }
    }

    /// `grDrawRect()`: a filled rectangle.
    pub fn draw_rect(&mut self, pal: &Palette, x: i32, y: i32, width: u16, height: u16, color: u8) {
        let x = (x + self.dx) as i16 as i32;
        let y = (y + self.dy) as i16 as i32;
        self.fill_rect(x, y, width as usize, height as usize, pal.color(color));
    }

    /// `grDrawCircle()`: a filled circle with an optional outline colour.
    pub fn draw_circle(
        &mut self,
        pal: &Palette,
        x1: i32,
        y1: i32,
        width: u16,
        height: u16,
        fg: u8,
        bg: u8,
    ) {
        let x1 = (x1 + self.dx) as i16 as i32;
        let y1 = (y1 + self.dy) as i16 as i32;

        if width != height {
            eprintln!("Warning : grDrawCircle() : unable to draw ellipse");
            return;
        }

        if width % 2 == 1 {
            eprintln!("Warning : grDrawCircle() : unable to process odd diameters");
            return;
        }

        let r: u16 = (width >> 1) - 1;
        let xc: u16 = (x1 as u16).wrapping_add(r);
        let yc: u16 = (y1 as u16).wrapping_add(r);

        let mut x: i16 = 0;
        let mut y: i16 = r as i16;
        let mut d: i32 = 1 - r as i32;

        loop {
            self.draw_horizontal_line(
                pal,
                xc as i32 - x as i32,
                xc as i32 + x as i32 + 1,
                yc as i32 + y as i32 + 1,
                bg,
            );
            self.draw_horizontal_line(
                pal,
                xc as i32 - x as i32,
                xc as i32 + x as i32 + 1,
                yc as i32 - y as i32,
                bg,
            );
            self.draw_horizontal_line(
                pal,
                xc as i32 - y as i32,
                xc as i32 + y as i32 + 1,
                yc as i32 + x as i32 + 1,
                bg,
            );
            self.draw_horizontal_line(
                pal,
                xc as i32 - y as i32,
                xc as i32 + y as i32 + 1,
                yc as i32 - x as i32,
                bg,
            );

            if y - x <= 1 {
                break;
            }

            if d < 0 {
                d += (x as i32) * 2 + 3;
            } else {
                d += ((x as i32) - (y as i32)) * 2 + 5;
                y -= 1;
            }

            x += 1;
        }

        if fg != bg {
            x = 0;
            y = r as i16;
            d = 1 - r as i32;

            loop {
                let fg_color = pal.color(fg);

                self.put(xc as i32 - x as i32, yc as i32 + y as i32 + 1, fg_color);
                self.put(xc as i32 + x as i32 + 1, yc as i32 + y as i32 + 1, fg_color);

                self.put(xc as i32 - x as i32, yc as i32 - y as i32, fg_color);
                self.put(xc as i32 + x as i32 + 1, yc as i32 - y as i32, fg_color);

                self.put(xc as i32 - y as i32, yc as i32 + x as i32 + 1, fg_color);
                self.put(xc as i32 + y as i32 + 1, yc as i32 + x as i32 + 1, fg_color);

                self.put(xc as i32 - y as i32, yc as i32 - x as i32, fg_color);
                self.put(xc as i32 + y as i32 + 1, yc as i32 - x as i32, fg_color);

                if y - x <= 1 {
                    break;
                }

                if d < 0 {
                    d += (x as i32) * 2 + 3;
                } else {
                    d += ((x as i32) - (y as i32)) * 2 + 5;
                    y -= 1;
                }

                x += 1;
            }
        }
    }

    /// `grDrawSprite()`
    pub fn draw_sprite(&mut self, slot: &TtmSlot, x: i32, y: i32, sprite_no: u16, bmp_slot: u16) {
        let slot_no = bmp_slot as usize;

        if slot_no >= MAX_BMP_SLOTS || sprite_no as usize >= slot.num_sprites[slot_no] {
            eprintln!(
                "Warning : grDrawSprite(): less than {} sprites loaded in slot {}",
                sprite_no, bmp_slot
            );
            return;
        }

        let sprite = &slot.sprites[slot_no][sprite_no as usize];
        let x = (x + self.dx) as i16 as i32;
        let y = (y + self.dy) as i16 as i32;
        self.blit(sprite, x, y, Some(MAGIC));
    }

    /// `grDrawSpriteFlip()`: the same sprite, mirrored horizontally.
    pub fn draw_sprite_flip(
        &mut self,
        slot: &TtmSlot,
        x: i32,
        y: i32,
        sprite_no: u16,
        bmp_slot: u16,
    ) {
        let slot_no = bmp_slot as usize;

        if slot_no >= MAX_BMP_SLOTS || sprite_no as usize >= slot.num_sprites[slot_no] {
            eprintln!(
                "Warning : grDrawSpriteFlip(): less than {} sprites loaded in slot {}",
                sprite_no, bmp_slot
            );
            return;
        }

        let sprite = &slot.sprites[slot_no][sprite_no as usize];
        let x = (x + self.dx) as i16 as i32 + sprite.w as i32 - 1;
        let y = (y + self.dy) as i16 as i32;

        for i in 0..sprite.w {
            self.blit_rect(
                sprite,
                i as i32,
                0,
                1,
                sprite.h,
                x - i as i32,
                y,
                Some(MAGIC),
            );
        }
    }

    /// `grClearScreen()`: fills the whole surface with the transparent colour,
    /// keeping the clip zone.
    pub fn clear_screen(&mut self) {
        let clip = self.clip;
        self.clip = None;
        self.fill_all(MAGIC);
        self.clip = clip;
    }
}

/// Decodes every image of a `.BMP` resource into the given sprite slot.
pub fn load_bmp(pal: &Palette, slot: &mut TtmSlot, bmp_slot: usize, bmp: &BmpResource) {
    if slot.num_sprites[bmp_slot] > 0 {
        release_bmp(slot, bmp_slot);
    }

    let data = &bmp.uncompressed_data;
    let mut in_offset = 0usize;

    slot.num_sprites[bmp_slot] = bmp.num_images as usize;

    for image in 0..bmp.num_images as usize {
        let width = bmp.widths[image] as usize;
        let height = bmp.heights[image] as usize;

        if width % 2 == 1 {
            fatal_error!("grLoadBmp(): can't manage odd widths");
        }

        let mut canvas = Canvas::new(width, height);

        for pixel in 0..(width * height) {
            let byte = data.get(in_offset + pixel / 2).copied().unwrap_or(0);
            let index = if pixel % 2 == 0 {
                (byte & 0xf0) >> 4
            } else {
                byte & 0x0f
            };
            canvas.pixels[pixel] = pal.color(index);
        }

        in_offset += width * height / 2;
        slot.sprites[bmp_slot].push(canvas);
    }
}

/// `grReleaseBmp()`
pub fn release_bmp(slot: &mut TtmSlot, bmp_slot: usize) {
    slot.sprites[bmp_slot].clear();
    slot.num_sprites[bmp_slot] = 0;
}

/// Top-level rendering state: the window, the palette and the global layers.
/// The two 640x350 screens that show the island itself.  Every other partial
/// screen (the city room, the ending panel) is a black cut-out that must
/// replace the backdrop as-is.
pub fn is_island_template(name: &str) -> bool {
    matches!(name, "ISLETEMP.SCR" | "ISLAND2.SCR")
}

/// Builds a full-screen sky-and-sea backdrop out of an island template, for
/// scenes running without a composed island behind them.
///
/// The templates are flat near-shore art: the island sits right of centre and
/// the left-hand columns are pure sky above the horizon and sea below it.  Those
/// columns are tiled across the screen, and the sea's bottom rows are repeated
/// below the template, so the backdrop continues the template's own art and
/// never leaves an island ghost where a shifted template exposes it.
fn extend_to_screen(src: &Canvas) -> Canvas {
    /// Columns of a template that contain sky and sea only.
    const CLEAN_W: usize = 64;

    let mut out = Canvas::new(SCREEN_W, SCREEN_H);

    // The colour the template's last row is mostly made of: the sea the band
    // below continues in.
    let last = &src.pixels[(src.h - 1) * src.w..src.h * src.w];
    let mut seen: Vec<(u32, usize)> = Vec::new();
    for &pixel in last {
        match seen.iter_mut().find(|(colour, _)| *colour == pixel) {
            Some((_, count)) => *count += 1,
            None => seen.push((pixel, 1)),
        }
    }
    let sea = seen
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(colour, _)| colour)
        .unwrap_or(0);

    for y in 0..SCREEN_H {
        if y < src.h {
            // Across the template's own rows, only the clean left-hand columns
            // are used, so a shifted template exposes sea, not island.
            for x in 0..SCREEN_W {
                out.pixels[y * SCREEN_W + x] = src.pixels[y * src.w + (x % CLEAN_W)];
            }
        } else {
            // Below the template the sea is flat — its wave lines stop at the
            // cut edge — so the band continues in that one colour, with no
            // repetition and no join to see.
            for x in 0..SCREEN_W {
                out.pixels[y * SCREEN_W + x] = sea;
            }
        }
    }
    out
}

pub struct Gfx {
    sdl: Sdl,
    window: Window,
    pub pal: Palette,
    pub windowed: bool,
    /// `grUpdateDelay`: how many ticks to wait before presenting a frame.
    pub update_delay: u16,
    /// `grBackgroundSfc`
    pub background: Option<Canvas>,
    /// `grSavedZonesLayer`
    pub saved_zones: Option<Canvas>,
    /// The image handed to SDL every frame.
    pub output: Canvas,
    pub events: events::Events,
    hasher: FrameHasher,
    fade_type: u8,
    /// `JC_RAW=1`: copy the reference engine's rendering exactly, including
    /// the quirks that leave black bands and misaligned islands on screen.
    pub raw_fidelity: bool,
}

impl Gfx {
    pub fn init(windowed: bool, pal: &PalResource) -> Gfx {
        let sdl = sdl2::init().unwrap_or_else(|e| fatal_error!("SDL init error: {e}"));
        let video = sdl
            .video()
            .unwrap_or_else(|e| fatal_error!("SDL video init error: {e}"));

        let title = "Johnny Reborn ...?";
        let mut window = video
            .window(title, SCREEN_W as u32, SCREEN_H as u32)
            .position_centered()
            .build()
            .unwrap_or_else(|e| fatal_error!("Could not create window: {e}"));

        if windowed {
            let _ = window.set_fullscreen(sdl2::video::FullscreenType::Off);
            sdl.mouse().show_cursor(true);
        } else {
            let _ = window.set_fullscreen(sdl2::video::FullscreenType::Desktop);
            sdl.mouse().show_cursor(false);
        }

        let mut gfx = Gfx {
            sdl,
            window,
            pal: Palette::from_resource(pal),
            windowed,
            update_delay: 0,
            background: None,
            saved_zones: None,
            output: Canvas::new(SCREEN_W, SCREEN_H),
            events: events::Events::new(),
            hasher: FrameHasher::new(),
            raw_fidelity: false,
            fade_type: 0,
        };

        gfx.events.init(&gfx.sdl);
        gfx.present();
        gfx
    }

    pub fn sdl(&self) -> &Sdl {
        &self.sdl
    }

    pub fn toggle_fullscreen(&mut self) {
        self.windowed = !self.windowed;

        if self.windowed {
            let _ = self.window.set_fullscreen(sdl2::video::FullscreenType::Off);
            self.sdl.mouse().show_cursor(true);
        } else {
            let _ = self
                .window
                .set_fullscreen(sdl2::video::FullscreenType::Desktop);
            self.sdl.mouse().show_cursor(false);
        }
        self.redraw();
    }

    /// `grNewLayer()`
    /// `grRefreshDisplay()`
    pub fn redraw(&mut self) {
        self.present();
    }

    pub fn new_layer(&self) -> Canvas {
        Canvas::new_transparent(SCREEN_W, SCREEN_H)
    }

    pub fn release_background(&mut self) {
        self.background = None;
    }

    pub fn release_saved_layer(&mut self) {
        self.saved_zones = None;
    }

    /// `grLoadScreen()`
    /// `grLoadScreen()`.
    ///
    /// A full 640x480 screen replaces the backdrop, as in the reference.  The
    /// island templates are only 640x350: they are the island's *local* view,
    /// so they are drawn at the scene's offset over the sea.  That keeps the
    /// island baked into the template lined up with the sprites drawn on top of
    /// it — and leaves sea, not a black band, below the template's last row.
    /// `raw_fidelity` restores the reference behaviour (template pasted at the
    /// origin with whatever was underneath left to show through).
    pub fn load_screen(&mut self, scr: &ScrResource, dx: i32, dy: i32) {
        self.release_saved_layer();

        if scr.width as usize % 2 == 1 {
            eprintln!("Warning: grLoadScreen(): can't manage odd widths");
        }

        if scr.width as usize > SCREEN_W || scr.height as usize > SCREEN_H {
            fatal_error!("grLoadScreen(): can't manage more than 640x480 resolutions");
        }

        let is_island_view = !self.raw_fidelity && is_island_template(&scr.res_name);
        if !is_island_view {
            self.release_background();
        }

        let width = scr.width as usize;
        let height = scr.height as usize;
        let mut canvas = Canvas::new(width, height);

        let data = &scr.uncompressed_data;
        let pixels = (width * height).min(data.len() * 2);

        for pixel in 0..pixels {
            let byte = data[pixel / 2];
            let index = if pixel % 2 == 0 {
                (byte & 0xf0) >> 4
            } else {
                byte & 0x0f
            };
            canvas.pixels[pixel] = self.pal.color(index);
        }

        if !is_island_view {
            self.background = Some(canvas);
            return;
        }

        // Without an island backdrop to sit on (single-scene runs), continue
        // the template's own sky above and sea below so nothing is left black.
        if self.background.is_none() {
            self.background = Some(extend_to_screen(&canvas));
        }

        let mut backdrop = self.background.take().unwrap();
        backdrop.blit(&canvas, dx, dy, None);
        self.background = Some(backdrop);
    }

    /// `grInitEmptyBackground()`
    pub fn init_empty_background(&mut self) {
        self.release_background();
        self.release_saved_layer();
        self.background = Some(Canvas::new(SCREEN_W, SCREEN_H));
    }

    /// `grCopyZoneToBg()`: remembers the given zone of a layer so it can be
    /// composited above the background afterwards.
    pub fn copy_zone_to_bg(&mut self, x: i32, y: i32, width: usize, height: usize, src: &Canvas) {
        // `x`/`y` are 16-bit quantities in the original: the coordinates go
        // through `uint16`, then through the `short` fields of an SDL_Rect, so
        // 65534 means -2.
        let x = ((x as u16).wrapping_add(src.dx as u16)) as i16 as i32;
        let y = ((y as u16).wrapping_add(src.dy as u16)) as i16 as i32;

        if self.saved_zones.is_none() {
            self.saved_zones = Some(Canvas::new_transparent(SCREEN_W, SCREEN_H));
        }

        let layer = self.saved_zones.as_mut().unwrap();
        layer.blit_rect(src, x, y, width + 2, height, x, y, Some(MAGIC));
    }

    /// Composes every visible layer and presents the frame.
    ///
    /// `layers` are the TTM thread layers in slot order; the holiday layer is
    /// drawn last, on top of everything.
    pub fn update_display(&mut self, layers: &[&Canvas], holiday: Option<&Canvas>) {
        if let Some(background) = &self.background {
            self.output.blit(background, 0, 0, None);
        }

        if let Some(saved) = &self.saved_zones {
            self.output.blit(saved, 0, 0, Some(MAGIC));
        }

        for layer in layers {
            self.output.blit(layer, 0, 0, Some(MAGIC));
        }

        if let Some(holiday) = holiday {
            self.output.blit(holiday, 0, 0, Some(MAGIC));
        }

        // Wait for the tick, then show the finished image.
        let delay = self.update_delay;
        events::wait_for_delay(self, delay);

        self.hash_frame();
        self.present();
    }

    /// Hashes the current frame (verification harness, `JC_FRAME_HASH`).
    fn hash_frame(&mut self) {
        let Gfx { hasher, output, .. } = self;
        hasher.hash(output.pixels.iter().copied());
    }

    /// Copies the composed image into the SDL window surface, scaling it when
    /// the drawable is not 640x480 (windowed mode on a HiDPI screen, or a
    /// fullscreen desktop).
    fn present(&mut self) {
        let Gfx {
            window,
            output,
            events,
            ..
        } = self;

        let sink = match events.pump.as_ref() {
            Some(sink) => sink,
            None => return,
        };

        let mut surface = match window.surface(&sink.pump) {
            Ok(surface) => surface,
            Err(_) => return,
        };

        let masks = match surface.pixel_format_enum().into_masks() {
            Ok(masks) => masks,
            Err(_) => PixelMasks {
                bpp: 32,
                rmask: 0x00ff_0000,
                gmask: 0x0000_ff00,
                bmask: 0x0000_00ff,
                amask: 0xff00_0000,
            },
        };

        let bytes_per_pixel = (masks.bpp / 8).max(1) as usize;
        let rshift = masks.rmask.trailing_zeros();
        let gshift = masks.gmask.trailing_zeros();
        let bshift = masks.bmask.trailing_zeros();

        let target_w = surface.width() as usize;
        let target_h = surface.height() as usize;
        let pitch = surface.pitch() as usize;

        let src = output;

        surface.with_lock_mut(|pixels| {
            for y in 0..target_h {
                let sy = y * SCREEN_H / target_h.max(1);
                let row_start = y * pitch;
                let row_end = (row_start + target_w * bytes_per_pixel).min(pixels.len());
                let row = &mut pixels[row_start..row_end];

                for x in 0..target_w {
                    let sx = x * SCREEN_W / target_w.max(1);
                    let color = src.pixels[sy * SCREEN_W + sx];

                    let r = (color >> 16) & 0xff;
                    let g = (color >> 8) & 0xff;
                    let b = color & 0xff;

                    let value = (r << rshift) | (g << gshift) | (b << bshift);
                    let offset = x * bytes_per_pixel;

                    if offset + bytes_per_pixel <= row.len() {
                        row[offset..offset + bytes_per_pixel]
                            .copy_from_slice(&value.to_ne_bytes()[..bytes_per_pixel]);
                    }
                }
            }
        });

        let _ = surface.update_window();
    }

    /// `grFadeOut()`: cycles through five wipe effects between two scenes.
    pub fn fade_out(&mut self) {
        let fade_type = self.fade_type;
        let pal = self.pal.clone();

        match fade_type {
            // Circle from the centre.
            0 => {
                for radius in (20..=400).step_by(20) {
                    let mut tmp = self.new_layer();
                    tmp.draw_circle(
                        &pal,
                        SCREEN_W as i32 / 2 - radius,
                        SCREEN_H as i32 / 2 - radius,
                        (radius * 2) as u16,
                        (radius * 2) as u16,
                        5,
                        5,
                    );
                    self.output.blit(&tmp, 0, 0, Some(MAGIC));
                    events::wait_for_delay(self, 1);
                    self.present();
                    self.hash_frame();
                }
            }
            // Rectangle growing from the centre.
            1 => {
                for i in 1..=20 {
                    self.output.draw_rect(
                        &pal,
                        SCREEN_W as i32 / 2 - i * 16,
                        SCREEN_H as i32 / 2 - i * 12,
                        (i * 32) as u16,
                        (i * 24) as u16,
                        5,
                    );
                    events::wait_for_delay(self, 1);
                    self.present();
                    self.hash_frame();
                }
            }
            // Right to left.
            2 => {
                let mut i = 600;
                while i >= 0 {
                    self.output.draw_rect(&pal, i, 0, 40, SCREEN_H as u16, 5);
                    events::wait_for_delay(self, 1);
                    self.present();
                    self.hash_frame();
                    i -= 40;
                }
            }
            // Left to right.
            3 => {
                let mut i = 0;
                while i < SCREEN_W as i32 {
                    self.output.draw_rect(&pal, i, 0, 40, SCREEN_H as u16, 5);
                    events::wait_for_delay(self, 1);
                    self.present();
                    self.hash_frame();
                    i += 40;
                }
            }
            // Middle to left and right.
            4 => {
                let mut i = 0;
                while i < SCREEN_W as i32 / 2 {
                    self.output
                        .draw_rect(&pal, SCREEN_W as i32 / 2 + i, 0, 20, SCREEN_H as u16, 5);
                    self.output.draw_rect(
                        &pal,
                        SCREEN_W as i32 / 2 - 20 - i,
                        0,
                        20,
                        SCREEN_H as u16,
                        5,
                    );
                    events::wait_for_delay(self, 1);
                    self.present();
                    self.hash_frame();
                    i += 20;
                }
            }
            _ => {}
        }

        self.fade_type = (self.fade_type + 1) % 5;
    }
}
