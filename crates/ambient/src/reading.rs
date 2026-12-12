//! The short patterns under the reading music. The engine plays these on
//! its own instruments; this module only chooses when to strike them.

use crate::groove::STEPS;

/// Free ambient loops stay where they are. Action adds its own grid.
pub(crate) const AMBIENT_TEMPO: f64 = 80.0;

/// The two quiet strikes that pull against the underlying ambient loops.
pub(crate) fn action_hits(step: usize) -> [f32; 2] {
    match step % STEPS {
        0 => [0.13, 0.0],
        3 | 10 | 14 => [0.0, 0.08],
        7 => [0.10, 0.0],
        12 => [0.11, 0.0],
        _ => [0.0, 0.0],
    }
}

pub(crate) const FOLK_TEMPO: f64 = 72.0;
pub(crate) const PULSE_TEMPO: f64 = 96.0;
pub(crate) const PHRASE_STEPS: usize = 4 * STEPS;

/// The scene still owns the place and shading. Folk gives the conductor
/// major modes to choose among, unless the scene is Action.
pub(crate) fn folk_harmony(mut atmosphere: crate::Atmosphere) -> crate::Atmosphere {
    if atmosphere != crate::Atmosphere::ACTION {
        let [lydian, ionian, mixolydian, ..] = atmosphere.modes;
        atmosphere.modes = [
            1.0 + lydian.max(0.0),
            4.0 + ionian.max(0.0),
            2.0 + mixolydian.max(0.0),
            0.0,
            0.0,
            0.0,
        ];
    }
    atmosphere
}

/// One step of the spaced arpeggio: voice, degree and touch.
pub(crate) fn folk_note(step: usize) -> Option<(usize, usize, f32)> {
    let (voice, touch) = match step % STEPS {
        0 => (0, 0.75),
        6 => (1, 0.62),
        12 => (2, 0.52),
        _ => return None,
    };
    let degree = [0, 3, 5, 4][step / STEPS];
    Some((voice, degree + 2 * voice, touch))
}

/// Bass on the beat, with a different last beat to lead into the next bar.
pub(crate) fn pulse_note(step: usize) -> Option<(usize, f32)> {
    match step % STEPS {
        0 => Some((0, 0.95)),
        4 => Some((0, 0.82)),
        8 => Some((0, 0.87)),
        12 => Some(([4, 0, 2, 6][step / STEPS], 0.79)),
        _ => None,
    }
}

pub(crate) fn pulse_hits(step: usize) -> [f32; 2] {
    match step % STEPS {
        0 | 8 => [0.05, 0.0],
        2 | 6 | 10 | 14 => [0.0, 0.045],
        _ => [0.0, 0.0],
    }
}
