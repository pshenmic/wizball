//! Title screen: traced title art + "PRESS FIRE" prompt.

use crate::assets;
use crate::palette;
use crate::video::SCREEN_W;
use macroquad::prelude::*;

/// Title sprite names in order (title_0 … title_6).
const TITLE_SPRITES: [&str; 7] = [
    "title_0", "title_1", "title_2", "title_3", "title_4", "title_5", "title_6",
];

/// Draw the title screen.
pub fn draw() {
    clear_background(palette::C64[palette::BLACK]);

    let spr = assets::sprites();

    // Calculate total width of title sprites
    let mut total_w = 0.0f32;
    let mut widths = [0.0f32; 7];
    for (i, name) in TITLE_SPRITES.iter().enumerate() {
        if let Some([_, _, sw, _]) = spr.rect(name) {
            widths[i] = sw;
            total_w += sw;
        }
    }

    // Center horizontally, draw at y=80
    let start_x = (SCREEN_W as f32 - total_w) / 2.0;
    let mut x = start_x;
    for (i, name) in TITLE_SPRITES.iter().enumerate() {
        spr.draw(name, x, 80.0);
        x += widths[i];
    }

    // "PRESS FIRE" prompt below the title
    let prompt = "PRESS FIRE";
    let pw = assets::font().text_width(prompt);
    let px = (SCREEN_W as f32 - pw) / 2.0;
    assets::draw_text(prompt, px, 110.0, palette::C64[palette::WHITE]);
}