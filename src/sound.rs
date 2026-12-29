//! Sound: the 25 `soundN.wav` samples played by the TTM `PLAY_SAMPLE`
//! instruction.
//!
//! The original opens a single SDL audio device whose callback streams the
//! current sample and pads with silence (127, i.e. 8-bit unsigned).  Same
//! approach here, with the device format taken from the WAV files.
//!
//! Ported from `sound.c`.

use std::sync::{Arc, Mutex};

use sdl2::audio::{AudioCallback, AudioDevice, AudioSpecDesired, AudioSpecWAV};
use sdl2::{AudioSubsystem, Sdl};

use crate::utils::debug_msg;

pub const NUM_OF_SOUNDS: usize = 25;

/// Shared playback cursor: the current sample and how much of it is left.
struct Playback {
    data: Vec<u8>,
    position: usize,
}

pub struct Player {
    playback: Arc<Mutex<Playback>>,
}

impl AudioCallback for Player {
    type Channel = u8;

    fn callback(&mut self, out: &mut [u8]) {
        let mut playback = match self.playback.lock() {
            Ok(playback) => playback,
            Err(_) => {
                out.fill(127);
                return;
            }
        };

        let remaining = playback.data.len().saturating_sub(playback.position);
        let count = remaining.min(out.len());

        out[..count].copy_from_slice(&playback.data[playback.position..playback.position + count]);
        out[count..].fill(127); // silence for 8-bit unsigned PCM

        playback.position += count;
    }
}

pub struct Sound {
    pub disabled: bool,
    subsystem: Option<AudioSubsystem>,
    device: Option<AudioDevice<Player>>,
    playback: Arc<Mutex<Playback>>,
    samples: Vec<Option<Vec<u8>>>,
    spec: (i32, u8),
}

impl Sound {
    pub fn new(disabled: bool) -> Sound {
        Sound {
            disabled,
            subsystem: None,
            device: None,
            playback: Arc::new(Mutex::new(Playback {
                data: Vec::new(),
                position: 0,
            })),
            samples: (0..NUM_OF_SOUNDS).map(|_| None).collect(),
            spec: (11025, 1),
        }
    }

    /// `soundInit()`
    pub fn init(&mut self, sdl: &Sdl, data_dir: &std::path::Path) {
        if self.disabled {
            return;
        }

        let subsystem = match sdl.audio() {
            Ok(subsystem) => subsystem,
            Err(error) => {
                debug_msg!("SDL init audio error: {}", error);
                self.disabled = true;
                return;
            }
        };

        for index in 0..NUM_OF_SOUNDS {
            // Compiled-in samples first when the feature is on; the files in
            // `data_dir` cover anything that was not embedded.
            #[cfg(feature = "embed")]
            {
                if let Some(bytes) = crate::embedded::sounds()[index] {
                    if let Ok(mut ops) = sdl2::rwops::RWops::from_bytes(bytes) {
                        if let Ok(wav) = AudioSpecWAV::load_wav_rw(&mut ops) {
                            self.samples[index] = Some(wav.buffer().to_vec());
                            self.spec = (wav.freq, wav.channels);
                            continue;
                        }
                    }
                }
            }

            let filename = data_dir.join(format!("sound{index}.wav"));

            match AudioSpecWAV::load_wav(&filename) {
                Ok(wav) => {
                    self.samples[index] = Some(wav.buffer().to_vec());
                    self.spec = (wav.freq, wav.channels);
                }
                Err(error) => {
                    debug_msg!("SDL_LoadWAV() warning: {}", error);
                }
            }
        }

        let desired = AudioSpecDesired {
            freq: Some(self.spec.0),
            channels: Some(self.spec.1),
            samples: Some(1024),
        };

        let playback = Arc::clone(&self.playback);

        match subsystem.open_playback(None, &desired, move |_spec| Player { playback }) {
            Ok(device) => {
                device.resume();
                self.device = Some(device);
                self.subsystem = Some(subsystem);
            }
            Err(error) => {
                debug_msg!("SDL_OpenAudio() error: {}", error);
                self.disabled = true;
            }
        }
    }

    /// `soundEnd()`: releases the device and the samples.
    #[allow(dead_code)]
    pub fn end(&mut self) {
        self.device = None;
        self.samples.iter_mut().for_each(|sample| *sample = None);
    }

    /// `soundPlay()`: starts (or restarts) the given sample.
    pub fn play(&mut self, index: i32) {
        if self.disabled {
            return;
        }

        if !(0..NUM_OF_SOUNDS as i32).contains(&index) {
            debug_msg!("soundPlay(): wrong sound sample index #{}", index);
            return;
        }

        let sample = self.samples[index as usize].as_ref();

        match sample {
            Some(data) if !data.is_empty() => {
                if let Ok(mut playback) = self.playback.lock() {
                    playback.data = data.clone();
                    playback.position = 0;
                }
            }
            _ => debug_msg!("Non-existent sound sample #{}", index),
        }
    }
}
