//! Decompression of the resource payloads.
//!
//! Sierra's Screen Antics resources are stored with one of two simple
//! schemes, selected by a byte in each resource header:
//!
//! * `1` — run-length encoding: a control byte with the high bit set means
//!   "repeat the next byte `control & 0x7f` times", otherwise "copy the next
//!   `control` bytes literally".
//! * `2` — LZW, the classic 9-to-12 bit variable-width flavour, with code 256
//!   as the clear code.
//!
//! This is a direct port of `uncompress.c`.

use crate::utils::fatal_error;

/// Bit-oriented reader over the compressed stream.
///
/// The original keeps this state in file-scope statics and re-initialises it
/// on every call; here it lives in the struct.
struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    current: u8,
    next_bit: u32,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            current: 0,
            next_bit: 0,
        }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn read_byte(&mut self) -> u8 {
        let byte = self.data.get(self.pos).copied().unwrap_or(0);
        self.pos += 1;
        byte
    }

    /// Reads `n` bits, least significant bit first.
    fn read_bits(&mut self, n: u32) -> u16 {
        if n == 0 {
            return 0;
        }

        let mut x: u32 = 0;

        for i in 0..n {
            if self.current & (1u8 << (self.next_bit & 7)) != 0 {
                // C shifts by up to 95 bits here, which on x86 masks the count
                // to five bits; the result is truncated to u16 anyway.
                x |= 1u32.wrapping_shl(i);
            }

            self.next_bit += 1;

            if self.next_bit > 7 {
                self.current = self.read_byte();
                self.next_bit = 0;
            }
        }

        x as u16
    }
}

/// LZW expanding from a fixed 9-bit width up to 12 bits.
fn uncompress_lzw(data: &[u8], out_size: usize) -> Vec<u8> {
    if out_size == 0 {
        fatal_error!("uncompressLZW(): can't uncompress to 0 bytes");
    }

    let mut out = vec![0u8; out_size];
    let mut out_offset = 0usize;

    let mut table_prefix = [0u16; 4096];
    let mut table_append = [0u8; 4096];
    let mut stack = [0u8; 4096];
    let mut stack_ptr = 0usize;

    let mut n_bits: u32 = 9;
    let mut free_entry: u32 = 257;
    let mut bitpos: u32 = 0;

    let mut reader = BitReader::new(&data[..data.len()]);
    reader.current = reader.read_byte();

    let mut old_code = reader.read_bits(n_bits);
    let mut last_byte = old_code;

    out[out_offset] = old_code as u8;
    out_offset += 1;

    while reader.remaining() > 0 {
        let new_code = reader.read_bits(n_bits);
        bitpos = bitpos.wrapping_add(n_bits);

        if new_code == 256 {
            // Clear code: skip the padding bits up to the next code boundary.
            let nbits3 = n_bits << 3;
            let nskip = (nbits3 - ((bitpos.wrapping_sub(1)) % nbits3)).wrapping_sub(1);
            reader.read_bits(nskip);
            n_bits = 9;
            free_entry = 256;
            bitpos = 0;
        } else {
            let mut code = new_code as u32;

            if code >= free_entry {
                if stack_ptr > 4095 {
                    break;
                }
                stack[stack_ptr] = last_byte as u8;
                stack_ptr += 1;
                code = old_code as u32;
            }

            while code > 255 {
                if code > 4095 {
                    break;
                }
                stack[stack_ptr] = table_append[code as usize];
                stack_ptr += 1;
                code = table_prefix[code as usize] as u32;
            }

            stack[stack_ptr] = code as u8;
            stack_ptr += 1;
            last_byte = code as u16;

            while stack_ptr > 0 {
                stack_ptr -= 1;

                if out_offset >= out_size {
                    return out;
                }

                out[out_offset] = stack[stack_ptr];
                out_offset += 1;
            }

            if free_entry < 4096 {
                table_prefix[free_entry as usize] = old_code;
                table_append[free_entry as usize] = last_byte as u8;
                free_entry += 1;

                let threshold = 1 << n_bits;
                if free_entry >= threshold && n_bits < 12 {
                    n_bits += 1;
                    bitpos = 0;
                }
            }

            old_code = new_code;
        }
    }

    if out_offset > out_size {
        fatal_error!("error while uncompressing LZW");
    }

    out
}

/// Run-length decoding, as implemented by `uncompressRLE()`.
fn uncompress_rle(data: &[u8], in_size: usize, out_size: usize) -> Vec<u8> {
    let mut out = vec![0u8; out_size];
    let mut out_offset = 0usize;
    let mut pos = 0usize;
    let end = in_size.min(data.len());

    let next = |pos: &mut usize| -> u8 {
        let byte = data.get(*pos).copied().unwrap_or(0);
        *pos += 1;
        byte
    };

    while out_offset < out_size && pos < end {
        let control = next(&mut pos);

        if control & 0x80 == 0x80 {
            let length = (control & 0x7f) as usize;
            let byte = next(&mut pos);

            for _ in 0..length {
                if out_offset >= out_size {
                    break;
                }
                out[out_offset] = byte;
                out_offset += 1;
            }
        } else {
            for _ in 0..control {
                if out_offset >= out_size {
                    break;
                }
                out[out_offset] = next(&mut pos);
                out_offset += 1;
            }
        }
    }

    out
}

/// Uncompresses a payload of `in_size` compressed bytes into `out_size` bytes.
///
/// Returns `None` for an unrecognised compression method.
pub fn uncompress(method: u8, data: &[u8], in_size: usize, out_size: usize) -> Option<Vec<u8>> {
    let in_size = in_size.min(data.len());

    match method {
        1 => Some(uncompress_rle(data, in_size, out_size)),
        2 => Some(uncompress_lzw(&data[..in_size], out_size)),
        _ => None,
    }
}
