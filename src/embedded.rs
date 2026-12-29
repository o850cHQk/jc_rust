//! Game data compiled into the binary, behind the `embed` feature.
//!
//! `RESOURCE.MAP`, `RESOURCE.001` and the `soundN.wav` samples are Sierra's
//! copyrighted data, so this is opt-in and such a binary should not be handed
//! out.  An explicit `--data-dir` or `JC_DATA_DIR` still wins over the embedded
//! copy, which keeps the reference comparisons usable from a normal build.

use crate::sound::NUM_OF_SOUNDS;

/// `RESOURCE.MAP`, the table of contents.
pub static RESOURCE_MAP: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/RESOURCE.MAP"
));

/// `RESOURCE.001`, every graphic and script.
pub static RESOURCE_BLOB: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/RESOURCE.001"
));

macro_rules! sounds {
    ($($index:literal),* $(,)?) => {{
        let mut samples: [Option<&'static [u8]>; crate::sound::NUM_OF_SOUNDS] =
            [None; crate::sound::NUM_OF_SOUNDS];
        $(
            samples[$index] = Some(include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/resources/sound",
                stringify!($index),
                ".wav"
            )));
        )*
        samples
    }};
}

/// The samples, indexed like `soundN.wav`; `None` where the data set this
/// binary was built against has no such file (the usual one has neither
/// `sound11.wav` nor `sound13.wav`).
pub fn sounds() -> [Option<&'static [u8]>; NUM_OF_SOUNDS] {
    // Written by build.rs with the files that were actually present.
    include!(concat!(env!("OUT_DIR"), "/embedded_sounds.rs"))
}
