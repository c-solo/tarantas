# Jetson Control setup

The project Jetson Orin Nano runs JetPack 7.2.1 / Ubuntu 24.04. The ARM64 Control binary targets glibc 2.35, publishes ROS 2 Jazzy sensor topics via RustDDS, and does not link against system ROS libraries. Keep motor power disconnected for UART bench tests.

## Build and install

On the build host, install `just`, `cargo-zigbuild`, and Zig 0.16 or later. Zig 0.15 rejects the AArch64 linker flag used by the current Rust nightly. From the workspace root:

```bash
rustup target add aarch64-unknown-linux-gnu
just check
just build-control
```

On the build host, `export TARANTAS_JETSON=user@host` (e.g. in `~/.bashrc`); `justfile` has no default. Use a non-root SSH account with passwordless `sudo` for installation and service management. The installer renders the systemd unit with that account and the supplementary group `dialout`.

On Jetson, `/dev/ttyTHS1` must be free of other users, including the serial console. Interactive Control also needs direct UART access (normally membership in `dialout`).

With explicit authorization for remote changes, run `just deploy-initial` for the first install. It builds first, installs the unit, reloads systemd, then installs the binary and starts the service. For updates, use `just deploy`; use `just deploy-service` separately when the unit changes. Update STM32 and Control together when UART fields change units (old encoder reports used mm and mm/s; current reports use rad and rad/s). Installation does not enable launch at boot. If desired, enable it explicitly on the Jetson after bench verification with `sudo systemctl enable tarantas-control.service`.

```bash
just status
just logs-last 50
just logs           # follows logs for up to 20 seconds
```

In service mode Control reads and logs UART reports without starting a keyboard task or sending movement commands. `just run-interactive` stops the service before taking the same UART for telecontrol. It leaves the service stopped on exit. Do not use telecontrol on powered drive hardware until movement safety has been verified.

## Local dashboard (no account)

Open `http://<jetson-ip>:8080/` from the trusted LAN. Home shows the TR300-P chassis, live ranges in centimetres, and 60 seconds of history. The animation uses signed `/sensors/encoders` velocities; without fresh encoder data the model does not move. The sidebar lists the ROS graph and lets users inspect up to eight topics at once. `/api/ranges` supplies range JSON in metres; `/api/topics` exposes the graph and bounded previews of selected messages. Topics with no publisher wait for messages. Unknown or mixed message types are listed but are not decoded. Large arrays are truncated. No SSH tunnel, Foxglove, or ROS installation is needed on the viewing device.

The monitor uses the installed Jazzy `rclpy` and binds only to the Jetson LAN address. It cannot publish commands; the HTTP endpoint has no authentication or TLS and can expose ROS logs as well as sensor data. Do not expose it outside the trusted LAN. The transient `tarantas-monitor.service` does not start at boot and is independent of Control and Foxglove.

To recreate the service on the Jetson after a reboot, with `monitor.py`, `topics.py`, `index.html`, `overview.svg`, and `track-motion.js` from `control/monitor/` already copied to `~/.local/share/tarantas-monitor-v3/`, replace `<jetson-ip>` with the Jetson LAN address:

```bash
JETSON_IP='<jetson-ip>'
sudo systemd-run --unit=tarantas-monitor --collect --uid="$(id -un)" \
  --property=Type=exec --property=NoNewPrivileges=yes --property=TimeoutStopSec=5s \
  /bin/bash -c 'source /opt/ros/jazzy/setup.bash; exec /usr/bin/python3 "$1" --bind "$2" --port 8080' \
  tarantas-monitor "$HOME/.local/share/tarantas-monitor-v3/monitor.py" "$JETSON_IP"
```

## ROS 2 Jazzy and optional Foxglove monitoring

The project Jetson already has [ROS 2 Jazzy `ros-base`](https://docs.ros.org/en/jazzy/Installation/Ubuntu-Install-Debs.html). From the Mac, build with `just build-control`. For an authorized Jetson update, use `just deploy` to build, install, and restart.

Check on the Jetson over SSH (default ROS domain `0`; use the same `ROS_DOMAIN_ID` for Control, CLI, and bridge if overriding):

```bash
source /opt/ros/jazzy/setup.bash
ros2 node list
ros2 topic list -t
ros2 topic echo --once --qos-reliability best_effort /sensors/range/front
ros2 topic echo --once --qos-reliability best_effort /sensors/range/rear
```

For the [Foxglove web app](https://app.foxglove.dev/), use Chrome. On the project Jetson, `ros-jazzy-foxglove-bridge` is installed and runs as the transient `tarantas-foxglove.service`, bound to `<jetson-ip>:8765`. It only streams `/sensors/...` and does not let clients publish or call services. It does not start after reboot. The LAN endpoint has no authentication or TLS; never forward it on the router. To run the same bridge manually when the service is not running:

```bash
JETSON_IP='<jetson-ip>' # Replace with the Jetson LAN address.
source /opt/ros/jazzy/setup.bash
timeout 20m ros2 launch foxglove_bridge foxglove_bridge_launch.xml \
  address:="$JETSON_IP" remote_access:=false sysinfo:=false \
  topic_whitelist:="['^/sensors/.*$']" capabilities:="['connectionGraph']"
```

On the Mac, sign in at [app.foxglove.dev](https://app.foxglove.dev/) first. The login page has no connection controls. In the app, choose **Open connection → Foxglove WebSocket** and enter `ws://<jetson-ip>:8765`. This is a WebSocket endpoint, not a page to open in the browser address bar. Allow local network access if Chrome asks. No ROS or SSH tunnel is required on the Mac. If browser policy blocks the connection, use Foxglove Desktop with the same URL. In **Raw Messages** inspect both topics; in **Plot** graph `/sensors/range/front.range` and `/sensors/range/rear.range` (metres). Check for fresh samples after moving a target. `NaN` is not a valid range; try a target 10–30 cm away.

Camera and SLAM are deferred.
