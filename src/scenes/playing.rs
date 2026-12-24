//! Playing scene: terrain, entities, cat, ball, HUD.

use crate::assets;
use crate::entities;
use crate::game::GameState;
use crate::hud;
use crate::levels::LevelData;
use crate::paint;
use crate::palette;
use crate::scroll;
use crate::video::SCREEN_W;
use macroquad::prelude::*;

/// Rendering context for the playing scene.
pub struct Ctx<'a> {
    pub g: &'a GameState,
    /// Base terrain texture (grey, for shades_done == 0).
    pub terrain: &'a Texture2D,
    /// Repainted terrain texture (for shades_done > 0).
    pub repaint_terrain: &'a Texture2D,
    pub level: &'a LevelData,
}

/// Draw the playing scene.
pub fn draw(ctx: &Ctx) {
    let g = ctx.g;
    let cam_x = g.cam.x;
    let level = ctx.level;

    frame_begin();

    clear_background(palette::C64[palette::BLACK]);

    // Terrain: use repainted variant if shades_done > 0
    let terrain_tex = if g.repaint.shades_done > 0 {
        ctx.repaint_terrain
    } else {
        ctx.terrain
    };
    scroll::draw_terrain(terrain_tex, cam_x, level);

    let spr = assets::sprites();

    // Enemies (screen-space)
    for e in g.enemies.iter().filter(|e| e.alive) {
        let sx = e.x - cam_x;
        if sx > -40.0 && sx < SCREEN_W as f32 + 40.0 {
            spr.draw_center(e.kind.sprite_name(), sx, e.y);
        }
    }

    // Bullets
    for b in &g.bullets {
        let sx = b.x - cam_x;
        spr.draw_center("bullet", sx, b.y);
    }

    // Droplets (colored rectangles)
    for d in &g.droplets {
        let sx = d.x - cam_x;
        let color = match d.kind {
            entities::DropKind::Paint(paint::Primary::Red) => palette::C64[palette::RED],
            entities::DropKind::Paint(paint::Primary::Green) => palette::C64[palette::GREEN],
            entities::DropKind::Paint(paint::Primary::Blue) => palette::C64[palette::BLUE],
            entities::DropKind::Pearl => palette::C64[palette::WHITE],
        };
        draw_rectangle(sx - 1.5, d.y - 2.0, 3.0, 4.0, color);
    }

    // Cauldrons (world-space)
    for pos in &g.cauldron_positions {
        let sx = pos.x - cam_x;
        if sx > -50.0 && sx < SCREEN_W as f32 + 50.0 {
            spr.draw_center("cauldron", sx, pos.y);
        }
    }

    // Catellite
    if g.cat.active {
        let sx = g.cat.x - cam_x;
        spr.draw_center("cat", sx, g.cat.y);
    }

    // Ball
    let ball_screen_x = g.ball.x - cam_x;
    let ball_name = if g.ball.on_ground() { "wizball_squash" } else { "wizball" };
    let cy = g.ball.y - 9.5;
    spr.draw_center(ball_name, ball_screen_x, cy);

    // HUD
    hud::draw(&g.score, &g.cauldrons, g.phase);

    frame_end();
}

fn frame_begin() {
    // Camera is set by the caller (Frame::begin)
}

fn frame_end() {
    // Present is called by the caller (Frame::present)
}