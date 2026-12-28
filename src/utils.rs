//! Small helpers shared by the rest of the engine.
//!
//! The reference implementation is plain C, reading its data files through
//! `FILE *` cursors.  Here the resource files are read into memory once and
//! parsed through [`Cursor`], which mirrors the byte-at-a-time `fgetc()`
//! behaviour of the original (little-endian, no padding, no alignment).

use std::sync::atomic::{AtomicBool, Ordering};

/// Set by `--debug`; mirrors the global `debugMode` of the original engine.
static DEBUG_MODE: AtomicBool = AtomicBool::new(false);

pub fn set_debug_mode(enabled: bool) {
    DEBUG_MODE.store(enabled, Ordering::Relaxed);
}

pub fn debug_mode() -> bool {
    DEBUG_MODE.load(Ordering::Relaxed)
}

/// Prints ` Fatal error : ...` on stderr and terminates, like `fatalError()`.
pub fn fatal(message: std::fmt::Arguments<'_>) -> ! {
    eprintln!("\n\n Fatal error : {message}\n");
    std::process::exit(1);
}

/// Prints a message on stdout when debug mode is enabled, like `debugMsg()`.
pub fn debug(message: std::fmt::Arguments<'_>) {
    if debug_mode() {
        println!("{message}");
    }
}

macro_rules! fatal_error {
    ($($arg:tt)*) => { crate::utils::fatal(format_args!($($arg)*)) };
}

macro_rules! debug_msg {
    ($($arg:tt)*) => { crate::utils::debug(format_args!($($arg)*)) };
}

pub(crate) use {debug_msg, fatal_error};

/// Sequential reader over an in-memory buffer.
pub struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Cursor { data, pos: 0 }
    }

    #[allow(dead_code)]
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// Advances to an absolute offset, like `fseek(..., SEEK_SET)`.
    pub fn seek(&mut self, offset: usize) {
        self.pos = offset.min(self.data.len());
    }

    /// Reads one byte; returns 0 past the end of the buffer.
    pub fn u8(&mut self) -> u8 {
        let byte = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        byte
    }

    pub fn u16(&mut self) -> u16 {
        let lo = self.u8() as u16;
        let hi = self.u8() as u16;
        lo | (hi << 8)
    }

    pub fn u32(&mut self) -> u32 {
        let a = self.u8() as u32;
        let b = self.u8() as u32;
        let c = self.u8() as u32;
        let d = self.u8() as u32;
        a | (b << 8) | (c << 16) | (d << 24)
    }

    pub fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.u8()).collect()
    }

    pub fn u16_block(&mut self, len: usize) -> Vec<u16> {
        (0..len).map(|_| self.u16()).collect()
    }

    /// Reads up to `maxlen` bytes, stopping right after the first NUL byte,
    /// exactly like `getString()` in the original engine.
    pub fn string(&mut self, maxlen: usize) -> Vec<u8> {
        let mut out = Vec::new();
        while out.len() < maxlen {
            let byte = self.u8();
            out.push(byte);
            if byte == 0 {
                break;
            }
        }
        out
    }
}

/// Bytes of a NUL-terminated field, as a `String`.
pub fn c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// Reads a little-endian `u16` from a script buffer, advancing `offset`.
pub fn peek_u16(data: &[u8], offset: &mut usize) -> u16 {
    let lo = data.get(*offset).copied().unwrap_or(0) as u16;
    let hi = data.get(*offset + 1).copied().unwrap_or(0) as u16;
    *offset += 2;
    lo | (hi << 8)
}

pub fn peek_u16_block(data: &[u8], offset: &mut usize, count: usize, dest: &mut [u16]) {
    for slot in dest.iter_mut().take(count) {
        *slot = peek_u16(data, offset);
    }
}

/// Reproduces the `(u32 - 5)` bookkeeping of the original: the stored
/// compressed size also counts the compression method byte and the
/// uncompressed size field.
pub fn compressed_payload_size(stored: u32) -> u32 {
    stored.wrapping_sub(5)
}

/// Day of the year (0-based), used by the story scheduler.
pub fn day_of_year() -> i32 {
    use chrono::Datelike;
    chrono::Local::now().ordinal0() as i32
}

pub fn hour() -> i32 {
    use chrono::Timelike;
    chrono::Local::now().hour() as i32
}

/// Current date as `MMDD`, used to detect holidays.
pub fn month_and_day() -> String {
    use chrono::{Datelike, Local};
    let now = Local::now();
    format!("{:02}{:02}", now.month(), now.day())
}

/// Small xorshift64* generator.
///
/// The original calls `rand()`/`srand(time(NULL))`; the algorithm itself does
/// not matter (only the distribution does), but a fixed seed can be forced
/// with `JC_DET_SEED` so two builds can be compared frame by frame.
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Self {
        let seed = std::env::var("JC_DET_SEED")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or_else(|| {
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0x2545_f491_4f6c_dd1d);
                nanos ^ 0x9e37_79b9_7f4a_7c15
            });
        // An all-zero state would stay zero forever; otherwise the seed is
        // used as-is so that `JC_DET_SEED` reproduces a reference sequence.
        Rng(if seed == 0 { 1 } else { seed })
    }

    /// Non-negative random number, like C's `rand()`.
    pub fn next(&mut self) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 33) & 0x7fff_ffff) as i32
    }

    /// `rand() % n`, for positive `n`.
    pub fn below(&mut self, n: usize) -> usize {
        debug_assert!(n > 0);
        (self.next() as usize) % n
    }

    /// Random `bool` from a `rand() % 2` call.
    #[allow(dead_code)]
    pub fn flip(&mut self) -> bool {
        self.below(2) == 1
    }
}

impl Default for Rng {
    fn default() -> Self {
        Self::new()
    }
}

/// Hashes the visible 640x480 RGB image as FNV-1a 64.
///
/// Used only by the verification harness (`JC_FRAME_HASH=1`): the C reference
/// build prints the same value for every presented frame, which is how the
/// Rust port is checked pixel-for-pixel.
pub struct FrameHasher {
    enabled: bool,
    dump_dir: Option<String>,
    frame_no: u32,
}

impl FrameHasher {
    pub fn new() -> Self {
        FrameHasher {
            enabled: std::env::var_os("JC_FRAME_HASH").is_some(),
            dump_dir: std::env::var("JC_FRAME_DUMP").ok(),
            frame_no: 0,
        }
    }

    fn frame_in_dump_range(&self) -> bool {
        let range = match std::env::var("JC_DUMP_RANGE") {
            Ok(range) => range,
            Err(_) => return self.frame_no < 40,
        };

        // `FROM-TO` or `FROM-TO/STRIDE`, e.g. `120-300/10`.
        let (span, stride) = match range.split_once('/') {
            Some((span, stride)) => (span, stride.parse().unwrap_or(1)),
            None => (range.as_str(), 1),
        };

        let mut parts = span.split('-');
        let from: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        let to: u32 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(40);
        let stride = stride.max(1);

        self.frame_no >= from && self.frame_no <= to && (self.frame_no - from) % stride == 0
    }

    pub fn hash(&mut self, pixels: impl Iterator<Item = u32>) {
        if !self.enabled {
            return;
        }

        let pixels: Vec<u32> = pixels.collect();

        let mut h: u64 = 1_469_598_103_934_665_603;
        for &px in pixels.iter() {
            for shift in [16, 8, 0] {
                h = (h ^ ((px >> shift) & 0xff) as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        println!("FRAME {} {:016x}", self.frame_no, h);

        if let Some(dir) = &self.dump_dir {
            if self.frame_in_dump_range() {
                write_bmp_24(
                    &format!("{dir}/r{:04}.bmp", self.frame_no),
                    640,
                    480,
                    &pixels,
                );
            }
        }

        self.frame_no += 1;
    }
}

impl Default for FrameHasher {
    fn default() -> Self {
        Self::new()
    }
}

/// Writes a 24-bit BMP, used by the verification harness to compare rendered
/// frames with the C reference implementation.
fn write_bmp_24(path: &str, width: usize, height: usize, pixels: &[u32]) {
    use std::io::Write;

    let row_size = (width * 3 + 3) & !3;
    let image_size = row_size * height;
    let file_size = 54 + image_size;

    let mut out = Vec::with_capacity(file_size);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(file_size as u32).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(height as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(image_size as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);

    for y in (0..height).rev() {
        let mut row = Vec::with_capacity(row_size);
        for x in 0..width {
            let color = pixels[y * width + x];
            row.push((color & 0xff) as u8);
            row.push(((color >> 8) & 0xff) as u8);
            row.push(((color >> 16) & 0xff) as u8);
        }
        row.resize(row_size, 0);
        out.extend_from_slice(&row);
    }

    if let Ok(mut file) = std::fs::File::create(path) {
        let _ = file.write_all(&out);
    }
}
