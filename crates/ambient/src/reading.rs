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
