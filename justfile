# Build, check, and deploy Tarantas from the workspace root.
# Remote Jetson recipes require TARANTAS_JETSON (e.g. export TARANTAS_JETSON="user@host")
# to be set in the environment; this file intentionally defines no default host.

set positional-arguments
set shell := ["bash", "-uc"]

jetson_target := "aarch64-unknown-linux-gnu"

# Check firmware and Engine for STM32, Control for the host.
check: check-firmware check-engine check-control

check-firmware:
    cargo check_f

check-engine:
    cargo check_e

check-control:
    cargo check_c

# Build Control for Jetson (glibc 2.35 baseline, includes ROS 2 Jazzy telemetry).
build-control:
    cargo zigbuild --release --target {{ jetson_target }}.2.35 -p control

# Program STM32 and attach RTT. Requires hardware authorization.
flash:
    cargo flash

# Build, install, and restart the existing Jetson service.
deploy: build-control deploy-only

# Install the already-built binary and restart the existing service.
deploy-only:
    bash deploy/install-control "$TARANTAS_JETSON" binary "target/{{ jetson_target }}/release/tarantas-control"
    ssh -- "$TARANTAS_JETSON" 'sudo -n systemctl restart tarantas-control.service'

# Install the systemd unit without enabling or starting it.
deploy-service:
    bash deploy/install-control "$TARANTAS_JETSON" unit deploy/tarantas-control.service
    ssh -- "$TARANTAS_JETSON" 'sudo -n systemctl daemon-reload'

# First deployment: build locally before making any remote changes.
deploy-initial: build-control deploy-service deploy-only

ssh:
    ssh -- "$TARANTAS_JETSON"

# Follow service logs for up to 20 seconds on the Jetson.
logs:
    ssh -- "$TARANTAS_JETSON" 'timeout 20s journalctl -u tarantas-control.service -f'; rc=$?; test "$rc" -eq 0 || test "$rc" -eq 124

logs-last n="50":
    case "$1" in ''|*[!0-9]*) echo 'Expected a numeric line count' >&2; exit 2 ;; esac; ssh -- "$TARANTAS_JETSON" "journalctl -u tarantas-control.service -n $1 --no-pager"

status:
    ssh -- "$TARANTAS_JETSON" 'systemctl status tarantas-control.service --no-pager'

restart:
    ssh -- "$TARANTAS_JETSON" 'sudo -n systemctl restart tarantas-control.service'

stop:
    ssh -- "$TARANTAS_JETSON" 'sudo -n systemctl stop tarantas-control.service'

start:
    ssh -- "$TARANTAS_JETSON" 'sudo -n systemctl start tarantas-control.service'

# Stop the service before opening the UART interactively; do not auto-restart.
run-interactive:
    ssh -t -- "$TARANTAS_JETSON" 'sudo -n systemctl stop tarantas-control.service && exec env -u TARANTAS_MODE /usr/local/bin/tarantas-control'
