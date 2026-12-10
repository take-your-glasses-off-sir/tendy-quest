//! 16-bit spiral stairwell down to the sewers (B route of the Pub 217 portal cutscene).
//!
//! After the crew follows the cloaked sage behind the bar and down the steps, the screen cuts to
//! a flat, side-on pixel-art scene: Stan (holding a lantern), TJ, Nate, Glenn and Derek standing in a
//! line on stone steps that descend along a mossy gold-brick wall. Everything is drawn in code
//! into a 384x216 image shown full-screen with nearest-neighbour sampling. The camera holds still
//! while the crew walks down: the steps and wall slide up-left past them, the central pillar's
//! bricks turn around its curve, and each of the five steps down onto the next stair with
//! alternating legs. The lantern flame and its smooth light flicker and travel with Stan.
//!
//! After `WALK_SECS` they stop and the `BEATS` play: Nate finds secret ooze on the step, a portal
//! opens in the rock behind Stan and goes black, and ooze tentacles drag Stan into it. Lines type
//! out in a blue dialogue window along the top and wait for Space (or a click/tap). A chiptune
//! score plays over it all, then it fades into the sewers (`sewer.rs`).
//!
//! Runs inside `GameState::PubPortalCutscene`: `pub_portal` sets `SpiralIntroState::requested`
//! when the steps beat ends and stops driving its own scene while this one is active.

use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::sprite::{BorderRect, SliceScaleMode, TextureSlicer};
use bevy::ui::widget::NodeImageMode;

use crate::audio::{play_chiptune_music, play_sfx, speak_voice, stop_voice};
use crate::state::GameState;
use crate::transition::{SceneTransition, sim_running};

/// Pixel canvas (16:9). Twice the old 192x108, so the wall, steps and pillar get finer detail.
const W: usize = 384;
const H: usize = 216;
/// Sprites are authored at the old resolution and drawn as `PX`x`PX` blocks.
const PX: i32 = 2;

/// Side-view stairs descending to the right: step `i` spans `X0 + i*STEP_W` and its top is at
/// `Y0 + i*RISE`. `Y0` keeps the crew in the lower half, leaving bare wall above them for the
/// dialogue box.
const STEP_W: i32 = 40;
const RISE: i32 = 10;
const X0: i32 = -80;
const Y0: i32 = 100;
const STEP_COUNT: i32 = 14;
/// Left edge of the spiral's central pillar.
const PILLAR_X: i32 = W as i32 - 44;
/// Radius of the pillar's curve, used to bunch its brick joints toward the silhouette edge.
const PILLAR_R: f32 = 44.0;
/// Seconds for the crew to walk down one step.
const STRIDE_SECS: f32 = 0.5;
/// One full turn of the spiral is `TURN_STEPS` steps. The wall, moss, steps and pillar repeat
/// every turn, so the walk loops with no seam (the README GIF is exactly one turn).
const TURN_STEPS: i32 = 16;
const TURN_W: i32 = TURN_STEPS * STEP_W;
const TURN_H: i32 = TURN_STEPS * RISE;
/// The pillar's 12-row courses rise this many rows per turn (a whole number of course pairs, so
/// the pillar repeats every turn too).
const PILLAR_RISE: i32 = 144;
/// Stan walks at the centre of this step; the others follow behind him at even spacing.
const STAN_STEP: i32 = 9;
const CREW_SPACING: i32 = 44;

/// The crew walks down for this long under the first line, then stops (feet planted over
/// `SETTLE_SECS`) and the scene holds still with only the lantern flickering.
const WALK_SECS: f32 = 6.0;
const SETTLE_SECS: f32 = 0.3;

/// Typewriter speed (characters per second, about reading pace so the text keeps up with the
/// voice) and fade-out into the sewers.
const TYPE_CPS: f32 = 16.0;
const FADE_SECS: f32 = 1.4;

/// Nate's pick-up: crouch, reach down to the ooze, stand, raise the green hand to look at it.
const PICKUP_SECS: f32 = 2.2;
/// The portal behind Stan: swirls open (to ~1.6 s), goes black from the centre out (2.0-3.2 s),
/// and its green rim fades to a dark edge (by ~4.2 s). The doorway then stays open.
const PORTAL_SECS: f32 = 4.5;
/// Portal doorway size in canvas pixels (an arch: half-width and full height).
const PORTAL_HW: f32 = 18.0;
const PORTAL_HEIGHT: f32 = 72.0;
/// Ooze tentacles take Stan: one over his mouth, two round his chest and legs, a struggle, then
/// he is pulled back into the doorway (3.0-4.2 s), dropping his lantern on the step as he goes.
const GRAB_SECS: f32 = 5.0;
const LANTERN_DROP_AT: f32 = 3.0;
/// The others follow Stan: walking down the steps at the stairwell pace, each steps into the
/// doorway over `ENTER_SECS` when they reach it (Derek, furthest back, is last in).
const FOLLOW_SPEED: f32 = STEP_W as f32 / STRIDE_SECS;
const ENTER_SECS: f32 = 0.7;
const FOLLOW_SECS: f32 = 3.4;

/// One step of the scene, played in order. Lines wait for Space (or a click/tap) once typed.
#[derive(Clone, Copy)]
enum Beat {
    /// Narrator line: (line, min_seconds before it can be dismissed).
    Narrate(&'static str, f32),
    /// A crew member speaks: (name shown as "NAME: line", line, voice).
    Says(&'static str, &'static str, &'static str),
    /// Nate crouches, touches the ooze on the step and stands up looking at his green hand.
    NatePickup,
    /// A swirling green portal opens in the rock behind Stan, then goes black: an open doorway.
    StanPortal,
    /// Ooze tentacles from the doorway wrap Stan and drag him in.
    StanGrabbed,
    /// The rest of the crew walk down to the doorway and follow Stan in, one after another.
    CrewFollows,
}

const BEATS: [Beat; 11] = [
    Beat::Narrate("The steps twist down and down, deeper than any pub cellar has a right to go...", WALK_SECS),
    Beat::Says("NATE", "Wait.....WHY IS THIS ALL STICKY?!", "nate"),
    Beat::NatePickup,
    Beat::Says("NATE", "Hmm....As I suspected, it's secret ooze...but from where?!", "nate"),
    Beat::StanPortal,
    Beat::StanGrabbed,
    Beat::Says("TJ", "Did that really just happen? Tell me you guys saw that too?", "tj"),
    Beat::Says("DEREK", "I'm pretty sure the lumberjack onesie has all our tendies..", "derek"),
    Beat::Says("GLENN", "After him!", "glenn"),
    Beat::Says("NATE", "Guys? This ooze isn't coming off..", "nate"),
    Beat::CrewFollows,
];

pub(crate) type Rgb = [f32; 3];

pub(crate) const fn rgb(r: f32, g: f32, b: f32) -> Rgb {
    [r, g, b]
}

const OUTLINE: Rgb = rgb(0.07, 0.05, 0.07);
const SKIN: Rgb = rgb(0.92, 0.72, 0.57);
const SKIN_SHADE: Rgb = rgb(0.74, 0.52, 0.40);
const EYE_WHITE: Rgb = rgb(0.98, 0.98, 0.96);
const PUPIL: Rgb = rgb(0.06, 0.05, 0.08);
const MOUTH: Rgb = rgb(0.55, 0.18, 0.18);
const LENS: Rgb = rgb(0.68, 0.86, 1.0);
const WHITE: Rgb = rgb(0.92, 0.93, 0.96);

// --- Sprites (16 wide, bottom row = feet). '.' is transparent. ---

/// Stan: red/black buffalo-plaid onesie with the hood up, brown hair, black shoes.
const STAN: [&str; 29] = [
    ".....KKKKKK.....",
    "....KPPPPPPK....",
    "...KPPHHHHPPK...",
    "..KPPHHHHHHPPK..",
    "..KPPSSSSSSPPK..",
    "..KPSWBSSWBSPK..",
    "..KPSSSSSSSSPK..",
    "..KPSSSMMSSSPK..",
    "...KPSSSSSSPK...",
    "...KPPPPPPPPK...",
    "..KPPPPPZPPPPK..",
    ".KPPPPPPZPPPPPK.",
    ".KPPKPPPZPPKPPK.",
    ".KPPKPPPZPPKPPK.",
    ".KPPKPPPZPPKPPK.",
    ".KSSKPPPZPPKSSK.",
    ".KKKKPPPZPPKKKK.",
    "....KPPPZPPPK...",
    "....KPPPPPPPK...",
    "....KPPPKPPPK...",
    "....KPPPKPPPK...",
    "....KPPPKPPPK...",
    "....KPPPKPPPK...",
    "....KPPPKPPPK...",
    "....KPPPKPPPK...",
    "....KCCCKCCCK...",
    "...KDDDDKDDDDK..",
    "...KOOOOKOOOOK..",
    "...KKKKKKKKKKK..",
];

/// TJ: glasses, navy shirt with a white collar, dark pants, white cast on his broken ankle.
pub(crate) const TJ: [&str; 27] = [
    ".....KKKKKK.....",
    "....KHHHHHHK....",
    "...KHHHHHHHHK...",
    "...KHSSSSSSHK...",
    "...KGGGSSGGGK...",
    "...KGLBGGLBGK...",
    "...KSSSSSSSSK...",
    "...KSSSMMSSSK...",
    "....KSSSSSSK....",
    "...KKCCSSCCKK...",
    "..KTTTCCCCTTTK..",
    ".KTTTTTCCTTTTTK.",
    ".KTTKTTTTTTKTTK.",
    ".KTTKTTTTTTKTTK.",
    ".KTTKTTTTTTKTTK.",
    ".KSSKTTTTTTKSSK.",
    ".KKKKTTTTTTKKKK.",
    "....KJJJJJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKAAAK...",
    "...KDDDDKAAAAK..",
    "...KDDDDKAAAAK..",
    "...KKKKKKKKKKK..",
];

/// Nate: navy cap with a white front, glasses, brown beard, navy jacket with white trim,
/// jeans and white shoes.
pub(crate) const NATE: [&str; 27] = [
    "......KKKK......",
    ".....KNNNNK.....",
    "....KNwwwwNK....",
    "...KNNNNNNNNK...",
    "..KKKKKKKKKKKK..",
    "...KSSSSSSSSK...",
    "...KGLBGGLBGK...",
    "...KSSSSSSSSK...",
    "...KRSSMMSSRK...",
    "...KRRRRRRRRK...",
    "....KRRRRRRK....",
    "..KJJJJwJJJJK...",
    ".KJJJJJwJJJJJK..",
    ".KJJKJJwJJKJJK..",
    ".KJJKJJwJJKJJK..",
    ".KJJKJJwJJKJJK..",
    ".KSSKJJwJJKSSK..",
    ".KKKKJJwJJKKKK..",
    "....KEEEEEEEK...",
    "....KEEEKEEEK...",
    "....KEEEKEEEK...",
    "....KEEEKEEEK...",
    "....KEEEKEEEK...",
    "....KEEEKEEEK...",
    "...KwwwwKwwwwK..",
    "...KwwwwKwwwwK..",
    "...KKKKKKKKKKK..",
];

/// Glenn: short black hair, black tank top with big bare arms, shorts and red shoes.
pub(crate) const GLENN: [&str; 27] = [
    "................",
    "....KKKKKKKK....",
    "...KHHHHHHHHK...",
    "...KHSSSSSSHK...",
    "...KSWBSSWBSK...",
    "...KSSSSSSSSK...",
    "...KSSSMMSSSK...",
    "....KSSSSSSK....",
    "..KKKKSSSSKKKK..",
    ".KSSKTTTTTTKSSK.",
    "KSSSKTTTTTTKSSSK",
    "KSSSKTTTTTTKSSSK",
    "KSSSKTTTTTTKSSSK",
    "KsSSKTTTTTTKSSsK",
    ".KSSKTTTTTTKSSK.",
    ".KSSKTTTTTTKSSK.",
    ".KKKKJJJJJJKKKK.",
    "....KJJJJJJK....",
    "....KJJJKJJJK...",
    "....KSSSKSSSK...",
    "....KSSSKSSSK...",
    "....KSSSKSSSK...",
    "....KSSSKSSSK...",
    "....KSSSKSSSK...",
    "...KRRRRKRRRRK..",
    "...KRRRRKRRRRK..",
    "...KKKKKKKKKKK..",
];

/// Derek: grey hoodie (hood bunched at the shoulders, drawstrings, kangaroo pocket), beard,
/// dark hair, navy pants and black shoes.
pub(crate) const DEREK: [&str; 27] = [
    "................",
    ".....KKKKKK.....",
    "....KHHHHHHK....",
    "...KHHHHHHHHK...",
    "...KHSSSSSSHK...",
    "...KSWBSSWBSK...",
    "...KSSSSSSSSK...",
    "...KRSSMMSSRK...",
    "...KRRRRRRRRK...",
    "....KRRRRRRK....",
    "..KDDKRRRRKDDK..",
    ".KTTTTTTTTTTTTK.",
    ".KTTKTTLLTTKTTK.",
    ".KTTKTTLLTTKTTK.",
    ".KTTKTTTTTTKTTK.",
    ".KTTKDDDDDDKTTK.",
    ".KSSKDDDDDDKSSK.",
    ".KKKKTTTTTTKKKK.",
    "....KJJJJJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "....KJJJKJJJK...",
    "...KXXXXKXXXXK..",
    "...KXXXXKXXXXK..",
    "...KKKKKKKKKKK..",
];

/// Lantern Stan holds out at his side; `Y` is the lit amber glass, `F` the flame.
const LANTERN: [&str; 8] = [
    "..K..",
    ".KKK.",
    "KYYYK",
    "KYFYK",
    "KYFYK",
    "KYYYK",
    ".KKK.",
    "..K..",
];

/// Sprite colour functions get the pixel's position inside the sprite, so patterns stay put on
/// the character while they walk.
fn stan_color(c: char, x: usize, y: usize) -> Option<Rgb> {
    Some(match c {
        'P' => {
            // Buffalo plaid: 2px checks of red and black, dark red where they cross (offset by 2
            // so the checks line up as they did when the scene was still)
            let (cx, cy) = (((x + 2) / 2) % 2 == 0, ((y + 2) / 2) % 2 == 0);
            match (cx, cy) {
                (true, true) => rgb(0.80, 0.09, 0.11),
                (false, false) => rgb(0.07, 0.05, 0.06),
                _ => rgb(0.46, 0.05, 0.07),
            }
        }
        'H' => rgb(0.42, 0.25, 0.13),
        'Z' => rgb(0.22, 0.22, 0.25),
        'C' => rgb(0.09, 0.09, 0.10),
        'D' => rgb(0.12, 0.12, 0.14),
        'O' => rgb(0.48, 0.48, 0.50),
        _ => return None,
    })
}

pub(crate) fn tj_color(c: char, _x: usize, _y: usize) -> Option<Rgb> {
    Some(match c {
        'H' => rgb(0.20, 0.13, 0.09),
        'G' => rgb(0.08, 0.08, 0.10),
        'L' => LENS,
        'C' => rgb(0.86, 0.90, 0.96),
        'T' => rgb(0.20, 0.31, 0.47),
        'J' => rgb(0.15, 0.16, 0.21),
        'D' => rgb(0.28, 0.21, 0.17),
        'A' => WHITE,
        _ => return None,
    })
}

pub(crate) fn nate_color(c: char, _x: usize, _y: usize) -> Option<Rgb> {
    Some(match c {
        'N' => rgb(0.09, 0.16, 0.38),
        'w' => WHITE,
        'G' => rgb(0.08, 0.08, 0.10),
        'L' => LENS,
        'R' => rgb(0.30, 0.18, 0.10),
        'J' => rgb(0.15, 0.26, 0.48),
        'E' => rgb(0.18, 0.25, 0.42),
        // Secret ooze on his hand and sleeve after the pick-up
        'Q' => OOZE,
        'q' => OOZE_DARK,
        'U' => OOZE_HI,
        _ => return None,
    })
}

const OOZE: Rgb = rgb(0.36, 0.86, 0.18);
const OOZE_DARK: Rgb = rgb(0.18, 0.52, 0.10);
const OOZE_HI: Rgb = rgb(0.78, 1.0, 0.55);

/// Where Nate's lantern-side arm is during the pick-up.
#[derive(Clone, Copy, PartialEq)]
enum NateArm {
    Down,
    Reach,
    Raised,
}

/// Nate's sprite rows for a pose: `crouch` (0-4) drops that many leg rows so he bends at the
/// knees; `arm` moves his lantern-side arm (columns 10-13); `ooze` turns that hand and sleeve green.
fn nate_rows(crouch: usize, arm: NateArm, ooze: bool) -> Vec<Vec<char>> {
    let mut r: Vec<Vec<char>> = NATE.iter().map(|s| s.chars().collect()).collect();
    let hand = if ooze { 'Q' } else { 'S' };
    match arm {
        NateArm::Down => {
            if ooze {
                for row in r.iter_mut().take(17).skip(13) {
                    row[11] = 'q';
                    row[12] = 'Q';
                }
            }
        }
        NateArm::Raised => {
            // Hanging arm gone, armpit outline under the shoulder
            for row in r.iter_mut().take(18).skip(14) {
                for c in &mut row[11..=13] {
                    *c = '.';
                }
            }
            for c in &mut r[13][11..=14] {
                *c = 'K';
            }
            // Upper arm out from the shoulder, forearm up beside his face, hand at eye level
            r[12][13] = 'J';
            r[12][14] = 'J';
            r[12][15] = 'K';
            for row in r.iter_mut().take(12).skip(9) {
                row[12] = 'K';
                row[13] = if ooze { 'q' } else { 'J' };
                row[14] = if ooze { 'Q' } else { 'J' };
                row[15] = 'K';
            }
            r[6][13] = 'K';
            r[6][14] = 'K';
            for row in r.iter_mut().take(9).skip(7) {
                row[13] = hand;
                row[14] = hand;
                row[15] = 'K';
            }
            if ooze {
                r[7][14] = 'U';
            }
        }
        NateArm::Reach => {}
    }
    // Bend at the knees: the five plain leg rows (19-23) lose `crouch` of their number
    r.drain(19..19 + crouch.min(4));
    if arm == NateArm::Reach {
        // Arm straight down past the knee to the step: sleeve to the bottom of the jacket, hand
        // beside his shoe. Rows below 18 are shifted up by `crouch`.
        let legs = 19;
        let sleeve = if ooze { 'q' } else { 'J' };
        for row in r.iter_mut().take(legs).skip(13) {
            row[10] = 'K';
            row[11] = sleeve;
            row[12] = sleeve;
            row[13] = 'K';
        }
        for row in r.iter_mut().skip(legs).take(2) {
            row[10] = 'K';
            row[11] = hand;
            row[12] = hand;
            row[13] = 'K';
        }
        r[legs + 2][11] = 'K';
        r[legs + 2][12] = 'K';
    }
    r
}

/// Nate's pose `e` seconds into the pick-up (`None` before it starts).
fn nate_pose(e: Option<f32>) -> Option<Vec<Vec<char>>> {
    let e = e?;
    let ooze = e >= 0.7;
    let crouch_in = |f: f32| (f.clamp(0.0, 1.0) * 4.0).round() as usize;
    Some(if e < 0.4 {
        nate_rows(crouch_in(e / 0.4), NateArm::Down, false)
    } else if e < 1.0 {
        nate_rows(4, NateArm::Reach, ooze)
    } else if e < 1.4 {
        nate_rows(4 - crouch_in((e - 1.0) / 0.4), NateArm::Down, true)
    } else {
        nate_rows(0, NateArm::Raised, true)
    })
}

pub(crate) fn glenn_color(c: char, _x: usize, _y: usize) -> Option<Rgb> {
    Some(match c {
        'H' => rgb(0.05, 0.05, 0.06),
        'T' => rgb(0.11, 0.11, 0.15),
        'J' => rgb(0.18, 0.20, 0.27),
        'R' => rgb(0.92, 0.18, 0.22),
        _ => return None,
    })
}

pub(crate) fn derek_color(c: char, _x: usize, _y: usize) -> Option<Rgb> {
    Some(match c {
        'H' => rgb(0.22, 0.15, 0.10),
        'R' => rgb(0.16, 0.11, 0.08),
        'T' => rgb(0.30, 0.31, 0.35),
        'D' => rgb(0.18, 0.19, 0.22),
        'L' => rgb(0.80, 0.82, 0.86),
        'J' => rgb(0.14, 0.17, 0.26),
        'X' => rgb(0.08, 0.08, 0.09),
        _ => return None,
    })
}

pub(crate) fn common_color(c: char) -> Option<Rgb> {
    Some(match c {
        'K' => OUTLINE,
        'S' => SKIN,
        's' => SKIN_SHADE,
        'W' => EYE_WHITE,
        'B' => PUPIL,
        'M' => MOUTH,
        _ => return None,
    })
}

/// Cheap deterministic hash for brick colours and moss placement.
fn hash2(a: i32, b: i32) -> u32 {
    let mut h = (a as u32).wrapping_mul(374_761_393) ^ (b as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn step_top(i: i32) -> i32 {
    Y0 + i * RISE
}

fn step_center_x(i: i32) -> i32 {
    X0 + i * STEP_W + STEP_W / 2
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) type ColorFn = fn(char, usize, usize) -> Option<Rgb>;

/// One of the crew: sprite and colours.
struct Walker {
    rows: &'static [&'static str],
    color: ColorFn,
}

/// Where crew member `n` stands across the pixel screen (canvas x of their centre).
fn crew_x(n: usize) -> i32 {
    step_center_x(STAN_STEP) - (CREW.len() - 1 - n) as i32 * CREW_SPACING
}

/// Nate's and Stan's places in `CREW`.
const NATE_IDX: usize = 2;
const STAN_IDX: usize = 4;

/// Back to front: Derek (top), Glenn, Nate, TJ, Stan in front with the lantern.
const CREW: [Walker; 5] = [
    Walker { rows: &DEREK, color: derek_color },
    Walker { rows: &GLENN, color: glenn_color },
    Walker { rows: &NATE, color: nate_color },
    Walker { rows: &TJ, color: tj_color },
    Walker { rows: &STAN, color: stan_color },
];

/// The unlit frame (wall, moss, stairs and the five walking sprites) plus where the lantern is.
struct Frame8 {
    lantern_origin: (i32, i32),
    light: (f32, f32),
    /// Stan's centre x and the step top under him (the portal stands on that step behind him).
    stan_feet: (i32, i32),
    /// Seconds since the portal began opening (`None` before it).
    portal: Option<f32>,
    /// Seconds since the tentacles came for Stan (`None` before).
    grab: Option<f32>,
}

/// Stan being taken, `e` seconds into the grab: his struggle shake (canvas pixels) and how far
/// he has been pulled into the doorway (0 to 1).
fn grab_state(e: f32) -> (i32, f32) {
    let shake = if (1.0..3.0).contains(&e) {
        if (e * 28.0).sin() > 0.0 { 1 } else { -1 }
    } else {
        0
    };
    (shake, smoothstep(3.0, 4.2, e))
}

/// Where a point on Stan ends up while he's pulled into the doorway: drawn in toward the
/// doorway's centre, shrinking to half size as he goes back into the dark.
fn pulled(p: (f32, f32), door: (f32, f32), pull: f32) -> (f32, f32) {
    let s = 1.0 - 0.5 * pull;
    (door.0 + (p.0 - door.0) * s, door.1 + (p.1 - door.1) * s)
}

/// Centre of the doorway behind Stan (`stan_feet` is his centre x and the step top).
fn door_centre(stan_feet: (i32, i32)) -> (f32, f32) {
    (stan_feet.0 as f32, stan_feet.1 as f32 - PORTAL_HEIGHT / 2.0)
}

/// Draws Stan shrunk and darkened by `pull` toward the doorway (he vanishes near the end).
fn blit_pulled(cv: &mut Canvas, rows: &[Vec<char>], color: ColorFn, left: i32, feet: i32, door: (f32, f32), pull: f32) {
    if pull >= 0.97 {
        return;
    }
    let top = feet - rows.len() as i32 * PX;
    let s = 1.0 - 0.5 * pull;
    let width = rows.first().map_or(0, |r| r.len()) as i32 * PX;
    let (x0, y0) = pulled((left as f32, top as f32), door, pull);
    let (x1, y1) = pulled(((left + width) as f32, feet as f32), door, pull);
    for ty in y0.floor() as i32..y1.ceil() as i32 {
        for tx in x0.floor() as i32..x1.ceil() as i32 {
            // Back to the unscaled sprite to find the pixel to show here
            let sx = door.0 + (tx as f32 + 0.5 - door.0) / s;
            let sy = door.1 + (ty as f32 + 0.5 - door.1) / s;
            let (col, row) = (((sx - left as f32) / PX as f32).floor(), ((sy - top as f32) / PX as f32).floor());
            if col < 0.0 || row < 0.0 {
                continue;
            }
            let Some(&ch) = rows.get(row as usize).and_then(|r| r.get(col as usize)) else {
                continue;
            };
            if ch == '.' {
                continue;
            }
            if let Some(c) = common_color(ch).or_else(|| color(ch, col as usize, row as usize)) {
                let k = 1.0 - pull;
                put_px_one(cv, tx, ty, [c[0] * k, c[1] * k, c[2] * k]);
            }
        }
    }
}

/// The unlit pixels, plus which of them belong to the crew (lit separately so they stand out).
struct Canvas {
    base: Vec<Rgb>,
    crew: Vec<bool>,
}

impl Canvas {
    fn new() -> Self {
        Self { base: vec![rgb(0.0, 0.0, 0.0); W * H], crew: vec![false; W * H] }
    }
}

fn put(base: &mut [Rgb], x: i32, y: i32, c: Rgb) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        base[y as usize * W + x as usize] = c;
    }
}

/// Fills a `PX`x`PX` block for one sprite pixel and marks it as crew.
fn put_px(cv: &mut Canvas, x: i32, y: i32, c: Rgb) {
    for dy in 0..PX {
        for dx in 0..PX {
            let (px, py) = (x + dx, y + dy);
            if px >= 0 && py >= 0 && (px as usize) < W && (py as usize) < H {
                let i = py as usize * W + px as usize;
                cv.base[i] = c;
                cv.crew[i] = true;
            }
        }
    }
}

/// First sprite row of the legs: the run of rows at the bottom that are split down the middle
/// (outline at column 8).
fn leg_start(rows: &[Vec<char>]) -> usize {
    let mut r = rows.len();
    while r > 0 && rows[r - 1].get(8) == Some(&'K') {
        r -= 1;
    }
    r
}

/// Draws a walking sprite (scaled by `PX`) with its feet at `feet`, one leg raised by `lift`
/// canvas pixels (the right leg if `right_leg`); returns its top-left corner.
fn blit_walker(
    cv: &mut Canvas,
    rows: &[Vec<char>],
    color: ColorFn,
    left: i32,
    feet: i32,
    lift: i32,
    right_leg: bool,
) -> (i32, i32) {
    let top = feet - rows.len() as i32 * PX;
    let legs = leg_start(rows);
    for (sy, row) in rows.iter().enumerate() {
        for (sx, &ch) in row.iter().enumerate() {
            if ch == '.' {
                continue;
            }
            let raised = sy >= legs && if right_leg { sx > 8 } else { sx < 8 };
            let x = left + sx as i32 * PX;
            let y = top + sy as i32 * PX - if raised { lift } else { 0 };
            if let Some(c) = common_color(ch).or_else(|| color(ch, sx, sy)) {
                put_px(cv, x, y, c);
            }
        }
    }
    (left, top)
}

/// The glob of secret ooze on the step beside Nate's right shoe (`left`/`feet` are his sprite's
/// left edge and the step top). Lit like the crew so it stands out.
fn draw_ooze(cv: &mut Canvas, left: i32, feet: i32) {
    let rows: [(i32, i32, i32, Rgb); 5] = [
        (-3, 23, 28, OOZE),
        (-2, 19, 32, OOZE),
        (-1, 16, 35, OOZE),
        (0, 16, 35, OOZE_DARK),
        (1, 18, 33, OOZE_DARK),
    ];
    for (dy, x0, x1, c) in rows {
        for x in left + x0..left + x1 {
            put_px_one(cv, x, feet + dy, c);
        }
    }
    for x in left + 24..left + 26 {
        put_px_one(cv, x, feet - 2, OOZE_HI);
    }
}

/// One canvas pixel, lit like the crew.
fn put_px_one(cv: &mut Canvas, x: i32, y: i32, c: Rgb) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        let i = y as usize * W + x as usize;
        cv.base[i] = c;
        cv.crew[i] = true;
    }
}

/// Draws the frame at time `t` into `base`. The world (wall, steps, pillar) scrolls up-left one
/// step every `STRIDE_SECS` while the crew stays at the same screen positions. `settle` (0 to 1)
/// eases everyone out of their stride onto the step under them, for when the walk stops.
/// `nate_pickup` is how far into his pick-up Nate is, `grab` how far into the tentacles taking
/// Stan, `follow` how long since the others set off after him (`None` before each).
fn compose(
    cv: &mut Canvas,
    t: f32,
    settle: f32,
    nate_pickup: Option<f32>,
    grab: Option<f32>,
    follow: Option<f32>,
) -> Frame8 {
    // Scroll in whole pixels; the vertical part follows the stair slope exactly (RISE:STEP_W)
    let ox = (t / STRIDE_SECS * STEP_W as f32).floor() as i32;
    let oy = ox * RISE / STEP_W;
    cv.base.fill(rgb(0.10, 0.07, 0.04));
    cv.crew.fill(false);
    let base = &mut cv.base[..];

    // --- Gold brick wall (32x16 bricks, staggered, 2px mortar, stepped bevels, moss) ---
    let golds = [
        rgb(0.80, 0.62, 0.26),
        rgb(0.72, 0.54, 0.21),
        rgb(0.86, 0.70, 0.32),
        rgb(0.66, 0.50, 0.20),
        rgb(0.76, 0.58, 0.24),
    ];
    let mortar = rgb(0.17, 0.11, 0.06);
    let moss = [rgb(0.24, 0.44, 0.15), rgb(0.36, 0.56, 0.19), rgb(0.48, 0.62, 0.22)];
    // Bricks, moss and drips are placed in world coordinates (wx, wy) so they scroll with the steps.
    // Their random choices use turn-local coordinates (rx, ry), so every turn looks the same.
    for y in 0..H as i32 {
        let wy = y + oy;
        let band = wy.div_euclid(TURN_H);
        let ry = wy - band * TURN_H;
        let row = wy / 16;
        let rrow = ry / 16;
        let off = if row % 2 == 0 { 0 } else { 16 };
        for x in 0..W as i32 {
            let wx = x + ox;
            let rx = wx - band * TURN_W;
            let bx = (rx + off).div_euclid(32);
            let lx = (wx + off) % 32;
            let ly = wy % 16;
            if lx >= 30 || ly >= 14 {
                put(base, x, y, mortar);
                continue;
            }
            let h = hash2(bx, rrow);
            let mut c = golds[(h % golds.len() as u32) as usize];
            // Stepped bevel: bright top/left edge, a softer second line, dark bottom/right edge
            let shade = if ly == 0 || lx == 0 {
                0.22
            } else if ly == 1 || lx == 1 {
                0.09
            } else if ly == 13 || lx == 29 {
                -0.24
            } else if ly == 12 || lx == 28 {
                -0.10
            } else {
                0.0
            };
            for ch in &mut c {
                *ch = (*ch + shade * *ch).clamp(0.0, 1.0);
            }
            // Mossy bricks: green creeping in from the top edge in 4px-wide lobes, light on top
            // and darker along its lower edge
            if h % 100 < 14 {
                let depth = 4 + 2 * (hash2(rx.div_euclid(4), rrow) % 4) as i32;
                if ly < depth {
                    c = if ly >= depth - 2 { moss[0] } else if ly <= 1 { moss[2] } else { moss[1] };
                }
            }
            put(base, x, y, c);
        }
    }
    // Moss drips running down the wall, 2px wide: about one column pair in nine has one per turn
    for x in 0..W as i32 {
        let wx = x + ox;
        for band in oy.div_euclid(TURN_H)..=(oy + H as i32).div_euclid(TURN_H) {
            let rx = wx - band * TURN_W;
            let pair = rx.div_euclid(2);
            if hash2(pair, 77) % 9 != 0 {
                continue;
            }
            let h = hash2(pair, 9001);
            let len = 6 + 2 * (h % 11) as i32;
            let y0 = band * TURN_H + ((h / 16) % (TURN_H as u32 - 28)) as i32 - oy;
            let lit_side = rx.rem_euclid(2) == 0;
            for dy in 0..len {
                let c = if dy >= len - 2 { moss[2] } else if lit_side { moss[1] } else { moss[0] };
                put(base, x, y0 + dy, c);
            }
        }
    }

    // --- Stone steps descending to the right ---
    let stone_hi = rgb(0.80, 0.70, 0.50);
    let stone_top = rgb(0.70, 0.60, 0.42);
    let stone_lip = rgb(0.56, 0.47, 0.33);
    let stone_light = rgb(0.47, 0.39, 0.29);
    let stone = rgb(0.40, 0.33, 0.25);
    let stone_dark = rgb(0.28, 0.22, 0.16);
    // Step `i` is a world step; the ones on screen start at the scroll position.
    let first = ox.div_euclid(STEP_W);
    for i in first..first + STEP_COUNT {
        let x0 = X0 + i * STEP_W - ox;
        let top = step_top(i) - oy;
        for x in x0..x0 + STEP_W {
            let lx = x - x0;
            for y in top..H as i32 {
                let ly = y - top;
                // Blocks are 24x12 with 1px joints, staggered every other course
                let by = (ly - 4).rem_euclid(12);
                let jx = (lx + if (ly - 4).div_euclid(12) % 2 == 0 { 0 } else { 12 }) % 24;
                let c = if ly == 0 {
                    stone_hi
                } else if ly <= 2 {
                    stone_top
                } else if ly == 3 {
                    stone_lip
                } else if lx >= STEP_W - 2 || by == 0 || jx == 0 {
                    stone_dark
                } else if by == 1 || jx == 1 {
                    stone_light
                } else {
                    stone
                };
                put(base, x, y, c);
            }
            put(base, x, top - 1, OUTLINE);
        }
        // Moss tufts on some step edges
        if hash2(i.rem_euclid(TURN_STEPS), 3) % 3 == 0 {
            for x in x0 + 4..x0 + 12 {
                put(base, x, top - 1, moss[1]);
            }
            for x in x0 + 6..x0 + 10 {
                put(base, x, top - 2, moss[2]);
            }
        }
    }

    // --- Curved central pillar of the spiral at the right edge ---
    // Its courses rise with the steps, and its vertical joints slide around the curve (bunching up
    // toward the silhouette edge) as the crew circles it.
    let turn = ox as f32 * 0.5;
    // Arc length around the curve at each pillar column (the same for every row)
    let arc: Vec<f32> = (0..W as i32 - PILLAR_X)
        .map(|lx| PILLAR_R * (1.0 - lx as f32 / PILLAR_R).clamp(-1.0, 1.0).acos())
        .collect();
    for y in 0..H as i32 {
        let cy = y + oy * PILLAR_RISE / TURN_H;
        let course = (cy / 12) % 2;
        for x in PILLAR_X..W as i32 {
            let lx = x - PILLAR_X;
            let offset = turn + (course * 8) as f32;
            let joint = lx > 0
                && ((arc[lx as usize] + offset) / 16.0).floor() != ((arc[lx as usize - 1] + offset) / 16.0).floor();
            let mut c = if lx == 0 {
                OUTLINE
            } else if cy % 12 == 11 || joint {
                rgb(0.20, 0.14, 0.08)
            } else if lx < 4 {
                rgb(0.72, 0.56, 0.25)
            } else if lx < 12 {
                rgb(0.62, 0.47, 0.20)
            } else if lx < 24 {
                rgb(0.50, 0.37, 0.16)
            } else if lx < 34 {
                rgb(0.41, 0.30, 0.13)
            } else {
                rgb(0.32, 0.23, 0.10)
            };
            // Light top edge on each course
            if lx > 0 && cy % 12 == 0 && !joint {
                for ch in &mut c {
                    *ch = (*ch * 1.15).min(1.0);
                }
            }
            put(base, x, y, c);
        }
    }

    // --- The crew walking down, against the wall: Derek (top), Glenn, Nate, TJ, Stan in front ---
    // Each stays at its screen x while the steps slide left under it. `p` is how far across the
    // current step it is: it steps down onto the step during the first 30% (feet start level with
    // the step above), and its trailing leg swings up during the last 40%, alternating legs. The
    // spacing is a little wider than a step, so each lands a beat after the one in front.
    // Feet height, raised-leg lift and which leg for a walker centred at canvas x `cx`.
    // `settle` eases them out of their stride onto the step under them.
    let place = |cx: i32, settle: f32| {
        let along = cx - X0 + ox;
        let k = along.div_euclid(STEP_W);
        let stride = along.rem_euclid(STEP_W) as f32 / STEP_W as f32;
        // Settling finishes the step down (p reaches 0.3) and lowers the raised leg
        let p = stride + (stride.max(0.3) - stride) * settle;
        let feet = step_top(k) - oy - (RISE as f32 * (1.0 - smoothstep(0.0, 0.3, p))).round() as i32;
        let lift = if settle >= 0.5 {
            0
        } else {
            PX * if stride >= 0.6 { 2 } else if stride >= 0.5 { 1 } else { 0 }
        };
        (feet, lift, k.rem_euclid(2) == 0)
    };
    // The doorway opens behind where Stan stopped
    let door_x = crew_x(STAN_IDX);
    let door_feet = place(door_x, settle).0;
    let mut stan = (0, 0);
    let stan_feet = (door_x, door_feet);
    for (n, w) in CREW.iter().enumerate() {
        let cx = crew_x(n);
        let (feet, lift, right_leg) = place(cx, settle);
        let left = cx - 8 * PX;
        let rows = if n == NATE_IDX {
            // Once the walk stops there's ooze at Nate's feet; he picks at it during the pick-up
            if settle > 0.0 {
                draw_ooze(cv, left, feet);
            }
            nate_pose(nate_pickup)
        } else {
            None
        };
        let rows = rows.unwrap_or_else(|| w.rows.iter().map(|s| s.chars().collect()).collect());
        if n == STAN_IDX {
            if let Some(e) = grab {
                // Struggling in the tentacles, then dragged back into the doorway
                let (shake, pull) = grab_state(e);
                blit_pulled(cv, &rows, w.color, left + shake, feet, door_centre(stan_feet), pull);
                stan = (left + shake, feet - rows.len() as i32 * PX);
                continue;
            }
        } else if let Some(f) = follow {
            // Walk on down the steps to the doorway, then step into the dark after Stan
            let arrive = (door_x - cx) as f32 / FOLLOW_SPEED;
            if f < arrive {
                let wx = cx + (f * FOLLOW_SPEED).round() as i32;
                let (wf, wl, wr) = place(wx, 0.0);
                blit_walker(cv, &rows, w.color, wx - 8 * PX, wf, wl, wr);
            } else {
                let pull = smoothstep(0.0, ENTER_SECS, f - arrive);
                blit_pulled(cv, &rows, w.color, door_x - 8 * PX, door_feet, door_centre(stan_feet), pull);
            }
            continue;
        }
        stan = blit_walker(cv, &rows, w.color, left, feet, lift, right_leg);
    }

    // Arm held out to the lantern hanging at Stan's side (Stan is drawn last). When the tentacles
    // yank him back he lets go: the lantern drops onto his step, bounces once and stays there lit.
    let (stan_left, stan_top) = stan;
    let dropped = grab.map(|e| e - LANTERN_DROP_AT).filter(|&d| d >= 0.0);
    if dropped.is_none() {
        for dx in 13..16 {
            put_px(cv, stan_left + dx * PX, stan_top + 15 * PX, SKIN);
        }
    }
    let mut lantern_origin = (stan_left + 15 * PX, stan_top + 15 * PX);
    if let Some(d) = dropped {
        let ground = stan_feet.1 - LANTERN.len() as i32 * PX;
        let drop = (ground - lantern_origin.1) as f32;
        let gravity: f32 = 700.0;
        let land = (2.0 * drop / gravity).sqrt();
        let y = if d < land {
            lantern_origin.1 as f32 + 0.5 * gravity * d * d
        } else {
            // One small bounce, then it rests on the step
            let b = d - land;
            ground as f32 - if b < 0.16 { 3.0 * (b / 0.16 * std::f32::consts::PI).sin() } else { 0.0 }
        };
        lantern_origin.1 = y.round() as i32;
    }
    let light = (lantern_origin.0 as f32 + 2.5 * PX as f32, lantern_origin.1 as f32 + 4.0 * PX as f32);
    Frame8 { lantern_origin, light, stan_feet, portal: None, grab }
}

/// Lights the composed frame with the flickering lantern (smooth falloff plus a warm halo) and
/// writes RGBA8 pixels. The crew get a higher floor than the wall so they stand out from it.
fn render_frame(cv: &Canvas, frame: &Frame8, t: f32, out: &mut [u8]) {
    let flicker = 1.0 + (t * 11.0).sin() * 0.05 + (t * 23.7).sin() * 0.035 + (t * 5.3).sin() * 0.04;
    let radius = 236.0 * (0.97 + 0.03 * flicker);
    let (lx, ly) = frame.light;
    // Green light thrown by the swirling portal (fades as it goes black)
    let portal_centre = (frame.stan_feet.0 as f32, frame.stan_feet.1 as f32 - PORTAL_HEIGHT / 2.0);
    let portal_glow = frame
        .portal
        .map_or(0.0, |e| smoothstep(0.0, 1.2, e) * (1.0 - smoothstep(2.2, 3.4, e)));
    for y in 0..H {
        for x in 0..W {
            let dx = x as f32 - lx;
            let dy = (y as f32 - ly) * 1.15;
            let d = (dx * dx + dy * dy).sqrt();
            let fall = (1.0 - d / radius).clamp(0.0, 1.0).powf(1.3);
            let lit = if cv.crew[y * W + x] {
                0.72 + 0.45 * fall * flicker
            } else {
                0.30 + 1.15 * fall * flicker
            };
            let glow = fall.powi(3) * flicker;
            let green = if portal_glow > 0.0 {
                let (gx, gy) = (x as f32 - portal_centre.0, (y as f32 - portal_centre.1) * 0.7);
                (1.0 - (gx * gx + gy * gy).sqrt() / 95.0).clamp(0.0, 1.0).powi(2) * portal_glow
            } else {
                0.0
            };
            let base = cv.base[y * W + x];
            let warm = [1.0, 0.86 + 0.14 * (1.0 - fall), 0.62 + 0.38 * (1.0 - fall)];
            let i = (y * W + x) * 4;
            for ch in 0..3 {
                let halo = [0.28, 0.17, 0.05][ch] * glow;
                let spill = [0.06, 0.40, 0.12][ch] * green;
                let v = (base[ch] * lit * warm[ch] + halo + spill).clamp(0.0, 1.0);
                out[i + ch] = (v * 255.0) as u8;
            }
            out[i + 3] = 255;
        }
    }
    if let Some(e) = frame.portal {
        draw_portal(cv, frame.stan_feet, e, out);
    }
    if let Some(e) = frame.grab {
        draw_tentacles(frame.stan_feet, e, out);
    }
    // Lantern itself: glowing glass and a flame that flickers between hot white and amber
    let hot = (t * 17.0).sin() > 0.0;
    let (ox, oy) = frame.lantern_origin;
    for (sy, row) in LANTERN.iter().enumerate() {
        for (sx, ch) in row.chars().enumerate() {
            let c = match ch {
                'K' => [0.10, 0.07, 0.05],
                'Y' => [1.0, 0.80 + 0.06 * flicker, 0.40],
                'F' => {
                    if hot {
                        [1.0, 0.97, 0.78]
                    } else {
                        [1.0, 0.70, 0.28]
                    }
                }
                _ => continue,
            };
            for py in 0..PX {
                for px in 0..PX {
                    let x = ox + sx as i32 * PX + px;
                    let y = oy + sy as i32 * PX + py;
                    if x < 0 || y < 0 || x as usize >= W || y as usize >= H {
                        continue;
                    }
                    let i = (y as usize * W + x as usize) * 4;
                    for k in 0..3 {
                        out[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
                    }
                }
            }
        }
    }
}

/// Is (u, v) inside the doorway arch? `u` runs -1..1 across, `v` -1 (top) to 1 (bottom); the
/// top is a half circle as wide as the door.
fn in_arch(u: f32, v: f32) -> bool {
    let r = PORTAL_HW / (PORTAL_HEIGHT / 2.0);
    let top = -1.0 + r;
    u.abs() <= 1.0 && v <= 1.0 && (v >= top || u * u + ((v - top) / r).powi(2) <= 1.0)
}

/// The portal in the wall behind Stan, `e` seconds after it began: a green swirl grows from the
/// centre to the full arch, then black spreads out from the middle until only a dark rim is left
/// around an open doorway. Drawn after lighting (it glows) and never over the crew, so Stan
/// stays in front of it.
fn draw_portal(cv: &Canvas, stan_feet: (i32, i32), e: f32, out: &mut [u8]) {
    let (cx, base) = (stan_feet.0 as f32, stan_feet.1 as f32);
    let cy = base - PORTAL_HEIGHT / 2.0;
    let half_h = PORTAL_HEIGHT / 2.0;
    let grow = 0.08 + 0.92 * smoothstep(0.0, 1.6, e);
    let dark = smoothstep(2.0, 3.2, e);
    let rim_fade = smoothstep(3.0, 4.2, e);
    let x0 = (cx - PORTAL_HW - 1.0).floor() as i32;
    let x1 = (cx + PORTAL_HW + 1.0).ceil() as i32;
    let y0 = (base - PORTAL_HEIGHT - 1.0).floor() as i32;
    for y in y0.max(0)..(base as i32).min(H as i32) {
        for x in x0.max(0)..x1.min(W as i32) {
            let i = y as usize * W + x as usize;
            if cv.crew[i] {
                continue;
            }
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let (u, v) = (dx / (PORTAL_HW * grow), dy / (half_h * grow));
            if !in_arch(u, v) {
                continue;
            }
            let rim = !in_arch(u / 0.86, v / 0.86);
            let c: [f32; 3] = if rim {
                let hot = [0.75, 1.0, 0.55];
                let cold = [0.03, 0.09, 0.04];
                std::array::from_fn(|k| hot[k] + (cold[k] - hot[k]) * rim_fade)
            } else if dark > 0.0 && in_arch(u / dark, v / dark) {
                [0.0, 0.0, 0.0]
            } else {
                // Three-armed spiral, spinning, in four flat bands of green
                let (sx, sy) = (dx, dy * 0.5);
                let r = (sx * sx + sy * sy).sqrt();
                let a = sy.atan2(sx);
                let s = (a * 3.0 + r * 0.35 - e * 7.0).sin() * 0.5 + 0.5;
                let band = (s * 4.0).floor().min(3.0) / 3.0;
                let core = (1.0 - r / 14.0).max(0.0) * 0.5;
                let lo = [0.02, 0.22, 0.06];
                let hi = [0.42, 1.0, 0.32];
                std::array::from_fn(|k| (lo[k] + (hi[k] - lo[k]) * band + core).min(1.0))
            };
            let o = i * 4;
            for k in 0..3 {
                out[o + k] = (c[k] * 255.0) as u8;
            }
        }
    }
}

/// Writes one lit-screen pixel (after lighting, so ooze keeps its glow).
fn put_out(out: &mut [u8], x: i32, y: i32, c: Rgb) {
    if x >= 0 && y >= 0 && (x as usize) < W && (y as usize) < H {
        let i = (y as usize * W + x as usize) * 4;
        for k in 0..3 {
            out[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
        }
    }
}

fn scaled(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// One ooze tentacle: a cubic curve from inside the doorway to Stan, drawn out to `grow` (0-1)
/// of its length, thick at the base and tapering, with a dark rim and a wet highlight on top.
fn draw_arm(out: &mut [u8], p: [(f32, f32); 4], grow: f32, size: f32, dim: f32) {
    if grow <= 0.0 {
        return;
    }
    const N: usize = 48;
    let last = (N as f32 * grow).round() as usize;
    let at = |t: f32| {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        (a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0, a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1)
    };
    for pass in 0..3 {
        for k in 0..=last {
            let t = k as f32 / N as f32;
            let (x, y) = at(t);
            let r = (2.8 - 1.2 * t) * size;
            let (cx, cy) = (x.round() as i32, y.round() as i32);
            if pass == 2 {
                put_out(out, cx, (y - r * 0.5).round() as i32, scaled(OOZE_HI, dim));
                continue;
            }
            let (rr, c) = if pass == 0 { (r + 1.0, scaled(OOZE_DARK, 0.6 * dim)) } else { (r, scaled(OOZE, dim)) };
            let span = rr.ceil() as i32;
            for dy in -span..=span {
                for dx in -span..=span {
                    if (dx * dx + dy * dy) as f32 <= rr * rr {
                        put_out(out, cx + dx, cy + dy, c);
                    }
                }
            }
        }
    }
}

/// A band of ooze wrapped across Stan: 5 rows from `row` (relative to his feet), spanning `x0..x1`
/// (relative to his centre), revealed from the arm's end to `wrap` (0-1). It moves and shrinks
/// with him as he is pulled into the doorway.
#[allow(clippy::too_many_arguments)]
fn draw_band(out: &mut [u8], stan: (f32, f32), door: (f32, f32), pull: f32, row: f32, x0: f32, x1: f32, from_left: bool, wrap: f32, dim: f32) {
    if wrap <= 0.0 {
        return;
    }
    let len = (x1 - x0) * wrap;
    let (a, b) = if from_left { (x0, x0 + len) } else { (x1 - len, x1) };
    let s = 1.0 - 0.5 * pull;
    let (tx0, ty0) = pulled((stan.0 + a, stan.1 + row), door, pull);
    let (tx1, ty1) = pulled((stan.0 + b, stan.1 + row + 5.0), door, pull);
    for ty in ty0.floor() as i32..ty1.ceil() as i32 {
        for tx in tx0.floor() as i32..tx1.ceil() as i32 {
            let lx = door.0 + (tx as f32 + 0.5 - door.0) / s - stan.0;
            let ly = door.1 + (ty as f32 + 0.5 - door.1) / s - stan.1;
            if lx < a || lx >= b || ly < row || ly >= row + 5.0 {
                continue;
            }
            let c = match (ly - row) as i32 {
                0 | 4 => scaled(OOZE_DARK, 0.6),
                1 => OOZE_HI,
                _ => OOZE,
            };
            put_out(out, tx, ty, scaled(c, dim));
        }
    }
}

/// The ooze taking Stan, `e` seconds in: an arm over his head to wrap his mouth first, then
/// arms round his chest and legs; they hold him while he struggles and go into the doorway with him.
fn draw_tentacles(stan_feet: (i32, i32), e: f32, out: &mut [u8]) {
    let (shake, pull) = grab_state(e);
    if pull >= 0.97 {
        return;
    }
    let door = door_centre(stan_feet);
    let stan = (stan_feet.0 as f32 + shake as f32, stan_feet.1 as f32);
    let size = 1.0 - 0.5 * pull;
    let dim = 1.0 - 0.7 * pull;
    type Arm = ([(f32, f32); 4], f32, (f32, f32, f32, bool), f32);
    // (base in the doorway, two bends, end on Stan), grow, band (row, x0, x1, from_left), wrap.
    // Offsets are from Stan's feet centre.
    let arms: [Arm; 3] = [
        ([(-6.0, -64.0), (-24.0, -66.0), (-26.0, -46.0), (-14.0, -44.0)], smoothstep(0.0, 0.9, e), (-46.0, -14.0, 13.0, true), smoothstep(0.8, 1.2, e)),
        ([(6.0, -64.0), (26.0, -60.0), (26.0, -34.0), (15.0, -32.0)], smoothstep(1.2, 1.9, e), (-34.0, -15.0, 15.0, false), smoothstep(1.8, 2.2, e)),
        ([(-17.0, -24.0), (-28.0, -24.0), (-24.0, -14.0), (-10.0, -14.0)], smoothstep(1.5, 2.2, e), (-16.0, -10.0, 10.0, true), smoothstep(2.1, 2.5, e)),
    ];
    for (pts, grow, (row, x0, x1, from_left), wrap) in arms {
        // The base stays in the doorway; the rest follows Stan
        let base = (stan_feet.0 as f32 + pts[0].0, stan_feet.1 as f32 + pts[0].1);
        let on_stan = |p: (f32, f32)| pulled((stan.0 + p.0, stan.1 + p.1), door, pull);
        draw_arm(out, [base, on_stan(pts[1]), on_stan(pts[2]), on_stan(pts[3])], grow, size, dim);
        draw_band(out, stan, door, pull, row, x0, x1, from_left, wrap, dim);
    }
}

#[derive(Resource, Default)]
pub struct SpiralIntroState {
    /// Set by `pub_portal` when the crew reaches the bottom of the bar steps.
    pub requested: bool,
    /// The stairwell scene is built and running.
    pub active: bool,
    t: f32,
    /// Index into `BEATS`, whether it has started, and how long it has been running.
    beat: usize,
    beat_started: bool,
    beat_t: f32,
    /// Scene times when Nate's pick-up, the portal and the tentacle grab began.
    pickup_at: Option<f32>,
    portal_at: Option<f32>,
    grab_at: Option<f32>,
    /// Scene time when the rest of the crew started after Stan.
    follow_at: Option<f32>,
    /// Next tentacle sound cue to play (index into `GRAB_SFX`).
    grab_sfx: usize,
    typed: f32,
    blip_cd: f32,
    fading: Option<f32>,
    image: Option<Handle<Image>>,
}

/// Sounds during the grab: (seconds in, effect).
const GRAB_SFX: [(f32, &str); 4] =
    [(0.85, "wet_squelch"), (1.85, "wet_squelch"), (2.2, "wet_squelch"), (3.0, "portal_suck")];

/// Unlit pixel buffer, recomposed every frame.
#[derive(Resource)]
struct SpiralCanvas(Canvas);

#[derive(Component)]
struct SpiralEntity;

/// The dialogue window along the top of the pixel screen.
#[derive(Component)]
struct SpiralWindow;

/// The window's tail, pointing down at whoever is speaking.
#[derive(Component)]
struct SpiralTail;

/// The window's text (the white line and its drop shadow both carry this).
#[derive(Component)]
struct SpiralText;

#[derive(Component)]
struct SpiralFade;

pub struct SpiralIntroPlugin;

impl Plugin for SpiralIntroPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SpiralIntroState>()
            .add_systems(OnEnter(GameState::PubPortalCutscene), stairwell_test_link)
            .add_systems(OnExit(GameState::PubPortalCutscene), cleanup_spiral_intro)
            .add_systems(
                Update,
                (start_spiral_intro, update_spiral_intro)
                    .chain()
                    .run_if(in_state(GameState::PubPortalCutscene))
                    .run_if(sim_running),
            );
    }
}

/// Test link: `?pub_portal=1&stairwell=1` skips the pub scene and plays the stairwell right away.
fn stairwell_test_link(mut spiral: ResMut<SpiralIntroState>) {
    if crate::audio::url_param("stairwell") == "1" {
        spiral.requested = true;
    }
}

/// Size of the dialogue window art and its corner slices (texture pixels, drawn 1:1 in UI points).
const WINDOW_TEX: usize = 96;
const WINDOW_SLICE: f32 = 24.0;
/// The window's tail (pointer to the speaker): its size, and how far it overlaps the window's
/// bottom edge so the two read as one shape.
const TAIL_W: usize = 44;
const TAIL_H: usize = 30;
const TAIL_OVERLAP: usize = 8;

/// One pixel of the dialogue panel, `depth` pixels inside its edge and `v` (0 top, 1 bottom) of
/// the way down the window art: a dark outer line, a silver border, a thin dark inner line and a
/// blue gradient fill, each blended over 1px so every edge is smooth. Returns colour and alpha.
fn panel_pixel(depth: f32, v: f32) -> ([f32; 3], f32) {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0)) };
    let past = |edge: f32| (depth - edge + 0.5).clamp(0.0, 1.0);
    let outer = [0.10, 0.10, 0.14];
    let silver = mix([0.93, 0.94, 0.98], [0.66, 0.69, 0.78], v);
    let inner = [0.08, 0.10, 0.24];
    let fill = mix([0.18, 0.33, 0.76], [0.03, 0.06, 0.30], v);
    let mut c = mix(outer, silver, past(1.5));
    c = mix(c, inner, past(5.5));
    c = mix(c, fill, past(7.0));
    (c, (depth + 0.5).clamp(0.0, 1.0))
}

fn panel_image(w: usize, h: usize, pixel: impl Fn(f32, f32) -> ([f32; 3], f32)) -> Image {
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let (c, alpha) = pixel(x as f32 + 0.5, y as f32 + 0.5);
            let i = (y * w + x) * 4;
            for k in 0..3 {
                data[i + k] = (c[k] * 255.0).round() as u8;
            }
            data[i + 3] = (alpha * 255.0).round() as u8;
        }
    }
    let mut image = Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}

/// The dialogue window's art: a rounded panel (see `panel_pixel`), bright blue at the top and
/// deep navy at the bottom. It is 9-sliced, so the corners stay crisp at any window size.
fn window_image() -> Image {
    let s = WINDOW_TEX as f32;
    let radius = 14.0;
    panel_image(WINDOW_TEX, WINDOW_TEX, |px, py| {
        // Signed distance to the rounded rectangle (negative inside)
        let qx = (px - s / 2.0).abs() - (s / 2.0 - radius);
        let qy = (py - s / 2.0).abs() - (s / 2.0 - radius);
        let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - radius;
        panel_pixel(-d, py / s)
    })
}

/// The window's tail: a downward wedge drawn as one shape with the bottom strip of the window it
/// overlaps (the union of the two), so the window's border opens into it and runs down both
/// sides to the point with no line across the join.
fn tail_image() -> Image {
    let (w, h, o) = (TAIL_W as f32, TAIL_H as f32, TAIL_OVERLAP as f32);
    let s = WINDOW_TEX as f32;
    let apex = (w / 2.0, h - 1.0);
    let half_base = w / 2.0 - 2.0;
    // Inside distance to the line through `a` and the apex (positive on the wedge's side)
    let side = |a: (f32, f32), px: f32, py: f32, sign: f32| {
        let (dx, dy) = (apex.0 - a.0, apex.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        sign * ((px - a.0) * dy - (py - a.1) * dx) / len
    };
    panel_image(TAIL_W, TAIL_H, |px, py| {
        let wedge = side((w / 2.0 - half_base, o), px, py, 1.0).min(side((w / 2.0 + half_base, o), px, py, -1.0));
        // The window's bottom edge is `o` pixels down this image
        let window = o - py;
        let v = ((s - o + py) / s).min(1.0);
        panel_pixel(wedge.max(window), v)
    })
}

/// `CREW` index for a speaker's name.
fn crew_index(name: &str) -> Option<usize> {
    ["DEREK", "GLENN", "NATE", "TJ", "STAN"].iter().position(|&n| n == name)
}

/// The tail's `left` inside the window (which spans 3%-97% of the screen) so it sits above
/// crew member `n`.
fn tail_left_percent(n: usize) -> f32 {
    let screen = crew_x(n) as f32 / W as f32 * 100.0;
    (screen - 3.0) / 94.0 * 100.0
}

fn start_spiral_intro(
    mut commands: Commands,
    mut spiral: ResMut<SpiralIntroState>,
    mut images: ResMut<Assets<Image>>,
) {
    if !spiral.requested || spiral.active {
        return;
    }
    spiral.active = true;
    spiral.t = 0.0;
    spiral.beat = 0;
    spiral.beat_started = false;
    spiral.beat_t = 0.0;
    spiral.pickup_at = None;
    spiral.portal_at = None;
    spiral.grab_at = None;
    spiral.follow_at = None;
    spiral.grab_sfx = 0;
    spiral.typed = 0.0;
    spiral.fading = None;
    stop_voice();

    let mut canvas = Canvas::new();
    let frame = compose(&mut canvas, 0.0, 0.0, None, None, None);
    let mut data = vec![0u8; W * H * 4];
    render_frame(&canvas, &frame, 0.0, &mut data);
    let mut image = Image::new(
        Extent3d { width: W as u32, height: H as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    spiral.image = Some(image.clone());
    commands.insert_resource(SpiralCanvas(canvas));
    let window_art = images.add(window_image());
    let tail_art = images.add(tail_image());

    // --- UI: pixel screen (16:9, letterboxed) with the dialogue window along its top, fade ---
    // The window starts hidden; `update_spiral_intro` shows it for each line.
    let font = TextFont { font_size: 20.0, ..default() };
    commands
        .spawn((
            SpiralEntity,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(60),
        ))
        .with_children(|root| {
            root.spawn((
                ImageNode::new(image),
                Node {
                    width: Val::Percent(100.0),
                    max_height: Val::Percent(100.0),
                    aspect_ratio: Some(W as f32 / H as f32),
                    ..default()
                },
            ))
            .with_children(|screen| {
                // Over the bare wall above the crew
                screen
                    .spawn((
                        SpiralWindow,
                        ImageNode {
                            image_mode: NodeImageMode::Sliced(TextureSlicer {
                                border: BorderRect::square(WINDOW_SLICE),
                                center_scale_mode: SliceScaleMode::Stretch,
                                sides_scale_mode: SliceScaleMode::Stretch,
                                max_corner_scale: 1.0,
                            }),
                            ..ImageNode::new(window_art)
                        },
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(3.0),
                            right: Val::Percent(3.0),
                            top: Val::Percent(3.0),
                            min_height: Val::Percent(20.0),
                            padding: UiRect::axes(Val::Px(28.0), Val::Px(18.0)),
                            ..default()
                        },
                        Visibility::Hidden,
                    ))
                    .with_children(|win| {
                        // Tail to the speaker: overlaps the window's bottom edge by TAIL_OVERLAP
                        win.spawn((
                            SpiralTail,
                            ImageNode::new(tail_art),
                            Node {
                                position_type: PositionType::Absolute,
                                width: Val::Px(TAIL_W as f32),
                                height: Val::Px(TAIL_H as f32),
                                bottom: Val::Px(-((TAIL_H - TAIL_OVERLAP) as f32)),
                                left: Val::Percent(50.0),
                                margin: UiRect::left(Val::Px(-(TAIL_W as f32) / 2.0)),
                                ..default()
                            },
                            Visibility::Hidden,
                        ));
                        win.spawn(Node { width: Val::Percent(100.0), ..default() }).with_children(|txt| {
                            // Drop shadow first so the white text sits on top of it
                            txt.spawn((
                                SpiralText,
                                Text::new(""),
                                font.clone(),
                                TextColor(Color::srgba(0.0, 0.0, 0.05, 0.85)),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(2.0),
                                    top: Val::Px(2.0),
                                    width: Val::Percent(100.0),
                                    ..default()
                                },
                            ));
                            txt.spawn((
                                SpiralText,
                                Text::new(""),
                                font.clone(),
                                TextColor(Color::WHITE),
                                Node { width: Val::Percent(100.0), ..default() },
                            ));
                        });
                    });
            });
            root.spawn((
                SpiralFade,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                BackgroundColor(Color::NONE),
            ));
        });

    play_chiptune_music();
}

#[allow(clippy::too_many_arguments)]
fn update_spiral_intro(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    mut spiral: ResMut<SpiralIntroState>,
    canvas: Option<ResMut<SpiralCanvas>>,
    mut images: ResMut<Assets<Image>>,
    mut next_state: SceneTransition,
    mut window_q: Query<&mut Visibility, (With<SpiralWindow>, Without<SpiralTail>)>,
    mut tail_q: Query<(&mut Node, &mut Visibility), (With<SpiralTail>, Without<SpiralWindow>)>,
    mut texts: Query<&mut Text, With<SpiralText>>,
    mut fade_q: Query<&mut BackgroundColor, With<SpiralFade>>,
) {
    if !spiral.active {
        return;
    }
    let dt = time.delta_secs().min(0.05);
    spiral.t += dt;
    let t = spiral.t;

    if crate::skip::skipping() {
        // The crew follow Stan through the ooze doorway into the sewers (`sewer.rs`)
        next_state.set(GameState::SewerPlay);
        return;
    }
    let pressed = keys.just_pressed(KeyCode::Space) || mouse.just_pressed(MouseButton::Left) || touches.any_just_pressed();

    // --- Start the current beat: show the window for lines, speak, or start a motion ---
    let beat = BEATS[spiral.beat];
    let line = match beat {
        Beat::Narrate(line, _) | Beat::Says(_, line, _) => Some(line),
        _ => None,
    };
    let prefix = if let Beat::Says(name, ..) = beat { format!("{name}: ") } else { String::new() };
    if !spiral.beat_started && spiral.fading.is_none() {
        spiral.beat_started = true;
        spiral.beat_t = 0.0;
        spiral.typed = 0.0;
        if let Ok(mut vis) = window_q.get_single_mut() {
            *vis = if line.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        }
        for mut text in &mut texts {
            text.0.clone_from(&prefix);
        }
        // Point the window's tail at whoever is speaking (none for the narrator)
        let speaker = if let Beat::Says(name, ..) = beat { crew_index(name) } else { None };
        if let Ok((mut node, mut vis)) = tail_q.get_single_mut() {
            *vis = if speaker.is_some() { Visibility::Inherited } else { Visibility::Hidden };
            if let Some(n) = speaker {
                node.left = Val::Percent(tail_left_percent(n));
            }
        }
        match beat {
            Beat::Narrate(line, _) => speak_voice(line, "narrator"),
            Beat::Says(_, line, voice) => speak_voice(line, voice),
            Beat::NatePickup => spiral.pickup_at = Some(t),
            Beat::StanPortal => {
                spiral.portal_at = Some(t);
                play_sfx("portal_warp");
            }
            Beat::StanGrabbed => spiral.grab_at = Some(t),
            Beat::CrewFollows => spiral.follow_at = Some(t),
        }
    }
    spiral.beat_t += dt;

    // Tentacle sounds as each one wraps him, then the pull into the doorway
    if let Some(g) = spiral.grab_at {
        if let Some(&(at, sfx)) = GRAB_SFX.get(spiral.grab_sfx) {
            if t - g >= at {
                play_sfx(sfx);
                spiral.grab_sfx += 1;
            }
        }
    }

    // --- Walk down the stairs for WALK_SECS, then stop; relight with the flickering lantern ---
    if let (Some(mut canvas), Some(handle)) = (canvas, spiral.image.as_ref()) {
        if let Some(img) = images.get_mut(handle) {
            let settle = smoothstep(WALK_SECS, WALK_SECS + SETTLE_SECS, t);
            let since = |at: Option<f32>| at.map(|a| t - a);
            let mut frame = compose(
                &mut canvas.0,
                t.min(WALK_SECS),
                settle,
                since(spiral.pickup_at),
                since(spiral.grab_at),
                since(spiral.follow_at),
            );
            frame.portal = since(spiral.portal_at);
            render_frame(&canvas.0, &frame, t, &mut img.data);
        }
    }

    // --- Lines type out at reading pace; Space (or click/tap) finishes a line, then moves on ---
    let done = if let Some(line) = line {
        let min_t = if let Beat::Narrate(_, m) = beat { m } else { 0.0 };
        let total_chars = line.chars().count();
        let before = spiral.typed as usize;
        let typed_done = before >= total_chars;
        if pressed && !typed_done {
            spiral.typed = total_chars as f32;
        } else {
            spiral.typed = (spiral.typed + TYPE_CPS * dt).min(total_chars as f32);
        }
        let shown = spiral.typed as usize;
        if shown != before {
            spiral.blip_cd -= dt;
            let ch = line.chars().nth(shown.saturating_sub(1)).unwrap_or(' ');
            if spiral.blip_cd <= 0.0 && !ch.is_whitespace() {
                play_sfx("text_blip");
                spiral.blip_cd = 0.06;
            }
            let text_now: String = prefix.chars().chain(line.chars().take(shown)).collect();
            for mut text in &mut texts {
                text.0.clone_from(&text_now);
            }
        }
        typed_done && pressed && spiral.beat_t >= min_t
    } else {
        match beat {
            Beat::NatePickup => spiral.beat_t >= PICKUP_SECS,
            Beat::StanPortal => spiral.beat_t >= PORTAL_SECS,
            Beat::CrewFollows => spiral.beat_t >= FOLLOW_SECS,
            _ => spiral.beat_t >= GRAB_SECS,
        }
    };
    if spiral.fading.is_none() && done {
        if line.is_some() {
            stop_voice();
        }
        if spiral.beat + 1 < BEATS.len() {
            spiral.beat += 1;
            spiral.beat_started = false;
        } else {
            spiral.fading = Some(0.0);
        }
    }
    if let Some(f) = spiral.fading {
        let f = f + dt;
        spiral.fading = Some(f);
        if let Ok(mut bg) = fade_q.get_single_mut() {
            bg.0 = Color::srgba(0.0, 0.0, 0.0, (f / FADE_SECS).clamp(0.0, 1.0));
        }
        if f >= FADE_SECS {
            // Through the ooze doorway after Stan, into the sewers (`sewer.rs`)
            next_state.set(GameState::SewerPlay);
        }
    }
}

fn cleanup_spiral_intro(
    mut commands: Commands,
    mut spiral: ResMut<SpiralIntroState>,
    q: Query<Entity, With<SpiralEntity>>,
) {
    for e in &q {
        commands.entity(e).despawn_recursive();
    }
    if spiral.active {
        stop_voice();
    }
    commands.remove_resource::<SpiralCanvas>();
    *spiral = SpiralIntroState::default();
}
