# Control — Jetson Orin Nano

Tokio application on Jetson Orin Nano. Owns the serial link to Engine (STM32). Service mode reads and logs telemetry; foreground mode also supports keyboard telecontrol.

## ROS 2 Jazzy telemetry

In service mode, Control runs the `/tarantas_control` node via `ros2-client` (pure RustDDS) and does not link to the Jetson ROS installation. Interactive mode does not start the ROS node.

| Topic                  | Type                         | Frame              |
|:-----------------------|:-----------------------------|:-------------------|
| `/sensors/range/front` | `sensor_msgs/msg/Range`      | `range_front_link` |
| `/sensors/range/rear`  | `sensor_msgs/msg/Range`      | `range_rear_link`  |
| `/sensors/encoders`    | `sensor_msgs/msg/JointState` | —                  |

Ranges are in metres, timestamped on UART receipt (no MCU timestamp). The provisional measurement bounds are 0.04–1.20 m. Out-of-range, unavailable, and suspect near values map to NaN, not free space. Best-effort/volatile QoS; no updates while UART reports are absent. Frame IDs identify sources; mounting TF is not published yet. Use for bench monitoring, not navigation clearance.

Encoder joint states (`left_drive_joint`, `right_drive_joint`) forward firmware rad and rad/s directly. Signs are passed through; validate physical wiring and sign before interpreting direction. This is not chassis odometry. Control keeps UART logs and takes no commands from ROS. IMU and camera integration are deferred.

## Build

```bash
cargo check_c        # Check compilation on the host
cargo test -p control # Run Control and ROS telemetry tests
just build-control   # Cross-build Control for Jetson
```

See [Jetson setup](SETUP.md) for deployment and read-only browser monitoring.
