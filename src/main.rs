mod assets;
mod audio;
mod cat;
mod entities;
mod game;
mod hud;
mod input;
mod levels;
mod paint;
mod palette;
mod physics;
mod repaint;
mod scenes;
mod score;
mod scroll;
mod spr_rects;
mod video;

use macroquad::audio::{load_sound_from_bytes, play_sound, play_sound_once, PlaySoundParams, Sound};
use macroquad::prelude::*;
use video::Frame;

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

    // --- Audio ---
    let title_sound = {
        let pcm = audio::tunes::title();
        let wav = audio::wav_bytes(&pcm);
        load_sound_from_bytes(&wav).await.expect("title tune")
    };
    let game_sound = {
        let pcm = audio::tunes::game();
        let wav = audio::wav_bytes(&pcm);
        load_sound_from_bytes(&wav).await.expect("game tune")
    };
    let mut sfx: std::collections::HashMap<audio::SfxId, Sound> =
        std::collections::HashMap::new();
    for id in [
        audio::SfxId::Shoot,
        audio::SfxId::Hit,
        audio::SfxId::Collect,
        audio::SfxId::Death,
        audio::SfxId::PhaseComplete,
    ] {
        let pcm = audio::sfx_pcm(id);
        let wav = audio::wav_bytes(&pcm);
        sfx.insert(id, load_sound_from_bytes(&wav).await.expect("sfx"));
    }

    // Play title tune in a loop
    play_sound(&title_sound, PlaySoundParams { looped: true, volume: 0.3 });

    // Load terrain texture
    let terrain_img = load_texture("assets/terrain_level1.png")
        .await
        .expect("terrain_level1.png");
    terrain_img.set_filter(FilterMode::Nearest);

    let level = &levels::LEVEL1;
    let frame = Frame::new();
    let mut acc = 0.0;
    let mut shot_done = screenshot_path.is_none();

    // --- Game state ---
    let mut g = game::GameState::new_game();
    g.scene = game::Scene::Title;

    // Track which music is playing for scene transitions
    let mut current_music = MusicTrack::Title;

    loop {
        acc += get_frame_time().min(0.25);
        while acc >= 1.0 / 50.0 {
            let mut joy = input::read_p1();
            // Map Enter to fire for scene transitions (title/gameover)
            if is_key_pressed(KeyCode::Enter) {
                joy.fire = true;
            }

            let prev_scene = g.scene;
            let events = game::step_game(&mut g, joy);

            // Handle scene transitions for music
            if prev_scene != g.scene {
                match g.scene {
                    game::Scene::Title => {
                        if current_music != MusicTrack::Title {
                            play_sound(&title_sound, PlaySoundParams { looped: true, volume: 0.3 });
                            current_music = MusicTrack::Title;
                        }
                    }
                    game::Scene::Playing => {
                        if current_music != MusicTrack::Game {
                            play_sound(&game_sound, PlaySoundParams { looped: true, volume: 0.3 });
                            current_music = MusicTrack::Game;
                        }
                    }
                    game::Scene::GameOver => {
                        // Keep current music or stop — keep for simplicity
                    }
                }
            }

            // Handle SFX events
            for ev in &events {
                if let game::GameEvent::Sfx(id) = ev {
                    if let Some(s) = sfx.get(id) {
                        play_sound_once(s);
                    }
                }
            }

            acc -= 1.0 / 50.0;
        }

        // --- Render ---
        if atlas_mode {
            draw_atlas(&frame);
        } else {
            match g.scene {
                game::Scene::Title => {
                    frame.begin();
                    scenes::title::draw();
                    frame.present();
                }
                game::Scene::Playing => {
                    let repaint_tex = repaint::terrain_variant(&terrain_img, g.repaint.shades_done);
                    frame.begin();
                    scenes::playing::draw(&scenes::playing::Ctx {
                        g: &g,
                        terrain: &terrain_img,
                        repaint_terrain: &repaint_tex,
                        level,
                    });
                    frame.present();
                }
                game::Scene::GameOver => {
                    frame.begin();
                    scenes::gameover::draw(&g.score);
                    frame.present();
                }
            }
        }

        // One-shot screenshot of the offscreen frame texture.
        if !shot_done {
            if let Some(ref path) = screenshot_path {
                frame.texture().get_texture_data().export_png(path);
                eprintln!("screenshot saved to {path}");
                shot_done = true;
            }
        }

        next_frame().await;
    }
}

#[derive(Clone, Copy, PartialEq)]
enum MusicTrack {
    Title,
    Game,
}


/// Atlas viewer: draws every sprite and font glyph at 4× scale on the
/// 320×200 offscreen frame so you can visually verify the trace.
fn draw_atlas(frame: &Frame) {
    frame.begin();
    clear_background(palette::C64[palette::BLACK]);

    let spr = assets::sprites();
    let fnt = assets::font();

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
        if y > video::SCREEN_H as f32 - 20.0 {
            break;
        }
    }

    let font_y_start = (video::SCREEN_H as f32 / 2.0).max(100.0);
    for (i, &(_, [gx, gy, gw, gh])) in spr_rects::FONT_RECTS.iter().enumerate() {
        let col = i % 16;
        let row = i / 16;
        let dx = col as f32 * 8.0;
        let dy = font_y_start + row as f32 * 8.0;
        if dy + 8.0 > video::SCREEN_H as f32 {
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