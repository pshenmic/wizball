//! In-game HUD: score, lives, paint levels, phase indicator.
//!
//! Layout (320×200 offscreen frame):
//!   - Top row (y=2):  score (left), lives (right)
//!   - Bottom row (y=190): paint R/G/B (left), phase (right)

use crate::assets;
use crate::palette;
use crate::paint::Cauldrons;
use crate::score::Score;
use crate::video::{SCREEN_H, SCREEN_W};
use macroquad::prelude::*;

/// Draw the HUD overlay.
pub fn draw(score: &Score, cauldrons: &Cauldrons, phase: u8) {
    let white = palette::C64[palette::WHITE];

    // Score (top-left, 6 digits)
    assets::draw_text(&format!("{:06}", score.points), 2.0, 2.0, white);

    // Lives (top-right)
    let lives_str = format!("X{}", score.lives);
    let lw = assets::font().text_width(&lives_str);
    assets::draw_text(&lives_str, SCREEN_W as f32 - lw - 2.0, 2.0, white);

    // Paint levels (bottom-left)
    assets::draw_text(
        &format!("R:{} G:{} B:{}", cauldrons.red, cauldrons.green, cauldrons.blue),
        2.0,
        SCREEN_H as f32 - 10.0,
        white,
    );

    // Phase (bottom-right)
    let phase_str = format!("P{}", phase + 1);
    let pw = assets::font().text_width(&phase_str);
    assets::draw_text(
        &phase_str,
        SCREEN_W as f32 - pw - 2.0,
        SCREEN_H as f32 - 10.0,
        white,
    );
}