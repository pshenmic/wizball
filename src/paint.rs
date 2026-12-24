//! Paint colours, cauldrons, and mixing targets.
//!
//! Each level has three colour phases.  The Catellite collects paint
//! droplets dropped by enemies and delivers them to cauldrons.  When a
//! phase's target quantities are reached, the landscape repaints.

use crate::palette;

/// A primary paint colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Primary {
    Red,
    Green,
    Blue,
}

// ---------------------------------------------------------------------------
// Mix target
// ---------------------------------------------------------------------------

/// A colour phase's paint target: exact quantities of each primary
/// needed, plus the C64 palette colour the landscape repaints to.
#[derive(Clone, Copy, Debug)]
pub struct MixTarget {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
    /// C64 palette index of the target colour.
    pub c64_color: u8,
}

/// Level 1 colour phase targets.
///
/// Phase 0 → Orange (C64 #8), Phase 1 → Light Green (C64 #14),
/// Phase 2 → Light Blue (C64 #15).
///
/// Quantities are initial estimates — refine from reference cauldron/HUD
/// observation (see `reference/measurements.md`).
pub static LEVEL1_TARGETS: [MixTarget; 3] = [
    MixTarget { red: 8, green: 4, blue: 0, c64_color: palette::ORANGE as u8 },
    MixTarget { red: 0, green: 8, blue: 4, c64_color: palette::LIGHT_GREEN as u8 },
    MixTarget { red: 0, green: 4, blue: 8, c64_color: palette::LIGHT_BLUE as u8 },
];

// ---------------------------------------------------------------------------
// Cauldrons
// ---------------------------------------------------------------------------

/// Maximum paint units a single cauldron can hold.
pub const MAX_PAINT: u16 = 16;

/// Paint accumulated in a cauldron, one counter per primary.
#[derive(Clone, Copy, Debug)]
pub struct Cauldrons {
    pub red: u16,
    pub green: u16,
    pub blue: u16,
}

impl Cauldrons {
    /// An empty cauldron.
    pub fn new() -> Self {
        Self { red: 0, green: 0, blue: 0 }
    }
}

impl Default for Cauldrons {
    fn default() -> Self {
        Self::new()
    }
}

/// A cauldron's world position.
#[derive(Clone, Copy, Debug)]
pub struct CauldronPos {
    pub x: f32,
    pub y: f32,
}

/// Add paint to the cauldron.  Returns `true` on success, `false` if the
/// addition would overflow [`MAX_PAINT`] (in which case the cauldron is
/// unchanged — the cat keeps carrying the droplet).
pub fn add_paint(c: &mut Cauldrons, p: Primary, amount: u16) -> bool {
    let slot = match p {
        Primary::Red => &mut c.red,
        Primary::Green => &mut c.green,
        Primary::Blue => &mut c.blue,
    };
    if *slot + amount > MAX_PAINT {
        return false;
    }
    *slot += amount;
    true
}

/// Returns `true` when the cauldron holds **exactly** the target
/// quantities for `t`.  Less or more → not ready.
pub fn mix_ready(c: &Cauldrons, t: &MixTarget) -> bool {
    c.red == t.red && c.green == t.green && c.blue == t.blue
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- add_paint ---

    #[test]
    fn add_paint_accumulates() {
        let mut c = Cauldrons::new();
        assert!(add_paint(&mut c, Primary::Red, 5));
        assert_eq!(c.red, 5);
        assert!(add_paint(&mut c, Primary::Red, 3));
        assert_eq!(c.red, 8);
    }

    #[test]
    fn add_paint_each_primary() {
        let mut c = Cauldrons::new();
        assert!(add_paint(&mut c, Primary::Red, 3));
        assert!(add_paint(&mut c, Primary::Green, 5));
        assert!(add_paint(&mut c, Primary::Blue, 7));
        assert_eq!(c.red, 3);
        assert_eq!(c.green, 5);
        assert_eq!(c.blue, 7);
    }

    #[test]
    fn add_paint_overflow_rejected() {
        let mut c = Cauldrons::new();
        c.red = MAX_PAINT - 2;
        assert!(add_paint(&mut c, Primary::Red, 2)); // exactly fills
        assert_eq!(c.red, MAX_PAINT);
        assert!(!add_paint(&mut c, Primary::Red, 1)); // overflow
        assert_eq!(c.red, MAX_PAINT, "unchanged on overflow");
    }

    #[test]
    fn add_paint_overflow_large_amount() {
        let mut c = Cauldrons::new();
        c.green = 10;
        assert!(!add_paint(&mut c, Primary::Green, 7)); // 10+7 > 16
        assert_eq!(c.green, 10);
    }

    // --- mix_ready ---

    #[test]
    fn mix_ready_exact() {
        let t = MixTarget { red: 5, green: 3, blue: 2, c64_color: palette::ORANGE as u8 };
        let mut c = Cauldrons::new();
        add_paint(&mut c, Primary::Red, 5);
        add_paint(&mut c, Primary::Green, 3);
        add_paint(&mut c, Primary::Blue, 2);
        assert!(mix_ready(&c, &t));
    }

    #[test]
    fn mix_ready_partial_not_ready() {
        let t = MixTarget { red: 5, green: 3, blue: 2, c64_color: palette::ORANGE as u8 };
        let mut c = Cauldrons::new();
        add_paint(&mut c, Primary::Red, 5);
        add_paint(&mut c, Primary::Green, 3);
        // blue missing
        assert!(!mix_ready(&c, &t));
    }

    #[test]
    fn mix_ready_wrong_primary() {
        let t = MixTarget { red: 5, green: 3, blue: 2, c64_color: palette::ORANGE as u8 };
        let mut c = Cauldrons::new();
        add_paint(&mut c, Primary::Red, 5);
        add_paint(&mut c, Primary::Blue, 3); // wrong: should be green
        add_paint(&mut c, Primary::Blue, 2);
        assert!(!mix_ready(&c, &t));
    }

    #[test]
    fn mix_ready_over_not_ready() {
        let t = MixTarget { red: 5, green: 0, blue: 0, c64_color: palette::ORANGE as u8 };
        let mut c = Cauldrons::new();
        add_paint(&mut c, Primary::Red, 6); // one too many
        assert!(!mix_ready(&c, &t));
    }

    #[test]
    fn mix_ready_empty_cauldron() {
        let t = MixTarget { red: 5, green: 3, blue: 2, c64_color: palette::ORANGE as u8 };
        let c = Cauldrons::new();
        assert!(!mix_ready(&c, &t));
    }

    // --- LEVEL1_TARGETS ---

    #[test]
    fn level1_targets_valid_colors() {
        for t in LEVEL1_TARGETS.iter() {
            assert!((t.c64_color as usize) < 16, "c64_color must be a valid palette index");
        }
    }

    #[test]
    fn level1_targets_distinct_colors() {
        let colors = [
            LEVEL1_TARGETS[0].c64_color,
            LEVEL1_TARGETS[1].c64_color,
            LEVEL1_TARGETS[2].c64_color,
        ];
        assert_ne!(colors[0], colors[1]);
        assert_ne!(colors[1], colors[2]);
        assert_ne!(colors[0], colors[2]);
    }

    #[test]
    fn level1_targets_reachable() {
        for t in LEVEL1_TARGETS.iter() {
            assert!(t.red <= MAX_PAINT);
            assert!(t.green <= MAX_PAINT);
            assert!(t.blue <= MAX_PAINT);
        }
    }
}