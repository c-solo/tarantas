//! Bench calibration for the range sensors and wheel encoders.

pub const DIST_FRONT_CORRECTION_MM: i16 = -20;
pub const DIST_BACK_CORRECTION_MM: i16 = -40;

/// Provisional QEI counts per drive revolution; verify on the installed motors.
pub const ENCODER_COUNTS_PER_REVOLUTION: f32 = 1500.0;
