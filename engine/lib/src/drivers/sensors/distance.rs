//! VL53L0X continuous ranging with bounded synchronous I2C probes.

use core::cell::RefCell;

use embassy_stm32::{
    gpio::Output,
    i2c::{I2c, Master},
    mode::Blocking,
};
use embassy_time::{Duration, Instant};
use embedded_hal_bus::i2c::RefCellDevice;
use protocol::sensors::Distance;
use vl53l0x::{Error, VL53L0x};

use crate::drivers::{guarded_i2c::GuardedI2c, sensors::SensorError};

const INIT_TIMEOUT: Duration = Duration::from_millis(300);
const STALE_TIMEOUT: Duration = Duration::from_millis(500);

type SharedI2c = RefCellDevice<'static, GuardedI2c<I2c<'static, Blocking, Master>>>;

pub struct DistanceSensor {
    name: &'static str,
    sensor: Option<VL53L0x<SharedI2c>>,
    _shutdown: Output<'static>,
    correction_mm: i16,
    last_fresh_at: Instant,
    stale_reported: bool,
}

impl DistanceSensor {
    /// Called before motor tasks are spawned. Both shutdown pins must already be low.
    pub fn init(
        name: &'static str,
        bus: &'static RefCell<GuardedI2c<I2c<'static, Blocking, Master>>>,
        mut shutdown: Output<'static>,
        addr: u8,
        correction_mm: i16,
    ) -> Self {
        bus.borrow_mut().set_deadline(Instant::now() + INIT_TIMEOUT);
        let result = (|| {
            let mut sensor = VL53L0x::new(RefCellDevice::new(bus)).map_err(map_err)?;
            sensor.set_address(addr).map_err(map_err)?;
            sensor
                .set_measurement_timing_budget(200_000)
                .map_err(|_| SensorError("timing configuration failed"))?;
            sensor
                .start_continuous(0)
                .map_err(|_| SensorError("continuous mode failed"))?;
            Ok::<_, SensorError>(sensor)
        })();
        // Always clear the guard, including when a device is absent or initialization fails.
        bus.borrow_mut().clear_deadline();
        let sensor = match result {
            Ok(sensor) => {
                defmt::info!("distance sensor '{}' initialized at 0x{:02x}", name, addr);
                Some(sensor)
            }
            Err(error) => {
                shutdown.set_low();
                defmt::warn!("distance sensor '{}': init failed: {:?}", name, error);
                None
            }
        };
        Self {
            name,
            sensor,
            _shutdown: shutdown,
            correction_mm,
            last_fresh_at: Instant::now(),
            stale_reported: false,
        }
    }

    /// One readiness probe; no loop waits for the sensor's next measurement.
    pub fn poll(&mut self, now: Instant) -> Option<Result<Distance, SensorError>> {
        // Up to three synchronous transactions per sensor, each with a 2 ms I2C timeout.
        // Two sensors can consume roughly 12 ms plus overhead in one 20 ms motor period;
        // executor jitter and hardware timing have not been measured.
        let sensor = match &mut self.sensor {
            Some(sensor) => sensor,
            None => {
                if self.stale_reported {
                    return None;
                }
                self.stale_reported = true;
                return Some(Err(SensorError("sensor not connected")));
            }
        };
        match sensor.read_range_mm() {
            Ok(raw_mm) => {
                self.last_fresh_at = now;
                self.stale_reported = false;
                defmt::debug!("distance sensor '{}': raw {} mm", self.name, raw_mm);
                Some(Ok(Distance::from_raw_mm(raw_mm, self.correction_mm)))
            }
            Err(nb::Error::WouldBlock) => {
                if !self.stale_reported && now.duration_since(self.last_fresh_at) >= STALE_TIMEOUT {
                    self.stale_reported = true;
                    Some(Err(SensorError("distance measurement stale")))
                } else {
                    None
                }
            }
            Err(nb::Error::Other(error)) => {
                if self.stale_reported {
                    None
                } else {
                    self.stale_reported = true;
                    Some(Err(map_err(error)))
                }
            }
        }
    }
}

fn map_err<E>(err: Error<E>) -> SensorError {
    match err {
        Error::InvalidDevice(_) | Error::InvalidAddress(_) | Error::InvalidArgument => {
            SensorError("invalid device or address")
        }
        Error::BusError(_) | Error::Timeout => SensorError("sensor is unavailable"),
    }
}
