//! Wizball bounce/spin physics — one 50 Hz frame step.
//!
//! All constants derived from `reference/measurements.md`:
//!   - Bounce period: 128 frames (2.556 s)
//!   - Apex height: 121 px (bottom-edge rise)
//!   - Drift at full spin: 2 px/frame
//!   - Spin buildup: ~75 frames to full spin
//!   - Ground baseline: y=163 (ball bottom at rest), floor y=164

use crate::input::Joystick;

// ---------------------------------------------------------------------------
// Physics constants (derived from measurements.md)
// ---------------------------------------------------------------------------

/// Gravity in px/frame².
/// Derived from semi-implicit Euler: apex 121 px = 2016 × GRAVITY.
/// (2016 = sum of 1..63, the rise frames after the bounce frame.)
pub const GRAVITY: f32 = 121.0 / 2016.0; // ≈ 0.06002

/// Initial upward velocity at bounce (px/frame).
/// Derived: BOUNCE_VY = -64 × GRAVITY (vy reaches 0 after 64 frames of
/// gravity accumulation, giving a 128-frame ground-to-ground period).
pub const BOUNCE_VY: f32 = -64.0 * GRAVITY; // ≈ -3.841

/// Spin acceleration per frame when a direction is held.
/// Spin ramps from 0 → SPIN_MAX over ~75 frames.
pub const SPIN_ACCEL: f32 = 1.0 / 75.0; // ≈ 0.01333

/// Maximum spin (normalized 0..1).
pub const SPIN_MAX: f32 = 1.0;

/// Horizontal drift per unit spin (px/frame).
/// At full spin (1.0) the ball drifts 2 px/frame.
pub const DRIFT_PER_SPIN: f32 = 2.0;

/// Maximum horizontal velocity (px/frame).
/// Clamps drift so spin overshoot never exceeds measured rate.
pub const MAX_VX: f32 = 2.0;

/// Ball bottom-y when resting on the canonical ground.
pub const GROUND_REST_Y: f32 = 163.0;

/// Bounce period in frames (for test assertions).
pub const BOUNCE_PERIOD: u32 = 128;

// ---------------------------------------------------------------------------
// Ball state
// ---------------------------------------------------------------------------

/// Wizball physics state.
///
/// `x` = world-x of ball center.
/// `y` = world-y of ball bottom edge (ground contact when y >= ground).
/// `vx` = horizontal velocity (px/frame).
/// `vy` = vertical velocity (px/frame, negative = upward).
/// `spin` = normalized spin 0..1 (direction encoded in sign of vx from drift).
/// `air_frames` = frames since last ground contact (for test/squash logic).
#[derive(Clone, Copy, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub spin: f32,
    pub air_frames: u32,
}

impl Ball {
    /// Create a ball resting on the ground at world-x `x`.
    pub fn grounded(x: f32) -> Self {
        Self {
            x,
            y: GROUND_REST_Y,
            vx: 0.0,
            vy: 0.0,
            spin: 0.0,
            air_frames: 0,
        }
    }

    /// Whether the ball is on the ground (for rendering squash frame).
    pub fn on_ground(&self) -> bool {
        self.air_frames == 0
    }
}

// ---------------------------------------------------------------------------
// Step function
// ---------------------------------------------------------------------------

/// Advance ball physics by one 50 Hz frame.
///
/// `ground` = the ground-y for the ball's current x (from `levels::ground_y`).
/// The ball bounces automatically on ground contact — no input needed.
///
/// Horizontal motion: left/right input changes spin; spin drives drift.
/// Spin is **signed**: positive = rightward, negative = leftward.
/// Opposing directions (left+right) cancel → no spin change.
/// X-clamping to level bounds is the caller's job.
pub fn step_ball(b: &mut Ball, joy: Joystick, ground: f32) {
    // --- Spin from input (signed: + = right, − = left) ---
    let dir_right = joy.right && !joy.left;
    let dir_left = joy.left && !joy.right;

    if dir_right {
        b.spin = (b.spin + SPIN_ACCEL).min(SPIN_MAX);
    } else if dir_left {
        b.spin = (b.spin - SPIN_ACCEL).max(-SPIN_MAX);
    } else {
        // No input: spin decays toward zero
        if b.spin > 0.0 {
            b.spin = (b.spin - SPIN_ACCEL * 0.5).max(0.0);
        } else if b.spin < 0.0 {
            b.spin = (b.spin + SPIN_ACCEL * 0.5).min(0.0);
        }
    }

    // --- Drift ---
    b.vx = (b.spin * DRIFT_PER_SPIN).clamp(-MAX_VX, MAX_VX);

    // --- Vertical (semi-implicit Euler) ---
    b.vy += GRAVITY;
    b.y += b.vy;

    // --- Ground contact ---
    if b.y >= ground && b.vy >= 0.0 {
        b.y = ground;
        b.vy = BOUNCE_VY; // automatic bounce
        b.air_frames = 0;
    } else {
        b.air_frames += 1;
    }

    // --- Position integrate (horizontal) ---
    b.x += b.vx;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_input() -> Joystick {
        Joystick::default()
    }

    fn right() -> Joystick {
        Joystick { right: true, ..Default::default() }
    }

    fn left() -> Joystick {
        Joystick { left: true, ..Default::default() }
    }

    fn both() -> Joystick {
        Joystick { left: true, right: true, ..Default::default() }
    }

    const GROUND: f32 = GROUND_REST_Y;

    #[test]
    fn ball_at_ground_bounces_on_first_step() {
        let mut b = Ball::grounded(160.0);
        b.y = GROUND;
        b.vy = 0.0;
        step_ball(&mut b, no_input(), GROUND);
        // After one step: vy += GRAVITY → vy > 0, y += vy → y > GROUND,
        // ground contact → snap y, vy = BOUNCE_VY
        assert_eq!(b.y, GROUND, "ball should snap to ground");
        assert!(
            (b.vy - BOUNCE_VY).abs() < 1e-6,
            "vy should be BOUNCE_VY after bounce, got {}",
            b.vy
        );
        assert_eq!(b.air_frames, 0, "air_frames reset on ground contact");
    }

    #[test]
    fn bounce_period_128_frames() {
        let mut b = Ball::grounded(160.0);
        b.y = GROUND;
        b.vy = 0.0;

        let mut ground_contacts: Vec<u32> = Vec::new();
        for frame in 0..200u32 {
            step_ball(&mut b, no_input(), GROUND);
            if b.y == GROUND && b.air_frames == 0 {
                ground_contacts.push(frame);
            }
        }

        // First contact at frame 0 (initial), next should be at frame 128
        assert!(
            ground_contacts.len() >= 2,
            "need at least 2 contacts, got {:?}",
            ground_contacts
        );
        let period = ground_contacts[1] - ground_contacts[0];
        assert!(
            (period as i64 - BOUNCE_PERIOD as i64).abs() <= 1,
            "bounce period should be 128±1, got {period}"
        );
    }

    #[test]
    fn apex_height_121_px() {
        let mut b = Ball::grounded(160.0);
        b.y = GROUND;
        b.vy = 0.0;

        let mut min_y = f32::MAX;
        for _ in 0..64 {
            step_ball(&mut b, no_input(), GROUND);
            if b.y < min_y {
                min_y = b.y;
            }
        }

        let rise = GROUND - min_y;
        assert!(
            (rise - 121.0).abs() <= 2.0,
            "apex rise should be 121±2 px, got {rise:.1}"
        );
    }

    #[test]
    fn holding_right_produces_drift() {
        let mut b = Ball::grounded(160.0);
        let start_x = b.x;

        for _ in 0..50 {
            step_ball(&mut b, right(), GROUND);
        }

        assert!(b.x > start_x, "ball should drift right, x={}", b.x);
        assert!(b.spin > 0.0, "spin should be positive, got {}", b.spin);
        assert!(b.vx <= MAX_VX, "vx should not exceed MAX_VX");
    }

    #[test]
    fn spin_reaches_max_in_75_frames() {
        let mut b = Ball::grounded(160.0);
        for _ in 0..75 {
            step_ball(&mut b, right(), GROUND);
        }
        assert!(
            (b.spin - SPIN_MAX).abs() < 1e-4,
            "spin should reach +SPIN_MAX after 75 frames, got {}",
            b.spin
        );
    }

    #[test]
    fn opposing_directions_cancel_spin() {
        let mut b = Ball::grounded(160.0);
        // Build up spin
        for _ in 0..50 {
            step_ball(&mut b, right(), GROUND);
        }
        let spin_before = b.spin;
        // Now hold both left+right → neutral, spin should decay
        for _ in 0..10 {
            step_ball(&mut b, both(), GROUND);
        }
        assert!(
            b.spin <= spin_before,
            "spin should not increase with opposing input, was {spin_before}, now {}",
            b.spin
        );
    }

    #[test]
    fn full_spin_drift_is_2_px_per_frame() {
        let mut b = Ball::grounded(160.0);
        // Spin up
        for _ in 0..75 {
            step_ball(&mut b, right(), GROUND);
        }
        // Measure drift over 10 frames
        let x_start = b.x;
        for _ in 0..10 {
            step_ball(&mut b, right(), GROUND);
        }
        let drift = (b.x - x_start) / 10.0;
        assert!(
            (drift - 2.0).abs() < 0.1,
            "drift at full spin should be ~2 px/frame, got {drift:.2}"
        );
    }
}