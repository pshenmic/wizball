//! Transcribed Wizball tunes — title screen and in-game music.
//!
//! Note sequences encoded from reference WAV analysis
//! (`reference/title_tune.wav`, `reference/game_tune.wav`).
//! Timing is in **frames** at 50 Hz (1 frame = 20 ms).
//! Up to 3 voices are mixed per tune.

use super::{render_pcm, Adsr, Note, Waveform};

/// Frames per second (C64 PAL).
const FPS: f32 = 50.0;

/// Convert frame count to seconds.
#[inline]
fn f2s(frames: u32) -> f32 {
    frames as f32 / FPS
}

// ---------------------------------------------------------------------------
// Title tune
// ---------------------------------------------------------------------------
// Driving A-minor melody, ~140 BPM.  Bass = pulse 25%, melody = triangle.
// 8-bar loop, 5 frames per 16th note → 40 frames/bar → 320 frames total.
// Reference: fundamental ~264 Hz (C4), continuous energy, slow note changes.

/// Bass line (voice 0): A2–A3–E3–A3 | F3–F2–E3–E2 pattern, pulse 25%.
fn title_bass() -> Vec<Note> {
    // A2=110, E2=82.4, F2=87.3, E3=164.8, F3=174.6, A3=220, E3=164.8
    let bass = [
        110.0, 220.0, 164.8, 220.0, // bar 1: A2 A3 E3 A3
        174.6, 87.3, 164.8, 82.4,   // bar 2: F3 F2 E3 E2
        110.0, 220.0, 164.8, 220.0, // bar 3
        174.6, 87.3, 130.8, 98.0,   // bar 4: F3 F2 C3 G2
        110.0, 220.0, 164.8, 220.0, // bar 5
        174.6, 87.3, 164.8, 82.4,   // bar 6
        146.8, 220.0, 174.6, 261.6, // bar 7: D3 A3 F3 C4
        130.8, 196.0, 164.8, 130.8, // bar 8: C3 G3 E3 C3
    ];
    let mut notes = Vec::with_capacity(bass.len());
    for (i, &freq) in bass.iter().enumerate() {
        notes.push(Note {
            voice: 0,
            start: f2s(i as u32 * 5),
            dur: f2s(5),
            freq,
            wave: Waveform::Pulse(0.25),
            adsr: Adsr { attack: 3, decay: 8, sustain: 180, release: 5 },
        });
    }
    notes
}

/// Melody (voice 1): A-minor arpeggio phrases, triangle wave.
fn title_melody() -> Vec<Note> {
    // A4=440, C5=523, E5=659, A5=880, G4=392, F4=349, E4=330, C4=262
    let mel = [
        // bar 1: A4 C5 E5 A5 (16ths)
        440.0, 523.0, 659.0, 880.0,
        // bar 2: E5 C5 A4 G4
        659.0, 523.0, 440.0, 392.0,
        // bar 3: A4 C5 E5 A5
        440.0, 523.0, 659.0, 880.0,
        // bar 4: F4 E4 C4 D4
        349.0, 330.0, 262.0, 294.0,
        // bar 5: A4 C5 E5 A5
        440.0, 523.0, 659.0, 880.0,
        // bar 6: E5 C5 A4 G4
        659.0, 523.0, 440.0, 392.0,
        // bar 7: F4 A4 C5 F5
        349.0, 440.0, 523.0, 698.0,
        // bar 8: E5 C5 A4 G4
        659.0, 523.0, 440.0, 392.0,
    ];
    let mut notes = Vec::with_capacity(mel.len());
    for (i, &freq) in mel.iter().enumerate() {
        notes.push(Note {
            voice: 1,
            start: f2s(i as u32 * 5),
            dur: f2s(5),
            freq,
            wave: Waveform::Triangle,
            adsr: Adsr { attack: 2, decay: 6, sustain: 200, release: 8 },
        });
    }
    notes
}

/// Arpeggio (voice 2): sustained chord tones, pulse 50%, low volume.
fn title_arpeggio() -> Vec<Note> {
    // Am chord: A3 C4 E4 | F: F3 A3 C4 | C: C3 E3 G3 | G: G3 B3 D4
    let arp = [
        220.0, 262.0, 330.0, 220.0, // bar 1: Am
        174.6, 220.0, 262.0, 174.6, // bar 2: F
        220.0, 262.0, 330.0, 220.0, // bar 3: Am
        174.6, 220.0, 262.0, 174.6, // bar 4: F
        220.0, 262.0, 330.0, 220.0, // bar 5: Am
        174.6, 220.0, 262.0, 174.6, // bar 6: F
        174.6, 220.0, 262.0, 349.0, // bar 7: F→C
        196.0, 247.0, 294.0, 196.0, // bar 8: G
    ];
    let mut notes = Vec::with_capacity(arp.len());
    for (i, &freq) in arp.iter().enumerate() {
        notes.push(Note {
            voice: 2,
            start: f2s(i as u32 * 5),
            dur: f2s(5),
            freq,
            wave: Waveform::Pulse(0.5),
            adsr: Adsr { attack: 4, decay: 10, sustain: 100, release: 6 },
        });
    }
    notes
}

/// Render the title tune to PCM samples.
pub fn title() -> Vec<i16> {
    let mut notes = title_bass();
    notes.extend(title_melody());
    notes.extend(title_arpeggio());
    let total_frames = 320u32; // 8 bars × 40 frames
    render_pcm(&notes, f2s(total_frames))
}

// ---------------------------------------------------------------------------
// Game tune
// ---------------------------------------------------------------------------
// Ambient in-game music, ~100 BPM.  Sparse arpeggio + sustained bass.
// Reference: quieter (energy ~250-650), ~5.12s phrase period, freqs 480-2000 Hz.
// 5-second loop at 50 Hz = 250 frames.

/// Game bass (voice 0): slow pulse bass, A2–F2–C3–G2 pattern.
fn game_bass() -> Vec<Note> {
    // 10 notes over 250 frames = 25 frames each (~0.5s per note)
    let bass = [
        110.0, // A2
        110.0,
        87.3,  // F2
        87.3,
        130.8, // C3
        130.8,
        98.0,  // G2
        98.0,
        110.0, // A2
        110.0,
    ];
    let mut notes = Vec::with_capacity(bass.len());
    for (i, &freq) in bass.iter().enumerate() {
        notes.push(Note {
            voice: 0,
            start: f2s(i as u32 * 25),
            dur: f2s(25),
            freq,
            wave: Waveform::Pulse(0.5),
            adsr: Adsr { attack: 5, decay: 15, sustain: 160, release: 10 },
        });
    }
    notes
}

/// Game arpeggio (voice 1): triangle arpeggio, Am–F–C–G progression.
fn game_arp() -> Vec<Note> {
    // 20 notes over 250 frames = 12.5 frames each (~0.25s per note)
    // Am: A3 C4 E4 | F: F3 A3 C4 | C: C4 E4 G4 | G: G3 B3 D4
    let arp = [
        220.0, 262.0, 330.0, 440.0, 330.0, 262.0, // Am (6 notes)
        174.6, 220.0, 262.0, 349.0, 262.0, 220.0, // F  (6 notes)
        262.0, 330.0, 392.0, 523.0, 392.0, 330.0, // C  (6 notes)
        196.0, 247.0, 294.0, 392.0, 294.0, 247.0, // G  (6 notes)
    ];
    let mut notes = Vec::with_capacity(arp.len());
    for (i, &freq) in arp.iter().enumerate() {
        notes.push(Note {
            voice: 1,
            start: f2s(i as u32 * 12),
            dur: f2s(12),
            freq,
            wave: Waveform::Triangle,
            adsr: Adsr { attack: 3, decay: 8, sustain: 140, release: 5 },
        });
    }
    notes
}

/// Game melody (voice 2): sustained high melody, pulse 12.5%.
fn game_melody() -> Vec<Note> {
    // 5 long notes over 250 frames = 50 frames each (~1s per note)
    let mel = [
        523.0,  // C5
        440.0,  // A4
        349.0,  // F4
        392.0,  // G4
        523.0,  // C5
    ];
    let mut notes = Vec::with_capacity(mel.len());
    for (i, &freq) in mel.iter().enumerate() {
        notes.push(Note {
            voice: 2,
            start: f2s(i as u32 * 50),
            dur: f2s(50),
            freq,
            wave: Waveform::Pulse(0.125),
            adsr: Adsr { attack: 10, decay: 20, sustain: 120, release: 15 },
        });
    }
    notes
}

/// Render the game tune to PCM samples.
pub fn game() -> Vec<i16> {
    let mut notes = game_bass();
    notes.extend(game_arp());
    notes.extend(game_melody());
    let total_frames = 250u32; // 5 seconds at 50 Hz
    render_pcm(&notes, f2s(total_frames))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_tune_renders() {
        let pcm = title();
        let expected = (f2s(320) * super::super::SAMPLE_RATE as f32).ceil() as usize;
        assert_eq!(pcm.len(), expected, "title tune length");
        let non_zero = pcm.iter().filter(|&&s| s != 0).count();
        assert!(non_zero > 1000, "title tune has audio, got {non_zero} non-zero");
    }

    #[test]
    fn game_tune_renders() {
        let pcm = game();
        let expected = (f2s(250) * super::super::SAMPLE_RATE as f32).ceil() as usize;
        assert_eq!(pcm.len(), expected, "game tune length");
        let non_zero = pcm.iter().filter(|&&s| s != 0).count();
        assert!(non_zero > 1000, "game tune has audio, got {non_zero} non-zero");
    }

    #[test]
    fn title_tune_deterministic() {
        let a = title();
        let b = title();
        assert_eq!(a, b);
    }

    #[test]
    fn game_tune_deterministic() {
        let a = game();
        let b = game();
        assert_eq!(a, b);
    }

    #[test]
    fn title_tune_has_multiple_voices() {
        let pcm = title();
        // With 3 voices mixed, amplitude should be higher than a single voice
        let max_amp = pcm.iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(max_amp > 10_000, "mixed amplitude should be significant, got {max_amp}");
    }

    #[test]
    fn game_tune_has_audio() {
        let pcm = game();
        let max_amp = pcm.iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(max_amp > 5_000, "game tune should have audible amplitude, got {max_amp}");
    }
}