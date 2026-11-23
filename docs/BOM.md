# Bill of Materials

Inventory and verification are tracked locally in `tmp/inbox/bench-checklist.md`. A checkmark indicates reported presence, not a functional test.

## Compute

- [x] Jetson Orin Nano 8 GB Developer Kit and cooling.
- [x] STM32G431CBU6 WeAct Black Pill.
- [x] OAK-D Lite stereo depth camera.
- [x] NVMe SSD, 500 GB, for Jetson; model not recorded.

## Drive

- [x] TR300-P tracked chassis, black; vendor dimensions 300 × 240 × 125 mm.
- [x] Two JGB37-520 motors, 12 V, 333 RPM, with encoders.
- [x] BTS7960 / IBT-2 drivers: present, quantity and operation to verify. Two required.

## Sensors

- [x] VL53L0X obstacle rangefinders: two black modules and one purple spare; verify both channels.
- [x] TOF400C / VL53L1X long-range sensor: present; firmware support not implemented.
- [x] BNO08x IMU: board present, owner reports BNO085; firmware support not implemented.
- [x] TOF050C / VL6180X: one module present; cliff sensor choice and driver not finalized.

## Power

- [x] Motor battery: 3S LiPo, 6200 mAh, 50C. Full charge 12.6 V.
- [x] Logic battery: 4S LiPo, 5200 mAh. Full charge 16.8 V.
- [ ] Balance charger: verify 3S/4S support and battery manuals before charging.

Do not connect a fully charged 4S pack directly to 12 V motors. The exact Jetson and STM32 power arrangement remains under review.
