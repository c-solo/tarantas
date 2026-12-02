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
just check                              # Check firmware, engine, and control
cargo test -p protocol --features tokio  # Protocol tests
just build-control                      # Cross-build Control for Jetson
just flash                              # Flash STM32 + RTT (requires authorization)
```

For Jetson, set `TARANTAS_JETSON=user@host` in your shell environment, then use `just deploy-initial` for the first installation and `just deploy` for updates. Both start or restart the service and require authorization. See [Jetson setup](control/SETUP.md) for prerequisites.

## Docs

- [Engine](engine/README.md) — STM32 wiring, pinout, flashing, bench test levels
- [Control](control/README.md) — Jetson Orin Nano
- [Wiring schema](docs/wiring.md) — full chassis wiring reference
- [BOM](docs/BOM.md) — bill of materials
