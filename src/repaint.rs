//! Terrain repaint — grey shades recolor to target C64 colors.
//!
//! Each completed paint phase recolors the terrain from grey to the
//! phase's target color.  The recolor is CPU-side (pixel iteration) and
//! cached per shade level.

use crate::palette;
use crate::paint::LEVEL1_TARGETS;
use macroquad::prelude::*;

/// Repaint state: how many phases have been completed (0–3).
#[derive(Clone, Copy, Debug)]
pub struct Repaint {
    pub shades_done: u8,
}

/// Cache of recolored terrain textures, indexed by `shades_done` (0–3).
static mut CACHE: [Option<Texture2D>; 4] = [None, None, None, None];

/// Return the terrain texture for the given shade completion level.
///
/// - `done == 0` → base texture (original grey)
/// - `done == 1` → grey pixels recolored to Orange (C64 #8)
/// - `done == 2` → grey pixels recolored to Light Green (C64 #14)
/// - `done == 3` → grey pixels recolored to Light Blue (C64 #15)
///
/// Results are cached after the first call for each level.
pub fn terrain_variant(base: &Texture2D, done: u8) -> Texture2D {
    if done == 0 {
        return base.clone();
    }

    // Check cache
    unsafe {
        if let Some(ref tex) = CACHE[done as usize] {
            return tex.clone();
        }
    }

    // Recolor: iterate pixels, replace grey shades with target color
    let img = base.get_texture_data();
    let w = img.width;
    let h = img.height;

    let target = palette::C64[LEVEL1_TARGETS[(done - 1) as usize].c64_color as usize];

    let mut out = Image::gen_image_color(w, h, Color::new(0.0, 0.0, 0.0, 1.0));
    for y in 0..h {
        for x in 0..w {
            let c = img.get_pixel(x as u32, y as u32);
            let r = (c.r * 255.0).round() as u32;
            let g = (c.g * 255.0).round() as u32;
            let b = (c.b * 255.0).round() as u32;
            // Grey detection: R==G==B, value in [0x30, 0xC0]
            // Excludes black (0x00) background and white (0xFF) highlights
            if r == g && g == b && r >= 0x30 && r <= 0xC0 {
                out.set_pixel(x as u32, y as u32, target);
            } else {
                out.set_pixel(x as u32, y as u32, c);
            }
        }
    }

    let tex = Texture2D::from_image(&out);
    tex.set_filter(FilterMode::Nearest);

    unsafe {
        CACHE[done as usize] = Some(tex.clone());
    }
    tex
}