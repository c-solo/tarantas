# Engine — STM32G431 Wiring

## Overview

Proposed hardware layout, not a verified power wiring diagram. Direct 4S supply and Jetson USB power for STM32 are planned; protection, fusing, and ground paths remain under review.

See the [system overview diagram](../docs/overview.mmd).

## Flashing

ST-Link V2 connects to WeAct board via 3 wires:

| ST-Link | WeAct board |
|:--------|:------------|
| GND     | G           |
| SWCLK   | CLK         |
| SWDIO   | IO          |

Board needs separate USB-C power — ST-Link 3.3V is too weak for sensors.

```bash
cargo flash      # Build release + flash + RTT logs (Ctrl+C to exit)
```

Requires `probe-rs` (`cargo install probe-rs-tools`). `DEFMT_LOG` in `.cargo/config.toml` controls log level.

## Pinout

Docs: [Datasheet STM32G431CB](https://www.st.com/resource/en/datasheet/stm32g431cb.pdf), [Reference Manual RM0440](https://www.st.com/resource/en/reference_manual/rm0440-stm32g4-series-advanced-armbased-32bit-mcus-stmicroelectronics.pdf)

### Pins

| Pin      | Function | Timer/Bus | Connection             | Notes                            |
|:---------|:---------|:----------|:-----------------------|:---------------------------------|
| **PA0**  | QEI CH1  | TIM2_CH1  | Encoder Right, Phase A | Verify board circuitry           |
| **PA1**  | QEI CH2  | TIM2_CH2  | Encoder Right, Phase B |                                  |
| **PA2**  | UART TX  | USART2    | Jetson Pin 10 (RXD)    | TX/RX crossover                  |
| **PA3**  | UART RX  | USART2    | Jetson Pin 8 (TXD)     | TX/RX crossover                  |
| **PA6**  | PWM      | TIM3_CH1  | BTS7960 Left RPWM      | Forward                          |
| **PA7**  | PWM      | TIM3_CH2  | BTS7960 Left LPWM      | Backward                         |
| **PA8**  | QEI CH1  | TIM1_CH1  | Encoder Left, Phase A  |                                  |
| **PA9**  | QEI CH2  | TIM1_CH2  | Encoder Left, Phase B  |                                  |
| **PB0**  | GPIO OUT | —         | VL53L0X Front XSHUT    | Sensor power control             |
| **PB1**  | GPIO OUT | —         | VL53L0X Back XSHUT     | Sensor power control             |
| **PB6**  | PWM      | TIM4_CH1  | BTS7960 Right RPWM     | Forward                          |
| **PB7**  | PWM      | TIM4_CH2  | BTS7960 Right LPWM     | Backward                         |
| **PA15** | I2C SCL  | I2C1      | All sensors SCL        | Not PB8! PB8=BOOT0 on WeAct G431 |
| **PB9**  | I2C SDA  | I2C1      | All sensors SDA        | Pull-ups usually on modules      |
| **PB12** | Planned  | —         | Front cliff sensor     | Sensor and driver not finalized  |
| **PB13** | Reserved | —         | Rear cliff sensor      | Deferred                         |
| **PC6**  | GPIO OUT | —         | Onboard LED            | Active Low, heartbeat            |
| **PC13** | Input    | —         | Onboard KEY button     |                                  |

### Timers

| Timer     | Type            | Purpose             | Pins     | Freq / Mode  |
|:----------|:----------------|:--------------------|:---------|:-------------|
| **TIM1**  | Advanced        | Encoder Left (QEI)  | PA8, PA9 | Encoder mode |
| **TIM2**  | GP 32-bit       | Encoder Right (QEI) | PA0, PA1 | Encoder mode |
| **TIM3**  | General Purpose | Motor Left (PWM)    | PA6, PA7 | 20 kHz PWM   |
| **TIM4**  | General Purpose | Motor Right (PWM)   | PB6, PB7 | 20 kHz PWM   |
| **TIM6**  | Basic           | Free                | —        |              |
| **TIM7**  | Basic           | Free                | —        |              |
| **TIM8**  | Advanced        | Embassy time driver | —        | Internal     |
| **TIM15** | General Purpose | Free                | —        |              |
| **TIM16** | General Purpose | Free                | —        |              |
| **TIM17** | General Purpose | Free                | —        |              |

### Power

| Pin      | Connection                                       |
|:---------|:-------------------------------------------------|
| **5V**   | STM32 USB-C; Jetson USB is a proposed option       |
| **3.3V** | Verify each driver, encoder, and sensor module's voltage and logic limits before connecting |
| **GND**  | Common for all devices                           |

## I2C Sensor Init

All sensors share I2C1 (PA15/PB9, 400 kHz). Both VL53L0X wake at default address 0x29. Firmware uses the XSHUT sequence below; it has not been verified on hardware:

1. All XSHUT pins start LOW — sensors sleeping.
2. Set PB0 HIGH — front sensor wakes at 0x29. Assign address 0x30.
3. Set PB1 HIGH — back sensor wakes at 0x29. Assign address 0x31.
4. Both sensors now on unique addresses, ready to poll.

Distance readings use corrected millimeters, `Far` beyond 1200 mm and `Unavailable` for failed or stale readings. Front correction is -20 mm and rear correction is 0 mm; calibration requires hardware verification. Each sensor starts before motor tasks with a 300 ms I2C guard deadline (plus up to one 2 ms in-flight transaction); the guard rejects subsequent requests after the deadline. Runtime readiness is probed every 50 ms; `WouldBlock` does not wait for a measurement. Two sensors may use up to six synchronous I2C transactions per polling pass (2 ms timeout each, ~12 ms plus overhead in the failure case). Actual motor-task jitter and timing under bus faults remain unmeasured. Last available values are reported every second by default; failed or stale channels report `Unavailable`, independently of the other sensor.

BNO08x IMU address and breakout configuration require verification; firmware driver is not implemented.
If I2C is unstable — add external 4.7K pull-ups on SCL/SDA to 3.3V.

## Commands

```bash
cargo flash      # Build release + flash via ST-Link + RTT logs (Ctrl+C to exit)
cargo check_f    # Check firmware compiles
cargo check_e    # Check engine lib compiles
```
