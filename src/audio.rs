//! SID-style audio synth engine.
//!
//! Renders note sequences to mono 22 050 Hz PCM, encodes WAV headers, and
//! loads into macroquad [`Sound`] objects.  Three voices are mixed; each
//! voice has its own waveform, ADSR envelope, and frequency.

pub mod tunes;

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Render sample rate (Hz).
pub const SAMPLE_RATE: u32 = 22_050;

// ---------------------------------------------------------------------------
// Waveform
// ---------------------------------------------------------------------------

/// SID-style waveform generator.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(dead_code)]
pub enum Waveform {
    /// Pulse wave with the given duty cycle (0.0–1.0).
    Pulse(f32),
    /// Sawtooth wave.
    Saw,
    /// Triangle wave.
    Triangle,
    /// White noise (LCG-based, deterministic).
    Noise,
}

/// Generate one sample of `wave` at phase `p` (0.0–1.0, wraps).
fn wave_sample(wave: Waveform, p: f32, noise_state: &mut u32) -> f32 {
    match wave {
        Waveform::Pulse(duty) => {
            if p < duty {
                1.0
            } else {
                -1.0
            }
        }
        Waveform::Saw => 2.0 * p - 1.0,
        Waveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        Waveform::Noise => {
            *noise_state = noise_state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (*noise_state >> 16) as f32 / 32_768.0 - 1.0
        }
    }
}

// ---------------------------------------------------------------------------
// ADSR envelope
// ---------------------------------------------------------------------------

/// ADSR envelope parameters (SID-style: times in frames at 50 Hz,
/// sustain as 0–255 amplitude).
#[derive(Clone, Copy, Debug)]
pub struct Adsr {
    /// Attack time in frames (time to reach peak).
    pub attack: u8,
    /// Decay time in frames (peak → sustain level).
    pub decay: u8,
    /// Sustain amplitude (0–255, SID convention).
    pub sustain: u8,
    /// Release time in frames (sustain → 0).
    pub release: u8,
}

impl Adsr {
    /// Quick pluck: fast attack, short decay, moderate sustain.
    pub const fn pluck() -> Self {
        Self { attack: 5, decay: 10, sustain: 128, release: 15 }
    }
    /// Sustained pad: slow attack, long decay, high sustain.
    #[allow(dead_code)]
    pub const fn pad() -> Self {
        Self { attack: 20, decay: 30, sustain: 200, release: 40 }
    }
    /// Short blip (SFX): very fast attack/decay.
    pub const fn blip() -> Self {
        Self { attack: 2, decay: 5, sustain: 100, release: 10 }
    }
}

/// Envelope stage.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Compute the envelope amplitude (0.0–1.0) for sample `i` within a note
/// of total duration `total` frames.
fn adsr_at(adsr: &Adsr, i: usize, total: usize) -> f32 {
    let sustain = adsr.sustain as f32 / 255.0;
    let attack = adsr.attack as usize;
    let decay = adsr.decay as usize;
    let release = adsr.release as usize;

    if i < attack {
        // Attack: linear ramp 0 → 1
        i as f32 / attack as f32
    } else if i < attack + decay {
        // Decay: linear ramp 1 → sustain
        let t = (i - attack) as f32 / decay as f32;
        1.0 - t * (1.0 - sustain)
    } else if i < total.saturating_sub(release) {
        sustain
    } else {
        // Release: linear ramp sustain → 0
        let rel_i = i.saturating_sub(total.saturating_sub(release));
        let t = rel_i as f32 / release as f32;
        sustain * (1.0 - t)
    }
}

// ---------------------------------------------------------------------------
// Note
// ---------------------------------------------------------------------------

/// A single note in a tune.
///
/// Timing is in **seconds** (not frames); frequency in **Hz**.  Up to
/// three voices (0–2) are mixed by [`render_pcm`].
#[derive(Clone, Copy, Debug)]
pub struct Note {
    /// Voice index (0–2).
    pub voice: u8,
    /// Start time in seconds.
    pub start: f32,
    /// Duration in seconds.
    pub dur: f32,
    /// Frequency in Hz.
    pub freq: f32,
    /// Waveform shape.
    pub wave: Waveform,
    /// ADSR envelope.
    pub adsr: Adsr,
}

// ---------------------------------------------------------------------------
// PCM rendering
// ---------------------------------------------------------------------------

/// Render a set of notes to mono 22 050 Hz PCM samples (i16).
///
/// Each note occupies `[start, start+dur)` seconds.  Overlapping notes
/// are summed and clipped to i16 range.  Output length is
/// `ceil(seconds * SAMPLE_RATE)`.
pub fn render_pcm(notes: &[Note], seconds: f32) -> Vec<i16> {
    let n_samples = (seconds * SAMPLE_RATE as f32).ceil() as usize;
    let mut buf = vec![0.0f32; n_samples];

    for note in notes {
        let start_s = (note.start * SAMPLE_RATE as f32) as usize;
        let end_s = ((note.start + note.dur) * SAMPLE_RATE as f32).ceil() as usize;
        let end_s = end_s.min(n_samples);
        if start_s >= end_s {
            continue;
        }

        let n = end_s - start_s;
        let phase_inc = note.freq / SAMPLE_RATE as f32;
        let mut phase = 0.0f32;
        let mut noise_state: u32 = 0xdead_beef ^ (note.voice as u32 * 0x51_7c_c1_b7);

        for i in 0..n {
            let env = adsr_at(&note.adsr, i, n);
            let s = wave_sample(note.wave, phase, &mut noise_state);
            let idx = start_s + i;
            if idx < n_samples {
                buf[idx] += s * env;
            }
            phase += phase_inc;
            if phase >= 1.0 {
                phase -= 1.0;
            }
        }
    }

    // Clip to i16
    buf.iter()
        .map(|&v| (v.clamp(-1.0, 1.0) * 32_767.0) as i16)
        .collect()
}

// ---------------------------------------------------------------------------
// WAV encoding
// ---------------------------------------------------------------------------

/// Encode PCM samples as a RIFF/WAVE file (mono, 16-bit, 22 050 Hz).
pub fn wav_bytes(pcm: &[i16]) -> Vec<u8> {
    let data_len = (pcm.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);

    // RIFF header
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");

    // fmt chunk (PCM, mono, 22050 Hz, 16-bit)
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // audio format (PCM)
    out.extend_from_slice(&1u16.to_le_bytes()); // channels (mono)
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes()); // sample rate
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample

    // data chunk
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }

    out
}

// ---------------------------------------------------------------------------
// SFX
// ---------------------------------------------------------------------------

/// Identifiers for synthesized sound effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SfxId {
    Shoot,
    Hit,
    Collect,
    Death,
    PhaseComplete,
}

/// Render the PCM samples for a sound effect.
pub fn sfx_pcm(id: SfxId) -> Vec<i16> {
    match id {
        SfxId::Shoot => {
            // Quick descending pulse blip
            let notes = [
                Note { voice: 0, start: 0.0, dur: 0.08, freq: 880.0, wave: Waveform::Pulse(0.25), adsr: Adsr::blip() },
                Note { voice: 0, start: 0.04, dur: 0.08, freq: 440.0, wave: Waveform::Pulse(0.25), adsr: Adsr::blip() },
            ];
            render_pcm(&notes, 0.15)
        }
        SfxId::Hit => {
            // Noise burst with decay
            let notes = [
                Note { voice: 0, start: 0.0, dur: 0.15, freq: 200.0, wave: Waveform::Noise, adsr: Adsr { attack: 1, decay: 3, sustain: 60, release: 20 } },
            ];
            render_pcm(&notes, 0.25)
        }
        SfxId::Collect => {
            // Rising triangle arpeggio (C-E-G)
            let notes = [
                Note { voice: 0, start: 0.0, dur: 0.06, freq: 523.0, wave: Waveform::Triangle, adsr: Adsr::blip() },
                Note { voice: 0, start: 0.06, dur: 0.06, freq: 659.0, wave: Waveform::Triangle, adsr: Adsr::blip() },
                Note { voice: 0, start: 0.12, dur: 0.10, freq: 784.0, wave: Waveform::Triangle, adsr: Adsr::blip() },
            ];
            render_pcm(&notes, 0.25)
        }
        SfxId::Death => {
            // Descending noise + pulse
            let notes = [
                Note { voice: 0, start: 0.0, dur: 0.4, freq: 440.0, wave: Waveform::Pulse(0.5), adsr: Adsr { attack: 2, decay: 10, sustain: 80, release: 30 } },
                Note { voice: 1, start: 0.0, dur: 0.5, freq: 100.0, wave: Waveform::Noise, adsr: Adsr { attack: 1, decay: 5, sustain: 40, release: 40 } },
            ];
            render_pcm(&notes, 0.6)
        }
        SfxId::PhaseComplete => {
            // Triumphant rising arpeggio (C-E-G-C)
            let notes = [
                Note { voice: 0, start: 0.0, dur: 0.12, freq: 523.0, wave: Waveform::Pulse(0.5), adsr: Adsr::pluck() },
                Note { voice: 0, start: 0.12, dur: 0.12, freq: 659.0, wave: Waveform::Pulse(0.5), adsr: Adsr::pluck() },
                Note { voice: 0, start: 0.24, dur: 0.12, freq: 784.0, wave: Waveform::Pulse(0.5), adsr: Adsr::pluck() },
                Note { voice: 0, start: 0.36, dur: 0.25, freq: 1_047.0, wave: Waveform::Pulse(0.5), adsr: Adsr::pluck() },
            ];
            render_pcm(&notes, 0.7)
        }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // --- wav_bytes ---

    #[test]
    fn wav_header_riff_wave() {
        let pcm = vec![0i16; 100];
        let wav = wav_bytes(&pcm);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }

    #[test]
    fn wav_header_fmt_chunk() {
        let pcm = vec![0i16; 100];
        let wav = wav_bytes(&pcm);
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(wav[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(wav[20..22].try_into().unwrap()), 1); // PCM
        assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1); // mono
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 22_050);
        assert_eq!(u16::from_le_bytes(wav[34..36].try_into().unwrap()), 16); // bits
    }

    #[test]
    fn wav_header_data_chunk() {
        let pcm = vec![0i16; 100];
        let wav = wav_bytes(&pcm);
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 200);
        assert_eq!(wav.len(), 44 + 200);
    }

    #[test]
    fn wav_riff_size_correct() {
        let pcm = vec![0i16; 250];
        let wav = wav_bytes(&pcm);
        let riff_size = u32::from_le_bytes(wav[4..8].try_into().unwrap());
        assert_eq!(riff_size, 36 + 500);
    }

    // --- render_pcm ---

    #[test]
    fn render_silence_no_notes() {
        let pcm = render_pcm(&[], 1.0);
        assert_eq!(pcm.len(), 22_050);
        assert!(pcm.iter().all(|&s| s == 0));
    }

    #[test]
    fn render_silence_outside_note() {
        let note = Note {
            voice: 0,
            start: 0.5,
            dur: 0.5,
            freq: 440.0,
            wave: Waveform::Pulse(0.5),
            adsr: Adsr { attack: 1, decay: 1, sustain: 255, release: 1 },
        };
        let pcm = render_pcm(&[note], 2.0);
        // First 0.5s should be silence (attack=1 sample, so sample 0 might be 0)
        assert!(pcm[0..100].iter().all(|&s| s == 0), "silence before note");
        // Last 0.5s should be silence (release=1 sample)
        let n = pcm.len();
        assert!(pcm[n - 100..n].iter().all(|&s| s == 0), "silence after note");
    }

    #[test]
    fn pulse_alternates_sign() {
        // 440 Hz pulse 50% at 22050 Hz → ~50 samples per cycle
        let note = Note {
            voice: 0,
            start: 0.0,
            dur: 1.0,
            freq: 440.0,
            wave: Waveform::Pulse(0.5),
            adsr: Adsr { attack: 0, decay: 0, sustain: 255, release: 0 },
        };
        let pcm = render_pcm(&[note], 1.0);
        // Skip first few samples (phase settling)
        let mut pos_count = 0;
        let mut neg_count = 0;
        for &s in &pcm[10..22_040] {
            if s > 0 {
                pos_count += 1;
            } else if s < 0 {
                neg_count += 1;
            }
        }
        assert!(pos_count > 0 && neg_count > 0, "both positive and negative samples");
        // Roughly equal (50% duty)
        let ratio = pos_count as f32 / (pos_count + neg_count) as f32;
        assert!(ratio > 0.4 && ratio < 0.6, "50% duty cycle, got ratio {ratio}");
    }

    #[test]
    fn triangle_peaks() {
        let note = Note {
            voice: 0,
            start: 0.0,
            dur: 1.0,
            freq: 440.0,
            wave: Waveform::Triangle,
            adsr: Adsr { attack: 0, decay: 0, sustain: 255, release: 0 },
        };
        let pcm = render_pcm(&[note], 1.0);
        let max_val = pcm.iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(max_val > 30_000, "triangle should peak near 32767, got {max_val}");
    }

    #[test]
    fn adsr_attack_ramps_from_zero() {
        // Test the envelope function directly
        let adsr = Adsr { attack: 100, decay: 50, sustain: 128, release: 30 };
        assert_eq!(adsr_at(&adsr, 0, 200), 0.0, "envelope starts at 0");
        let half = adsr_at(&adsr, 50, 200);
        assert!(half > 0.0 && half < 1.0, "mid-attack between 0 and 1, got {half}");
        let full = adsr_at(&adsr, 100, 200);
        assert!((full - 1.0).abs() < 0.01, "attack reaches peak, got {full}");

        // Render with 1 Hz pulse (phase stays < 0.5 during 100-sample attack)
        let note = Note {
            voice: 0,
            start: 0.0,
            dur: 3.0,
            freq: 1.0,
            wave: Waveform::Pulse(0.5),
            adsr: Adsr { attack: 100, decay: 0, sustain: 255, release: 0 },
        };
        let pcm = render_pcm(&[note], 3.0);
        assert_eq!(pcm[0], 0, "first sample is zero");
        assert!(pcm[99].abs() > pcm[10].abs(), "amplitude increases during attack");
    }

    #[test]
    fn render_deterministic() {
        let notes = vec![
            Note { voice: 0, start: 0.0, dur: 0.5, freq: 440.0, wave: Waveform::Pulse(0.5), adsr: Adsr::pluck() },
            Note { voice: 1, start: 0.1, dur: 0.3, freq: 330.0, wave: Waveform::Saw, adsr: Adsr::pad() },
        ];
        let a = render_pcm(&notes, 1.0);
        let b = render_pcm(&notes, 1.0);
        assert_eq!(a, b, "same input → identical output");
    }

    #[test]
    fn render_multiple_voices_mixed() {
        let notes = vec![
            Note { voice: 0, start: 0.0, dur: 1.0, freq: 440.0, wave: Waveform::Pulse(0.5), adsr: Adsr { attack: 0, decay: 0, sustain: 255, release: 0 } },
            Note { voice: 1, start: 0.0, dur: 1.0, freq: 220.0, wave: Waveform::Pulse(0.5), adsr: Adsr { attack: 0, decay: 0, sustain: 255, release: 0 } },
        ];
        let pcm = render_pcm(&notes, 1.0);
        // Mixed output should have larger amplitude than a single voice
        let single = render_pcm(&notes[..1], 1.0);
        let max_mix = pcm.iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0);
        let max_single = single.iter().map(|&s| s.unsigned_abs()).max().unwrap_or(0);
        assert!(max_mix >= max_single, "mixed >= single voice amplitude");
    }

    #[test]
    fn saw_ramps() {
        let note = Note {
            voice: 0,
            start: 0.0,
            dur: 1.0,
            freq: 100.0,
            wave: Waveform::Saw,
            adsr: Adsr { attack: 0, decay: 0, sustain: 255, release: 0 },
        };
        let pcm = render_pcm(&[note], 1.0);
        // Saw should have both positive and negative samples
        let has_pos = pcm.iter().any(|&s| s > 1000);
        let has_neg = pcm.iter().any(|&s| s < -1000);
        assert!(has_pos && has_neg, "saw has both polarities");
    }

    #[test]
    fn noise_produces_output() {
        let note = Note {
            voice: 0,
            start: 0.0,
            dur: 0.5,
            freq: 440.0,
            wave: Waveform::Noise,
            adsr: Adsr { attack: 0, decay: 0, sustain: 255, release: 0 },
        };
        let pcm = render_pcm(&[note], 0.5);
        let non_zero = pcm.iter().filter(|&&s| s != 0).count();
        assert!(non_zero > 1000, "noise produces output, got {non_zero} non-zero");
    }

    // --- SFX ---

    #[test]
    fn sfx_all_produce_output() {
        for id in [SfxId::Shoot, SfxId::Hit, SfxId::Collect, SfxId::Death, SfxId::PhaseComplete] {
            let pcm = sfx_pcm(id);
            assert!(!pcm.is_empty(), "{id:?} should produce samples");
            let non_zero = pcm.iter().filter(|&&s| s != 0).count();
            assert!(non_zero > 10, "{id:?} should have non-zero samples, got {non_zero}");
        }
    }

    #[test]
    fn sfx_deterministic() {
        let a = sfx_pcm(SfxId::Shoot);
        let b = sfx_pcm(SfxId::Shoot);
        assert_eq!(a, b);
    }

    // --- Adsr presets ---

    #[test]
    fn adsr_presets_valid() {
        for adsr in [Adsr::pluck(), Adsr::pad(), Adsr::blip()] {
            assert!(adsr.sustain <= 255);
            assert!(adsr.attack < 100);
            assert!(adsr.decay < 100);
            assert!(adsr.release < 100);
        }
    }
}