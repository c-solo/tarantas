//! Communication between Core (STM32 MCU) and Main system (Jetson Orin Nano).

#![cfg_attr(not(feature = "tokio"), no_std)]

use serde::{Deserialize, Serialize};

pub mod movements;
pub mod sensors;
pub mod system;

pub mod codec;

/// Baud rate shared by the STM32 and Jetson UART endpoints.
pub const UART_BAUD_RATE: u32 = 115_200;

/// Maximum serialized message size shared by all codecs.
pub const MAX_MESSAGE_SIZE: usize = 256;

/// Commands sent from Main system (Jetson Orin Nano) to Engine (STM32 MCU).
/// There is no direct response to commands (fire and forget), instead Engine sends [`Report`]
/// messages back instantly or periodically.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Command {
    Move(movements::MoveCmd),
    Sensor(sensors::I2cSensorCmd),
    System(system::SystemCmd),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Error {
    // todo finish
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Report {
    /// Periodic updates from various sensors.
    Telemetry(sensors::Data),
    /// Immediate engine events.
    Event(EngineEvent),
    /// Response to ping command with the same nonce.
    Pong(u32),
    /// System error report.
    Error(Error),
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum EngineEvent {
    Ready,
    EmergencyStop,
    LowBattery,
    Unavailable(sensors::I2cSensor),
}
