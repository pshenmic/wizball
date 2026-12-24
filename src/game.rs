//! Game state machine — pure 50 Hz simulation.
//!
//! `GameState` owns every entity, the camera, the score, and the scene.
//! `step_game` advances one frame and returns [`GameEvent`]s that the
//! caller (main.rs) maps to audio.  No macroquad calls — the rendering
//! layer reads state only.

use crate::audio::SfxId;
use crate::cat::{self, Cat, ControlMode};
use crate::entities::{self, Bullet, Droplet, Enemy, EnemyKind, Rect, overlap};
use crate::input::Joystick;
use crate::levels::{self, LevelData};
use crate::paint::{self, CauldronPos, Cauldrons};
use crate::physics::{self, Ball};
use crate::repaint::Repaint;
use crate::score::{self, Score, ScoreEvent};
use crate::scroll;

// ---------------------------------------------------------------------------
// Scene
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Title,
    Playing,
    GameOver,
}

// ---------------------------------------------------------------------------
// GameEvent
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GameEvent {
    PhaseComplete(u8),
    LevelComplete,
    Death,
    GameOver,
    Sfx(SfxId),
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Invulnerability frames after respawn (2 seconds at 50 Hz).
const INVULN_FRAMES: u32 = 100;

/// Ball collision rect half-extents (12×12 centred on ball visual centre).
const BALL_HIT_W: f32 = 12.0;
const BALL_HIT_H: f32 = 12.0;

/// Starting x position for the ball.
const START_X: f32 = 50.0;

/// Enemy spawn positions for level 1: (x, kind).
const LEVEL1_ENEMIES: &[(f32, EnemyKind)] = &[
    (200.0, EnemyKind::Planet),
    (350.0, EnemyKind::Rocket),
    (500.0, EnemyKind::Planet),
    (650.0, EnemyKind::Rocket),
    (800.0, EnemyKind::Planet),
];

/// Cauldron world positions for level 1.
const LEVEL1_CAULDRONS: [CauldronPos; 3] = [
    CauldronPos { x: 30.0, y: 160.0 },
    CauldronPos { x: 70.0, y: 160.0 },
    CauldronPos { x: 110.0, y: 160.0 },
];

// ---------------------------------------------------------------------------
// GameState
// ---------------------------------------------------------------------------

pub struct GameState {
    pub scene: Scene,
    pub ball: Ball,
    pub cat: Cat,
    pub enemies: Vec<Enemy>,
    pub droplets: Vec<Droplet>,
    pub bullets: Vec<Bullet>,
    pub cauldrons: Cauldrons,
    pub score: Score,
    pub phase: u8,
    pub cam: scroll::Camera,
    pub repaint: Repaint,
    // Internal
    pub prev_fire: bool,
    pub invuln_frames: u32,
    pub cauldron_positions: [CauldronPos; 3],
}

impl GameState {
    /// Create a fresh game: 3 lives, level 1, phase 0, scene = Playing.
    pub fn new_game() -> Self {
        let level = &crate::levels::LEVEL1;
        let mut ball = Ball::grounded(START_X);
        ball.y = levels::ground_y(level, ball.x);

        let mut enemies = Vec::new();
        for &(ex, kind) in LEVEL1_ENEMIES {
            let gy = levels::ground_y(level, ex);
            let ey = if kind == EnemyKind::Planet {
                gy - 30.0
            } else {
                gy - 50.0
            };
            enemies.push(Enemy { kind, x: ex, y: ey, t: 0, alive: true });
        }

        Self {
            scene: Scene::Playing,
            ball,
            cat: Cat { x: ball.x, y: ball.y - 20.0, carrying: None, active: true },
            enemies,
            droplets: Vec::new(),
            bullets: Vec::new(),
            cauldrons: Cauldrons::new(),
            score: Score::new(),
            phase: 0,
            cam: scroll::Camera { x: 0.0 },
            repaint: Repaint { shades_done: 0 },
            prev_fire: false,
            invuln_frames: 0,
            cauldron_positions: LEVEL1_CAULDRONS,
        }
    }

    /// Ball collision rect (world-space, 12×12 centred on visual centre).
    fn ball_rect(&self) -> Rect {
        let cx = self.ball.x;
        let cy = self.ball.y - 9.5;
        Rect {
            x: cx - BALL_HIT_W / 2.0,
            y: cy - BALL_HIT_H / 2.0,
            w: BALL_HIT_W,
            h: BALL_HIT_H,
        }
    }
}

// ---------------------------------------------------------------------------
// step_game — pure 50 Hz step
// ---------------------------------------------------------------------------

pub fn step_game(g: &mut GameState, joy: Joystick) -> Vec<GameEvent> {
    let mut events = Vec::new();

    match g.scene {
        Scene::Title => {
            if joy.fire {
                *g = GameState::new_game();
            }
        }
        Scene::Playing => {
            step_playing(g, joy, &mut events);
        }
        Scene::GameOver => {
            if joy.fire {
                g.scene = Scene::Title;
            }
        }
    }

    events
}

fn step_playing(g: &mut GameState, joy: Joystick, events: &mut Vec<GameEvent>) {
    let level = &crate::levels::LEVEL1;

    // 1. Step ball physics
    let ground = levels::ground_y(level, g.ball.x);
    physics::step_ball(&mut g.ball, joy, ground);
    g.ball.x = g.ball.x.clamp(10.0, level.width_px as f32 - 10.0);

    // 2. Control mode: based on *previous* fire state so the first press
    //    frame is still Wiz (bullet fires) before switching to Cat.
    let mode = cat::control_mode(g.prev_fire);

    // 3. Fire bullet on press edge (Wiz mode only)
    if mode == ControlMode::Wiz && joy.fire && !g.prev_fire {
        let dir = if g.ball.spin >= 0.0 { 1.0 } else { -1.0 };
        entities::fire_bullet(&mut g.bullets, &g.ball, dir);
        events.push(GameEvent::Sfx(SfxId::Shoot));
    }
    g.prev_fire = joy.fire;

    // 4. Step bullets
    g.bullets.retain_mut(entities::step_bullet);

    // 5. Step enemies
    for e in g.enemies.iter_mut() {
        entities::step_enemy(e);
    }

    // 6. Ball-enemy collision → death (checked *before* bullet-enemy so a
    //    bullet killing an enemy on top of the ball doesn't prevent death)
    let ball_rect = g.ball_rect();
    let mut died = false;
    if g.invuln_frames == 0 {
        for e in g.enemies.iter().filter(|e| e.alive) {
            let [ew, eh] = e.kind.size();
            let erect = Rect {
                x: e.x - ew / 2.0,
                y: e.y - eh / 2.0,
                w: ew,
                h: eh,
            };
            if overlap(&ball_rect, &erect) {
                died = true;
                break;
            }
        }
    }

    // 7. Bullet-enemy collision
    let mut kill_bullets: Vec<usize> = Vec::new();
    let mut kill_enemies: Vec<usize> = Vec::new();
    for (bi, bullet) in g.bullets.iter().enumerate() {
        let brect = Rect { x: bullet.x, y: bullet.y, w: 2.0, h: 2.0 };
        for (ei, enemy) in g.enemies.iter().enumerate() {
            if !enemy.alive {
                continue;
            }
            let [ew, eh] = enemy.kind.size();
            let erect = Rect {
                x: enemy.x - ew / 2.0,
                y: enemy.y - eh / 2.0,
                w: ew,
                h: eh,
            };
            if overlap(&brect, &erect) {
                g.enemies[ei].alive = false;
                kill_enemies.push(ei);
                kill_bullets.push(bi);
                break;
            }
        }
    }
    kill_bullets.sort_unstable();
    for &bi in kill_bullets.iter().rev() {
        g.bullets.remove(bi);
    }
    for &ei in &kill_enemies {
        let e = g.enemies[ei];
        score::award(&mut g.score, ScoreEvent::Alien(e.kind.points()));
        entities::spawn_drops(&mut g.droplets, &e);
    }
    if !kill_enemies.is_empty() {
        events.push(GameEvent::Sfx(SfxId::Hit));
    }

    // 8. Step droplets
    for d in g.droplets.iter_mut() {
        let dg = levels::ground_y(level, d.x);
        entities::step_droplet(d, dg);
    }

    // 9. Pearl collection (ball overlap)
    let mut pearl_collected = false;
    for i in (0..g.droplets.len()).rev() {
        if g.droplets[i].kind == entities::DropKind::Pearl {
            let drect = Rect { x: g.droplets[i].x - 2.0, y: g.droplets[i].y - 2.0, w: 4.0, h: 4.0 };
            if overlap(&ball_rect, &drect) {
                g.droplets.remove(i);
                score::award(&mut g.score, ScoreEvent::Pearl);
                pearl_collected = true;
            }
        }
    }
    if pearl_collected {
        events.push(GameEvent::Sfx(SfxId::Collect));
    }

    // 10. Step cat (only when in Cat mode — fire held)
    if mode == ControlMode::Cat {
        cat::step_cat(
            &mut g.cat,
            &joy,
            &mut g.droplets,
            &mut g.cauldrons,
            &g.cauldron_positions,
        );
    }

    // 11. Invulnerability countdown
    if g.invuln_frames > 0 {
        g.invuln_frames -= 1;
    }

    // 12. Process death or phase completion
    if died {
        events.push(GameEvent::Death);
        events.push(GameEvent::Sfx(SfxId::Death));
        g.score.lives = g.score.lives.saturating_sub(1);
        if g.score.lives == 0 {
            g.scene = Scene::GameOver;
            events.push(GameEvent::GameOver);
        } else {
            respawn(g, level);
        }
    } else {
        // Phase completion check
        let target = &paint::LEVEL1_TARGETS[g.phase as usize];
        if paint::mix_ready(&g.cauldrons, target) {
            score::award(&mut g.score, ScoreEvent::ColorCompleted);
            events.push(GameEvent::PhaseComplete(g.phase));
            events.push(GameEvent::Sfx(SfxId::PhaseComplete));
            g.repaint.shades_done = (g.repaint.shades_done + 1).min(3);
            if g.phase >= 2 {
                // Level complete
                score::award(&mut g.score, ScoreEvent::LevelCompleted);
                events.push(GameEvent::LevelComplete);
                g.scene = Scene::Title;
            } else {
                g.phase += 1;
                g.cauldrons = Cauldrons::new();
            }
        }
    }

    // 13. Camera follow
    scroll::follow(&mut g.cam, g.ball.x, level.width_px);
}

/// Respawn after death: ball at start, cauldrons reset, invulnerability
/// window, cat repositioned, bullets and droplets cleared.
fn respawn(g: &mut GameState, level: &LevelData) {
    g.ball = Ball::grounded(START_X);
    g.ball.y = levels::ground_y(level, START_X);
    g.cat.x = g.ball.x;
    g.cat.y = g.ball.y - 20.0;
    g.cat.carrying = None;
    g.cauldrons = Cauldrons::new();
    g.bullets.clear();
    g.droplets.clear();
    g.invuln_frames = INVULN_FRAMES;
    g.prev_fire = false;
    g.cam = scroll::Camera { x: 0.0 };
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::DropKind;

    /// Helper: create a new game and place a Planet enemy on the ball.
    fn game_with_enemy_on_ball() -> GameState {
        let mut g = GameState::new_game();
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });
        g
    }

    // --- Scene transitions ---

    #[test]
    fn title_fire_starts_playing() {
        let mut g = GameState::new_game();
        g.scene = Scene::Title;
        let joy = Joystick { fire: true, ..Default::default() };
        step_game(&mut g, joy);
        assert_eq!(g.scene, Scene::Playing);
    }

    #[test]
    fn title_no_fire_stays_title() {
        let mut g = GameState::new_game();
        g.scene = Scene::Title;
        step_game(&mut g, Joystick::default());
        assert_eq!(g.scene, Scene::Title);
    }

    #[test]
    fn gameover_fire_returns_to_title() {
        let mut g = GameState::new_game();
        g.scene = Scene::GameOver;
        let joy = Joystick { fire: true, ..Default::default() };
        step_game(&mut g, joy);
        assert_eq!(g.scene, Scene::Title);
    }

    #[test]
    fn gameover_no_fire_stays_gameover() {
        let mut g = GameState::new_game();
        g.scene = Scene::GameOver;
        step_game(&mut g, Joystick::default());
        assert_eq!(g.scene, Scene::GameOver);
    }

    // --- Fire-edge bullet ---

    #[test]
    fn fire_edge_spawns_bullet() {
        let mut g = GameState::new_game();
        g.prev_fire = false;
        let joy = Joystick { fire: true, ..Default::default() };
        let events = step_game(&mut g, joy);
        assert_eq!(g.bullets.len(), 1, "one bullet on fire press edge");
        assert!(events.contains(&GameEvent::Sfx(SfxId::Shoot)));
    }

    #[test]
    fn fire_held_no_double_bullet() {
        let mut g = GameState::new_game();
        let joy = Joystick { fire: true, ..Default::default() };
        // First frame: press edge
        step_game(&mut g, joy);
        assert_eq!(g.bullets.len(), 1);
        // Second frame: fire still held, no new bullet
        step_game(&mut g, joy);
        // Bullet may have moved off-screen or still alive — check no second bullet
        // (the first bullet travels 4 px/frame, level is 1010 px wide, so still alive)
        assert!(g.bullets.len() <= 1, "no double bullet on held fire");
    }

    // --- Death ---

    #[test]
    fn enemy_overlap_ball_death_event() {
        let mut g = game_with_enemy_on_ball();
        assert_eq!(g.score.lives, 3);
        let events = step_game(&mut g, Joystick::default());
        assert!(events.contains(&GameEvent::Death), "death event emitted");
        assert!(events.contains(&GameEvent::Sfx(SfxId::Death)));
        assert_eq!(g.score.lives, 2, "lives decremented once");
    }

    #[test]
    fn death_respawn_invulnerability() {
        let mut g = game_with_enemy_on_ball();
        // First death
        let events = step_game(&mut g, Joystick::default());
        assert!(events.contains(&GameEvent::Death));
        assert_eq!(g.score.lives, 2);
        assert!(g.invuln_frames > 0, "invulnerability active after respawn");

        // Place a new enemy on the ball (old one drifted away)
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });

        // Second frame: enemy on ball but invuln prevents death
        let events2 = step_game(&mut g, Joystick::default());
        assert!(
            !events2.contains(&GameEvent::Death),
            "no death during invulnerability"
        );
        assert_eq!(g.score.lives, 2, "lives still 2");
    }

    #[test]
    fn three_deaths_gameover() {
        let mut g = GameState::new_game();
        // lives = 3, place enemy, die 3 times
        for expected_lives in [2u8, 1, 0] {
            g.invuln_frames = 0; // skip invulnerability
            g.enemies.clear();
            g.enemies.push(Enemy {
                kind: EnemyKind::Planet,
                x: g.ball.x,
                y: g.ball.y - 9.5,
                t: 0,
                alive: true,
            });
            let events = step_game(&mut g, Joystick::default());
            assert!(events.contains(&GameEvent::Death));
            assert_eq!(g.score.lives, expected_lives);
            if expected_lives == 0 {
                assert_eq!(g.scene, Scene::GameOver);
                assert!(events.contains(&GameEvent::GameOver));
            }
        }
    }

    // --- Death on same frame as mix_ready → death wins ---

    #[test]
    fn death_wins_over_phase_complete() {
        let mut g = GameState::new_game();
        // Set cauldrons to phase 0 target: red=8, green=4, blue=0
        g.cauldrons.red = 8;
        g.cauldrons.green = 4;
        g.cauldrons.blue = 0;
        // Place enemy on ball
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });
        let events = step_game(&mut g, Joystick::default());
        assert!(events.contains(&GameEvent::Death), "death emitted");
        assert!(
            !events.iter().any(|e| matches!(e, GameEvent::PhaseComplete(_))),
            "phase did not complete (death wins)"
        );
        assert_eq!(g.phase, 0, "phase unchanged");
        assert_eq!(g.score.lives, 2, "lives decremented");
    }

    // --- Phase completion ---

    #[test]
    fn phase_complete_advances_phase() {
        let mut g = GameState::new_game();
        // Phase 0 target: red=8, green=4, blue=0
        g.cauldrons.red = 8;
        g.cauldrons.green = 4;
        g.cauldrons.blue = 0;
        let events = step_game(&mut g, Joystick::default());
        assert!(events.contains(&GameEvent::PhaseComplete(0)));
        assert_eq!(g.phase, 1, "phase advanced to 1");
        assert_eq!(g.cauldrons.red, 0, "cauldrons reset");
        assert_eq!(g.cauldrons.green, 0);
        assert_eq!(g.cauldrons.blue, 0);
        assert_eq!(g.repaint.shades_done, 1, "shades_done incremented");
    }

    #[test]
    fn phase_complete_scores() {
        let mut g = GameState::new_game();
        g.cauldrons.red = 8;
        g.cauldrons.green = 4;
        g.cauldrons.blue = 0;
        step_game(&mut g, Joystick::default());
        // ColorCompleted = 2000 points
        assert_eq!(g.score.points, 2_000);
    }

    #[test]
    fn third_phase_level_complete_to_title() {
        let mut g = GameState::new_game();
        g.phase = 2;
        g.repaint.shades_done = 2; // simulate phases 0 and 1 already completed
        // Phase 2 target: red=0, green=4, blue=8
        g.cauldrons.red = 0;
        g.cauldrons.green = 4;
        g.cauldrons.blue = 8;
        let events = step_game(&mut g, Joystick::default());
        assert!(events.contains(&GameEvent::PhaseComplete(2)));
        assert!(events.contains(&GameEvent::LevelComplete));
        assert_eq!(g.scene, Scene::Title, "level complete → title");
        assert_eq!(g.repaint.shades_done, 3);
        // ColorCompleted (2000) + LevelCompleted (7500) = 9500
        assert_eq!(g.score.points, 9_500);
    }

    // --- Review Focus 5: death while Cat → Wiz on respawn ---

    #[test]
    fn death_while_cat_returns_to_wiz() {
        let mut g = GameState::new_game();
        g.prev_fire = true; // was in Cat mode (fire held)
        g.cat.carrying = Some(crate::paint::Primary::Green); // cat was carrying
        // Place enemy on ball
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });
        let joy = Joystick { fire: true, ..Default::default() };
        let events = step_game(&mut g, joy);
        assert!(events.contains(&GameEvent::Death));
        assert_eq!(g.score.lives, 2, "lives decremented once");
        // After respawn:
        assert!(!g.prev_fire, "prev_fire reset on respawn");
        assert!(g.cat.carrying.is_none(), "cat carrying cleared");
        assert!(g.invuln_frames > 0, "invulnerability active");
    }

    #[test]
    fn death_while_cat_no_double_decrement() {
        let mut g = GameState::new_game();
        let joy = Joystick { fire: true, ..Default::default() };
        // First death: fire held (Cat mode), enemy on ball
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });
        let events = step_game(&mut g, joy);
        assert!(events.contains(&GameEvent::Death));
        assert_eq!(g.score.lives, 2);

        // Place new enemy on ball (old one drifted)
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });
        // Second frame: fire still held, enemy on ball, but invuln prevents death
        let events2 = step_game(&mut g, joy);
        assert!(
            !events2.contains(&GameEvent::Death),
            "no double decrement (invuln prevents)"
        );
        assert_eq!(g.score.lives, 2, "lives still 2");
    }

    // --- new_game defaults ---

    #[test]
    fn new_game_defaults() {
        let g = GameState::new_game();
        assert_eq!(g.scene, Scene::Playing);
        assert_eq!(g.score.lives, 3);
        assert_eq!(g.score.points, 0);
        assert_eq!(g.phase, 0);
        assert_eq!(g.repaint.shades_done, 0);
        assert_eq!(g.enemies.len(), 5);
        assert!(g.bullets.is_empty());
        assert!(g.droplets.is_empty());
        assert_eq!(g.cauldrons.red, 0);
        assert_eq!(g.cauldrons.green, 0);
        assert_eq!(g.cauldrons.blue, 0);
        assert!(!g.prev_fire);
        assert_eq!(g.invuln_frames, 0);
    }

    // --- Pearl collection ---

    #[test]
    fn pearl_collected_by_ball() {
        let mut g = GameState::new_game();
        // Place a pearl droplet on the ball
        g.droplets.push(Droplet {
            kind: DropKind::Pearl,
            x: g.ball.x,
            y: g.ball.y - 9.5,
            vy: 0.0,
            grounded: true,
        });
        let events = step_game(&mut g, Joystick::default());
        assert!(g.droplets.is_empty(), "pearl removed");
        assert!(events.contains(&GameEvent::Sfx(SfxId::Collect)));
        assert_eq!(g.score.points, 100, "pearl = 100 points");
    }

    // --- Bullet-enemy collision ---

    #[test]
    fn bullet_kills_enemy() {
        let mut g = GameState::new_game();
        // Place enemy far enough that the bullet (spawned at ball.x+10,
        // 38-wide planet rect starts at enemy_x-19) doesn't overlap on the
        // spawn frame.  ball.x+40 → rect at 71, bullet at 64 → clear.
        let enemy_x = g.ball.x + 40.0;
        g.enemies.clear();
        g.enemies.push(Enemy {
            kind: EnemyKind::Planet,
            x: enemy_x,
            y: g.ball.y - 9.5,
            t: 0,
            alive: true,
        });
        // Fire: bullet spawns at ball position, travels right at 4 px/frame
        let joy = Joystick { fire: true, ..Default::default() };
        g.prev_fire = false;
        step_game(&mut g, joy);
        assert_eq!(g.bullets.len(), 1);
        // Step a few more frames for the bullet to reach the enemy
        for _ in 0..5 {
            g.prev_fire = false; // reset so we don't fire more bullets
            step_game(&mut g, Joystick::default());
        }
        // The enemy should be dead (bullet traveled 4*6=24 px from spawn at +10,
        // enemy rect edge at +21, so bullet reaches it around frame 3-4)
        assert!(
            g.enemies.iter().any(|e| !e.alive),
            "enemy killed by bullet"
        );
    }
}