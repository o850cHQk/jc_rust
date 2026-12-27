//! Event pumping and frame pacing, ported from `events.c`.
//!
//! The engine is single threaded: every iteration draws a frame, calls
//! [`wait_for_delay`] — which pumps the SDL event queue while it sleeps — and
//! then presents.  One tick is 20 ms, as in the original.
//!
//! Events are read through `SDL_PollEvent` directly rather than through the
//! `sdl2` crate's typed `Event` enum: this build is commonly linked against
//! `sdl2-compat` on top of SDL3, which delivers event types the SDL2
//! bindings do not know and would otherwise panic on.

use sdl2::{sys, EventPump, Sdl};

use crate::graphics::Gfx;

const SDL_QUIT: u32 = 0x100;
const SDL_WINDOWEVENT: u32 = 0x200;
const SDL_KEYDOWN: u32 = 0x300;

const SDLK_ESCAPE: i32 = 27;
const SDLK_RETURN: i32 = 13;
const SDLK_SPACE: i32 = 32;
const SDLK_M: i32 = 109;
const KMOD_LALT: u16 = 0x0100;

pub struct Events {
    /// Only used to obtain the window surface; events are polled directly.
    pub pump: Option<EventSink>,
    last_ms: u32,
    pub paused: bool,
    pub max_speed: bool,
    pub one_frame: bool,
    /// `evHotKeysEnabled`: when false, any key press terminates the engine,
    /// exactly like the original screen saver.
    pub hotkeys: bool,
}

/// Wrapper holding the SDL event pump (needed by `SDL_GetWindowSurface`)
/// together with the timer subsystem used for pacing.
pub struct EventSink {
    pub pump: EventPump,
    timer: sdl2::TimerSubsystem,
}

impl EventSink {
    fn now(&self) -> u32 {
        self.timer.ticks()
    }

    fn sleep(&self, millis: u32) {
        self.timer.delay(millis);
    }
}

impl Events {
    pub fn new() -> Events {
        Events {
            pump: None,
            last_ms: 0x00ff_ffff,
            paused: false,
            max_speed: false,
            one_frame: false,
            hotkeys: false,
        }
    }

    pub fn init(&mut self, sdl: &Sdl) {
        if let (Ok(pump), Ok(timer)) = (sdl.event_pump(), sdl.timer()) {
            self.pump = Some(EventSink { pump, timer });
            self.last_ms = self.now();
        }
    }

    fn now(&self) -> u32 {
        self.pump.as_ref().map(|sink| sink.now()).unwrap_or(0)
    }
}

impl Default for Events {
    fn default() -> Self {
        Events::new()
    }
}

fn quit() -> ! {
    std::process::exit(255)
}

enum RawEvent {
    KeyDown { sym: i32, modifiers: u16 },
    Window,
    Quit,
}

/// Polls one event from the SDL queue, ignoring anything we do not handle.
fn poll_raw() -> Option<RawEvent> {
    let mut raw: sys::SDL_Event = unsafe { std::mem::zeroed() };

    if unsafe { sys::SDL_PollEvent(&mut raw) } == 0 {
        return None;
    }

    match unsafe { raw.type_ } {
        SDL_KEYDOWN => {
            let key = unsafe { raw.key };
            Some(RawEvent::KeyDown {
                sym: key.keysym.sym as i32,
                modifiers: key.keysym.mod_ as u16,
            })
        }
        SDL_WINDOWEVENT => Some(RawEvent::Window),
        SDL_QUIT => Some(RawEvent::Quit),
        _ => None,
    }
}

/// Pumps the event queue once, like `eventsProcessEvents()`.
pub fn process_events(gfx: &mut Gfx) {
    let hotkeys = gfx.events.hotkeys;
    let mut paused = gfx.events.paused;
    let mut max_speed = gfx.events.max_speed;
    let mut one_frame = gfx.events.one_frame;
    let mut toggle_fullscreen = false;
    let mut redraw = false;

    while let Some(event) = poll_raw() {
        match event {
            RawEvent::KeyDown { sym, modifiers } => {
                if !hotkeys {
                    // No hot keys: any key press ends the screen saver.
                    quit();
                }

                if sym == SDLK_ESCAPE {
                    quit();
                } else if sym == SDLK_SPACE {
                    paused = !paused;
                } else if sym == SDLK_M {
                    max_speed = !max_speed;
                } else if sym == SDLK_RETURN {
                    if modifiers & KMOD_LALT != 0 {
                        toggle_fullscreen = true;
                    }
                    one_frame = true;
                }
            }

            RawEvent::Window => redraw = true,
            RawEvent::Quit => quit(),
        }
    }

    gfx.events.paused = paused;
    gfx.events.max_speed = max_speed;
    gfx.events.one_frame = one_frame;

    if toggle_fullscreen {
        gfx.toggle_fullscreen();
    }

    if redraw {
        gfx.redraw();
    }
}

/// `eventsWaitTick()`: waits `delay` ticks (20 ms each), pumping events.
pub fn wait_for_delay(gfx: &mut Gfx, delay: u16) {
    let delay = (delay as u32) * 20;
    gfx.events.one_frame = false;

    process_events(gfx);

    loop {
        let paused = gfx.events.paused && !gfx.events.one_frame;
        let early =
            !gfx.events.max_speed && gfx.events.now().wrapping_sub(gfx.events.last_ms) < delay;

        if !(paused || early) {
            break;
        }

        if let Some(sink) = &gfx.events.pump {
            sink.sleep(5);
        }

        process_events(gfx);
    }

    gfx.events.last_ms = gfx.events.now();
}
