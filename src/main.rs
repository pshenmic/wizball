mod levels;
mod palette;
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
    let frame = Frame::new();
    let mut acc = 0.0;
    loop {
        acc += get_frame_time().min(0.25);
        while acc >= 1.0 / 50.0 {
            // simulation step goes here in Task 11
            acc -= 1.0 / 50.0;
        }
        // render: 16-color bar test pattern, one 20px bar per palette entry
        frame.begin();
        clear_background(palette::C64[palette::BLACK]);
        let bar_w = (SCREEN_W / 16) as f32;
        for (i, color) in palette::C64.iter().enumerate() {
            draw_rectangle(i as f32 * bar_w, 0.0, bar_w, SCREEN_H as f32, *color);
        }
        frame.present();
        next_frame().await;
    }
}