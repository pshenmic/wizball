//! 320x200 offscreen frame, integer-scaled and letterboxed into the window.

use macroquad::prelude::*;

pub const SCREEN_W: u32 = 320;
pub const SCREEN_H: u32 = 200;

/// Largest integer scale that fits the screen, never below 1, with the
/// leftover space split evenly as letterbox offsets (clamped >= 0).
pub fn fit_scale(sw: f32, sh: f32) -> (u32, f32, f32) {
    let scale = (sw / SCREEN_W as f32)
        .min(sh / SCREEN_H as f32)
        .floor()
        .max(1.0) as u32;
    let offset_x = ((sw - SCREEN_W as f32 * scale as f32) / 2.0).max(0.0);
    let offset_y = ((sh - SCREEN_H as f32 * scale as f32) / 2.0).max(0.0);
    (scale, offset_x, offset_y)
}

/// Owns the 320x200 render target and the camera that draws into it.
pub struct Frame {
    target: RenderTarget,
    camera: Camera2D,
}

impl Frame {
    pub fn new() -> Self {
        let target = render_target(SCREEN_W, SCREEN_H);
        target.texture.set_filter(FilterMode::Nearest);
        let mut camera =
            Camera2D::from_display_rect(Rect::new(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32));
        camera.render_target = Some(target.clone());
        Self { target, camera }
    }

    /// Route subsequent draw calls into the 320x200 offscreen frame.
    pub fn begin(&self) {
        set_camera(&self.camera);
    }

    /// Access the offscreen render target texture (for screenshot / debug).
    pub fn texture(&self) -> &Texture2D {
        &self.target.texture
    }

    /// Blit the offscreen frame to the window, integer-scaled and letterboxed.
    pub fn present(&self) {
        set_default_camera();
        clear_background(BLACK);
        let (scale, offset_x, offset_y) = fit_scale(screen_width(), screen_height());
        draw_texture_ex(
            &self.target.texture,
            offset_x,
            offset_y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(
                    SCREEN_W as f32 * scale as f32,
                    SCREEN_H as f32 * scale as f32,
                )),
                ..Default::default()
            },
        );
    }
}

impl Default for Frame {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_scale_1920x1080() {
        assert_eq!(fit_scale(1920., 1080.), (5, 160., 40.));
    }

    #[test]
    fn fit_scale_exact_320x200() {
        assert_eq!(fit_scale(320., 200.), (1, 0., 0.));
    }

    #[test]
    fn fit_scale_never_below_one_and_offsets_clamped() {
        assert_eq!(fit_scale(100., 100.), (1, 0., 0.));
    }

    #[test]
    fn fit_scale_640x480() {
        assert_eq!(fit_scale(640., 480.), (2, 0., 40.));
    }
}