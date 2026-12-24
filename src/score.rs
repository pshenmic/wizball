//! Scoring and lives.
//!
//! Values from the Wizball original:
//!   - Alien kills: 10–500 per type
//!   - Pearl: 100
//!   - Droplet (paint collected): 150
//!   - Color completed: 2 000
//!   - Level completed: 7 500
//!   - Extra life every 100 000 points

/// Current score, lives, and extra-life tracking.
#[derive(Clone, Debug)]
pub struct Score {
    pub points: u32,
    pub lives: u8,
    /// Points threshold for the next extra life.  Starts at 100 000.
    pub next_extra: u32,
}

impl Score {
    /// A fresh score: 0 points, 3 lives, extra life at 100 000.
    pub fn new() -> Self {
        Self {
            points: 0,
            lives: 3,
            next_extra: 100_000,
        }
    }
}

impl Default for Score {
    fn default() -> Self {
        Self::new()
    }
}

/// A scoring event.
#[derive(Clone, Copy, Debug)]
pub enum ScoreEvent {
    /// Alien kill — points vary by enemy type (10–500).
    Alien(u16),
    /// Pearl pickup: 100 points.
    Pearl,
    /// Paint droplet collected: 150 points.
    Droplet,
    /// A colour phase completed: 2 000 points.
    ColorCompleted,
    /// Level completed: 7 500 points.
    LevelCompleted,
}

impl ScoreEvent {
    /// Base point value for this event (before extra-life logic).
    pub fn points(&self) -> u32 {
        match self {
            ScoreEvent::Alien(p) => *p as u32,
            ScoreEvent::Pearl => 100,
            ScoreEvent::Droplet => 150,
            ScoreEvent::ColorCompleted => 2_000,
            ScoreEvent::LevelCompleted => 7_500,
        }
    }
}

/// Award points for a scoring event.  Grants an extra life when the
/// threshold is crossed.  Since the maximum single-event value is 7 500
/// and the threshold spacing is 100 000, at most one crossing occurs per
/// award.
pub fn award(s: &mut Score, ev: ScoreEvent) {
    s.points += ev.points();
    if s.points >= s.next_extra {
        s.lives += 1;
        s.next_extra += 100_000;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_score_defaults() {
        let s = Score::new();
        assert_eq!(s.points, 0);
        assert_eq!(s.lives, 3);
        assert_eq!(s.next_extra, 100_000);
    }

    #[test]
    fn pearl_awards_100() {
        let mut s = Score::new();
        award(&mut s, ScoreEvent::Pearl);
        assert_eq!(s.points, 100);
        assert_eq!(s.lives, 3);
    }

    #[test]
    fn droplet_awards_150() {
        let mut s = Score::new();
        award(&mut s, ScoreEvent::Droplet);
        assert_eq!(s.points, 150);
    }

    #[test]
    fn color_completed_awards_2000() {
        let mut s = Score::new();
        award(&mut s, ScoreEvent::ColorCompleted);
        assert_eq!(s.points, 2_000);
    }

    #[test]
    fn level_completed_awards_7500() {
        let mut s = Score::new();
        award(&mut s, ScoreEvent::LevelCompleted);
        assert_eq!(s.points, 7_500);
    }

    #[test]
    fn alien_awards_exact_value() {
        let mut s = Score::new();
        award(&mut s, ScoreEvent::Alien(50));
        assert_eq!(s.points, 50);

        award(&mut s, ScoreEvent::Alien(500));
        assert_eq!(s.points, 550);
    }

    #[test]
    fn extra_life_at_100k() {
        let mut s = Score::new();
        s.points = 99_500;
        award(&mut s, ScoreEvent::Droplet); // +150 → 99 650 (no crossing)
        assert_eq!(s.points, 99_650);
        assert_eq!(s.lives, 3);

        award(&mut s, ScoreEvent::Droplet); // +150 → 99 800
        assert_eq!(s.lives, 3);

        award(&mut s, ScoreEvent::LevelCompleted); // +7500 → 107 300 (crosses)
        assert_eq!(s.points, 107_300);
        assert_eq!(s.lives, 4, "extra life granted");
        assert_eq!(s.next_extra, 200_000, "next threshold advances");
    }

    #[test]
    fn extra_life_exact_boundary() {
        let mut s = Score::new();
        s.points = 99_900;
        award(&mut s, ScoreEvent::Pearl); // +100 → exactly 100 000
        assert_eq!(s.points, 100_000);
        assert_eq!(s.lives, 4);
        assert_eq!(s.next_extra, 200_000);
    }

    #[test]
    fn no_extra_life_below_threshold() {
        let mut s = Score::new();
        s.points = 99_000;
        award(&mut s, ScoreEvent::Alien(500)); // → 99 500
        assert_eq!(s.points, 99_500);
        assert_eq!(s.lives, 3, "no extra life below 100k");
        assert_eq!(s.next_extra, 100_000);
    }

    #[test]
    fn second_extra_life_at_200k() {
        let mut s = Score::new();
        s.points = 199_000;
        s.next_extra = 200_000;
        award(&mut s, ScoreEvent::LevelCompleted); // +7500 → 206 500
        assert_eq!(s.points, 206_500);
        assert_eq!(s.lives, 4);
        assert_eq!(s.next_extra, 300_000);
    }

    #[test]
    fn event_points_method() {
        assert_eq!(ScoreEvent::Alien(10).points(), 10);
        assert_eq!(ScoreEvent::Alien(500).points(), 500);
        assert_eq!(ScoreEvent::Pearl.points(), 100);
        assert_eq!(ScoreEvent::Droplet.points(), 150);
        assert_eq!(ScoreEvent::ColorCompleted.points(), 2_000);
        assert_eq!(ScoreEvent::LevelCompleted.points(), 7_500);
    }
}