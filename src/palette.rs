//! C64 palette — Pepto PAL, reconciled against VICE 3.10 (Task 2).
//!
//! Values are the Pepto PAL palette (pepto.de/projects/colorvic/, as shipped
//! in VICE's `pepto-pal.vpl`). Verified pixel-exact: VICE 3.10 run with
//! `-VICIIextpal -VICIIpalette tools/pepto-pal.vpl -VICIIColorSaturation 1000
//! -VICIIColorContrast 1000` renders these exact RGB values into its
//! screenshots (see reference/measurements.md). The provisional table from
//! Task 1 was the older "Wikipedia" C64 palette, not Pepto — replaced here.

// The index consts are the public interface later tasks draw with; not all of
// them are referenced yet, so silence dead_code for this data-table module.
#![allow(dead_code)]

use macroquad::prelude::Color;

pub const BLACK: usize = 0;
pub const WHITE: usize = 1;
pub const RED: usize = 2;
pub const CYAN: usize = 3;
pub const PURPLE: usize = 4;
pub const GREEN: usize = 5;
pub const BLUE: usize = 6;
pub const YELLOW: usize = 7;
pub const ORANGE: usize = 8;
pub const BROWN: usize = 9;
pub const LIGHT_RED: usize = 10;
pub const DARK_GREY: usize = 11;
pub const GREY: usize = 12;
pub const LIGHT_GREEN: usize = 13;
pub const LIGHT_BLUE: usize = 14;
pub const LIGHT_GREY: usize = 15;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub const C64: [Color; 16] = [
    rgb(0x00, 0x00, 0x00), // 0  black
    rgb(0xFF, 0xFF, 0xFF), // 1  white
    rgb(0x68, 0x37, 0x2B), // 2  red
    rgb(0x70, 0xA4, 0xB2), // 3  cyan
    rgb(0x6F, 0x3D, 0x86), // 4  purple
    rgb(0x58, 0x8D, 0x43), // 5  green
    rgb(0x35, 0x28, 0x79), // 6  blue
    rgb(0xB8, 0xC7, 0x6F), // 7  yellow
    rgb(0x6F, 0x4F, 0x25), // 8  orange
    rgb(0x43, 0x39, 0x00), // 9  brown
    rgb(0x9A, 0x67, 0x59), // 10 light red
    rgb(0x44, 0x44, 0x44), // 11 dark grey
    rgb(0x6C, 0x6C, 0x6C), // 12 grey
    rgb(0x9A, 0xD2, 0x84), // 13 light green
    rgb(0x6C, 0x5E, 0xB5), // 14 light blue
    rgb(0x95, 0x95, 0x95), // 15 light grey
];

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::Color;

    fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }

    #[test]
    fn c64_matches_pepto_pal_table() {
        // Pepto PAL values, verified pixel-exact against VICE 3.10 screenshots
        // (external palette pepto-pal.vpl, neutral saturation/contrast).
        let expected = [
            rgb(0x00, 0x00, 0x00), // 0  black
            rgb(0xFF, 0xFF, 0xFF), // 1  white
            rgb(0x68, 0x37, 0x2B), // 2  red
            rgb(0x70, 0xA4, 0xB2), // 3  cyan
            rgb(0x6F, 0x3D, 0x86), // 4  purple
            rgb(0x58, 0x8D, 0x43), // 5  green
            rgb(0x35, 0x28, 0x79), // 6  blue
            rgb(0xB8, 0xC7, 0x6F), // 7  yellow
            rgb(0x6F, 0x4F, 0x25), // 8  orange
            rgb(0x43, 0x39, 0x00), // 9  brown
            rgb(0x9A, 0x67, 0x59), // 10 light red
            rgb(0x44, 0x44, 0x44), // 11 dark grey
            rgb(0x6C, 0x6C, 0x6C), // 12 grey
            rgb(0x9A, 0xD2, 0x84), // 13 light green
            rgb(0x6C, 0x5E, 0xB5), // 14 light blue
            rgb(0x95, 0x95, 0x95), // 15 light grey
        ];
        for (i, want) in expected.iter().enumerate() {
            assert_eq!(C64[i], *want, "palette entry {i}");
        }
    }

    #[test]
    fn index_consts_match_c64_order() {
        assert_eq!(BLACK, 0);
        assert_eq!(WHITE, 1);
        assert_eq!(RED, 2);
        assert_eq!(CYAN, 3);
        assert_eq!(PURPLE, 4);
        assert_eq!(GREEN, 5);
        assert_eq!(BLUE, 6);
        assert_eq!(YELLOW, 7);
        assert_eq!(ORANGE, 8);
        assert_eq!(BROWN, 9);
        assert_eq!(LIGHT_RED, 10);
        assert_eq!(DARK_GREY, 11);
        assert_eq!(GREY, 12);
        assert_eq!(LIGHT_GREEN, 13);
        assert_eq!(LIGHT_BLUE, 14);
        assert_eq!(LIGHT_GREY, 15);
    }
}