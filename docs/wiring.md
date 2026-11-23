# Chassis Control System Wiring Schema

**Board:** STM32G431CBU6 "WeAct Black Pill"
**Development Language:** Rust (`embassy-stm32`)
**Architecture:** Differential Drive (Skid-Steer), 2 encoder channels.

---

### Global Rust Configuration

- tim8: timer 8 is used as embassy time driver (add time-driver-tim8 for embassy-stm32)

---

## Pinout Map

### 1. Main Computer Communication (Jetson Orin Nano)
*Protocol: UART (Serial). Baud-rate: 115200+. Device on Jetson: `/dev/ttyTHS1`.*

| STM32 Pin | Function  | Connection (Jetson Orin Nano) | Notes                        |
|:----------|:----------|:------------------------------|:-----------------------------|
| **PA2**   | USART2_TX | **UART1 RXD** (Pin 10)        | Data FROM Robot TO Jetson    |
| **PA3**   | USART2_RX | **UART1 TXD** (Pin 8)         | Data FROM Jetson TO Robot    |
| **GND**   | Ground    | **GND** (Pin 6/9/14)          | **MUST** share common ground |

*> Note: Jetson Orin Nano uses 3.3V logic on UART — same as STM32, no level shifter needed.*

### 2. Motors (Power Stage)
*Drivers: 2x BTS7960. Timers used in PWM Generation mode.*

| STM32 Pin | Timer/Channel | Rust Function | Connection (Drivers)                     |
|:----------|:--------------|:--------------|:-----------------------------------------|
| **PA6**   | TIM3_CH1      | `SimplePwm`   | **Left** BTS7960 -> **RPWM** (Forward)   |
| **PA7**   | TIM3_CH2      | `SimplePwm`   | **Left** BTS7960 -> **LPWM** (Backward)  |
| **PB6**   | TIM4_CH1      | `SimplePwm`   | **Right** BTS7960 -> **RPWM** (Forward)  |
| **PB7**   | TIM4_CH2      | `SimplePwm`   | **Right** BTS7960 -> **LPWM** (Backward) |
| **TBD**   | Power         | -             | **R_EN**, **L_EN**, **VCC**: verify exact board and logic levels |
| **GND**   | Ground        | -             | **GND** (Driver logic)                   |

*> Motor supply plan: 3S LiPo to driver B+/B−; M+/M− to motors. Verify fuses, switching, and driver logic voltage before connecting.*

### 3. Encoders (Feedback)
*Wheel speed reading. Hardware timers used in QEI mode. Reading FRONT wheels only.*

| STM32 Pin | Timer    | Rust Function | Connection (Encoders)              |
|:----------|:---------|:--------------|:-----------------------------------|
| **PA8**   | TIM1_CH1 | `Qei`         | **Left** Front -> Phase **A**      |
| **PA9**   | TIM1_CH2 | `Qei`         | **Left** Front -> Phase **B**      |
| **PA0**   | TIM2_CH1 | `Qei`         | **Right** Front -> Phase **A**     |
| **PA1**   | TIM2_CH2 | `Qei`         | **Right** Front -> Phase **B**     |
| **TBD**   | Power    | -             | Verify encoder VCC and A/B logic levels |
| **GND**   | Ground   | -             | Encoder ground; verify actual pinout      |

*> Verify encoder output levels and pinout for the actual module before connecting to the STM32. The board KEY is PC13; verify PA0 circuitry on the actual board.*

### 4. Sensors (Navigation & Obstacle Avoidance)

- **BNO085** - 9-DOF IMU (Inertial Measurement Unit)
- **VL53L0X** - Distance Sensor 
- **VL6180X** - Candidate cliff sensor; driver not implemented, final choice pending

*Bus: I2C1. Address Conflict Resolution: GPIO Control (XSHUT).*

All sensors share the I2C bus (PA15/PB9). Since VL53L0X and VL6180X share the default address `0x29`,
their **XSHUT** pins must be connected to individual GPIOs. The MCU must enable them sequentially
at startup to assign unique addresses (e.g., `0x30`, `0x31`...).

*> Warning: Do NOT use PB8 for I2C SCL — on WeAct G431 board PB8 is BOOT0. Sensor pull-ups on SCL will pull BOOT0 HIGH and chip enters bootloader instead of running firmware.*

| STM32 Pin | Function | Device                   | Device Pin        |
|:----------|:---------|:-------------------------|:------------------|
| **PA15**  | I2C1_SCL | All Sensors              | **SCL**           |
| **PB9**   | I2C1_SDA | All Sensors              | **SDA**           |
| **3.3V**  | Power    | All Sensors              | **VIN / VCC**     |
| **GND**   | Ground   | All Sensors              | **GND**           |
| **PB0**   | GPIO_OUT | VL53L0X (Front Distance) | **XSHUT**         |
| **PB1**   | GPIO_OUT | VL53L0X (Back Distance)  | **XSHUT**         |
| **PB12**  | Planned  | Front cliff sensor       | Enable pin TBD    |
| **PB13**  | Reserved | Rear cliff sensor        | Deferred          |

### 5. Power

*Provisional two-battery plan. Converter, fuses, switching and charging arrangements require verification before wiring.*

| Path       | Source         | Converter  | Voltage    | Feeds                     |
|:-----------|:---------------|:-----------|:-----------|:--------------------------|
| **Motors** | 3S LiPo        | —          | up to 12.6V | BTS7960 drivers (B+/B-)  |
| **Jetson** | 4S LiPo        | TBD        | up to 16.8V | Verify carrier and converter |
| **STM32**  | Jetson USB     | —          | 5V USB-C    | Planned; verify USB capacity |

**GND:** The motor driver logic and STM32 need a common signal reference. Design the common-ground path and fusing for separate batteries; never connect the 3S and 4S packs in parallel.

**Noise filtering:**
- Select converter input/output capacitance from its datasheet; verify startup and load transients.
- Consider input decoupling at each BTS7960 and ferrites on motor leads if measurements show interference.

### 6. Component Layout

*Separate power and logic zones to minimize EMI from motor drivers.*

```
┌──────────────────────────────────────┐
│  REAR (power zone)                   │
│  [Battery 3S]  [BTS7960]             │
│  short thick wires to motors         │
├──────────────────────────────────────┤
│  FRONT (logic zone)                  │
│  [STM32]  [Jetson]  [OAK-D Lite]     │
│  [Buck converter]  [Sensors]         │
└──────────────────────────────────────┘
```

**Rules:**
- BTS7960 at least 5-10cm away from STM32/Jetson
- Motor power wires: short, twisted pair (M+/M- together). Never parallel to UART
- UART wires (PA2/PA3): short (10-15cm), twist TX/GND and RX/GND pairs. Cross power wires at 90° if needed
- Signal wires (I2C, encoders): 22-26 AWG, away from motor power wires
- Power wires (battery, motors): 14-18 AWG

### 7. Miscellaneous (Debug & Status)

| STM32 Pin      | Purpose                                                              |
|:---------------|:---------------------------------------------------------------------|
| **PC6**        | On-board Blue LED (Active Low). Use for "Heartbeat" indication.      |
| **PC13**       | On-board KEY button.                                                 |
| **G, CLK, IO** | ST-Link V2 header (GND, SWCLK, SWDIO). For flashing and RTT logging. |

---
