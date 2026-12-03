//! Local emergency-stop handling on STM32.
//! Higher-level control runs on Jetson and communicates via UART.

use crate::{
    bus::{SystemError, bus::inbound},
    drivers::led::LedCmd,
};
use defmt::error;
use protocol::movements::MoveCmd;

/// Trigger an emergency stop due to the given cause.
pub fn emergency_stop(cause: SystemError) {
    error!("emergency stop triggered ({})!", cause);
    inbound::MOVE_CMD.signal(MoveCmd::stop());
    inbound::LED.signal(LedCmd::Blink(10));
}
