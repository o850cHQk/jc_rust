//! Parsing of `RESOURCE.MAP` / `RESOURCE.001`.
//!
//! The map file is an index of offsets into the big resource file; every
//! entry there starts with a 13-byte name (e.g. `GJFFFOOD.TTM`) and a size,
//! followed by a type specific header.  This module is a port of
//! `resource.c`.

use std::path::Path as FsPath;

use crate::uncompress::uncompress;
use crate::utils::{c_string, compressed_payload_size, fatal_error, Cursor};

/// A resource name/value pair stored in the `TAG:` section of TTM and ADS
/// resources.
#[derive(Clone, Debug)]
pub struct Tag {
    pub id: u16,
    pub description: String,
}

/// A sub-resource declared by an ADS script (slot number + TTM name).
#[derive(Clone, Debug)]
pub struct AdsRes {
    pub id: u16,
    pub name: String,
}

/// Fields the engine does not currently use are kept so the parsed layout
/// still documents the file format.
#[allow(dead_code)]
pub struct AdsResource {
    pub res_name: String,
    pub version_size: u32,
    pub version_string: Vec<u8>,
    pub ads_unknown: [u8; 4],
    pub res_size: u32,
    pub res: Vec<AdsRes>,
    pub compressed_size: u32,
    pub compression_method: u8,
    pub uncompressed_size: u32,
    pub uncompressed_data: Vec<u8>,
    pub tag_size: u32,
    pub tags: Vec<Tag>,
}

/// Fields the engine does not currently use are kept so the parsed layout
/// still documents the file format.
#[allow(dead_code)]
pub struct BmpResource {
    pub res_name: String,
    pub width: u16,
    pub height: u16,
    pub data_size: u32,
    pub num_images: u16,
    pub widths: Vec<u16>,
    pub heights: Vec<u16>,
    pub compressed_size: u32,
    pub compression_method: u8,
    pub uncompressed_size: u32,
    pub uncompressed_data: Vec<u8>,
}

#[derive(Clone, Copy, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Fields the engine does not currently use are kept so the parsed layout
/// still documents the file format.
#[allow(dead_code)]
pub struct PalResource {
    pub res_name: String,
    pub size: u16,
    pub unknown: [u8; 2],
    pub colors: [Color; 256],
}

/// Fields the engine does not currently use are kept so the parsed layout
/// still documents the file format.
#[allow(dead_code)]
pub struct ScrResource {
    pub res_name: String,
    pub total_size: u16,
    pub flags: u16,
    pub dim_size: u32,
    pub width: u16,
    pub height: u16,
    pub compressed_size: u32,
    pub compression_method: u8,
    pub uncompressed_size: u32,
    pub uncompressed_data: Vec<u8>,
}

/// Fields the engine does not currently use are kept so the parsed layout
/// still documents the file format.
#[allow(dead_code)]
pub struct TtmResource {
    pub res_name: String,
    pub version_size: u32,
    pub version_string: Vec<u8>,
    pub num_pages: u32,
    pub pag_unknown: [u8; 2],
    pub compressed_size: u32,
    pub compression_method: u8,
    pub uncompressed_size: u32,
    pub uncompressed_data: Vec<u8>,
    pub tti_unknown: [u8; 4],
    pub tag_size: u32,
    pub tags: Vec<Tag>,
}

#[allow(dead_code)]
struct MapFileEntry {
    length: u32,
    offset: u32,
    res_name: String,
    res_size: u32,
}

#[allow(dead_code)]
struct MapFile {
    unknown: [u8; 6],
    res_file_name: String,
    entries: Vec<MapFileEntry>,
}

/// Every resource of the game data files, indexed by name.
pub struct Resources {
    pub ads: Vec<AdsResource>,
    pub bmp: Vec<BmpResource>,
    pub pal: Vec<PalResource>,
    pub scr: Vec<ScrResource>,
    pub ttm: Vec<TtmResource>,
}

fn read_bytes(cur: &mut Cursor<'_>, len: usize) -> Vec<u8> {
    cur.bytes(len)
}

fn expect(cur: &mut Cursor<'_>, marker: &str, resource_kind: &str) {
    let found = read_bytes(cur, 4);
    if found != marker.as_bytes() {
        fatal_error!("'{marker}' string not found while parsing {resource_kind} resource");
    }
}

fn parse_ads(cur: &mut Cursor<'_>, res_name: &str) -> AdsResource {
    expect(cur, "VER:", "ADS");
    let version_size = cur.u32();
    let version_string = read_bytes(cur, 5);

    expect(cur, "ADS:", "ADS");
    let ads_unknown = [cur.u8(), cur.u8(), cur.u8(), cur.u8()];

    expect(cur, "RES:", "ADS");
    let res_size = cur.u32();
    let num_res = cur.u16();
    let mut res = Vec::with_capacity(num_res as usize);
    for _ in 0..num_res {
        let id = cur.u16();
        let name = c_string(&cur.string(40));
        res.push(AdsRes { id, name });
    }

    expect(cur, "SCR:", "ADS");
    let compressed_size = compressed_payload_size(cur.u32());
    let compression_method = cur.u8();
    let uncompressed_size = cur.u32();
    let payload = read_bytes(cur, compressed_size as usize);
    let uncompressed_data = uncompress(
        compression_method,
        &payload,
        compressed_size as usize,
        uncompressed_size as usize,
    )
    .unwrap_or_default();

    expect(cur, "TAG:", "ADS");
    let tag_size = cur.u32();
    let num_tags = cur.u16();
    let mut tags = Vec::with_capacity(num_tags as usize);
    for _ in 0..num_tags {
        let id = cur.u16();
        let description = c_string(&cur.string(40));
        tags.push(Tag { id, description });
    }

    AdsResource {
        res_name: res_name.to_string(),
        version_size,
        version_string,
        ads_unknown,
        res_size,
        res,
        compressed_size,
        compression_method,
        uncompressed_size,
        uncompressed_data,
        tag_size,
        tags,
    }
}

fn parse_bmp(cur: &mut Cursor<'_>, res_name: &str) -> BmpResource {
    expect(cur, "BMP:", "BMP");
    let width = cur.u16();
    let height = cur.u16();

    expect(cur, "INF:", "BMP");
    let data_size = cur.u32();
    let num_images = cur.u16();
    let widths = cur.u16_block(num_images as usize);
    let heights = cur.u16_block(num_images as usize);

    expect(cur, "BIN:", "BMP");
    let compressed_size = compressed_payload_size(cur.u32());
    let compression_method = cur.u8();
    let uncompressed_size = cur.u32();
    let payload = read_bytes(cur, compressed_size as usize);
    let uncompressed_data = uncompress(
        compression_method,
        &payload,
        compressed_size as usize,
        uncompressed_size as usize,
    )
    .unwrap_or_default();

    BmpResource {
        res_name: res_name.to_string(),
        width,
        height,
        data_size,
        num_images,
        widths,
        heights,
        compressed_size,
        compression_method,
        uncompressed_size,
        uncompressed_data,
    }
}

fn parse_pal(cur: &mut Cursor<'_>, res_name: &str) -> PalResource {
    expect(cur, "PAL:", "PAL");
    let size = cur.u16();
    let unknown = [cur.u8(), cur.u8()];

    expect(cur, "VGA:", "PAL");
    for _ in 0..4 {
        cur.u8();
    }

    let mut colors = [Color::default(); 256];
    for color in colors.iter_mut() {
        color.r = cur.u8();
        color.g = cur.u8();
        color.b = cur.u8();
    }

    PalResource {
        res_name: res_name.to_string(),
        size,
        unknown,
        colors,
    }
}

fn parse_scr(cur: &mut Cursor<'_>, res_name: &str) -> ScrResource {
    expect(cur, "SCR:", "SCR");
    let total_size = cur.u16();
    let flags = cur.u16();

    expect(cur, "DIM:", "SCR");
    let dim_size = cur.u32();
    let width = cur.u16();
    let height = cur.u16();

    expect(cur, "BIN:", "SCR");
    let compressed_size = compressed_payload_size(cur.u32());
    let compression_method = cur.u8();
    let uncompressed_size = cur.u32();
    let payload = read_bytes(cur, compressed_size as usize);
    let uncompressed_data = uncompress(
        compression_method,
        &payload,
        compressed_size as usize,
        uncompressed_size as usize,
    )
    .unwrap_or_default();

    ScrResource {
        res_name: res_name.to_string(),
        total_size,
        flags,
        dim_size,
        width,
        height,
        compressed_size,
        compression_method,
        uncompressed_size,
        uncompressed_data,
    }
}

fn parse_ttm(cur: &mut Cursor<'_>, res_name: &str) -> TtmResource {
    expect(cur, "VER:", "TTM");
    let version_size = cur.u32();
    let version_string = read_bytes(cur, 5);

    expect(cur, "PAG:", "TTM");
    let num_pages = cur.u32();
    let pag_unknown = [cur.u8(), cur.u8()];

    expect(cur, "TT3:", "TTM");
    let compressed_size = compressed_payload_size(cur.u32());
    let compression_method = cur.u8();
    let uncompressed_size = cur.u32();
    let payload = read_bytes(cur, compressed_size as usize);
    let uncompressed_data = uncompress(
        compression_method,
        &payload,
        compressed_size as usize,
        uncompressed_size as usize,
    )
    .unwrap_or_default();

    expect(cur, "TTI:", "TTM");
    let tti_unknown = [cur.u8(), cur.u8(), cur.u8(), cur.u8()];

    expect(cur, "TAG:", "TTM");
    let tag_size = cur.u32();
    let num_tags = cur.u16();
    let mut tags = Vec::with_capacity(num_tags as usize);
    for _ in 0..num_tags {
        let id = cur.u16();
        let description = c_string(&cur.string(40));
        tags.push(Tag { id, description });
    }

    TtmResource {
        res_name: res_name.to_string(),
        version_size,
        version_string,
        num_pages,
        pag_unknown,
        compressed_size,
        compression_method,
        uncompressed_size,
        uncompressed_data,
        tti_unknown,
        tag_size,
        tags,
    }
}

fn parse_map_file(data: &[u8]) -> MapFile {
    let mut cur = Cursor::new(data);

    let unknown = [cur.u8(), cur.u8(), cur.u8(), cur.u8(), cur.u8(), cur.u8()];
    let res_file_name = c_string(&cur.string(13));
    let num_entries = cur.u16();

    let mut entries = Vec::with_capacity(num_entries as usize);
    for _ in 0..num_entries {
        let length = cur.u32();
        let offset = cur.u32();
        entries.push(MapFileEntry {
            length,
            offset,
            res_name: String::new(),
            res_size: 0,
        });
    }

    MapFile {
        unknown,
        res_file_name,
        entries,
    }
}

impl Resources {
    /// Reads `RESOURCE.MAP` and the resource file it points at from `dir`.
    pub fn load(dir: &FsPath) -> Resources {
        let map_path = dir.join("RESOURCE.MAP");
        let map_data = std::fs::read(&map_path).unwrap_or_else(|_| {
            fatal_error!("Resources map file not found: {}", map_path.display())
        });

        let map_file = parse_map_file(&map_data);

        let res_path = dir.join(&map_file.res_file_name);
        let res_data = std::fs::read(&res_path).unwrap_or_else(|_| {
            fatal_error!("Main resources file not found: {}", res_path.display())
        });

        Resources::parse(map_file, &res_data)
    }

    /// The data set compiled into the binary by the `embed` feature.
    #[cfg(feature = "embed")]
    pub fn load_embedded() -> Resources {
        Resources::parse(
            parse_map_file(crate::embedded::RESOURCE_MAP),
            crate::embedded::RESOURCE_BLOB,
        )
    }

    /// `load`, unless the caller asked for the compiled-in data and the build
    /// actually has some.
    pub fn load_embedded_or_not(dir: &FsPath, prefer_embedded: bool) -> Resources {
        #[cfg(feature = "embed")]
        if prefer_embedded {
            return Resources::load_embedded();
        }

        let _ = prefer_embedded;
        Resources::load(dir)
    }

    fn parse(mut map_file: MapFile, res_data: &[u8]) -> Resources {
        crate::utils::debug_msg!(
            "Map: {} resource file, {} entries, unknowns {:?}",
            map_file.res_file_name,
            map_file.entries.len(),
            map_file.unknown
        );

        if crate::utils::debug_mode() {
            print!("Loading resources ");
            use std::io::Write;
            let _ = std::io::stdout().flush();
        }

        let mut resources = Resources {
            ads: Vec::new(),
            bmp: Vec::new(),
            pal: Vec::new(),
            scr: Vec::new(),
            ttm: Vec::new(),
        };

        let mut cur = Cursor::new(&res_data);

        for entry in map_file.entries.iter_mut() {
            cur.seek(entry.offset as usize);

            let raw_name = read_bytes(&mut cur, 13);
            entry.res_name = c_string(&raw_name);
            entry.res_size = cur.u32();

            let name = entry.res_name.clone();
            let res_type = if name.len() >= 4 {
                &name[name.len() - 4..]
            } else {
                ""
            };

            if crate::utils::debug_mode() {
                print!(".");
                use std::io::Write;
                let _ = std::io::stdout().flush();
            }

            match res_type {
                ".ADS" => resources.ads.push(parse_ads(&mut cur, &name)),
                ".BMP" => resources.bmp.push(parse_bmp(&mut cur, &name)),
                ".PAL" => resources.pal.push(parse_pal(&mut cur, &name)),
                ".SCR" => resources.scr.push(parse_scr(&mut cur, &name)),
                ".TTM" => resources.ttm.push(parse_ttm(&mut cur, &name)),
                // FILES.VIN is only a list of file names, of no use here.
                _ => {}
            }
        }

        if crate::utils::debug_mode() {
            println!();
        }

        crate::utils::debug_msg!(
            "Resources: {} ADS, {} BMP, {} PAL, {} SCR, {} TTM",
            resources.ads.len(),
            resources.bmp.len(),
            resources.pal.len(),
            resources.scr.len(),
            resources.ttm.len()
        );

        resources
    }

    pub fn find_ads(&self, name: &str) -> &AdsResource {
        match self.ads.iter().find(|r| r.res_name == name) {
            Some(found) => found,
            None => fatal_error!("ADS resource {} not found.", name),
        }
    }

    pub fn find_bmp(&self, name: &str) -> &BmpResource {
        match self.bmp.iter().find(|r| r.res_name == name) {
            Some(found) => found,
            None => fatal_error!("BMP resource {} not found.", name),
        }
    }

    pub fn find_scr(&self, name: &str) -> &ScrResource {
        match self.scr.iter().find(|r| r.res_name == name) {
            Some(found) => found,
            None => fatal_error!("SCR resource {} not found.", name),
        }
    }

    pub fn find_ttm(&self, name: &str) -> &TtmResource {
        match self.ttm.iter().find(|r| r.res_name == name) {
            Some(found) => found,
            None => fatal_error!("TTM resource {} not found.", name),
        }
    }

    /// The single palette of the game data (`JOHNCAST.PAL`), if present.
    pub fn palette(&self) -> &PalResource {
        match self.pal.first() {
            Some(pal) => pal,
            None => fatal_error!("No palette resource found."),
        }
    }
}
