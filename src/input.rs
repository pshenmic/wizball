//! Keyboard → C64 joystick abstraction.
//!
//! Wizball reads joystick port 1 for ball movement and fire.  The C64
//! joystick has 4 directions + fire; opposing directions (left+right or
//! up+down) are *not* cancelled in the raw `Joystick` — the physics layer
//! treats them as neutral (Task 6).

use macroquad::prelude::*;

/// C64 joystick state (5 buttons).  Copy + Default so tests can build
/// them with struct literals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Joystick {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub fire: bool,
}

/// Key mapping for one joystick port.
#[derive(Clone, Copy, Debug)]
pub struct KeyMap {
    pub left: KeyCode,
    pub right: KeyCode,
    pub up: KeyCode,
    pub down: KeyCode,
    pub fire: KeyCode,
}

/// Player 1: arrow keys + Space (LeftControl is an alias, handled in
/// `read_p1`).
pub static P1: KeyMap = KeyMap {
    left: KeyCode::Left,
    right: KeyCode::Right,
    up: KeyCode::Up,
    down: KeyCode::Down,
    fire: KeyCode::Space,
};

/// Player 2: WASD + Tab (defined now, used in a later plan).
pub static P2: KeyMap = KeyMap {
    left: KeyCode::A,
    right: KeyCode::D,
    up: KeyCode::W,
    down: KeyCode::S,
    fire: KeyCode::Tab,
};

/// Build a `Joystick` from a key-down predicate and a key map.
///
/// `is_down` is called with each of the 5 mapped keys; if it returns
/// `true`, the corresponding field is set.  No cancellation of opposing
/// directions — the consumer's job.
pub fn joystick_from<F>(is_down: F, map: &KeyMap) -> Joystick
where
    F: Fn(KeyCode) -> bool,
{
    Joystick {
        left: is_down(map.left),
        right: is_down(map.right),
        up: is_down(map.up),
        down: is_down(map.down),
        fire: is_down(map.fire),
    }
}

/// Read player 1 from macroquad's keyboard state.
///
/// Fire = Space **or** LeftControl (alias).
pub fn read_p1() -> Joystick {
    let mut joy = joystick_from(is_key_down, &P1);
    if is_key_down(KeyCode::LeftControl) {
        joy.fire = true;
    }
    joy
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: build a predicate from a set of "pressed" keys.
    fn pressed(keys: &[KeyCode]) -> impl Fn(KeyCode) -> bool + use<'_> {
        move |k| keys.contains(&k)
    }

    #[test]
    fn empty_predicate_all_false() {
        let joy = joystick_from(pressed(&[]), &P1);
        assert_eq!(joy, Joystick::default());
    }

    #[test]
    fn each_mapped_key_sets_its_bit() {
        let cases: &[(KeyCode, &str)] = &[
            (KeyCode::Left, "left"),
            (KeyCode::Right, "right"),
            (KeyCode::Up, "up"),
            (KeyCode::Down, "down"),
            (KeyCode::Space, "fire"),
        ];
        for &(key, label) in cases {
            let joy = joystick_from(pressed(&[key]), &P1);
            let expected = match label {
                "left" => Joystick { left: true, ..Default::default() },
                "right" => Joystick { right: true, ..Default::default() },
                "up" => Joystick { up: true, ..Default::default() },
                "down" => Joystick { down: true, ..Default::default() },
                "fire" => Joystick { fire: true, ..Default::default() },
                _ => unreachable!(),
            };
            assert_eq!(joy, expected, "key {label} should set only its bit");
        }
    }

    #[test]
    fn unmapped_keys_ignored() {
        // LeftShift is not in P1's map
        let joy = joystick_from(pressed(&[KeyCode::LeftShift]), &P1);
        assert_eq!(joy, Joystick::default());
    }

    #[test]
    fn left_right_both_held_both_true() {
        let joy = joystick_from(pressed(&[KeyCode::Left, KeyCode::Right]), &P1);
        assert!(joy.left, "left should be true");
        assert!(joy.right, "right should be true");
        // No cancellation in the raw Joystick
    }

    #[test]
    fn fire_alias_via_combined_predicate() {
        // Simulate read_p1's closure: fire = Space OR LeftControl
        let is_down = |k: KeyCode| k == KeyCode::Space || k == KeyCode::LeftControl;
        let joy = joystick_from(is_down, &P1);
        // joystick_from checks map.fire (Space) → true
        assert!(joy.fire);

        // Now test with LeftControl only (not in P1 map, so joystick_from
        // returns false for fire, but read_p1 would add the alias)
        let is_down2 = |k: KeyCode| k == KeyCode::LeftControl;
        let mut joy2 = joystick_from(is_down2, &P1);
        assert!(!joy2.fire, "LeftControl not in P1 map");
        // read_p1 would set fire = true after this
        if is_down2(KeyCode::LeftControl) {
            joy2.fire = true;
        }
        assert!(joy2.fire, "fire alias should set fire after read_p1 logic");
    }

    #[test]
    fn p2_keymap_is_distinct() {
        assert_ne!(P1.left, P2.left);
        assert_ne!(P1.fire, P2.fire);
    }
}