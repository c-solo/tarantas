//! Error handling module for the firmware.

use crate::{
    bus::{SystemError, bus::internal},
    system::reflex::emergency_stop,
};
use defmt::error;
use protocol::sensors::I2cSensor;

/// Requests a stop on cliff errors and logs other sensor errors.
#[embassy_executor::task]
pub async fn error_handler() {
    loop {
        match internal::ERROR.receive().await {
            err @ SystemError::SensorError(I2cSensor::Cliff) => {
                emergency_stop(err);
            }
            err @ SystemError::SensorError(I2cSensor::Distance)
            | err @ SystemError::SensorError(I2cSensor::Imu) => {
                error!("{}", err);
            }
        }
    }
}
