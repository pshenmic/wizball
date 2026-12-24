//! The Catellite — Wizball's cat companion.
//!
//! While the fire button is held, the joystick steers the cat instead of
//! spinning the Wizball.  The cat flies in 8 directions, picks up paint
//! droplets, and delivers them to the nearest cauldron.

use crate::entities::{self, DropKind};
use crate::input::Joystick;
use crate::paint::{self, CauldronPos, Cauldrons, Primary};

// ---------------------------------------------------------------------------
// Control mode
// ---------------------------------------------------------------------------

/// Which entity the joystick currently drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlMode {
    /// Joystick spins the Wizball (default).
    Wiz,
    /// Fire held — joystick steers the Catellite.
    Cat,
}

/// Returns [`ControlMode::Cat`] when fire is held, [`ControlMode::Wiz`]
/// otherwise.
pub fn control_mode(fire_held: bool) -> ControlMode {
    if fire_held {
        ControlMode::Cat
    } else {
        ControlMode::Wiz
    }
}

// ---------------------------------------------------------------------------
// Cat
// ---------------------------------------------------------------------------

/// Catellite flight speed (px/frame).
const CAT_SPEED: f32 = 2.0;

/// Delivery radius (px) — cat auto-delivers when within this distance of a
/// cauldron centre.
const DELIVERY_RADIUS: f32 = 20.0;

/// The Catellite.
#[derive(Clone, Copy, Debug)]
pub struct Cat {
    /// World-x of cat centre.
    pub x: f32,
    /// World-y of cat centre.
    pub y: f32,
    /// Paint droplet currently carried (None = empty).
    pub carrying: Option<Primary>,
    /// Whether the cat is active (spawned).
    pub active: bool,
}

/// Advance the cat one 50 Hz frame: 8-directional movement, droplet
/// pickup, and cauldron delivery.
///
/// * **Movement** — joystick left/right/up/down set velocity components
///   (diagonal = both axes, same speed per axis, no normalisation).
/// * **Pickup** — on overlap with a [`DropKind::Paint`] droplet (and not
///   already carrying), the droplet is removed from `drops` and its colour
///   stored in `carrying`.  Pearls are ignored (scored separately).
/// * **Delivery** — when carrying and within [`DELIVERY_RADIUS`] of the
///   nearest cauldron, the paint is added via [`paint::add_paint`].  If the
///   cauldron overflows, the cat keeps carrying.
pub fn step_cat(
    cat: &mut Cat,
    joy: &Joystick,
    drops: &mut Vec<entities::Droplet>,
    cauldrons: &mut Cauldrons,
    positions: &[CauldronPos],
) {
    if !cat.active {
        return;
    }

    // --- 8-directional movement ---
    let mut dx = 0.0f32;
    let mut dy = 0.0f32;
    if joy.left {
        dx -= CAT_SPEED;
    }
    if joy.right {
        dx += CAT_SPEED;
    }
    if joy.up {
        dy -= CAT_SPEED;
    }
    if joy.down {
        dy += CAT_SPEED;
    }
    cat.x += dx;
    cat.y += dy;

    // --- droplet pickup (paint only, not pearls) ---
    if cat.carrying.is_none() {
        let cat_rect = entities::Rect { x: cat.x - 3.0, y: cat.y - 3.0, w: 6.0, h: 6.0 };
        for i in 0..drops.len() {
            if let DropKind::Paint(p) = drops[i].kind {
                let drect = entities::Rect { x: drops[i].x - 2.0, y: drops[i].y - 2.0, w: 4.0, h: 4.0 };
                if entities::overlap(&cat_rect, &drect) {
                    cat.carrying = Some(p);
                    drops.remove(i);
                    break;
                }
            }
        }
    }

    // --- cauldron delivery (nearest cauldron within radius) ---
    if let Some(p) = cat.carrying {
        let mut best: Option<(f32, usize)> = None;
        for (i, pos) in positions.iter().enumerate() {
            let dx = cat.x - pos.x;
            let dy = cat.y - pos.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= DELIVERY_RADIUS
                && best.as_ref().is_none_or(|&(bd, _)| dist < bd)
            {
                best = Some((dist, i));
            }
        }
        if let Some((_, _ci)) = best {
            // Single shared Cauldrons struct — add_paint handles the slot.
            if paint::add_paint(cauldrons, p, 1) {
                cat.carrying = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::Droplet;
    use crate::input::Joystick;

    fn cat_at(x: f32, y: f32) -> Cat {
        Cat { x, y, carrying: None, active: true }
    }

    fn no_joy() -> Joystick {
        Joystick::default()
    }

    fn joy(left: bool, right: bool, up: bool, down: bool) -> Joystick {
        Joystick { left, right, up, down, fire: false }
    }

    fn paint_drop(x: f32, y: f32, p: Primary) -> Droplet {
        Droplet { kind: DropKind::Paint(p), x, y, vy: 0.0, grounded: false }
    }

    fn pearl_drop(x: f32, y: f32) -> Droplet {
        Droplet { kind: DropKind::Pearl, x, y, vy: 0.0, grounded: false }
    }

    // --- control_mode ---

    #[test]
    fn control_mode_wiz_when_not_firing() {
        assert_eq!(control_mode(false), ControlMode::Wiz);
    }

    #[test]
    fn control_mode_cat_when_firing() {
        assert_eq!(control_mode(true), ControlMode::Cat);
    }

    // --- movement ---

    #[test]
    fn cat_moves_right() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &joy(false, true, false, false), &mut drops, &mut cauldrons, &positions);
        assert!((c.x - 102.0).abs() < 0.01);
        assert!((c.y - 100.0).abs() < 0.01);
    }

    #[test]
    fn cat_moves_left() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &joy(true, false, false, false), &mut drops, &mut cauldrons, &positions);
        assert!((c.x - 98.0).abs() < 0.01);
    }

    #[test]
    fn cat_moves_up() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &joy(false, false, true, false), &mut drops, &mut cauldrons, &positions);
        assert!((c.y - 98.0).abs() < 0.01);
    }

    #[test]
    fn cat_moves_down() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &joy(false, false, false, true), &mut drops, &mut cauldrons, &positions);
        assert!((c.y - 102.0).abs() < 0.01);
    }

    #[test]
    fn cat_moves_diagonal() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &joy(false, true, true, false), &mut drops, &mut cauldrons, &positions);
        assert!((c.x - 102.0).abs() < 0.01);
        assert!((c.y - 98.0).abs() < 0.01);
    }

    #[test]
    fn cat_no_input_stays() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert!((c.x - 100.0).abs() < 0.01);
        assert!((c.y - 100.0).abs() < 0.01);
    }

    #[test]
    fn cat_inactive_doesnt_move() {
        let mut c = Cat { x: 100.0, y: 100.0, carrying: None, active: false };
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &joy(true, false, false, false), &mut drops, &mut cauldrons, &positions);
        assert!((c.x - 100.0).abs() < 0.01, "inactive cat should not move");
    }

    // --- droplet pickup ---

    #[test]
    fn cat_picks_up_paint_droplet() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![paint_drop(100.0, 100.0, Primary::Green)];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(c.carrying, Some(Primary::Green));
        assert!(drops.is_empty(), "droplet removed from vec");
    }

    #[test]
    fn cat_ignores_pearl() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![pearl_drop(100.0, 100.0)];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(c.carrying, None, "cat should not pick up pearls");
        assert_eq!(drops.len(), 1, "pearl stays in vec");
    }

    #[test]
    fn cat_carrying_ignores_more_drops() {
        let mut c = Cat { x: 100.0, y: 100.0, carrying: Some(Primary::Red), active: true };
        let mut drops = vec![paint_drop(100.0, 100.0, Primary::Green)];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(c.carrying, Some(Primary::Red), "keeps original carrying");
    }

    #[test]
    fn cat_picks_up_red_droplet() {
        let mut c = cat_at(50.0, 80.0);
        let mut drops = vec![paint_drop(50.0, 80.0, Primary::Red)];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(c.carrying, Some(Primary::Red));
    }

    #[test]
    fn cat_picks_up_blue_droplet() {
        let mut c = cat_at(50.0, 80.0);
        let mut drops = vec![paint_drop(50.0, 80.0, Primary::Blue)];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 1000.0, y: 100.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(c.carrying, Some(Primary::Blue));
    }

    // --- cauldron delivery ---

    #[test]
    fn cat_delivers_to_cauldron() {
        let mut c = Cat { x: 50.0, y: 160.0, carrying: Some(Primary::Green), active: true };
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 60.0, y: 160.0 }]; // dist 10 < 20
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(cauldrons.green, 1);
        assert_eq!(c.carrying, None, "carrying cleared after delivery");
    }

    #[test]
    fn cat_no_delivery_without_carrying() {
        let mut c = cat_at(50.0, 160.0);
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 55.0, y: 160.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(cauldrons.red, 0);
        assert_eq!(cauldrons.green, 0);
        assert_eq!(cauldrons.blue, 0);
    }

    #[test]
    fn cat_no_delivery_outside_radius() {
        let mut c = Cat { x: 50.0, y: 160.0, carrying: Some(Primary::Blue), active: true };
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [CauldronPos { x: 100.0, y: 160.0 }]; // dist 50 > 20
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(cauldrons.blue, 0, "too far to deliver");
        assert_eq!(c.carrying, Some(Primary::Blue), "still carrying");
    }

    #[test]
    fn cat_delivers_to_nearest_cauldron() {
        let mut c = Cat { x: 50.0, y: 160.0, carrying: Some(Primary::Red), active: true };
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        let positions = [
            CauldronPos { x: 60.0, y: 160.0 },  // dist 10
            CauldronPos { x: 65.0, y: 160.0 },  // dist 15
        ];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(cauldrons.red, 1, "delivered to nearest");
        assert_eq!(c.carrying, None);
    }

    #[test]
    fn cat_delivery_overflow_keeps_carrying() {
        let mut c = Cat { x: 50.0, y: 160.0, carrying: Some(Primary::Red), active: true };
        let mut drops = vec![];
        let mut cauldrons = Cauldrons::new();
        cauldrons.red = paint::MAX_PAINT; // full
        let positions = [CauldronPos { x: 55.0, y: 160.0 }];
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(cauldrons.red, paint::MAX_PAINT, "unchanged");
        assert_eq!(c.carrying, Some(Primary::Red), "cat keeps carrying");
    }

    // --- pickup + deliver round-trip ---

    #[test]
    fn cat_pickup_then_deliver() {
        let mut c = cat_at(100.0, 100.0);
        let mut drops = vec![paint_drop(100.0, 100.0, Primary::Green)];
        let mut cauldrons = Cauldrons::new();
        // Cauldron 21 px away (just outside 20 px delivery radius).
        // Frame 1: pickup only (dist 21 > 20).
        // Frames 2-3: move right → dist 19, 17 → delivers on frame 2.
        let positions = [CauldronPos { x: 121.0, y: 100.0 }];

        // Frame 1: pickup (cauldron outside delivery radius)
        step_cat(&mut c, &no_joy(), &mut drops, &mut cauldrons, &positions);
        assert_eq!(c.carrying, Some(Primary::Green));
        assert!(drops.is_empty());
        assert_eq!(cauldrons.green, 0, "not yet delivered");

        // Frame 2: move right → x=102, dist=19 ≤ 20 → delivers
        step_cat(&mut c, &joy(false, true, false, false), &mut drops, &mut cauldrons, &positions);
        assert_eq!(cauldrons.green, 1, "delivered after reaching cauldron");
        assert_eq!(c.carrying, None);
    }
}