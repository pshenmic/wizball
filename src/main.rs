mod assets;
mod audio;
mod cat;
mod entities;
mod input;
mod levels;
mod paint;
mod palette;
mod physics;
mod score;
mod scroll;
mod spr_rects;
mod video;

use macroquad::audio::{load_sound_from_bytes, play_sound, play_sound_once, PlaySoundParams, Sound};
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
    let mut sfx: std::collections::HashMap<audio::SfxId, Sound> = std::collections::HashMap::new();
    for id in [audio::SfxId::Shoot, audio::SfxId::Hit, audio::SfxId::Collect,
               audio::SfxId::Death, audio::SfxId::PhaseComplete]
    {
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
    let mut cam = scroll::Camera { x: 0.0 };

    let frame = Frame::new();
    let mut acc = 0.0;
    let mut shot_done = screenshot_path.is_none();
    // Start ball at the first terrain column with ground (x≈50)
    let start_x = 50.0;
    let mut ball = physics::Ball::grounded(start_x);
    ball.y = levels::ground_y(level, ball.x);

    // --- Entity state ---
    let mut enemies: Vec<entities::Enemy> = Vec::new();
    let mut bullets: Vec<entities::Bullet> = Vec::new();
    let mut droplets: Vec<entities::Droplet> = Vec::new();
    let mut sc = score::Score::new();
    let mut prev_fire = false;

    // --- Catellite + cauldrons ---
    let cauldron_positions = [
        paint::CauldronPos { x: 30.0, y: 160.0 },
        paint::CauldronPos { x: 70.0, y: 160.0 },
        paint::CauldronPos { x: 110.0, y: 160.0 },
    ];
    let mut cauldrons = paint::Cauldrons::new();
    let mut cat = cat::Cat { x: ball.x, y: ball.y - 20.0, carrying: None, active: true };

    // Spawn level-1 enemies at fixed positions
    for &(ex, kind) in &[
        (200.0f32, entities::EnemyKind::Planet),
        (350.0, entities::EnemyKind::Rocket),
        (500.0, entities::EnemyKind::Planet),
        (650.0, entities::EnemyKind::Rocket),
        (800.0, entities::EnemyKind::Planet),
    ] {
        let gy = levels::ground_y(level, ex);
        let ey = if kind == entities::EnemyKind::Planet {
            gy - 30.0
        } else {
            gy - 50.0
        };
        enemies.push(entities::Enemy { kind, x: ex, y: ey, t: 0, alive: true });
    }

    loop {
        acc += get_frame_time().min(0.25);
        while acc >= 1.0 / 50.0 {
            let joy = input::read_p1();
            let ground = levels::ground_y(level, ball.x);
            physics::step_ball(&mut ball, joy, ground);

            // Clamp ball to level bounds
            ball.x = ball.x.clamp(10.0, level.width_px as f32 - 10.0);

            // Control mode: fire held → cat control, else wiz control
            let mode = cat::control_mode(joy.fire);

            // Fire bullet on press edge (only in Wiz control mode)
            if mode == cat::ControlMode::Wiz && joy.fire && !prev_fire {
                let dir = if ball.spin >= 0.0 { 1.0 } else { -1.0 };
                entities::fire_bullet(&mut bullets, &ball, dir);
                if let Some(s) = sfx.get(&audio::SfxId::Shoot) {
                    play_sound_once(s);
                }
            }
            prev_fire = joy.fire;

            // Step bullets
            bullets.retain_mut(entities::step_bullet);

            // Step enemies
            for e in enemies.iter_mut() {
                entities::step_enemy(e);
            }

            // Bullet-enemy collision
            let mut kill_bullets: Vec<usize> = Vec::new();
            let mut kill_enemies: Vec<usize> = Vec::new();
            for (bi, bullet) in bullets.iter().enumerate() {
                let brect = entities::Rect { x: bullet.x, y: bullet.y, w: 2.0, h: 2.0 };
                for (ei, enemy) in enemies.iter().enumerate() {
                    if !enemy.alive { continue; }
                    let [ew, eh] = enemy.kind.size();
                    let erect = entities::Rect {
                        x: enemy.x - ew / 2.0,
                        y: enemy.y - eh / 2.0,
                        w: ew,
                        h: eh,
                    };
                    if entities::overlap(&brect, &erect) {
                        enemies[ei].alive = false;
                        kill_enemies.push(ei);
                        kill_bullets.push(bi);
                        break;
                    }
                }
            }
            // Remove hit bullets (reverse order to preserve indices)
            kill_bullets.sort_unstable();
            for &bi in kill_bullets.iter().rev() {
                bullets.remove(bi);
            }
            // Award score + spawn drops for killed enemies
            for &ei in &kill_enemies {
                let e = enemies[ei];
                score::award(&mut sc, score::ScoreEvent::Alien(e.kind.points()));
                entities::spawn_drops(&mut droplets, &e);
            }
            if !kill_enemies.is_empty() {
                if let Some(s) = sfx.get(&audio::SfxId::Hit) {
                    play_sound_once(s);
                }
            }

            // Step droplets
            for d in droplets.iter_mut() {
                let dg = levels::ground_y(level, d.x);
                entities::step_droplet(d, dg);
            }

            // Step cat (movement + pickup + delivery)
            cat::step_cat(&mut cat, &joy, &mut droplets, &mut cauldrons, &cauldron_positions);

            scroll::follow(&mut cam, ball.x, level.width_px);
            acc -= 1.0 / 50.0;
        }

        if atlas_mode {
            draw_atlas(&frame);
        } else {
            // Render: terrain + enemies + bullets + droplets + ball
            frame.begin();
            clear_background(palette::C64[palette::BLACK]);

            // Terrain strip
            scroll::draw_terrain(&terrain_img, cam.x, level);

            let spr = assets::sprites();

            // Enemies (screen-space)
            for e in enemies.iter().filter(|e| e.alive) {
                let sx = e.x - cam.x;
                if sx > -40.0 && sx < SCREEN_W as f32 + 40.0 {
                    spr.draw_center(e.kind.sprite_name(), sx, e.y);
                }
            }

            // Bullets
            for b in &bullets {
                let sx = b.x - cam.x;
                spr.draw_center("bullet", sx, b.y);
            }

            // Droplets (no sprite yet — draw as coloured rectangles)
            for d in &droplets {
                let sx = d.x - cam.x;
                let color = match d.kind {
                    entities::DropKind::Paint(paint::Primary::Red) => palette::C64[palette::RED],
                    entities::DropKind::Paint(paint::Primary::Green) => palette::C64[palette::GREEN],
                    entities::DropKind::Paint(paint::Primary::Blue) => palette::C64[palette::BLUE],
                    entities::DropKind::Pearl => palette::C64[palette::WHITE],
                };
                draw_rectangle(sx - 1.5, d.y - 2.0, 3.0, 4.0, color);
            }

            // Cauldrons (world-space)
            for pos in &cauldron_positions {
                let sx = pos.x - cam.x;
                if sx > -50.0 && sx < SCREEN_W as f32 + 50.0 {
                    spr.draw_center("cauldron", sx, pos.y);
                }
            }

            // Catellite
            if cat.active {
                let sx = cat.x - cam.x;
                spr.draw_center("cat", sx, cat.y);
            }

            // Ball
            let ball_screen_x = ball.x - cam.x;
            let ball_name = if ball.on_ground() { "wizball_squash" } else { "wizball" };
            let cy = ball.y - 9.5;
            spr.draw_center(ball_name, ball_screen_x, cy);

            // HUD debug text
            let alive = enemies.iter().filter(|e| e.alive).count();
            let carry = match cat.carrying {
                Some(paint::Primary::Red) => "R",
                Some(paint::Primary::Green) => "G",
                Some(paint::Primary::Blue) => "B",
                None => "-",
            };
            assets::draw_text(
                &format!("{:.0} {:.1} {:5.0} E{} C{}:{} {} {}",
                    ball.x, ball.y, sc.points, alive,
                    cauldrons.red, cauldrons.green, cauldrons.blue, carry),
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