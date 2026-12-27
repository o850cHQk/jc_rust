#!/usr/bin/env python3
"""Generate Rust data modules from the original C data headers.

Keeps the large tables (walk animation, walk matrix, story scenes) byte-exact
instead of hand-transcribing them.
"""
import re
import sys
import pathlib

SRC = pathlib.Path("/home/kurtisa/.hermes/cache/scratch/jc_reborn")
OUT = pathlib.Path("/home/kurtisa/Projects/jc-rust/src/data")
OUT.mkdir(parents=True, exist_ok=True)

HEADER = """\
//! {title}
//!
//! Generated from the original C sources (jc_reborn) by `tools/gen_data.py`.
//! Kept as plain tables so the Rust port behaves exactly like the reference.

"""


def strip_comments(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return text


def walk_data():
    src = strip_comments((SRC / "walk_data.h").read_text())

    m = re.search(r"walkData\[\]\[4\] = \{(.*?)\n\};", src, re.S)
    rows = re.findall(r"\{\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+)\s*\}", m.group(1))
    body = ",\n    ".join("[%s, %s, %s, %s]" % r for r in rows)

    def matrix(name):
        pat = name + r"\[(?:6|NUM_OF_NODES)\]\[(?:6|NUM_OF_NODES)\] = \{(.*?)\n\};"
        m = re.search(pat, src, re.S)
        rows = re.findall(r"\{\s*(-?\d+),\s*(-?\d+),\s*(-?\d+),\s*(-?\d+),\s*(-?\d+),\s*(-?\d+)\s*\}", m.group(1))
        return "[\n    " + ",\n    ".join("[%s]" % ", ".join(r) for r in rows) + ",\n]"

    def vector(name):
        m = re.search(name + r"\[NUM_OF_NODES\] = \{(.*?)\};", src, re.S)
        return "[" + ", ".join(re.findall(r"-?\d+", m.group(1))) + "]"

    out = HEADER.format(title="Johnny's walking animation data.")
    out += "// Data extracted from the original SCRANTIC.SCR (see extract_walk_data.c).\n\n"
    out += "#![allow(dead_code)]\n\npub const NUM_OF_NODES: usize = 6;\n\n"
    out += "/// `[flip, x, y, sprite]` frames, in playback order.\n"
    out += "pub const WALK_DATA: [[u16; 4]; %d] = [\n    %s,\n];\n\n" % (len(rows), body)
    out += "/// Start offset in `WALK_DATA` of the walk from spot `[from][to]`.\n"
    out += "pub const BOOKMARKS: [[i32; 6]; 6] = %s;\n\n" % matrix("walkDataBookmarks")
    out += "/// Start offset of the turn frames for each spot.\n"
    out += "pub const BOOKMARKS_TURNS: [i32; 6] = %s;\n\n" % vector("walkDataBookmarksTurns")
    out += "/// Heading when starting to walk from `[from][to]`.\n"
    out += "pub const START_HEADINGS: [[i32; 6]; 6] = %s;\n\n" % matrix("walkDataStartHeadings")
    out += "/// Heading on arrival when walking from `[from][to]`.\n"
    out += "pub const END_HEADINGS: [[i32; 6]; 6] = %s;\n" % matrix("walkDataEndHeadings")
    (OUT / "walk_data.rs").write_text(out)
    print("walk_data.rs:", len(rows), "frames")


def calcpath_data():
    src = strip_comments((SRC / "calcpath_data.h").read_text())
    m = re.search(r"walkMatrix\[.*?\] = \{(.*?)\n\};", src, re.S)
    rows = re.findall(r"\{\s*([01]),\s*([01]),\s*([01]),\s*([01]),\s*([01]),\s*([01])\s*\}", m.group(1))
    assert len(rows) == 42, len(rows)
    body = ",\n    ".join("[%s]" % ", ".join(r) for r in rows)
    out = HEADER.format(title="Spot graph used to compute Johnny's walk paths.")
    out += "pub const NUM_OF_NODES: usize = 6;\n"
    out += "pub const UNDEF_NODE: i32 = 6;\n\n"
    out += "/// `WALK_MATRIX[prev][cur][next]` is non-zero when a walk from\n"
    out += "/// `prev -> cur` may continue to `next`. The last block is \"from any spot\".\n"
    out += "pub const WALK_MATRIX: [[u8; 6]; 42] = [\n    %s,\n];\n\n" % body
    out += "/// `WALK_MATRIX` accessor: may a walk `prev -> cur` continue to `next`?\n"
    out += "pub fn can_walk(prev: usize, cur: usize, next: usize) -> bool {\n"
    out += "    WALK_MATRIX[prev * NUM_OF_NODES + cur][next] != 0\n}\n"
    (OUT / "calcpath_data.rs").write_text(out)
    print("calcpath_data.rs:", len(rows), "rows")


FLAG_NAMES = ["FINAL", "FIRST", "ISLAND", "LEFT_ISLAND", "VARPOS_OK", "LOWTIDE_OK",
              "NORAFT", "HOLIDAY_NOK"]


def story_data():
    src = strip_comments((SRC / "story_data.h").read_text())
    m = re.search(r"storyScenes\[NUM_SCENES\] = \{(.*?)\n\};", src, re.S)
    entries = []
    for line in m.group(1).splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        mm = re.match(r'\{\s*"([^"]+)"\s*,\s*(.+?)\s*\},?$', line)
        assert mm, line
        name, rest = mm.group(1), mm.group(2)
        fields = [f.strip() for f in rest.split(",")]
        assert len(fields) == 7, (line, fields)
        entries.append((name, fields))

    out = HEADER.format(title="The scenes of Johnny's eleven-day story.")
    out += "#![allow(dead_code)]\n\n// Spot indices\n"
    out += "pub const SPOT_A: i32 = 0;\npub const SPOT_B: i32 = 1;\npub const SPOT_C: i32 = 2;\n"
    out += "pub const SPOT_D: i32 = 3;\npub const SPOT_E: i32 = 4;\npub const SPOT_F: i32 = 5;\n\n"
    out += "// Headings\n"
    for i, n in enumerate(["S", "SW", "W", "NW", "N", "NE", "E", "SE"]):
        out += "pub const HDG_%s: i32 = %d;\n" % (n, i)
    out += "\n// Scene flags\n"
    for i, n in enumerate(FLAG_NAMES):
        out += "pub const %s: u16 = 0x%02x;\n" % (n, 1 << i)
    out += "\n#[derive(Clone, Copy)]\npub struct StoryScene {\n"
    out += "    pub ads_name: &'static str,\n    pub ads_tag_no: i32,\n"
    out += "    pub spot_start: i32,\n    pub hdg_start: i32,\n"
    out += "    pub spot_end: i32,\n    pub hdg_end: i32,\n"
    out += "    pub day_no: i32,\n    pub flags: u16,\n}\n\n"
    out += "pub const SCENES: [StoryScene; %d] = [\n" % len(entries)
    for i, (name, f) in enumerate(entries):
        out += '    StoryScene { ads_name: "%s", ads_tag_no: %s, spot_start: %s, hdg_start: %s, spot_end: %s, hdg_end: %s, day_no: %s, flags: %s },\n' % (
            name, f[0], f[1], f[2], f[3], f[4], f[5], f[6])
    out += "];\n"
    (OUT / "story_data.rs").write_text(out)
    print("story_data.rs:", len(entries), "scenes")


walk_data()
calcpath_data()
story_data()
