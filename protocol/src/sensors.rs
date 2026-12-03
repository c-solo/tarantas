//! Sensor commands and reports shared by STM32 and Jetson.
//! Defines calibrated ranges in mm and wheel angles and rates in rad and rad/s.

use serde::{Deserialize, Serialize};

/// Subscribe commands for various sensors.
/// After subscription, sensors will start sending [`Data`] data at specified intervals.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum I2cSensorCmd {
    SubscribeTo {
        sensor: I2cSensor,
        poll_interval_ms: u32,
    },
}

/// Distance measurement result.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Distance {
    /// Corrected distance in millimeters.
    Mm(u16),
    /// Beyond the reporting range.
    Far,
    /// No reliable fresh measurement is available.
    Unavailable,
}

impl Distance {
    /// Minimum reliable corrected distance in millimeters.
    pub const MIN_MM: u16 = 40;
    /// Maximum reported corrected distance in millimeters.
    pub const MAX_MM: u16 = 1200;

    /// Apply calibration `correction` and filter readings outside `MIN_MM..=MAX_MM`.
    pub fn from_raw_mm(raw: u16, correction: i16) -> Self {
        let corrected = raw.saturating_add_signed(correction);
        if corrected < Self::MIN_MM {
            Self::Unavailable
        } else if corrected > Self::MAX_MM {
            Self::Far
        } else {
            Self::Mm(corrected)
        }
    }
}

#[cfg(test)]
mod distance_tests {
    use super::Distance;

    #[test]
    fn correction_and_range_boundaries() {
        assert_eq!(Distance::from_raw_mm(222, -20), Distance::Mm(202));
        assert_eq!(Distance::from_raw_mm(5, -20), Distance::Unavailable);
        assert_eq!(Distance::from_raw_mm(59, -20), Distance::Unavailable);
        assert_eq!(Distance::from_raw_mm(60, -20), Distance::Mm(40));
        assert_eq!(Distance::from_raw_mm(1200, 0), Distance::Mm(1200));
        assert_eq!(Distance::from_raw_mm(1200, -20), Distance::Mm(1180));
        assert_eq!(Distance::from_raw_mm(1190, 20), Distance::Far);
    }
}

/// Telemetry data from various sensors.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Data {
    DistanceFront(Distance),
    DistanceBack(Distance),
    /// Wheel encoder telemetry. Sent continuously without subscription,
    /// at a fixed interval configured in engine settings (default 100ms).
    Encoder {
        /// Cumulative angle of left drive shaft, rad.
        left_rad: f32,
        /// Cumulative angle of right drive shaft, rad.
        right_rad: f32,
        /// Angular velocity of left drive shaft, rad/s.
        left_rad_s: f32,
        /// Angular velocity of right drive shaft, rad/s.
        right_rad_s: f32,
    },
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum I2cSensor {
    /// Measures distance, detects obstacle.
    Distance,
    /// Detects no ground under the robot (cliffs, stairs).
    Cliff,
    /// Inertial Measurement Unit, measures acceleration and rotation.
    Imu,
}
