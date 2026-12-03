# Tarantas Project Guide

Tracked home/outdoor robot on a `TR300-P` chassis. The STM32 Engine and Jetson Control nodes communicate over UART. Read `README.md`, `docs/wiring.md`, and `tmp/decisions.md` (if present) before acting. Talk to the user in Russian; write agent-facing docs and code comments in concise English.

## Architecture

| Crate      | Path              | Target                      | Role                                                 |
|------------|-------------------|-----------------------------|------------------------------------------------------|
| `protocol` | `protocol/`       | `no_std` by default         | Shared `Command` and `Report` types and serial codecs |
| `engine`   | `engine/lib/`     | `thumbv7em-none-eabihf`      | Embassy drivers, inter-task bus, and safety logic   |
| `firmware` | `engine/firmware` | `thumbv7em-none-eabihf`      | `no_std` entry point, peripheral setup, task wiring  |
| `control`  | `control/`        | `aarch64-unknown-linux-gnu`  | Jetson Tokio app, serial bridge, and WASD telecontrol |

- **UART protocol:** Control sends `Command`; Engine sends `Report`. Serde/postcard payloads use COBS framing with a `0x00` delimiter. `protocol/src/codec/mod.rs` contains typed `EngineCodec` and `ControlCodec`; the `tokio` feature adds Tokio codec adapters in `codec/tokio.rs`. The `defmt` feature enables firmware logging formats. Control uses `tokio-serial`.
- **Inter-task bus:** `engine/lib/src/bus/bus.rs` uses Embassy `Signal` (latest value wins) and `Channel` (queued). `inbound` is Control to Engine, `outbound` is Engine to Control, and `internal` is Engine to Engine. Engine owns motor PWM, QEI encoders, distance sensing, and the 500 ms command watchdog.

## Hardware

- **Engine:** `STM32G431CBU6` (WeAct Black Pill, rated up to 170 MHz). `PC6` is the active-low LED; `PC13` is KEY. `I2C1` uses `PA15` (SCL) and `PB9` (SDA). Never use `PB8` for SCL: it is tied to `BOOT0`.
- **SWD:** ST-Link V2 `GND` to `G`, `SWCLK` to `CLK`, `SWDIO` to `IO`. Power the board separately via USB-C for sensor tests; do not also feed power from ST-Link.
- **Control:** Jetson Orin Nano 8 GB, JetPack 7.2.1 (Ubuntu 24.04), ROS 2 Jazzy, OAK-D Lite stereo depth camera. SSH target: `$TARANTAS_JETSON` (local details in `tmp/jetson.md`). Inventory: `../hardware/jetson/README.md`.
- **UART:** 115200 baud; STM32 USART2 `PA2` TX and `PA3` RX with DMA; Jetson `/dev/ttyTHS1`.
- **Drive and power:** Two JGB37-520 12 V motors with Hall encoders, one BTS7960 driver per motor. Planned: 3S LiPo for motors and 4S LiPo via a suitable converter for Jetson. STM32 power and the complete wiring remain to be verified before connection.

## Build, Test & Deploy

Run `just` recipes from the workspace root. See [Jetson setup](control/SETUP.md) for prerequisites and remote effects.

Use Rust nightly (`rust-toolchain.toml`) and Rust 2024. Follow `rustfmt.toml` (`imports_granularity = "Crate"`, `merge_derives = false`). Cargo targets and aliases are configured in `.cargo/config.toml` files.

```bash
just check                              # Check firmware, engine, and control
cargo check_f                           # Check firmware on the STM32 target
cargo check_e                           # Check engine on the STM32 target
cargo check_c                           # Check control on the host
cargo test -p protocol --features tokio  # Test framing and Tokio codecs
just build-control                      # Cross-build control with cargo-zigbuild (glibc 2.35)
just flash                              # Build, flash STM32, and view RTT logs
just deploy                             # Update Control and restart the installed unit
just deploy-initial                     # First install: unit, binary, and service start
```

`cargo flash` is equivalent to `just flash`. The Cargo runner is `probe-rs run --chip STM32G431CBUx`. The `firmware` profile inherits `debug = 2` for defmt ELF metadata and optimizes for size. `.cargo/config.toml` sets the compile-time `DEFMT_LOG` filter. Exit RTT with `Ctrl+C`.

## Rules & Safety

- **MCP first:** Try relevant MCP tools before shell or manual alternatives. Prefer RustRover MCP for project search, navigation, inspections, and refactoring. Use `rg`, `grep`, or other fallbacks only when the relevant MCP tool is unavailable, fails, or cannot perform the operation.
- **Discuss before coding:** Present the approach and get user approval before changing code. Append technical decisions to `tmp/decisions.md`, newest last.
- **Verify compilation:** Always run `just check` (or the relevant `cargo check_f`, `cargo check_e`, or `cargo check_c`) after code edits.
- **Audit async blocking:** Inspect direct calls and callees for blocking I/O, sleeps, waits, and busy loops. Prefer yielding or offloading. Allow blocking only with a nearby comment justifying its purpose, worst-case duration (including failures), and impact on the executor's timing budget. No unbounded waits.
- **Hardware and remote safety:** Never flash STM32, deploy or restart `tarantas-control`, or send motor movement commands without explicit user confirmation. Set remote-side timeouts for streaming commands, e.g. `ssh "$TARANTAS_JETSON" 'timeout 20 journalctl -u tarantas-control -f'`. Close SSH and probe-rs sessions before finishing.
- **Local changes only:** Do not commit or push without explicit user permission.
