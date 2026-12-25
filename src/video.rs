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
    flip_x: bool,
    flip_y: bool,
}

impl Frame {
    pub fn new() -> Self {
        let target = render_target(SCREEN_W, SCREEN_H);
        target.texture.set_filter(FilterMode::Nearest);
        let mut camera =
            Camera2D::from_display_rect(Rect::new(0.0, 0.0, SCREEN_W as f32, SCREEN_H as f32));
        camera.render_target = Some(target.clone());
        let mut frame = Self {
            target,
            camera,
            flip_x: false,
            flip_y: false,
        };
        frame.detect_orientation();
        if frame.flip_x || frame.flip_y {
            eprintln!(
                "video: render target mirrored (flip_x={}, flip_y={})",
                frame.flip_x, frame.flip_y
            );
        }
        frame.apply_flip();
        frame
    }

    /// The present blit puts the RT texture's GL row 0 (the frame's bottom
    /// row) at the top of the destination, so the window shows the frame
    /// vertically flipped.  Pre-flip the stored content about the frame
    /// centre by negating the camera's y zoom — unless the driver already
    /// mirrors y in the RT, in which case its mirror cancels the inherent
    /// flip.  A driver x-mirror is cancelled by negating x.
    fn apply_flip(&mut self) {
        if self.flip_x {
            self.camera.zoom.x = -self.camera.zoom.x;
        }
        if !self.flip_y {
            self.camera.zoom.y = -self.camera.zoom.y;
        }
    }

    /// Some GL drivers store render-target contents mirrored.  Draw a known
    /// marker into the target and read it back to find out which axes are
    /// mirrored, so `apply_flip` can cancel them.  `WIZBALL_FLIP=x|y|xy|none`
    /// forces the flags (diagnostics / testing).
    fn detect_orientation(&mut self) {
        if let Ok(f) = std::env::var("WIZBALL_FLIP") {
            self.flip_x = f.contains('x');
            self.flip_y = f.contains('y');
            return;
        }
        set_camera(&self.camera);
        clear_background(BLACK);
        draw_rectangle(0.0, 0.0, 4.0, 4.0, WHITE);
        // Flush the batched draw into the target before reading it back.
        set_default_camera();
        let img = self.target.texture.get_texture_data();
        let (w, h) = (img.width as i64, img.height as i64);
        let (mut sx, mut sy, mut n) = (0i64, 0i64, 0i64);
        for y in 0..h {
            for x in 0..w {
                let c = img.get_pixel(x as u32, y as u32);
                if c.r > 0.78 && c.g > 0.78 && c.b > 0.78 {
                    sx += x;
                    sy += y;
                    n += 1;
                }
            }
        }
        if n > 0 {
            // Marker drawn at world (0,0) = frame top-left.  Readback row 0
            // is the GL *bottom* row, so an unmirrored driver reports the
            // marker near the last row; a small row index means the driver
            // stored the target y-mirrored.  x has no such convention.
            self.flip_x = sx / n > w / 2;
            self.flip_y = sy / n < h / 2;
        }
    }

    /// Route subsequent draw calls into the 320x200 offscreen frame.
    pub fn begin(&self) {
        set_camera(&self.camera);
    }

    /// Access the offscreen render target texture (for screenshot / debug).
    pub fn texture(&self) -> &Texture2D {
        &self.target.texture
    }

    /// Blit the frame texture with the current camera (no camera reset).
    pub fn blit(&self) {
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

    /// Blit the offscreen frame to the window, integer-scaled and letterboxed.
    pub fn present(&self) {
        set_default_camera();
        clear_background(BLACK);
        self.blit();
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