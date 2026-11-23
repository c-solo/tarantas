# Tarantas Robot

Rust-based robot with two compute nodes communicating over UART:

- **Engine** (STM32G431) — `no_std` firmware, motors and sensors via Embassy async runtime
- **Control** (Jetson Orin Nano) — `std` application, high-level planning, uses tokio

## Crates

| Crate              | Path               | Description                                |
|:-------------------|:-------------------|:-------------------------------------------|
| `engine`           | `engine/lib`       | STM32 drivers, bus, system tasks           |
| `firmware`         | `engine/firmware`  | `#![no_std]` entry point, wires up Embassy |
| `control`          | `control`          | Jetson tokio app, serial + telecontrol     |
| `protocol`         | `protocol`         | Shared `no_std` types, postcard + COBS     |

## Commands

```bash
cargo flash      # Build release + flash STM32 via ST-Link + RTT logs
cargo check_f    # Check firmware (thumbv7em-none-eabihf)
cargo check_e    # Check engine lib
cargo check_c    # Check control (host target)
cargo test -p protocol --features tokio   # Protocol tests
```

## Docs

- [Engine](engine/README.md) — STM32 wiring, pinout, flashing, bench test levels
- [Control](control/README.md) — Jetson Orin Nano
- [Wiring schema](docs/wiring.md) — full chassis wiring reference
- [BOM](docs/BOM.md) — bill of materials
