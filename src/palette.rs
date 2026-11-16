//! C64 palette (Pepto values, provisional — Task 2 reconciles against VICE).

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
    rgb(0x88, 0x39, 0x32), // 2  red
    rgb(0x67, 0xB6, 0xBD), // 3  cyan
    rgb(0x8B, 0x3F, 0x96), // 4  purple
    rgb(0x55, 0xA0, 0x49), // 5  green
    rgb(0x40, 0x31, 0x8D), // 6  blue
    rgb(0xBF, 0xCE, 0x72), // 7  yellow
    rgb(0x8B, 0x54, 0x29), // 8  orange
    rgb(0x57, 0x42, 0x00), // 9  brown
    rgb(0xB8, 0x69, 0x62), // 10 light red
    rgb(0x50, 0x50, 0x50), // 11 dark grey
    rgb(0x78, 0x78, 0x78), // 12 grey
    rgb(0x94, 0xE0, 0x89), // 13 light green
    rgb(0x78, 0x69, 0xC4), // 14 light blue
    rgb(0x9F, 0x9F, 0x9F), // 15 light grey
];

#[cfg(test)]
mod tests {
    use super::*;
    use macroquad::prelude::Color;

    fn rgb(r: u8, g: u8, b: u8) -> Color {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }

    #[test]
    fn c64_matches_pepto_table() {
        // Provisional Pepto values; Task 2 reconciles against VICE.
        let expected = [
            rgb(0x00, 0x00, 0x00), // 0  black
            rgb(0xFF, 0xFF, 0xFF), // 1  white
            rgb(0x88, 0x39, 0x32), // 2  red
            rgb(0x67, 0xB6, 0xBD), // 3  cyan
            rgb(0x8B, 0x3F, 0x96), // 4  purple
            rgb(0x55, 0xA0, 0x49), // 5  green
            rgb(0x40, 0x31, 0x8D), // 6  blue
            rgb(0xBF, 0xCE, 0x72), // 7  yellow
            rgb(0x8B, 0x54, 0x29), // 8  orange
            rgb(0x57, 0x42, 0x00), // 9  brown
            rgb(0xB8, 0x69, 0x62), // 10 light red
            rgb(0x50, 0x50, 0x50), // 11 dark grey
            rgb(0x78, 0x78, 0x78), // 12 grey
            rgb(0x94, 0xE0, 0x89), // 13 light green
            rgb(0x78, 0x69, 0xC4), // 14 light blue
            rgb(0x9F, 0x9F, 0x9F), // 15 light grey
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