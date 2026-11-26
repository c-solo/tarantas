//! Shared I2C guard for bounded initialization of third-party sensor drivers.
//! A deadline rejects the *next* transaction; an in-flight transaction is bounded
//! separately by the underlying I2C peripheral timeout.

use embassy_stm32::i2c::Error;
use embassy_time::Instant;
use embedded_hal::i2c::{ErrorType, I2c, Operation};

pub struct GuardedI2c<B> {
    bus: B,
    deadline: Option<Instant>,
}

impl<B> GuardedI2c<B> {
    pub fn new(bus: B) -> Self {
        Self {
            bus,
            deadline: None,
        }
    }

    /// Scope the guard to one sensor's initialization; call `clear_deadline`
    /// before using the shared bus for normal measurements.
    pub fn set_deadline(&mut self, deadline: Instant) {
        self.deadline = Some(deadline);
    }

    pub fn clear_deadline(&mut self) {
        self.deadline = None;
    }
}

impl<B: I2c<Error = Error>> ErrorType for GuardedI2c<B> {
    type Error = Error;
}

impl<B: I2c<Error = Error>> I2c for GuardedI2c<B> {
    fn transaction(&mut self, address: u8, operations: &mut [Operation<'_>]) -> Result<(), Error> {
        if self.deadline.is_some_and(|limit| Instant::now() >= limit) {
            return Err(Error::Timeout);
        }
        self.bus.transaction(address, operations)
    }
}
