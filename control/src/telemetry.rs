//! Read-only ROS 2 Jazzy telemetry bridge for incoming STM32 UART reports.
//!
//! Runs `/tarantas_control` on a dedicated RustDDS thread (service mode only) and publishes
//! `/sensors/range/front`, `/sensors/range/rear` (`Range`), and `/sensors/encoders` (`JointState`).

use protocol::Report;

/// Background ROS 2 publisher handle (inactive in interactive keyboard mode).
pub struct Telemetry {
    ros: Option<ros::Bridge>,
}

impl Telemetry {
    /// Spawns the ROS 2 worker thread unless `interactive` is true.
    pub fn new(interactive: bool) -> Self {
        Self {
            ros: if interactive {
                None
            } else {
                ros::Bridge::spawn()
            },
        }
    }

    /// Non-blocking enqueue of sensor reports for ROS 2 publication; drops if queue is full.
    pub fn publish(&self, report: &Report) {
        if let Some(bridge) = &self.ros {
            bridge.publish(report);
        }
    }

    /// Stops the worker thread, waiting up to 500 ms.
    pub async fn shutdown(self) {
        if let Some(bridge) = self.ros {
            bridge.shutdown().await;
        }
    }
}

mod ros {
    use std::{
        thread,
        time::{Duration, SystemTime},
    };

    use eyre::{Result, WrapErr};
    use protocol::sensors::{Data, Distance};
    use ros2_client::{
        Context, ContextOptions, MessageTypeName, Name, Node, NodeName, NodeOptions, Publisher,
        QosProfile,
        qos::{Durability, History},
    };
    use ros2_interfaces_jazzy_serde::{
        builtin_interfaces::msg::Time,
        sensor_msgs::msg::{JointState, Range},
        std_msgs::msg::Header,
    };
    use tokio::{
        runtime,
        sync::{mpsc, oneshot},
        time::timeout,
    };
    use tracing::{info, warn};

    use super::Report;

    const TOPIC_NS: &str = "/sensors/range";
    const DRIVE_JOINTS: [&str; 2] = ["left_drive_joint", "right_drive_joint"];

    #[derive(Clone, Copy)]
    enum Side {
        Front,
        Rear,
    }

    impl Side {
        fn frame_id(self) -> &'static str {
            match self {
                Self::Front => "range_front_link",
                Self::Rear => "range_rear_link",
            }
        }
    }

    pub struct Bridge {
        tx: mpsc::Sender<Sample>,
        done: oneshot::Receiver<()>,
    }

    impl Bridge {
        pub fn spawn() -> Option<Self> {
            let (tx, rx) = mpsc::channel(8);
            let (finished, done) = oneshot::channel();
            // RustDDS init can wait 10 s for discovery and Drop joins DDS threads.
            // Neither runs on the UART executor; Control waits at most 500 ms on exit.
            if let Err(err) = thread::Builder::new()
                .name("tarantas-ros2".into())
                .spawn(move || {
                    let result = runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()
                        .map_err(eyre::Report::from)
                        .and_then(|runtime| runtime.block_on(run_bridge(rx)));
                    if let Err(err) = result {
                        warn!(%err, "ROS 2 telemetry stopped; UART and logs remain available");
                    }
                    let _ = finished.send(());
                })
            {
                warn!(%err, "could not start ROS 2 worker");
                return None;
            }
            Some(Self { tx, done })
        }

        pub async fn shutdown(self) {
            drop(self.tx);
            if timeout(Duration::from_millis(500), self.done)
                .await
                .is_err()
            {
                warn!("ROS 2 worker did not stop within 500 ms");
            }
        }

        pub fn publish(&self, report: &Report) {
            let reading = match report {
                Report::Telemetry(Data::DistanceFront(d)) => Reading::Range(Side::Front, d.clone()),
                Report::Telemetry(Data::DistanceBack(d)) => Reading::Range(Side::Rear, d.clone()),
                Report::Telemetry(Data::Encoder {
                    left_rad,
                    right_rad,
                    left_rad_s,
                    right_rad_s,
                }) => Reading::Encoder {
                    rad: [*left_rad, *right_rad],
                    rad_s: [*left_rad_s, *right_rad_s],
                },
                _ => return,
            };
            let sample = Sample {
                reading,
                received_at: SystemTime::now(),
            };
            if matches!(
                self.tx.try_send(sample),
                Err(mpsc::error::TrySendError::Full(_))
            ) {
                warn!("ROS 2 telemetry queue full; dropping sample");
            }
        }
    }

    enum Reading {
        Range(Side, Distance),
        Encoder { rad: [f32; 2], rad_s: [f32; 2] },
    }

    struct Sample {
        reading: Reading,
        received_at: SystemTime,
    }

    fn ros_stamp(received_at: SystemTime) -> Result<Time> {
        // UART reports have no device timestamp; use the Jetson reception time.
        let since_epoch = received_at.duration_since(SystemTime::UNIX_EPOCH)?;
        Ok(Time {
            sec: since_epoch.as_secs().try_into()?,
            nanosec: since_epoch.subsec_nanos(),
        })
    }

    fn range_message(side: Side, distance: Distance, stamp: Time) -> Range {
        let range = match distance {
            Distance::Mm(mm) => f32::from(mm) / 1000.0,
            // Current firmware cannot distinguish all no-return and invalid cases.
            Distance::Far | Distance::Unavailable => f32::NAN,
        };
        Range {
            header: Header {
                stamp,
                frame_id: side.frame_id().to_owned(),
            },
            radiation_type: 1,                  // sensor_msgs/Range INFRARED
            field_of_view: 25_f32.to_radians(), // Nominal VL53L0X FoV.
            min_range: f32::from(Distance::MIN_MM) / 1000.0,
            max_range: f32::from(Distance::MAX_MM) / 1000.0,
            range,
            variance: 0.0, // Unknown (Jazzy Range definition).
        }
    }

    fn drive_message(rad: [f32; 2], rad_s: [f32; 2], stamp: Time) -> JointState {
        let finite = |values: [f32; 2]| {
            values
                .into_iter()
                .map(|v| {
                    if v.is_finite() {
                        f64::from(v)
                    } else {
                        f64::NAN
                    }
                })
                .collect()
        };
        JointState {
            header: Header {
                stamp,
                frame_id: String::new(),
            },
            name: DRIVE_JOINTS.map(str::to_owned).to_vec(),
            position: finite(rad),
            velocity: finite(rad_s),
            effort: Vec::new(),
        }
    }

    fn sensor_qos() -> QosProfile {
        QosProfile::publisher_default()
            .reliability_best_effort()
            .durability(Durability::Volatile)
            .history(History::KeepLast { depth: 5 })
    }

    fn make_publisher(node: &mut Node, suffix: &str) -> Result<Publisher<Range>> {
        let qos = sensor_qos();
        let topic = node.create_topic(
            &Name::new(TOPIC_NS, suffix)?,
            MessageTypeName::new("sensor_msgs", "Range"),
            &qos,
        )?;
        Ok(node.create_publisher(&topic, Some(qos))?)
    }

    async fn run_bridge(mut rx: mpsc::Receiver<Sample>) -> Result<()> {
        let domain_id = match std::env::var("ROS_DOMAIN_ID") {
            Ok(value) => value.parse::<u16>().wrap_err("invalid ROS_DOMAIN_ID")?,
            Err(std::env::VarError::NotPresent) => 0,
            Err(err) => return Err(err.into()),
        };
        eyre::ensure!(domain_id <= 232, "ROS_DOMAIN_ID must be 0..=232");
        let context = Context::with_options(ContextOptions::new().domain_id(domain_id))?;
        let mut node = context.new_node(
            NodeName::new("/", "tarantas_control")?,
            NodeOptions::new()
                .enable_rosout(false)
                .start_parameter_services(false),
        )?;
        let front = make_publisher(&mut node, "front")?;
        let rear = make_publisher(&mut node, "rear")?;
        let qos = sensor_qos();
        let topic = node.create_topic(
            &Name::new("/sensors", "encoders")?,
            MessageTypeName::new("sensor_msgs", "JointState"),
            &qos,
        )?;
        let drive: Publisher<JointState> = node.create_publisher(&topic, Some(qos))?;
        let spinner = node.spinner()?;
        info!(domain_id, "ROS 2 sensor publishers started");
        let publish = async {
            while let Some(sample) = rx.recv().await {
                let stamp = match ros_stamp(sample.received_at) {
                    Ok(stamp) => stamp,
                    Err(err) => {
                        warn!(%err, "invalid ROS 2 timestamp");
                        continue;
                    }
                };
                let write = async {
                    match sample.reading {
                        Reading::Range(side, distance) => {
                            let target = match side {
                                Side::Front => &front,
                                Side::Rear => &rear,
                            };
                            target
                                .async_publish(range_message(side, distance, stamp))
                                .await
                                .map_err(|err| format!("{err:?}"))
                        }
                        Reading::Encoder { rad, rad_s } => drive
                            .async_publish(drive_message(rad, rad_s, stamp))
                            .await
                            .map_err(|err| format!("{err:?}")),
                    }
                };
                match timeout(Duration::from_millis(100), write).await {
                    Ok(Ok(())) => {}
                    Ok(Err(err)) => warn!(%err, "ROS 2 sensor write failed"),
                    Err(_) => warn!("ROS 2 sensor write timed out"),
                }
            }
        };
        tokio::select! {
            result = spinner.spin() => result.wrap_err("ROS 2 discovery stopped"),
            _ = publish => Ok(()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn message(side: Side, distance: Distance) -> Range {
            range_message(
                side,
                distance,
                ros_stamp(SystemTime::UNIX_EPOCH + Duration::new(123, 456)).unwrap(),
            )
        }

        #[test]
        fn encoders_keep_independent_signed_rates() {
            let stamp = ros_stamp(SystemTime::UNIX_EPOCH).unwrap();
            let state = drive_message([0.0, -1.0], [1.0, f32::INFINITY], stamp);
            assert_eq!(state.name, DRIVE_JOINTS);
            assert_eq!(state.position, [0.0, -1.0]);
            assert_eq!(state.velocity[0], 1.0);
            assert!(state.velocity[1].is_nan());
            assert!(state.effort.is_empty());
        }

        #[test]
        fn range_uses_metres_and_distinct_frames() {
            let front = message(Side::Front, Distance::Mm(450));
            assert_eq!(front.range, 0.45);
            assert_eq!(front.header.frame_id, "range_front_link");
            assert_eq!(front.header.stamp.sec, 123);
            assert_eq!(front.header.stamp.nanosec, 456);
            assert_eq!(
                message(Side::Rear, Distance::Mm(1200)).header.frame_id,
                "range_rear_link"
            );
        }

        #[test]
        fn invalid_or_ambiguous_range_is_not_free_space() {
            for distance in [Distance::Unavailable, Distance::Far] {
                assert!(message(Side::Rear, distance).range.is_nan());
            }
        }
    }
}
