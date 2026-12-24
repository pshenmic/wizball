//! Game-over screen: "GAME OVER" + final score.

use crate::assets;
use crate::palette;
use crate::score::Score;
use crate::video::SCREEN_W;
use macroquad::prelude::*;

/// Draw the game-over screen.
pub fn draw(score: &Score) {
    clear_background(palette::C64[palette::BLACK]);

    let white = palette::C64[palette::WHITE];

    // "GAME OVER" centered
    let title = "GAME OVER";
    let tw = assets::font().text_width(title);
    assets::draw_text(title, (SCREEN_W as f32 - tw) / 2.0, 80.0, white);

    // Final score
    let score_str = format!("SCORE:{:06}", score.points);
    let sw = assets::font().text_width(&score_str);
    assets::draw_text(&score_str, (SCREEN_W as f32 - sw) / 2.0, 100.0, white);

    // "PRESS FIRE" prompt
    let prompt = "PRESS FIRE";
    let pw = assets::font().text_width(prompt);
    assets::draw_text(prompt, (SCREEN_W as f32 - pw) / 2.0, 120.0, white);
}