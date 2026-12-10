//! The Cedar Rapids sewers: a 16-bit top-down puzzle dungeon under the city, reached through the
//! ooze doorway at the bottom of the spiral stairwell (`spiral_intro.rs`).
//!
//! For now this is a single test room, drawn in code into a 480x270 pixel screen as a 30x16 grid
//! of 16px tiles, in a chunky cartoon style: thick ink outlines, flat colours with one highlight
//! and one shadow, slate-purple brick walls with inner walls making alcoves, a green ooze
//! channel flowing across the room under a wooden footbridge, and props (candles, a chest, pots,
//! skull piles, cobwebs, a bowl of crunch berries, a CR manhole). One crew member walks around.
//!
//! The static room is drawn once; each frame copies it, adds the walker and the soft glows
//! (candles, ooze, the doorway) and draws the animated parts on top (the flowing, bubbling ooze
//! and the candle flames).

use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::spiral_intro::{
    common_color, derek_color, glenn_color, nate_color, rgb, tj_color, ColorFn, Rgb, DEREK, GLENN, NATE, TJ,
};
use crate::state::GameState;
use crate::transition::sim_running;

// ===== Room drawing (pure: no Bevy until "Bevy glue" below) =====

/// Pixel screen (16:9) and tile size. The room is a 30x16 tile grid, centred vertically.
const SW: usize = 480;
const SH: usize = 270;
const TILE: i32 = 16;
const GRID_Y: i32 = 7;
const COLS: usize = 30;
const ROWS: usize = 16;

/// The test room: `#` wall, `.` floor, `~` ooze channel, `=` wooden footbridge, `D` the arched
/// doorway the crew came through, `G` grated culvert where the channel runs under a wall.
const ROOM: [&str; ROWS] = [
    "####DD########################",
    "#...................#........#",
    "#...................#........#",
    "#...................#........#",
    "#...................#........#",
    "#............................#",
    "#............................#",
    "G~~~~~~~~~~~~~==~~~~~~~~~~~~~G",
    "G~~~~~~~~~~~~~==~~~~~~~~~~~~~G",
    "#............................#",
    "#............................#",
    "#.......#....................#",
    "#.......#....................#",
    "#.......#....................#",
    "#.......#....................#",
    "##############################",
];

/// Ooze surface inside the channel rows (between the stone curbs), and its flow speed.
const OOZE_TOP: i32 = GRID_Y + 7 * TILE + 3;
const OOZE_BOTTOM: i32 = GRID_Y + 9 * TILE - 3;
const FLOW: f32 = 18.0;

/// Props, by tile: candles (flames drawn lit each frame), the chest, pots, the crunch-berry
/// bowl, skull piles, loose bones, cobwebs (corner), ooze puddles, and the CR manhole.
const CANDLES: [(i32, i32); 6] = [(3, 1), (6, 1), (21, 1), (27, 1), (2, 11), (7, 11)];
const CHEST: (i32, i32) = (24, 2);
const POTS: [(i32, i32, bool); 4] = [(26, 14, false), (27, 14, true), (28, 13, false), (5, 14, true)];
const BOWL: (i32, i32) = (3, 13);
const SKULL_PILES: [(i32, i32); 4] = [(27, 4), (13, 1), (18, 14), (1, 5)];
const BONES: [(i32, i32); 4] = [(10, 3), (17, 10), (24, 10), (12, 13)];
const WEBS: [(i32, i32, i32, i32); 4] = [(1, 1, 1, 1), (28, 1, -1, 1), (28, 14, -1, -1), (1, 14, 1, -1)];
const PUDDLES: [(i32, i32); 4] = [(4, 1), (5, 6), (19, 9), (11, 1)];
const MANHOLE: (i32, i32) = (15, 12);
const PIPE_COL: i32 = 11;
const CANDLE_RADIUS: i32 = 44;

const VOID: Rgb = rgb(0.03, 0.02, 0.05);
const INK: Rgb = rgb(0.07, 0.05, 0.10);
const FLOOR_LINE: Rgb = rgb(0.15, 0.11, 0.20);
const FLOORS: [Rgb; 3] = [rgb(0.29, 0.24, 0.37), rgb(0.27, 0.22, 0.35), rgb(0.31, 0.26, 0.40)];
const BRICK: Rgb = rgb(0.50, 0.40, 0.64);
const BRICK_HI: Rgb = rgb(0.63, 0.53, 0.77);
const BRICK_DK: Rgb = rgb(0.40, 0.31, 0.53);
const MORTAR: Rgb = rgb(0.19, 0.14, 0.27);
const FACE: Rgb = rgb(0.31, 0.24, 0.42);
const BONE: Rgb = rgb(0.93, 0.89, 0.78);
const BONE_SH: Rgb = rgb(0.68, 0.62, 0.52);
const IRON: Rgb = rgb(0.24, 0.24, 0.30);
const IRON_HI: Rgb = rgb(0.44, 0.44, 0.52);
const RUST: Rgb = rgb(0.72, 0.40, 0.20);
const RUST_HI: Rgb = rgb(0.92, 0.60, 0.32);
const WEB: Rgb = rgb(0.84, 0.82, 0.92);
const OOZE: Rgb = rgb(0.38, 0.82, 0.24);
const OOZE_DARK: Rgb = rgb(0.22, 0.60, 0.17);
const OOZE_EDGE: Rgb = rgb(0.12, 0.38, 0.11);
const OOZE_SHINE: Rgb = rgb(0.86, 1.0, 0.66);
const OOZE_BUBBLE: Rgb = rgb(0.56, 0.93, 0.38);

fn hash(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(374_761_393) ^ (b as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn shade(c: Rgb, k: f32) -> Rgb {
    [(c[0] * k).min(1.0), (c[1] * k).min(1.0), (c[2] * k).min(1.0)]
}

/// The tile at (col, row): `#` outside the map.
fn tile(c: i32, r: i32) -> char {
    if c < 0 || r < 0 || c >= COLS as i32 || r >= ROWS as i32 {
        return '#';
    }
    ROOM[r as usize].as_bytes()[c as usize] as char
}

fn is_wall(ch: char) -> bool {
    matches!(ch, '#' | 'D' | 'G')
}

/// Top-left pixel of a tile.
fn tile_xy(c: i32, r: i32) -> (i32, i32) {
    (c * TILE, GRID_Y + r * TILE)
}

/// 3x5 pixel glyphs for the few letters the room spells out.
fn glyph(c: char) -> [&'static str; 5] {
    match c {
        'C' => ["111", "100", "100", "100", "111"],
        _ => ["110", "101", "110", "101", "101"],
    }
}

/// The room's unchanging parts: unlit pixels, where you can't walk, and the steady glow (the
/// ooze channel and the doorway); candle glows are added each frame.
pub(crate) struct Room {
    base: Vec<Rgb>,
    solid: Vec<bool>,
    glow: Vec<Rgb>,
    /// Candle glow kernel, (2R+1)^2.
    candle: Vec<f32>,
}

struct Paint<'a> {
    px: &'a mut [Rgb],
}

impl Paint<'_> {
    fn put(&mut self, x: i32, y: i32, c: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < SW && (y as usize) < SH {
            self.px[y as usize * SW + x as usize] = c;
        }
    }
    fn get(&self, x: i32, y: i32) -> Rgb {
        if x >= 0 && y >= 0 && (x as usize) < SW && (y as usize) < SH {
            self.px[y as usize * SW + x as usize]
        } else {
            VOID
        }
    }
    fn darken(&mut self, x: i32, y: i32, k: f32) {
        let c = self.get(x, y);
        self.put(x, y, shade(c, k));
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Rgb) {
        for y in y0..y1 {
            for x in x0..x1 {
                self.put(x, y, c);
            }
        }
    }
    /// A prop sprite with a thick cartoon outline: every clear pixel touching the sprite is
    /// inked first, then the sprite is painted (`.` is clear).
    fn prop(&mut self, x0: i32, y0: i32, rows: &[&str], color: impl Fn(char) -> Option<Rgb>) {
        let at = |x: i32, y: i32| -> bool {
            y >= 0 && x >= 0 && rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)).is_some_and(|&b| b != b'.')
        };
        let h = rows.len() as i32;
        let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        for y in -1..=h {
            for x in -1..=w {
                if !at(x, y) && (at(x - 1, y) || at(x + 1, y) || at(x, y - 1) || at(x, y + 1)) {
                    self.put(x0 + x, y0 + y, INK);
                }
            }
        }
        for (dy, row) in rows.iter().enumerate() {
            for (dx, ch) in row.chars().enumerate() {
                if let Some(c) = color(ch) {
                    self.put(x0 + dx as i32, y0 + dy as i32, c);
                }
            }
        }
    }
    /// A filled blob (union of circles) with an ink outline.
    fn blob(&mut self, circles: &[(f32, f32, f32)], fill: Rgb, hi: Rgb) {
        let inside = |x: i32, y: i32| {
            circles.iter().any(|&(cx, cy, r)| {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                dx * dx + dy * dy <= r * r
            })
        };
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for &(cx, cy, r) in circles {
            x0 = x0.min((cx - r) as i32 - 2);
            y0 = y0.min((cy - r) as i32 - 2);
            x1 = x1.max((cx + r) as i32 + 2);
            y1 = y1.max((cy + r) as i32 + 2);
        }
        for y in y0..y1 {
            for x in x0..x1 {
                if inside(x, y) {
                    let lit = !inside(x - 1, y - 1);
                    self.put(x, y, if lit { hi } else { fill });
                } else if inside(x - 1, y) || inside(x + 1, y) || inside(x, y - 1) || inside(x, y + 1) {
                    self.put(x, y, INK);
                }
            }
        }
    }
    fn text(&mut self, x0: i32, y0: i32, s: &str, c: Rgb) {
        for (i, ch) in s.chars().enumerate() {
            for (dy, row) in glyph(ch).iter().enumerate() {
                for (dx, bit) in row.chars().enumerate() {
                    if bit == '1' {
                        self.put(x0 + i as i32 * 4 + dx as i32, y0 + dy as i32, c);
                    }
                }
            }
        }
    }
}

/// Floor tiles: flat colour with a dark grout line on the top and left, a light line inside it,
/// and the odd crack or pebble.
fn floor_tile(p: &mut Paint, c: i32, r: i32) {
    let (x0, y0) = tile_xy(c, r);
    let base = FLOORS[(hash(c, r) % 3) as usize];
    for y in 0..TILE {
        for x in 0..TILE {
            let col = if x == 0 || y == 0 {
                FLOOR_LINE
            } else if x == 1 || y == 1 {
                shade(base, 1.18)
            } else if x == TILE - 1 || y == TILE - 1 {
                shade(base, 0.88)
            } else {
                base
            };
            p.put(x0 + x, y0 + y, col);
        }
    }
    match hash(c, r + 50) % 7 {
        0 => {
            // Crack
            let (sx, sy) = (x0 + 4 + (hash(c, r + 60) % 6) as i32, y0 + 3);
            for k in 0..8 {
                p.put(sx + (k + 1) / 3, sy + k, FLOOR_LINE);
            }
        }
        1 => {
            // Pebbles
            for k in 0..3 {
                let (px, py) = (x0 + 3 + (hash(c * 7 + k, r) % 10) as i32, y0 + 3 + (hash(c, r * 7 + k) % 10) as i32);
                p.put(px, py, shade(base, 1.35));
                p.put(px + 1, py + 1, FLOOR_LINE);
            }
        }
        _ => {}
    }
}

/// Wall tiles: chunky bricks seen from above, with a darker front face where a wall drops down to
/// the floor below it, and a shadow cast onto the floor next to it.
fn wall_tile(p: &mut Paint, c: i32, r: i32) {
    let (x0, y0) = tile_xy(c, r);
    let face = !is_wall(tile(c, r + 1));
    let top_h = if face { TILE - 5 } else { TILE };
    for y in 0..top_h {
        let wy = y0 + y;
        let course = wy.div_euclid(6);
        let off = if course % 2 == 0 { 0 } else { 5 };
        for x in 0..TILE {
            let wx = x0 + x;
            let (bx, by) = ((wx + off).rem_euclid(10), wy.rem_euclid(6));
            let brick = if hash((wx + off).div_euclid(10), course) % 5 == 0 { BRICK_DK } else { BRICK };
            let col = if bx == 9 || by == 5 {
                MORTAR
            } else if by == 0 || bx == 0 {
                BRICK_HI
            } else {
                brick
            };
            p.put(wx, wy, col);
        }
    }
    if face {
        for y in top_h..TILE {
            for x in 0..TILE {
                let col = if y == top_h {
                    INK
                } else if (x0 + x).rem_euclid(10) == 0 {
                    shade(FACE, 0.75)
                } else if y == TILE - 1 {
                    shade(FACE, 0.8)
                } else {
                    FACE
                };
                p.put(x0 + x, y0 + y, col);
            }
        }
    }
    // Ink line where the wall meets the floor on each side
    for k in 0..TILE {
        if !is_wall(tile(c - 1, r)) {
            p.put(x0, y0 + k, INK);
        }
        if !is_wall(tile(c + 1, r)) {
            p.put(x0 + TILE - 1, y0 + k, INK);
        }
        if !is_wall(tile(c, r - 1)) {
            p.put(x0 + k, y0, INK);
        }
        if face {
            p.put(x0 + k, y0 + TILE - 1, INK);
        }
    }
}

/// Shadow cast by walls onto the floor tiles beside and below them.
fn wall_shadows(p: &mut Paint) {
    for r in 0..ROWS as i32 {
        for c in 0..COLS as i32 {
            if is_wall(tile(c, r)) || tile(c, r) == '~' {
                continue;
            }
            let (x0, y0) = tile_xy(c, r);
            for k in 0..TILE {
                for d in 0..4 {
                    let s = 0.62 + 0.09 * d as f32;
                    if is_wall(tile(c, r - 1)) {
                        p.darken(x0 + k, y0 + d, s);
                    }
                    if is_wall(tile(c - 1, r)) {
                        p.darken(x0 + d, y0 + k, s);
                    }
                    if is_wall(tile(c + 1, r)) && d < 2 {
                        p.darken(x0 + TILE - 1 - d, y0 + k, s + 0.1);
                    }
                }
            }
        }
    }
}

/// The channel's stone curbs top and bottom (the ooze between them is drawn each frame), and the
/// grated culverts in the side walls.
fn channel(p: &mut Paint) {
    let (top, bottom) = (GRID_Y + 7 * TILE, GRID_Y + 9 * TILE);
    for x in TILE..(COLS as i32 - 1) * TILE {
        p.put(x, top, INK);
        p.put(x, top + 1, BRICK_HI);
        p.put(x, top + 2, BRICK_DK);
        p.put(x, bottom - 3, INK);
        p.put(x, bottom - 2, BRICK);
        p.put(x, bottom - 1, INK);
    }
    for c in [0, COLS as i32 - 1] {
        let (x0, _) = tile_xy(c, 7);
        p.rect(x0, top, x0 + TILE, bottom, INK);
        p.rect(x0 + 2, top + 3, x0 + TILE - 2, bottom - 3, VOID);
        for x in (x0 + 3..x0 + TILE - 2).step_by(3) {
            p.rect(x, top + 3, x + 1, bottom - 3, IRON_HI);
        }
        p.rect(x0 + 2, top + 2, x0 + TILE - 2, top + 3, IRON_HI);
        p.rect(x0 + 2, bottom - 3, x0 + TILE - 2, bottom - 2, IRON);
    }
}

/// Wooden footbridge across the channel: planks with dark gaps, rails at the sides and posts at
/// the corners.
fn bridge(p: &mut Paint) {
    let (x0, y0) = tile_xy(14, 7);
    let (x1, y1) = (x0 + 2 * TILE, y0 + 2 * TILE);
    let wood = rgb(0.62, 0.40, 0.22);
    for y in y0 - 2..y1 + 2 {
        for x in x0..x1 {
            let ly = y - (y0 - 2);
            let col = if x == x0 || x == x1 - 1 {
                INK
            } else if x == x0 + 1 || x == x1 - 2 {
                rgb(0.42, 0.26, 0.14)
            } else if ly % 5 == 0 {
                INK
            } else if ly % 5 == 1 {
                rgb(0.76, 0.52, 0.30)
            } else if (x + ly / 5 * 7).rem_euclid(11) == 0 {
                rgb(0.50, 0.31, 0.17)
            } else {
                wood
            };
            p.put(x, y, col);
        }
    }
    const POST: [&str; 5] = ["hww", "www", "wwd", "wwd", "ddd"];
    let post = |ch| match ch {
        'h' => Some(rgb(0.82, 0.58, 0.34)),
        'w' => Some(rgb(0.58, 0.37, 0.20)),
        'd' => Some(rgb(0.38, 0.23, 0.12)),
        _ => None,
    };
    for (x, y) in [(x0 - 1, y0 - 5), (x1 - 2, y0 - 5), (x0 - 1, y1 - 1), (x1 - 2, y1 - 1)] {
        p.prop(x, y, &POST, post);
    }
}

/// The arched doorway the crew came through, still faintly glowing with ooze.
fn doorway(p: &mut Paint) {
    let (x0, y0) = tile_xy(4, 0);
    let (cx, w) = (x0 + TILE, 11);
    for y in y0 + 1..y0 + TILE {
        for x in cx - w - 2..cx + w + 2 {
            let dx = (x as f32 + 0.5 - cx as f32) / w as f32;
            let top = y0 as f32 + 3.0 + 7.0 * (1.0 - (1.0 - dx * dx).max(0.0).sqrt());
            let fy = y as f32;
            if dx.abs() <= 1.0 && fy >= top {
                let rim = dx.abs() > 0.82 || fy < top + 1.5;
                p.put(x, y, if rim { rgb(0.22, 0.55, 0.16) } else { VOID });
            } else if dx.abs() <= 1.2 && fy >= top - 2.0 {
                p.put(x, y, if fy < top - 1.0 || dx.abs() > 1.1 { INK } else { BRICK_HI });
            }
        }
    }
}

/// A rusty pipe sticking out of the wall's face, dribbling ooze into a puddle below.
fn pipe(p: &mut Paint) {
    let (x0, y0) = tile_xy(PIPE_COL, 0);
    const PIPE: [&str; 7] = [".rrrrrr.", "rRRRRRRr", "rROOOORr", "rROOOORr", "rRRRRRRr", ".rrrrrr.", "..d..d.."];
    let col = |ch| match ch {
        'r' => Some(RUST),
        'R' => Some(RUST_HI),
        'O' => Some(VOID),
        'd' => Some(rgb(0.45, 0.24, 0.12)),
        _ => None,
    };
    p.prop(x0 + 4, y0 + 7, &PIPE, col);
    for y in y0 + 13..y0 + TILE + 4 {
        p.put(x0 + 7, y, OOZE);
        p.put(x0 + 8, y, OOZE_DARK);
    }
}

const SKULL: [&str; 7] = [".BBBBB.", "BBBBBBB", "BKKBKKB", "BKKBKKB", "BBBKBBB", ".BsBsB.", "..sBs.."];
const FEMUR: [&str; 3] = ["Bs......sB", "BBBBBBBBBB", "Bs......sB"];

fn bone_color(ch: char) -> Option<Rgb> {
    match ch {
        'B' => Some(BONE),
        's' => Some(BONE_SH),
        'K' => Some(INK),
        _ => None,
    }
}

/// Everything standing on the floor.
fn props(p: &mut Paint) {
    doorway(p);
    pipe(p);
    for &(c, r) in &PUDDLES {
        let (x, y) = tile_xy(c, r);
        let (x, y) = (x as f32 + 8.0, y as f32 + 9.0);
        let k = hash(c, r) % 3;
        p.blob(&[(x, y, 4.5), (x + 4.0, y + 1.0, 3.5), (x - 4.0, y + 1.5, 2.5 + k as f32)], OOZE, OOZE_SHINE);
    }
    for &(c, r) in &BONES {
        let (x, y) = tile_xy(c, r);
        p.prop(x + 3, y + 6, &FEMUR, bone_color);
    }
    for &(c, r) in &SKULL_PILES {
        let (x, y) = tile_xy(c, r);
        p.prop(x + 3, y + 11, &FEMUR, bone_color);
        p.prop(x + 1, y + 4, &SKULL, bone_color);
        p.prop(x + 8, y + 5, &SKULL, bone_color);
    }
    for &(c, r, red) in &POTS {
        let (x, y) = tile_xy(c, r);
        const POT: [&str; 13] = [
            "...hppd...", "....pp....", "..hpppppd.", ".hhppppddd", "hhpppppddd", "hppppppddd", "pppppppddd",
            "pppppppddd", ".ppppppdd.", ".dpppppdd.", "..dddddd..", "..........", "..........",
        ];
        let (pc, hc, dc) = if red {
            (rgb(0.74, 0.42, 0.28), rgb(0.92, 0.62, 0.44), rgb(0.50, 0.26, 0.17))
        } else {
            (rgb(0.36, 0.42, 0.76), rgb(0.58, 0.66, 0.94), rgb(0.22, 0.26, 0.52))
        };
        p.prop(x + 3, y + 3, &POT[..11], |ch| match ch {
            'p' => Some(pc),
            'h' => Some(hc),
            'd' => Some(dc),
            _ => None,
        });
    }
    {
        let (x, y) = tile_xy(CHEST.0, CHEST.1);
        const CHEST_ART: [&str; 12] = [
            ".bbbbbbbbbbbbbb.",
            "bbbbbbbbbbbbbbbb",
            "GBBBBBBBBBBBBBBG",
            "GBBBBBBBBBBBBBBG",
            "KKKKKKKGGKKKKKKK",
            "GBBBBBBKYKBBBBBG",
            "GBBBBBBKKKBBBBBG",
            "GBBBBBBBBBBBBBBG",
            "GddddddddddddddG",
            "GBBBBBBBBBBBBBBG",
            "GddddddddddddddG",
            "GGGGGGGGGGGGGGGG",
        ];
        p.prop(x, y + 2, &CHEST_ART, |ch| match ch {
            'b' => Some(rgb(0.74, 0.48, 0.27)),
            'B' => Some(rgb(0.56, 0.34, 0.18)),
            'd' => Some(rgb(0.40, 0.23, 0.12)),
            'G' => Some(rgb(0.92, 0.72, 0.26)),
            'Y' => Some(rgb(1.0, 0.93, 0.58)),
            'K' => Some(INK),
            _ => None,
        });
    }
    {
        // Bowl of soggy cereal: crunch berries (health snacks) and corn pillows
        let (x, y) = tile_xy(BOWL.0, BOWL.1);
        const BOWL_ART: [&str; 9] = [
            "..rrR.yy.rR...",
            ".rRrrryyyrrRr.",
            "wwwwwwwwwwwwww",
            "hwwwwwwwwwwwwd",
            ".hwwwwwwwwwwd.",
            "..wwwwwwwwwd..",
            "...dddddddd...",
            "....dddddd....",
            "..............",
        ];
        p.prop(x + 1, y + 5, &BOWL_ART[..8], |ch| match ch {
            'r' => Some(rgb(0.82, 0.20, 0.44)),
            'R' => Some(rgb(1.0, 0.62, 0.80)),
            'y' => Some(rgb(0.98, 0.82, 0.34)),
            'w' => Some(rgb(0.86, 0.84, 0.92)),
            'h' => Some(rgb(1.0, 1.0, 1.0)),
            'd' => Some(rgb(0.58, 0.56, 0.70)),
            _ => None,
        });
    }
    for &(c, r) in &CANDLES {
        let (x, y) = tile_xy(c, r);
        const CANDLE: [&str; 12] = [
            ".KK.", "KWWK", "KWWK", "KWwK", "KWwK", "Gggd", ".gg.", ".gg.", "Gggd", "gggd", "....", "....",
        ];
        p.prop(x + 6, y + 4, &CANDLE[..10], |ch| match ch {
            'W' => Some(rgb(0.96, 0.93, 0.82)),
            'w' => Some(rgb(0.80, 0.74, 0.62)),
            'G' => Some(rgb(1.0, 0.86, 0.42)),
            'g' => Some(rgb(0.86, 0.62, 0.20)),
            'd' => Some(rgb(0.56, 0.38, 0.12)),
            'K' => Some(INK),
            _ => None,
        });
    }
    for &(c, r, dx, dy) in &WEBS {
        // Strands fanning out of the corner, joined by two sagging threads
        let (x, y) = tile_xy(c, r);
        let (ox, oy) = (if dx > 0 { x } else { x + TILE - 1 }, if dy > 0 { y } else { y + TILE - 1 });
        for k in 0..14 {
            p.put(ox + dx * k, oy + dy * (k / 3), WEB);
            p.put(ox + dx * (k / 3), oy + dy * k, WEB);
            p.put(ox + dx * k * 2 / 3, oy + dy * k * 2 / 3, WEB);
        }
        for (rad, step) in [(6.0f32, 0.2f32), (11.0, 0.12)] {
            let mut a = 0.0f32;
            while a <= std::f32::consts::FRAC_PI_2 {
                let sag = 1.0 - 0.18 * (a * 2.0).sin();
                p.put(ox + dx * (a.cos() * rad * sag) as i32, oy + dy * (a.sin() * rad * sag) as i32, WEB);
                a += step;
            }
        }
    }
    {
        // Manhole cover from the street above, stamped CR
        let (x, y) = tile_xy(MANHOLE.0, MANHOLE.1);
        let (cx, cy) = (x + TILE, y + 2);
        for yy in cy - 13..=cy + 13 {
            for xx in cx - 13..=cx + 13 {
                let d = (((xx - cx) * (xx - cx) + (yy - cy) * (yy - cy)) as f32).sqrt();
                let c = if d > 13.0 {
                    continue;
                } else if d > 12.0 {
                    INK
                } else if d > 10.0 {
                    if yy < cy { IRON_HI } else { IRON }
                } else if (xx - cx).rem_euclid(4) == 0 || (yy - cy).rem_euclid(4) == 0 {
                    shade(IRON, 0.75)
                } else {
                    IRON
                };
                p.put(xx, yy, c);
            }
        }
        p.rect(cx - 5, cy - 4, cx + 5, cy + 3, IRON);
        p.text(cx - 3, cy - 3, "CR", IRON_HI);
    }
}

impl Room {
    pub(crate) fn build() -> Self {
        let mut base = vec![VOID; SW * SH];
        {
            let p = &mut Paint { px: &mut base };
            for r in 0..ROWS as i32 {
                for c in 0..COLS as i32 {
                    match tile(c, r) {
                        '.' => floor_tile(p, c, r),
                        '#' | 'D' | 'G' => wall_tile(p, c, r),
                        _ => {}
                    }
                }
            }
            wall_shadows(p);
            channel(p);
            bridge(p);
            props(p);
        }
        // Walls, the channel (except the bridge) and the bigger props block the way
        let mut solid = vec![false; SW * SH];
        let mut block = |x0: i32, y0: i32, x1: i32, y1: i32| {
            for y in y0.max(0)..y1.min(SH as i32) {
                for x in x0.max(0)..x1.min(SW as i32) {
                    solid[y as usize * SW + x as usize] = true;
                }
            }
        };
        block(0, 0, SW as i32, GRID_Y);
        block(0, GRID_Y + ROWS as i32 * TILE, SW as i32, SH as i32);
        for r in 0..ROWS as i32 {
            for c in 0..COLS as i32 {
                let (x, y) = tile_xy(c, r);
                match tile(c, r) {
                    '#' | 'D' | 'G' => block(x, y, x + TILE, y + TILE),
                    '~' => block(x, y + 2, x + TILE, y + TILE),
                    '=' => {
                        block(x, y, x + 2, y + TILE);
                        block(x + TILE - 2, y, x + TILE, y + TILE);
                    }
                    _ => {}
                }
            }
        }
        for &(c, r) in CANDLES.iter().chain([CHEST, BOWL].iter()).chain(POTS.iter().map(|(c, r, _)| (*c, *r)).collect::<Vec<_>>().iter()) {
            let (x, y) = tile_xy(c, r);
            block(x + 2, y + 6, x + TILE - 2, y + TILE);
        }
        // Steady glow: green from the ooze channel and the doorway
        let mut glow = vec![[0.0; 3]; SW * SH];
        let mid = (OOZE_TOP + OOZE_BOTTOM) as f32 / 2.0;
        let half = (OOZE_BOTTOM - OOZE_TOP) as f32 / 2.0;
        let (door_x, door_y) = (tile_xy(4, 0).0 as f32 + TILE as f32, (GRID_Y + TILE) as f32);
        for y in 0..SH {
            let d = ((y as f32 - mid).abs() - half).max(0.0);
            let g = (1.0 - d / 36.0).clamp(0.0, 1.0).powi(2) * 0.16;
            for x in 0..SW {
                let (ddx, ddy) = (x as f32 - door_x, y as f32 - door_y);
                let dg = (1.0 - (ddx * ddx + ddy * ddy).sqrt() / 40.0).clamp(0.0, 1.0).powi(2) * 0.22;
                glow[y * SW + x] = [0.25 * (g + dg), g + dg, 0.3 * (g + dg)];
            }
        }
        let r = CANDLE_RADIUS;
        let mut candle = Vec::with_capacity(((2 * r + 1) * (2 * r + 1)) as usize);
        for dy in -r..=r {
            for dx in -r..=r {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                candle.push((1.0 - d / r as f32).max(0.0).powi(2));
            }
        }
        Room { base, solid, glow, candle }
    }

    /// Can a walker's feet (a box `half` wide either side of x, 4px tall above y) stand here?
    fn walkable(&self, x: f32, y: f32, half: i32) -> bool {
        let (x, y) = (x.round() as i32, y.round() as i32);
        for fy in y - 4..=y {
            for fx in x - half..=x + half {
                if fx < 0 || fy < 0 || fx as usize >= SW || fy as usize >= SH || self.solid[fy as usize * SW + fx as usize] {
                    return false;
                }
            }
        }
        true
    }
}

/// Which way a walker faces.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Facing {
    Down,
    Up,
    Left,
    Right,
}

/// A crew member as seen in the sewer: the stairwell sprite (front) plus a back view made from it
/// by covering the face with hair (or cap/hood) and dropping front-only details.
pub(crate) struct Crewmate {
    front: Vec<Vec<char>>,
    back: Vec<Vec<char>>,
    side: Vec<Vec<char>>,
    color: ColorFn,
}

/// Turns a front sprite into a back view: `head` rows become `hair` (outline kept), then each
/// (rows, from, to) swap applies.
fn back_view(rows: &[&str], head: std::ops::Range<usize>, hair: char, swaps: &[(std::ops::Range<usize>, char, char)]) -> Vec<Vec<char>> {
    let mut r: Vec<Vec<char>> = rows.iter().map(|s| s.chars().collect()).collect();
    for row in r.iter_mut().take(head.end).skip(head.start) {
        for c in row.iter_mut() {
            if *c != 'K' && *c != '.' {
                *c = hair;
            }
        }
    }
    for (range, from, to) in swaps {
        for row in r.iter_mut().take(range.end).skip(range.start) {
            for c in row.iter_mut() {
                if *c == *from {
                    *c = *to;
                }
            }
        }
    }
    r
}

/// A side view (facing right) from the front: in the face rows everything inside the head's
/// outline slides one pixel toward the facing side, and the far eye is covered with skin.
fn side_view(rows: &[&str], face: std::ops::Range<usize>, back_fill: char) -> Vec<Vec<char>> {
    let mut r: Vec<Vec<char>> = rows.iter().map(|s| s.chars().collect()).collect();
    for row in r.iter_mut().take(face.end).skip(face.start) {
        let (Some(l), Some(rr)) = (row.iter().position(|&c| c == 'K'), row.iter().rposition(|&c| c == 'K')) else {
            continue;
        };
        if rr <= l + 2 {
            continue;
        }
        let inner: Vec<char> = row[l + 1..rr].to_vec();
        // Far (left) eye becomes skin before sliding
        let mut inner: Vec<char> = inner
            .iter()
            .enumerate()
            .map(|(i, &c)| if i < inner.len() / 2 && matches!(c, 'W' | 'B' | 'L' | 'G') { 'S' } else { c })
            .collect();
        inner.rotate_right(1);
        inner[0] = back_fill;
        row[l + 1..rr].copy_from_slice(&inner);
    }
    r
}

impl Crewmate {
    /// The crew member picked at character select (`net` index: Stan 0, Nate 1, Glenn 2, TJ 3,
    /// Derek 4). Stan has been taken by the ooze, so picking him gives Nate.
    pub(crate) fn for_char(c: u8) -> Self {
        let full = |rows: &[&str]| rows.iter().map(|s| s.chars().collect()).collect::<Vec<Vec<char>>>();
        match c {
            2 => Crewmate {
                front: full(&GLENN),
                back: back_view(&GLENN, 2..7, 'H', &[]),
                side: side_view(&GLENN, 3..7, 'H'),
                color: glenn_color,
            },
            3 => Crewmate {
                front: full(&TJ),
                back: back_view(&TJ, 1..8, 'H', &[(9..12, 'C', 'T')]),
                side: side_view(&TJ, 3..8, 'H'),
                color: tj_color,
            },
            4 => Crewmate {
                front: full(&DEREK),
                back: back_view(&DEREK, 2..9, 'H', &[(9..10, 'R', 'D'), (11..17, 'L', 'T'), (15..17, 'D', 'T')]),
                side: side_view(&DEREK, 4..9, 'H'),
                color: derek_color,
            },
            _ => Crewmate {
                front: full(&NATE),
                back: back_view(&NATE, 5..11, 'R', &[(0..4, 'w', 'N'), (11..18, 'w', 'J')]),
                side: side_view(&NATE, 5..10, 'R'),
                color: nate_color,
            },
        }
    }
}

/// Where the walker is and what they're doing.
pub(crate) struct Player {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) facing: Facing,
    /// Walk-cycle clock (advances while moving).
    pub(crate) walk: f32,
    pub(crate) moving: bool,
}

/// Moves the player by an input direction (screen axes, length up to 1) for `dt` seconds,
/// sliding along walls and the ooze channel's edge.
pub(crate) fn step_player(room: &Room, p: &mut Player, dir: (f32, f32), dt: f32) {
    const SPEED: f32 = 64.0;
    let len = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
    p.moving = len > 0.15;
    if !p.moving {
        return;
    }
    let (dx, dy) = (dir.0 / len.max(1.0) * SPEED * dt, dir.1 / len.max(1.0) * SPEED * dt);
    p.facing = if dx.abs() > dy.abs() {
        if dx > 0.0 { Facing::Right } else { Facing::Left }
    } else if dy > 0.0 {
        Facing::Down
    } else {
        Facing::Up
    };
    if room.walkable(p.x + dx, p.y, 5) {
        p.x += dx;
    }
    if room.walkable(p.x, p.y + dy, 5) {
        p.y += dy;
    }
    p.walk += dt;
}

/// The ooze surface at (x, y), time `t`, cartoon style: flat bright green with darker bands
/// flowing downstream, thin shine streaks, and an inked edge along the curbs and the bridge.
fn ooze_color(x: i32, y: i32, t: f32) -> Rgb {
    let edge = (y - OOZE_TOP).min(OOZE_BOTTOM - 1 - y);
    let (bl, br) = (14 * TILE, 16 * TILE);
    if edge == 0 || x == bl - 1 || x == br {
        return OOZE_EDGE;
    }
    let u = x as f32 - t * FLOW;
    let v = (y - (OOZE_TOP + OOZE_BOTTOM) / 2) as f32;
    let w = (u * 0.08 + (v * 0.32 + u * 0.03).sin() * 1.3).sin();
    let streak = (u * 0.21 - v * 0.6 + t * 1.1).sin();
    if streak > 0.93 && edge > 2 {
        OOZE_SHINE
    } else if w < -0.35 || edge == 1 {
        OOZE_DARK
    } else {
        OOZE
    }
}

/// Bubbles rising in the ooze: each swells for a while drifting downstream, then pops (a ring).
/// Returns (centre, radius, popping) for those alive at `t`.
fn bubbles(t: f32) -> Vec<((f32, f32), f32, bool)> {
    let (left, right) = (TILE + 6, (COLS as i32 - 1) * TILE - 6);
    let (bl, br) = (14 * TILE, 16 * TILE);
    let mut out = Vec::new();
    for i in 0..14 {
        let period = 2.2 + (hash(i, 1) % 100) as f32 / 55.0;
        let phase = (hash(i, 2) % 1000) as f32 / 1000.0 * period;
        let cycle = ((t + phase) / period).floor() as i32;
        let life = ((t + phase) / period).fract();
        let x = left as f32 + (hash(i, cycle) % (right - left) as u32) as f32 + life * period * FLOW * 0.5;
        let y = (OOZE_TOP + 5) as f32 + (hash(i, cycle + 9000) % (OOZE_BOTTOM - OOZE_TOP - 10) as u32) as f32;
        let xi = x as i32;
        if (xi >= bl - 5 && xi < br + 5) || xi >= right {
            continue;
        }
        if life < 0.8 {
            out.push(((x, y), 1.5 + life / 0.8 * 2.0, false));
        } else if life < 0.9 {
            out.push(((x, y), 4.5, true));
        }
    }
    out
}

/// How much each candle flickers at `t` (around 1).
fn candle_flicker(i: usize, t: f32) -> f32 {
    let ph = i as f32 * 1.7;
    1.0 + (t * 11.0 + ph).sin() * 0.08 + (t * 23.7 + ph * 2.0).sin() * 0.05 + (t * 5.3 + ph * 3.0).sin() * 0.06
}

/// Draws one frame into RGBA8 `out`.
pub(crate) fn render(room: &Room, walker: &Crewmate, player: &Player, t: f32, out: &mut [u8]) {
    let mut px = room.base.clone();
    let mut crew = vec![false; SW * SH];
    // Soft shadow under the walker, then the walker (feet at player.x, player.y)
    {
        let p = &mut Paint { px: &mut px };
        let (fx, fy) = (player.x.round() as i32, player.y.round() as i32);
        for dy in -2..=1 {
            for dx in -6..=6 {
                if (dx * dx) as f32 / 36.0 + (dy * dy) as f32 / 4.0 <= 1.0 {
                    p.darken(fx + dx, fy + dy, 0.55);
                }
            }
        }
    }
    let rows = match player.facing {
        Facing::Down => &walker.front,
        Facing::Up => &walker.back,
        Facing::Left | Facing::Right => &walker.side,
    };
    let flip = player.facing == Facing::Left;
    let legs = {
        let mut r = rows.len();
        while r > 0 && rows[r - 1].get(8) == Some(&'K') {
            r -= 1;
        }
        r
    };
    let stride = if player.moving { ((player.walk / 0.14) as i32).rem_euclid(2) } else { -1 };
    let width = rows.first().map_or(0, |r| r.len()) as i32;
    let left = player.x.round() as i32 - width / 2;
    let top = player.y.round() as i32 - rows.len() as i32;
    for (sy, row) in rows.iter().enumerate() {
        for (sx, &ch) in row.iter().enumerate() {
            if ch == '.' {
                continue;
            }
            let Some(c) = common_color(ch).or_else(|| (walker.color)(ch, sx, sy)) else {
                continue;
            };
            let raised = sy >= legs && stride >= 0 && if stride == 0 { sx > 8 } else { sx < 8 };
            let x = left + if flip { width - 1 - sx as i32 } else { sx as i32 };
            let y = top + sy as i32 - i32::from(raised);
            if x >= 0 && y >= 0 && (x as usize) < SW && (y as usize) < SH {
                let i = y as usize * SW + x as usize;
                px[i] = c;
                crew[i] = true;
            }
        }
    }
    // Flat cartoon colours plus soft added glows: the steady green ones and each candle's pool
    let mut glow = room.glow.clone();
    let warm = rgb(0.30, 0.20, 0.05);
    let r = CANDLE_RADIUS;
    let side = (2 * r + 1) as usize;
    for (n, &(c, row)) in CANDLES.iter().enumerate() {
        let f = candle_flicker(n, t);
        let (tx, ty) = tile_xy(c, row);
        let (lx, ly) = (tx + 7, ty + 2);
        for dy in -r..=r {
            let y = ly + dy;
            if y < 0 || y as usize >= SH {
                continue;
            }
            for dx in -r..=r {
                let x = lx + dx;
                if x < 0 || x as usize >= SW {
                    continue;
                }
                let k = room.candle[(dy + r) as usize * side + (dx + r) as usize] * f;
                if k > 0.0 {
                    let g = &mut glow[y as usize * SW + x as usize];
                    for ch in 0..3 {
                        g[ch] += warm[ch] * k;
                    }
                }
            }
        }
    }
    for i in 0..SW * SH {
        let (c, g) = (px[i], glow[i]);
        let o = i * 4;
        for k in 0..3 {
            out[o + k] = ((c[k] * (1.0 + g[k] * 1.6) + g[k] * 0.25).clamp(0.0, 1.0) * 255.0) as u8;
        }
        out[o + 3] = 255;
    }
    // Animated parts on top (never over the walker): the flowing ooze and its bubbles, then the
    // candle flames
    let mut lit = |x: i32, y: i32, c: Rgb| {
        if x >= 0 && y >= 0 && (x as usize) < SW && (y as usize) < SH && !crew[y as usize * SW + x as usize] {
            let o = (y as usize * SW + x as usize) * 4;
            for k in 0..3 {
                out[o + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
    };
    let (bl, br) = (14 * TILE, 16 * TILE);
    for y in OOZE_TOP..OOZE_BOTTOM {
        for x in TILE..(COLS as i32 - 1) * TILE {
            if (bl..br).contains(&x) {
                continue;
            }
            lit(x, y, ooze_color(x, y, t));
        }
    }
    for ((bx, by), rad, popping) in bubbles(t) {
        let span = rad.ceil() as i32 + 1;
        let (cx, cy) = (bx.round() as i32, by.round() as i32);
        for dy in -span..=span {
            for dx in -span..=span {
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                let (x, y) = (cx + dx, cy + dy);
                if !(OOZE_TOP + 1..OOZE_BOTTOM - 1).contains(&y) {
                    continue;
                }
                if popping {
                    if (d - rad).abs() < 0.5 && (dx == 0 || dy == 0 || dx.abs() == dy.abs()) {
                        lit(x, y, OOZE_SHINE);
                    }
                } else if d <= rad - 0.5 {
                    lit(x, y, OOZE_BUBBLE);
                } else if d <= rad + 0.5 {
                    lit(x, y, OOZE_EDGE);
                }
            }
        }
        if !popping && rad > 2.0 {
            lit(cx - 1, cy - 1, rgb(0.97, 1.0, 0.90));
        }
    }
    for (n, &(c, row)) in CANDLES.iter().enumerate() {
        let hot = candle_flicker(n, t) > 1.0;
        let (tx, ty) = tile_xy(c, row);
        let (x, y) = (tx + 7, ty);
        let tip = if hot { rgb(1.0, 0.98, 0.80) } else { rgb(1.0, 0.86, 0.45) };
        lit(x, y, tip);
        lit(x + i32::from(!hot), y + 1, tip);
        lit(x, y + 1, rgb(1.0, 0.76, 0.30));
        lit(x + 1, y + 2, rgb(1.0, 0.62, 0.22));
        lit(x, y + 2, rgb(1.0, 0.76, 0.30));
        lit(x, y + 3, rgb(0.95, 0.48, 0.16));
        lit(x + 1, y + 3, rgb(0.95, 0.48, 0.16));
    }
}

// ===== Bevy glue =====

/// The running sewer room.
#[derive(Resource)]
struct Sewer {
    room: Room,
    walker: Crewmate,
    player: Player,
    t: f32,
    image: Handle<Image>,
}

#[derive(Component)]
struct SewerEntity;

pub struct SewerPlugin;

impl Plugin for SewerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(GameState::SewerPlay), start_sewer)
            .add_systems(OnExit(GameState::SewerPlay), cleanup_sewer)
            .add_systems(Update, update_sewer.run_if(in_state(GameState::SewerPlay)).run_if(sim_running));
    }
}

fn start_sewer(mut commands: Commands, mut images: ResMut<Assets<Image>>, net: Res<crate::net::NetState>) {
    // The sewers are still being designed: the story lands on a placeholder, and only the test
    // link `?sewer=1` opens the work-in-progress test room.
    if crate::audio::url_param("sewer") != "1" {
        commands
            .spawn((
                SewerEntity,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BackgroundColor(Color::BLACK),
                GlobalZIndex(50),
            ))
            .with_children(|root| {
                root.spawn((Text::new("Nothing here yet"), TextFont { font_size: 32.0, ..default() }, TextColor(Color::WHITE)));
            });
        return;
    }
    let room = Room::build();
    let walker = Crewmate::for_char(net.local_char());
    // Arrive just inside the doorway they came through, facing into the room
    let player = Player { x: 80.0, y: 52.0, facing: Facing::Down, walk: 0.0, moving: false };
    let mut data = vec![0u8; SW * SH * 4];
    render(&room, &walker, &player, 0.0, &mut data);
    let mut image = Image::new(
        Extent3d { width: SW as u32, height: SH as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    commands
        .spawn((
            SewerEntity,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(50),
        ))
        .with_children(|root| {
            root.spawn((
                ImageNode::new(image.clone()),
                Node {
                    width: Val::Percent(100.0),
                    max_height: Val::Percent(100.0),
                    aspect_ratio: Some(SW as f32 / SH as f32),
                    ..default()
                },
            ));
        });
    commands.insert_resource(Sewer { room, walker, player, t: 0.0, image });
    crate::audio::set_touch_playing(true);
}

fn update_sewer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    sewer: Option<ResMut<Sewer>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(mut sewer) = sewer else {
        return;
    };
    let dt = time.delta_secs().min(0.05);
    sewer.t += dt;
    // Keyboard (WASD / arrows) plus the touch joystick (its y is "forward", i.e. up the screen)
    let key = |a: KeyCode, b: KeyCode| if keys.pressed(a) || keys.pressed(b) { 1.0 } else { 0.0 };
    let mut dir = (
        key(KeyCode::KeyD, KeyCode::ArrowRight) - key(KeyCode::KeyA, KeyCode::ArrowLeft),
        key(KeyCode::KeyS, KeyCode::ArrowDown) - key(KeyCode::KeyW, KeyCode::ArrowUp),
    );
    dir.0 += crate::audio::touch_move_x();
    dir.1 -= crate::audio::touch_move_y();
    let sewer = &mut *sewer;
    step_player(&sewer.room, &mut sewer.player, dir, dt);
    if let Some(img) = images.get_mut(&sewer.image) {
        render(&sewer.room, &sewer.walker, &sewer.player, sewer.t, &mut img.data);
    }
}

fn cleanup_sewer(mut commands: Commands, q: Query<Entity, With<SewerEntity>>) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
    commands.remove_resource::<Sewer>();
}
