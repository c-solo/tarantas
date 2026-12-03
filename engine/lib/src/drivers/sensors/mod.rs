//! STM32 sensor drivers and polling tasks.
//! Publishes independent front and rear range reports on the Engine bus.

use core::cell::RefCell;
use embassy_time::{Duration, Instant, Ticker};
use protocol::sensors::{Data, Distance, I2cSensor, I2cSensorCmd};
use static_cell::StaticCell;

use crate::{
    bus::{
        SystemError,
        bus::{inbound, internal, outbound},
    },
    drivers::guarded_i2c::GuardedI2c,
};
use distance::DistanceSensor;
use embassy_stm32::{
    i2c::{I2c, Master},
    mode::Blocking,
};

pub mod distance;
pub mod encoder;

pub static SHARED_I2C: StaticCell<RefCell<GuardedI2c<I2c<'static, Blocking, Master>>>> =
    StaticCell::new();

#[derive(defmt::Format)]
pub struct SensorError(&'static str);

#[embassy_executor::task]
pub async fn sensor_polling(mut front: DistanceSensor, mut back: DistanceSensor) {
    let mut ticker = Ticker::every(Duration::from_millis(50));
    let mut interval = Duration::from_secs(1);
    let mut last_front_sent: Option<Instant> = None;
    let mut last_back_sent: Option<Instant> = None;
    let mut front_value = Distance::Unavailable;
    let mut back_value = Distance::Unavailable;
    loop {
        use embassy_futures::select::{Either, select};
        match select(ticker.next(), inbound::SENSOR_CMD.receive()).await {
            Either::First(_) => {
                if let Some(result) = front.poll(Instant::now()) {
                    if result.is_err() {
                        last_front_sent = None;
                    }
                    front_value = result.unwrap_or_else(|error| {
                        defmt::warn!("front distance sensor error: {:?}", error);
                        let _ =
                            internal::ERROR.try_send(SystemError::SensorError(I2cSensor::Distance));
                        Distance::Unavailable
                    });
                }
                if let Some(result) = back.poll(Instant::now()) {
                    if result.is_err() {
                        last_back_sent = None;
                    }
                    back_value = result.unwrap_or_else(|error| {
                        defmt::warn!("back distance sensor error: {:?}", error);
                        let _ =
                            internal::ERROR.try_send(SystemError::SensorError(I2cSensor::Distance));
                        Distance::Unavailable
                    });
                }
                let now = Instant::now();
                // Track each channel independently: a full queue must not cause the
                // successful channel to starve the failed channel on every retry.
                if last_front_sent.is_none_or(|last| now.duration_since(last) >= interval)
                    && outbound::TELEMETRY
                        .try_send(Data::DistanceFront(front_value.clone()))
                        .is_ok()
                {
                    last_front_sent = Some(now);
                }
                if last_back_sent.is_none_or(|last| now.duration_since(last) >= interval)
                    && outbound::TELEMETRY
                        .try_send(Data::DistanceBack(back_value.clone()))
                        .is_ok()
                {
                    last_back_sent = Some(now);
                }
            }
            Either::Second(I2cSensorCmd::SubscribeTo {
                sensor: I2cSensor::Distance,
                poll_interval_ms,
            }) => {
                interval = Duration::from_millis(u64::from(poll_interval_ms.max(1)));
                last_front_sent = None;
                last_back_sent = None;
            }
            Either::Second(_) => defmt::warn!("sensor subscription not yet implemented"),
        }
    }
}
