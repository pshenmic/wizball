//! Level scrolling camera and terrain rendering.
//!
//! The ball stays screen-centred (cx≈159.5) and the world scrolls.
//! Camera dead-zone: the ball is allowed to move within a central band
//! before the camera starts following.  From reference: the ball sits at
//! cx≈159.5 (centre of 320) and stays there while drifting — the dead-zone
//! is effectively zero-width for the ball itself, but the camera needs
//! clamping to level bounds.

use crate::levels::{self, LevelData};
use crate::video::{SCREEN_H, SCREEN_W};
use macroquad::prelude::*;

/// BMP-to-visible y offset: VICE screenshots are 384×272 with the visible
/// 320×200 area starting at y=36.
const BMP_VISIBLE_Y: u32 = 36;

/// Camera state for horizontal scrolling.
#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Left edge of the visible window in world-x.
    pub x: f32,
}

/// Dead-zone half-width: the ball may move this far from centre before
/// the camera starts following.  Wizball keeps the ball at screen centre,
/// so the dead-zone is effectively 0 — but we use a small buffer to avoid
/// jitter at the clamp edges.
const DEAD_ZONE_HALF: f32 = 0.0;

/// Follow the ball: keep it within the dead-zone, clamp camera to level
/// bounds `[0, level_width - SCREEN_W]`.
pub fn follow(cam: &mut Camera, ball_x: f32, level_width: u32) {
    let max_cam = (level_width as f32 - SCREEN_W as f32).max(0.0);

    if level_width <= SCREEN_W {
        cam.x = 0.0;
        return;
    }

    // Ball's screen position = ball_x - cam.x
    // We want ball_x - cam.x to stay near SCREEN_W/2 + DEAD_ZONE_HALF
    let screen_cx = SCREEN_W as f32 / 2.0;
    let ball_screen = ball_x - cam.x;

    if ball_screen < screen_cx - DEAD_ZONE_HALF {
        cam.x = ball_x - (screen_cx - DEAD_ZONE_HALF);
    } else if ball_screen > screen_cx + DEAD_ZONE_HALF {
        cam.x = ball_x - (screen_cx + DEAD_ZONE_HALF);
    }

    cam.x = cam.x.clamp(0.0, max_cam);
}

/// Render the terrain strip, offset by the camera.
///
/// The terrain PNG is the full VICE BMP height (272 px); we crop to the
/// visible 200 rows by using source rect y = BMP_VISIBLE_Y.
///
/// If the camera x doesn't align to a pixel boundary the strip is drawn
/// once (macroquad handles sub-pixel sampling).  For two-call wrapping
/// (when cam.x + SCREEN_W > width_px), a second draw fills the right gap.
pub fn draw_terrain(tex: &Texture2D, cam_x: f32, level: &LevelData) {
    let strip_w = level.width_px as f32;
    let visible_h = SCREEN_H as f32;

    // Source rect: the visible portion of the strip
    let src_x = cam_x.max(0.0);
    let src_w = (strip_w - src_x).min(SCREEN_W as f32);

    if src_w > 0.0 {
        draw_texture_ex(
            tex,
            src_x - cam_x, // screen x
            0.0,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(
                    src_x,
                    BMP_VISIBLE_Y as f32,
                    src_w,
                    visible_h,
                )),
                ..Default::default()
            },
        );
    }

    // Wrap: if the strip ends before filling the screen, draw the left
    // portion on the right side.
    let drawn = src_x - cam_x + src_w;
    if drawn < SCREEN_W as f32 {
        let gap = SCREEN_W as f32 - drawn;
        let wrap_w = gap.min(strip_w);
        if wrap_w > 0.0 {
            draw_texture_ex(
                tex,
                drawn,
                0.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(0.0, BMP_VISIBLE_Y as f32, wrap_w, visible_h)),
                    ..Default::default()
                },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cam_at(x: f32) -> Camera {
        Camera { x }
    }

    #[test]
    fn ball_centered_cam_unchanged() {
        let mut cam = cam_at(0.0);
        // Level width 1000, ball at screen center = 160
        follow(&mut cam, 160.0, 1000);
        assert_eq!(cam.x, 0.0, "ball at centre, cam should stay at 0");
    }

    #[test]
    fn ball_past_deadzone_right_cam_follows() {
        let mut cam = cam_at(0.0);
        // Ball at x=200, screen cx=160, dead-zone half=0
        // Ball screen pos = 200 - 0 = 200 > 160 → cam moves
        follow(&mut cam, 200.0, 1000);
        assert!(
            (cam.x - 40.0).abs() < 0.01,
            "cam should be 40, got {}",
            cam.x
        );
        // Ball screen pos should now be 200 - 40 = 160 = centre
        assert!((200.0 - cam.x - 160.0).abs() < 0.01);
    }

    #[test]
    fn ball_past_deadzone_left_cam_follows() {
        let mut cam = cam_at(100.0);
        // Ball at x=100, screen pos = 100 - 100 = 0 < 160
        follow(&mut cam, 100.0, 1000);
        assert!(
            (cam.x - (-60.0)).abs() < 0.01 || cam.x < 0.01,
            "cam should be clamped to 0 (ball at left edge), got {}",
            cam.x
        );
    }

    #[test]
    fn cam_never_below_zero() {
        let mut cam = cam_at(50.0);
        // Ball at x=10, way left of centre
        follow(&mut cam, 10.0, 1000);
        assert!(cam.x >= 0.0, "cam should be >= 0, got {}", cam.x);
    }

    #[test]
    fn cam_never_above_width_minus_screen() {
        let mut cam = cam_at(0.0);
        // Ball at x=990, level width=1000
        follow(&mut cam, 990.0, 1000);
        let max_cam = 1000.0 - SCREEN_W as f32; // 680
        assert!(
            cam.x <= max_cam + 0.01,
            "cam should be <= {max_cam}, got {}",
            cam.x
        );
    }

    #[test]
    fn narrow_level_cam_zero() {
        let mut cam = cam_at(50.0);
        follow(&mut cam, 160.0, 300); // 300 < 320
        assert_eq!(cam.x, 0.0, "level narrower than screen → cam 0");
    }

    #[test]
    fn exact_level_width_cam_at_max() {
        let mut cam = cam_at(0.0);
        follow(&mut cam, 160.0, 320); // exactly 320
        // max_cam = 0, so cam stays at 0
        assert_eq!(cam.x, 0.0);
    }
}