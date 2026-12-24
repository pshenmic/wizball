//! Bullets, enemies, droplets, and pearls.
//!
//! Collision uses axis-aligned bounding boxes ([`Rect`] + [`overlap`]).
//! Enemy movement patterns are encoded from reference observation
//! (see `reference/measurements.md`).

use crate::paint::Primary;

// ---------------------------------------------------------------------------
// Collision
// ---------------------------------------------------------------------------

/// Axis-aligned bounding box (top-left origin, w/h are extents).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// AABB overlap test.  Touching edges do **not** overlap (strict `<`).
pub fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

// ---------------------------------------------------------------------------
// Bullet
// ---------------------------------------------------------------------------

/// Bullet speed in px/frame.
/// The original bullet is a 2×2 white dot; speed estimated from
/// reference frame-diff observation (not yet precisely measured).
pub const BULLET_SPEED: f32 = 4.0;

/// A fired bullet (2×2 px white dot).
#[derive(Clone, Copy, Debug)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
    /// Horizontal velocity (px/frame).  Sign = direction.
    pub vx: f32,
}

/// Fire a bullet from the ball's centre in direction `dir` (+1 right, −1 left).
///
/// The caller handles fire-press edge detection (one shot per press edge);
/// this function simply spawns the bullet.
pub fn fire_bullet(bullets: &mut Vec<Bullet>, ball: &crate::physics::Ball, dir: f32) {
    let bx = if dir >= 0.0 { ball.x + 10.0 } else { ball.x - 10.0 };
    let by = ball.y - 9.5; // ball centre y (ball.y is bottom edge, sprite 19 tall)
    bullets.push(Bullet {
        x: bx,
        y: by,
        vx: dir * BULLET_SPEED,
    });
}

/// Step a bullet one frame.  Returns `true` if still alive (on-screen).
pub fn step_bullet(b: &mut Bullet) -> bool {
    b.x += b.vx;
    b.x >= -4.0 && b.x <= 1010.0 // level width + margin
}

// ---------------------------------------------------------------------------
// Enemy
// ---------------------------------------------------------------------------

/// Level-1 enemy types (from `reference/sprite_checklist.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnemyKind {
    /// Ring-planet enemy, 38×24.  Drifts horizontally with vertical bob.
    Planet,
    /// Obstacle rocket, 20×30.  Moves horizontally at a faster rate.
    Rocket,
}

impl EnemyKind {
    /// Sprite name in the atlas.
    pub fn sprite_name(&self) -> &'static str {
        match self {
            EnemyKind::Planet => "enemy_planet",
            EnemyKind::Rocket => "rocket",
        }
    }

    /// Sprite dimensions `[w, h]`.
    pub fn size(&self) -> [f32; 2] {
        match self {
            EnemyKind::Planet => [38.0, 24.0],
            EnemyKind::Rocket => [20.0, 30.0],
        }
    }

    /// Score value when destroyed.
    ///
    /// Per-type table (initial estimates — refine from reference):
    ///   Planet: 100, Rocket: 200.
    pub fn points(&self) -> u16 {
        match self {
            EnemyKind::Planet => 100,
            EnemyKind::Rocket => 200,
        }
    }
}

/// An enemy instance.
#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    /// World-x of enemy centre.
    pub x: f32,
    /// World-y of enemy centre.
    pub y: f32,
    /// Frame counter since spawn (used for movement patterns).
    pub t: u32,
    pub alive: bool,
}

/// Planet movement: drift right at 0.5 px/frame, vertical bob
/// (sine-driven, ~0.3 px/frame rate, 120-frame period).
const PLANET_DRIFT: f32 = 0.5;
const PLANET_BOB_PERIOD: f32 = 120.0;

/// Rocket movement: drift right at 1.5 px/frame (no vertical bob).
const ROCKET_DRIFT: f32 = 1.5;

/// Advance an enemy by one 50 Hz frame.
pub fn step_enemy(e: &mut Enemy) {
    if !e.alive {
        return;
    }
    match e.kind {
        EnemyKind::Planet => {
            e.x += PLANET_DRIFT;
            // Sine bob: use a triangular approximation for determinism
            let phase = (e.t as f32 / PLANET_BOB_PERIOD) * 2.0 * std::f32::consts::PI;
            e.y += phase.sin() * 0.3; // gentle vertical oscillation
        }
        EnemyKind::Rocket => {
            e.x += ROCKET_DRIFT;
        }
    }
    e.t += 1;
}

// ---------------------------------------------------------------------------
// Droplet / Pearl
// ---------------------------------------------------------------------------

/// What a droplet is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropKind {
    /// Paint droplet (collected by Catellite, Task 9).
    Paint(Primary),
    /// Pearl (score pickup: 100 points).
    Pearl,
}

/// Gravity for falling droplets (px/frame²).
const DROP_GRAVITY: f32 = 0.15;

/// A droplet or pearl.
#[derive(Clone, Copy, Debug)]
pub struct Droplet {
    pub kind: DropKind,
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub grounded: bool,
}

/// Step a droplet one frame: fall by gravity, rest on ground.
///
/// `ground` = the ground-y at the droplet's current x (from `levels::ground_y`).
/// The droplet never goes below ground.
pub fn step_droplet(d: &mut Droplet, ground: f32) {
    if d.grounded {
        return;
    }
    d.vy += DROP_GRAVITY;
    d.y += d.vy;
    if d.y >= ground {
        d.y = ground;
        d.vy = 0.0;
        d.grounded = true;
    }
}

/// Spawn drops when an enemy is destroyed.
///
/// Each enemy kind has a primary paint colour:
///   - Planet → Green
///   - Rocket → Blue
///
/// A pearl accompanies the paint drop (30 % chance — initial estimate,
/// refine from reference).
pub fn spawn_drops(drops: &mut Vec<Droplet>, e: &Enemy) {
    let paint = match e.kind {
        EnemyKind::Planet => Primary::Green,
        EnemyKind::Rocket => Primary::Blue,
    };
    drops.push(Droplet {
        kind: DropKind::Paint(paint),
        x: e.x,
        y: e.y,
        vy: 0.0,
        grounded: false,
    });
    // Pearl: simple deterministic check on frame counter
    if e.t.is_multiple_of(3) {
        drops.push(Droplet {
            kind: DropKind::Pearl,
            x: e.x + 5.0,
            y: e.y,
            vy: 0.0,
            grounded: false,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::Ball;

    // --- Rect / overlap ---

    #[test]
    fn overlap_touching_edges() {
        let a = Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        let b = Rect { x: 10.0, y: 0.0, w: 10.0, h: 10.0 };
        assert!(!overlap(&a, &b), "touching edges should NOT overlap");
        assert!(!overlap(&b, &a));
    }

    #[test]
    fn overlap_contained() {
        let outer = Rect { x: 0.0, y: 0.0, w: 20.0, h: 20.0 };
        let inner = Rect { x: 5.0, y: 5.0, w: 5.0, h: 5.0 };
        assert!(overlap(&outer, &inner));
        assert!(overlap(&inner, &outer));
    }

    #[test]
    fn overlap_disjoint() {
        let a = Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        let b = Rect { x: 20.0, y: 20.0, w: 10.0, h: 10.0 };
        assert!(!overlap(&a, &b));
    }

    #[test]
    fn overlap_partial() {
        let a = Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        let b = Rect { x: 5.0, y: 5.0, w: 10.0, h: 10.0 };
        assert!(overlap(&a, &b));
    }

    // --- Bullet ---

    #[test]
    fn fire_bullet_right() {
        let ball = Ball { x: 100.0, y: 163.0, vx: 0.0, vy: 0.0, spin: 0.0, air_frames: 0 };
        let mut bullets = Vec::new();
        fire_bullet(&mut bullets, &ball, 1.0);
        assert_eq!(bullets.len(), 1);
        assert!(bullets[0].vx > 0.0, "vx should be positive (right)");
        assert!((bullets[0].vx - BULLET_SPEED).abs() < 0.01);
        // Spawn at ball centre + half-width
        assert!((bullets[0].x - 110.0).abs() < 0.01, "x should be ball.x + 10");
    }

    #[test]
    fn fire_bullet_left() {
        let ball = Ball { x: 100.0, y: 163.0, vx: 0.0, vy: 0.0, spin: 0.0, air_frames: 0 };
        let mut bullets = Vec::new();
        fire_bullet(&mut bullets, &ball, -1.0);
        assert_eq!(bullets.len(), 1);
        assert!(bullets[0].vx < 0.0, "vx should be negative (left)");
        assert!((bullets[0].vx + BULLET_SPEED).abs() < 0.01);
        assert!((bullets[0].x - 90.0).abs() < 0.01, "x should be ball.x - 10");
    }

    #[test]
    fn step_bullet_moves() {
        let mut b = Bullet { x: 100.0, y: 50.0, vx: 4.0 };
        assert!(step_bullet(&mut b));
        assert!((b.x - 104.0).abs() < 0.01);
    }

    #[test]
    fn step_bullet_dies_off_screen() {
        let mut b = Bullet { x: 1008.0, y: 50.0, vx: 4.0 };
        // 1008 + 4 = 1012 > 1010 → dead
        assert!(!step_bullet(&mut b));
    }

    #[test]
    fn step_bullet_alive_on_screen() {
        let mut b = Bullet { x: 500.0, y: 50.0, vx: 4.0 };
        assert!(step_bullet(&mut b)); // 504, well within bounds
        assert!((b.x - 504.0).abs() < 0.01);
    }

    // --- Enemy ---

    #[test]
    fn enemy_kind_points() {
        assert_eq!(EnemyKind::Planet.points(), 100);
        assert_eq!(EnemyKind::Rocket.points(), 200);
    }

    #[test]
    fn enemy_kind_sprite_name() {
        assert_eq!(EnemyKind::Planet.sprite_name(), "enemy_planet");
        assert_eq!(EnemyKind::Rocket.sprite_name(), "rocket");
    }

    #[test]
    fn enemy_kind_size() {
        assert_eq!(EnemyKind::Planet.size(), [38.0, 24.0]);
        assert_eq!(EnemyKind::Rocket.size(), [20.0, 30.0]);
    }

    #[test]
    fn step_enemy_planet_drifts_right() {
        let mut e = Enemy {
            kind: EnemyKind::Planet,
            x: 100.0,
            y: 50.0,
            t: 0,
            alive: true,
        };
        let x0 = e.x;
        for _ in 0..10 {
            step_enemy(&mut e);
        }
        assert!(e.x > x0, "planet should drift right");
        assert!((e.x - x0 - 5.0).abs() < 0.01, "10 frames × 0.5 = 5 px");
        assert_eq!(e.t, 10);
    }

    #[test]
    fn step_enemy_rocket_drifts_right() {
        let mut e = Enemy {
            kind: EnemyKind::Rocket,
            x: 100.0,
            y: 50.0,
            t: 0,
            alive: true,
        };
        let x0 = e.x;
        for _ in 0..10 {
            step_enemy(&mut e);
        }
        assert!(e.x > x0, "rocket should drift right");
        assert!((e.x - x0 - 15.0).abs() < 0.01, "10 frames × 1.5 = 15 px");
    }

    #[test]
    fn step_enemy_dead_doesnt_move() {
        let mut e = Enemy {
            kind: EnemyKind::Planet,
            x: 100.0,
            y: 50.0,
            t: 0,
            alive: false,
        };
        step_enemy(&mut e);
        assert_eq!(e.x, 100.0, "dead enemy should not move");
        assert_eq!(e.t, 0, "dead enemy frame counter unchanged");
    }

    // --- Droplet ---

    #[test]
    fn droplet_falls() {
        let mut d = Droplet {
            kind: DropKind::Paint(Primary::Green),
            x: 100.0,
            y: 50.0,
            vy: 0.0,
            grounded: false,
        };
        step_droplet(&mut d, 163.0);
        assert!(d.y > 50.0, "should fall");
        assert!(!d.grounded, "should not be grounded yet");
    }

    #[test]
    fn droplet_rests_on_ground() {
        let mut d = Droplet {
            kind: DropKind::Paint(Primary::Green),
            x: 100.0,
            y: 162.0,
            vy: 0.0,
            grounded: false,
        };
        // Step until grounded
        for _ in 0..200 {
            step_droplet(&mut d, 163.0);
            if d.grounded {
                break;
            }
        }
        assert!(d.grounded, "should be grounded");
        assert_eq!(d.y, 163.0, "should rest at ground");
        assert_eq!(d.vy, 0.0, "vy should be zero when grounded");
    }

    #[test]
    fn droplet_grounded_stays() {
        let mut d = Droplet {
            kind: DropKind::Pearl,
            x: 100.0,
            y: 163.0,
            vy: 0.0,
            grounded: true,
        };
        step_droplet(&mut d, 163.0);
        assert_eq!(d.y, 163.0, "grounded droplet should not move");
    }

    #[test]
    fn droplet_on_slope_uses_ground_y() {
        // Simulate a sloped ground: ground_y returns different values
        // based on x.  We just test that step_droplet respects the
        // ground parameter.
        let mut d = Droplet {
            kind: DropKind::Paint(Primary::Red),
            x: 100.0,
            y: 50.0,
            vy: 0.0,
            grounded: false,
        };
        // Ground at y=100 (higher than 163)
        for _ in 0..200 {
            step_droplet(&mut d, 100.0);
            if d.grounded {
                break;
            }
        }
        assert!(d.grounded);
        assert_eq!(d.y, 100.0, "should rest at the provided ground level");
    }

    // --- spawn_drops ---

    #[test]
    fn spawn_drops_planet_gives_green() {
        let e = Enemy {
            kind: EnemyKind::Planet,
            x: 200.0,
            y: 100.0,
            t: 0,
            alive: false,
        };
        let mut drops = Vec::new();
        spawn_drops(&mut drops, &e);
        assert!(!drops.is_empty());
        assert_eq!(drops[0].kind, DropKind::Paint(Primary::Green));
        assert!((drops[0].x - 200.0).abs() < 0.01);
        assert!((drops[0].y - 100.0).abs() < 0.01);
    }

    #[test]
    fn spawn_drops_rocket_gives_blue() {
        let e = Enemy {
            kind: EnemyKind::Rocket,
            x: 300.0,
            y: 80.0,
            t: 0,
            alive: false,
        };
        let mut drops = Vec::new();
        spawn_drops(&mut drops, &e);
        assert!(!drops.is_empty());
        assert_eq!(drops[0].kind, DropKind::Paint(Primary::Blue));
    }

    #[test]
    fn spawn_drops_pearl_chance() {
        // t=0: 0 % 3 == 0 → pearl spawns
        let e = Enemy {
            kind: EnemyKind::Planet,
            x: 200.0,
            y: 100.0,
            t: 0,
            alive: false,
        };
        let mut drops = Vec::new();
        spawn_drops(&mut drops, &e);
        assert_eq!(drops.len(), 2, "t=0 should spawn paint + pearl");
        assert_eq!(drops[1].kind, DropKind::Pearl);

        // t=1: 1 % 3 == 1 → no pearl
        let e2 = Enemy {
            kind: EnemyKind::Planet,
            x: 200.0,
            y: 100.0,
            t: 1,
            alive: false,
        };
        let mut drops2 = Vec::new();
        spawn_drops(&mut drops2, &e2);
        assert_eq!(drops2.len(), 1, "t=1 should spawn paint only");
    }
}