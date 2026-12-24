//! Primary paint colours (Task 8 — Primary enum only; cauldrons/mixing in Task 9).

/// A primary paint colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Primary {
    Red,
    Green,
    Blue,
}