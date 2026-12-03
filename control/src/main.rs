//! Owns the Jetson UART connection to STM32.
//! Publishes ROS telemetry in service mode or accepts keyboard input interactively.

use std::{future, time::Duration};

use control::{input::stdin_task, network::serial::SerialConnection};
use crossterm::terminal;
use eyre::Result;
use futures::{SinkExt, StreamExt};
use protocol::{Command, EngineEvent, Report, UART_BAUD_RATE, movements::MoveCmd, sensors::Data};
use tokio::{
    signal::unix::{SignalKind, signal},
    sync::mpsc,
    time::timeout,
};
use tracing::{error, info, warn};

mod telemetry;
use telemetry::Telemetry;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt::init();
    let interactive = std::env::var("TARANTAS_MODE").as_deref() != Ok("service");
    info!(
        version = env!("CARGO_PKG_VERSION"),
        interactive, "tarantas control starting"
    );

    let mut sigint = signal(SignalKind::interrupt())?;
    let mut sigterm = signal(SignalKind::terminate())?;
    let shutdown = async {
        tokio::select! {
            _ = sigint.recv() => {}
            _ = sigterm.recv() => {}
        }
    };

    let commands = if interactive {
        terminal::enable_raw_mode()?;
        let (tx, rx) = mpsc::channel(32);
        tokio::spawn(stdin_task(tx));
        Some(rx)
    } else {
        None
    };

    let telemetry = Telemetry::new(interactive);
    run_app(commands, shutdown, &telemetry).await;
    telemetry.shutdown().await;
    if interactive {
        terminal::disable_raw_mode()?;
    }
    Ok(())
}

async fn run_app(
    mut commands: Option<mpsc::Receiver<Command>>,
    shutdown: impl Future<Output = ()>,
    telemetry: &Telemetry,
) {
    tokio::pin!(shutdown);
    loop {
        if commands.as_ref().is_some_and(mpsc::Receiver::is_closed) {
            break;
        }
        info!("connecting to engine...");
        match SerialConnection::new("/dev/ttyTHS1", UART_BAUD_RATE) {
            Ok(conn) => {
                info!("connected");
                match run(conn, &mut commands, shutdown.as_mut(), telemetry).await {
                    Ok(Shutdown::Graceful) => break,
                    Ok(Shutdown::Reconnect) => {
                        warn!("connection lost, reconnecting ...");
                    }
                    Err(e) => {
                        error!("error: {e:#}, reconnecting ...");
                    }
                }
            }
            Err(e) => {
                error!("failed to connect: {e:#}");
            }
        }
        tokio::select! {
            _ = &mut shutdown => break,
            _ = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
    }
    info!("shutting down");
}

enum Shutdown {
    Graceful,
    Reconnect,
}

async fn recv_command(commands: &mut Option<mpsc::Receiver<Command>>) -> Option<Command> {
    match commands {
        Some(rx) => rx.recv().await,
        None => future::pending().await,
    }
}

async fn run(
    conn: SerialConnection,
    commands: &mut Option<mpsc::Receiver<Command>>,
    mut shutdown: impl Future<Output = ()> + Unpin,
    telemetry: &Telemetry,
) -> Result<Shutdown> {
    let mut stream = conn.stream;
    let mut sink = conn.sink;
    let interactive = commands.is_some();
    let write_timeout = Duration::from_millis(200);

    loop {
        tokio::select! {
            biased;
            _ = &mut shutdown => break,
            cmd = recv_command(commands) => {
                match cmd {
                    Some(cmd) => timeout(write_timeout, sink.send(cmd)).await??,
                    None => break,
                }
            }
            report = stream.next() => {
                match report {
                    Some(Ok(report)) => {
                        telemetry.publish(&report);
                        handle_report(&report);
                    }
                    Some(Err(e)) => {
                        error!("decode error: {e}");
                        return Ok(Shutdown::Reconnect);
                    }
                    None => return Ok(Shutdown::Reconnect),
                }
            }
        }
    }

    if interactive {
        info!("requesting motor stop");
        match timeout(write_timeout, sink.send(Command::Move(MoveCmd::stop()))).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => warn!(%err, "could not send motor stop"),
            Err(_) => warn!("timed out sending motor stop"),
        }
    }
    Ok(Shutdown::Graceful)
}

fn handle_report(report: &Report) {
    match report {
        Report::Telemetry(data) => match data {
            Data::Encoder {
                left_rad,
                right_rad,
                left_rad_s,
                right_rad_s,
            } => {
                info!(left_rad, right_rad, left_rad_s, right_rad_s, "encoder");
            }
            Data::DistanceFront(d) => info!(?d, "distance front"),
            Data::DistanceBack(d) => info!(?d, "distance back"),
        },
        Report::Event(event) => match event {
            EngineEvent::Ready => info!("engine ready"),
            EngineEvent::EmergencyStop => warn!("emergency stop"),
            EngineEvent::LowBattery => warn!("low battery"),
            EngineEvent::Unavailable(sensor) => warn!(?sensor, "sensor unavailable"),
        },
        Report::Pong(nonce) => info!(nonce, "pong"),
        Report::Error(err) => error!(?err, "engine error"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::FutureExt;

    #[test]
    fn service_has_no_command_source() {
        assert!(recv_command(&mut None).now_or_never().is_none());
    }

    #[tokio::test]
    async fn interactive_input_closure_requests_shutdown() {
        let (tx, rx) = mpsc::channel(1);
        let mut commands = Some(rx);
        tx.send(Command::Move(MoveCmd::stop())).await.unwrap();
        drop(tx);
        assert!(matches!(
            recv_command(&mut commands).await,
            Some(Command::Move(_))
        ));
        assert!(recv_command(&mut commands).await.is_none());
    }
}
