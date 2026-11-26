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
    /// Preserve raw out-of-range readings; clamp negative calibration to zero.
    pub fn from_raw_mm(raw: u16, correction: i16) -> Self {
        let corrected = raw.saturating_add_signed(correction);
        if corrected > 1200 {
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
        assert_eq!(Distance::from_raw_mm(5, -20), Distance::Mm(0));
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
    /// Wheel encoder odometry. Sent continuously without subscription,
    /// at a fixed interval configured in engine settings (default 100ms).
    Encoder {
        /// Distance traveled by left wheels, mm.
        left_mm: f32,
        /// Distance traveled by right wheels, mm.
        right_mm: f32,
        /// Left wheels speed, mm/s.
        left_speed: f32,
        /// Right wheels speed, mm/s.
        right_speed: f32,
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
