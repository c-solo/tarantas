# Control — Jetson Orin Nano

High-level robot control. Tokio application running on Jetson Orin Nano.

## What it does

- Serial bridge to Engine (STM32) via `tokio-serial` + `ControlCodec`
- Telecontrol via stdin (WASD)

## Planned ROS2 integration

Not implemented in the current application. Proposed library: [`ros2-client`](https://github.com/Atostek/ros2-client) — pure Rust DDS, communicates with the ROS2 ecosystem directly.
Message types: [`ros2-interfaces-jazzy-serde`](https://crates.io/crates/ros2-interfaces-jazzy-serde) — ready-made `Odometry`, `Twist`, `Range`, `TFMessage`.

### Proposed topics

| Topic              | Type                         | Direction   | Description                     |
|:-------------------|:-----------------------------|:------------|:--------------------------------|
| `/odom`            | `nav_msgs/Odometry`          | pub         | Odometry from encoders          |
| `/cmd_vel`         | `geometry_msgs/Twist`        | sub         | Movement commands → `Command`   |
| `/cliff`           | `std_msgs/Bool`              | pub         | Cliff sensor                    |
| `/distance`        | `sensor_msgs/Range`          | pub         | VL53L0x rangefinder             |
| `/tf`              | `tf2_msgs/TFMessage`         | pub         | Transform `odom → base_link`    |

### Candidate dependencies (not yet added)

```toml
ros2-client = "0.8"
ros2-interfaces-jazzy-serde = { version = "0.0.4", features = ["geometry_msgs", "nav_msgs", "sensor_msgs", "tf2_msgs", "std_msgs"] }
```

## Build

```bash
cargo check_c          # check compilation
cargo build -p control # build
```

The current Control application does not require ROS2 to build.
