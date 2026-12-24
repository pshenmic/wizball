mod assets;
mod input;
mod levels;
mod palette;
mod physics;
mod spr_rects;
mod video;

use macroquad::prelude::*;
use video::{Frame, SCREEN_H, SCREEN_W};

fn window_conf() -> Conf {
    Conf {
        window_title: "Wizball".to_owned(),
        window_width: 960,
        window_height: 600,
        high_dpi: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let atlas_mode = args.iter().any(|a| a == "--atlas");
    let screenshot_path = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .cloned();

    assets::init().await;

    let frame = Frame::new();
    let mut acc = 0.0;
    let mut shot_done = screenshot_path.is_none();
    let mut ball = physics::Ball::grounded(160.0);
    const ARENA_GROUND: f32 = physics::GROUND_REST_Y;
    loop {
        acc += get_frame_time().min(0.25);
        while acc >= 1.0 / 50.0 {
            let joy = input::read_p1();
            physics::step_ball(&mut ball, joy, ARENA_GROUND);
            acc -= 1.0 / 50.0;
        }

        if atlas_mode {
            draw_atlas(&frame);
        } else {
            // Temporary physics arena: flat ground, bouncing wizball
            frame.begin();
            clear_background(palette::C64[palette::BLACK]);
            // Ground band
            draw_rectangle(
                0.0,
                ARENA_GROUND - 1.0,
                SCREEN_W as f32,
                (SCREEN_H as f32 - ARENA_GROUND) + 1.0,
                palette::C64[palette::LIGHT_GREY],
            );
            // Ball: draw_center at (ball.x, ball.y - 9.5) since y is bottom
            let spr = assets::sprites();
            let ball_name = if ball.on_ground() { "wizball_squash" } else { "wizball_0" };
            let cy = ball.y - 9.5;
            spr.draw_center(ball_name, ball.x, cy);
            // HUD debug text
            assets::draw_text(
                &format!("{:.0} {:.1} {:.2}", ball.x, ball.y, ball.spin),
                2.0,
                2.0,
                WHITE,
            );
            frame.present();
        }

        // One-shot screenshot: read the render target after first present
        if !shot_done {
            if let Some(ref path) = screenshot_path {
                let img = frame.texture().get_texture_data();
                img.export_png(path);
                eprintln!("screenshot saved to {path}");
                shot_done = true;
            }
        }

        next_frame().await;
    }
}

/// Atlas viewer: draws every sprite and font glyph at 4× scale on the
/// 320×200 offscreen frame so you can visually verify the trace.
fn draw_atlas(frame: &Frame) {
    frame.begin();
    clear_background(palette::C64[palette::BLACK]);

    let spr = assets::sprites();
    let fnt = assets::font();

    // Draw sprites with labels
    let mut y = 2.0;
    for &(name, [sx, sy, sw, sh]) in spr_rects::SPR_RECTS.iter() {
        draw_texture_ex(
            &spr.tex,
            2.0,
            y,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(sx, sy, sw, sh)),
                dest_size: Some(vec2(sw * 4.0, sh * 4.0)),
                ..Default::default()
            },
        );
        assets::draw_text(name, 2.0 + sw * 4.0 + 4.0, y + sh * 2.0 - 4.0, WHITE);
        y += sh * 4.0 + 4.0;
        if y > SCREEN_H as f32 - 20.0 {
            break;
        }
    }

    // Draw font glyphs in a grid, bottom half
    let font_y_start = (SCREEN_H as f32 / 2.0).max(100.0);
    for (i, &(_, [gx, gy, gw, gh])) in spr_rects::FONT_RECTS.iter().enumerate() {
        let col = i % 16;
        let row = i / 16;
        let dx = col as f32 * 8.0;
        let dy = font_y_start + row as f32 * 8.0;
        if dy + 8.0 > SCREEN_H as f32 {
            break;
        }
        draw_texture_ex(
            &fnt.tex,
            dx,
            dy,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(gx, gy, gw, gh)),
                ..Default::default()
            },
        );
    }

    frame.present();
}