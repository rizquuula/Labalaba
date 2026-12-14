use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context};
use labalaba_daemon::infrastructure::net::{probe_port, PortState};
use tauri::Manager;

#[derive(Clone, serde::Serialize)]
pub struct DaemonConnection {
    pub base_url: String,
    pub ws_url: String,
    pub token: String,
    #[serde(skip)]
    port: u16,
}

pub struct DaemonHandle {
    pub connection: Mutex<Option<DaemonConnection>>,
    pub child: Mutex<Option<std::process::Child>>,
    /// Serializes automatic and manual startup attempts.
    starting: Mutex<()>,
    /// Why the last connection attempt failed, if it did. Lets
    /// `get_daemon_connection` report the real reason instead of timing out on a
    /// connect that already gave up.
    pub error: Mutex<Option<String>>,
    /// Set while `set_portable_mode` is stopping the daemon, moving data, and
    /// starting it again. Two of those runs interleaving would race over the
    /// marker and the port, so the second one is refused rather than queued.
    pub switching: AtomicBool,
}

impl Default for DaemonHandle {
    fn default() -> Self {
        Self {
            connection: Mutex::new(None),
            child: Mutex::new(None),
            starting: Mutex::new(()),
            error: Mutex::new(None),
            switching: AtomicBool::new(false),
        }
    }
}

impl DaemonHandle {
    pub(crate) fn connected_port(&self) -> Option<u16> {
        self.connection
            .lock()
            .unwrap()
            .as_ref()
            .map(|conn| conn.port)
    }
}

/// Connect to (or start) the daemon and publish the result into the managed
/// [`DaemonHandle`].
///
/// Runs off the main thread: `start_or_connect_daemon` waits for shutdown or
/// startup when the daemon needs replacing, and Tauri's `setup` hook runs
/// before the event loop starts — blocking there leaves an unpainted window and
/// wedges `tauri_plugin_single_instance`, whose Windows `SendMessageW` has no
/// timeout and hangs every later launch until we pump messages again.
pub fn connect_in_background(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        let state = app.state::<DaemonHandle>();
        if let Err(e) = start_daemon_if_needed(&state, start_or_connect_daemon) {
            eprintln!("Failed to connect to daemon: {e}");
        }
    });
}

#[derive(Clone, serde::Serialize)]
pub struct DaemonStatus {
    pub running: bool,
    pub port: u16,
    pub autostart: bool,
}

#[tauri::command]
pub async fn daemon_status(state: tauri::State<'_, DaemonHandle>) -> Result<DaemonStatus, String> {
    let connected_port = state.connected_port();
    let (running_port, autostart) = tauri::async_runtime::spawn_blocking(move || {
        (
            connected_port.filter(|port| is_listening(*port)),
            crate::commands::service::is_autostart_installed(),
        )
    })
    .await
    .map_err(|e| e.to_string())?;

    let port = match running_port {
        Some(port) => port,
        None => labalaba_daemon::load_settings().await.0.daemon_port,
    };
    Ok(DaemonStatus {
        running: running_port.is_some(),
        port,
        autostart,
    })
}

#[tauri::command]
pub async fn start_daemon(app: tauri::AppHandle) -> Result<(), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let state = app.state::<DaemonHandle>();
        let _ = tx.send(start_daemon_if_needed(&state, start_or_connect_daemon));
    });
    rx.await
        .map_err(|_| "daemon startup failed unexpectedly".to_string())?
}

fn start_daemon_if_needed(
    state: &DaemonHandle,
    connect: impl FnOnce() -> anyhow::Result<(DaemonConnection, Option<std::process::Child>)>,
) -> Result<(), String> {
    let _startup = state.starting.lock().unwrap();
    // Saved settings may specify a different port. Keep the current daemon
    // until it has stopped so two daemons never write to the same data.
    if state.connected_port().is_some_and(is_listening) {
        return Ok(());
    }

    *state.connection.lock().unwrap() = None;
    *state.error.lock().unwrap() = None;
    let (conn, child) = connect().map_err(|e| {
        let msg = e.to_string();
        *state.error.lock().unwrap() = Some(msg.clone());
        msg
    })?;
    let mut guard = state.child.lock().unwrap();
    if let Some(mut old) = std::mem::replace(&mut *guard, child) {
        let _ = old.try_wait();
    }
    *state.connection.lock().unwrap() = Some(conn);
    Ok(())
}

#[tauri::command]
pub fn cleanup_daemon(state: tauri::State<'_, DaemonHandle>, purge: bool) -> Result<(), String> {
    let res = tauri::async_runtime::block_on(async {
        match state.connected_port() {
            Some(port) => labalaba_daemon::cleanup::cleanup_on_port(purge, port).await,
            None => labalaba_daemon::cleanup(purge).await,
        }
    }).map_err(|e| e.to_string());
    // The daemon has been told to stop; drop our stale child handle so the Exit
    // handler doesn't later try to kill a dead pid.
    if let Some(mut old) = state.child.lock().unwrap().take() { let _ = old.try_wait(); }
    res
}

/// Records that autostart was enabled when an update install began. Written by
/// `prepare_for_update`, consumed by `restore_autostart_after_update` on the
/// next launch.
fn autostart_marker_path() -> PathBuf {
    labalaba_daemon::data_dir().join("autostart.pending")
}

/// Stop the daemon so an update installer can overwrite its binary.
///
/// The daemon is a separate process installed next to the app (see
/// `resolve_daemon_bin`) and it deliberately outlives the window. At install
/// time it therefore still holds an open handle on the very file the installer
/// wants to replace — on Windows that lock makes the install fail outright.
///
/// Call this after the update has been downloaded and its signature verified.
/// Graceful shutdown leaves managed tasks running for the next daemon to adopt.
#[tauri::command]
pub async fn prepare_for_update(app: tauri::AppHandle) -> Result<(), String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    std::thread::spawn(move || {
        let state = app.state::<DaemonHandle>();
        let _startup = state.starting.lock().unwrap();
        let _ = tx.send(stop_for_update(&state).map_err(|err| err.to_string()));
    });
    rx.await
        .map_err(|_| "daemon update preparation failed unexpectedly".to_string())?
}

fn stop_for_update(state: &DaemonHandle) -> anyhow::Result<()> {
    let active_port = state
        .connected_port()
        .unwrap_or_else(|| tauri::async_runtime::block_on(labalaba_daemon::connection_port()));
    let configured_port = tauri::async_runtime::block_on(labalaba_daemon::load_settings())
        .0
        .daemon_port;
    stop_daemon_for_replacement(active_port, configured_port)?;

    // The listener can close before a GUI-started process exits and releases
    // the executable. Keep the handle if it still needs time to shut down.
    let mut child = state.child.lock().unwrap();
    if let Some(running) = child.as_mut() {
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        while running.try_wait()?.is_none() {
            ensure!(
                Instant::now() < deadline,
                "The Labalaba daemon is still shutting down. Wait for it to exit and try again."
            );
            std::thread::sleep(CONNECT_POLL);
        }
        *child = None;
    }
    drop(child);
    *state.connection.lock().unwrap() = None;

    // The Windows installer runs `labalaba-daemon.exe cleanup` from the NSIS
    // pre-uninstall hook, and cleanup removes the autostart entry as well as
    // stopping the daemon. Record the current state so the next launch can put
    // it back rather than silently losing it on every update.
    let marker = autostart_marker_path();
    if crate::commands::service::is_autostart_installed() {
        if let Err(e) = std::fs::write(&marker, "1") {
            eprintln!(
                "could not record autostart state at {}: {e}",
                marker.display()
            );
        }
    } else {
        let _ = std::fs::remove_file(&marker);
    }

    Ok(())
}

/// Re-install the autostart entry if an update installer removed it. No-op
/// unless `prepare_for_update` left a marker behind, so a user who deliberately
/// turned autostart off never has it forced back on.
pub(crate) fn restore_autostart_after_update() {
    let marker = autostart_marker_path();
    if !marker.exists() {
        return;
    }
    let _ = std::fs::remove_file(&marker);

    if labalaba_daemon::infrastructure::autostart::is_installed() {
        return;
    }

    let Some(bin) = resolve_daemon_bin() else {
        eprintln!("cannot restore autostart after update: daemon binary not found");
        return;
    };
    match labalaba_daemon::infrastructure::autostart::install(&bin) {
        Ok(()) => eprintln!("restored the autostart entry removed during the update"),
        Err(e) => eprintln!("could not restore autostart entry after update: {e}"),
    }
}

/// Give the background worker time to report a concrete startup error.
const CONNECT_WAIT: Duration = Duration::from_secs(30);
const STARTUP_WAIT: Duration = Duration::from_secs(25);
const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);
const CONNECT_POLL: Duration = Duration::from_millis(100);
const BUNDLED_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Await the connection established by [`connect_in_background`].
///
/// `async` on purpose: Tauri runs sync commands on the main thread, so blocking
/// here would freeze the very window this wait exists to keep responsive.
#[tauri::command]
pub async fn get_daemon_connection(
    state: tauri::State<'_, DaemonHandle>,
) -> Result<DaemonConnection, String> {
    let deadline = Instant::now() + CONNECT_WAIT;
    loop {
        // Scoped so no std MutexGuard is held across an await.
        {
            if let Some(conn) = state.connection.lock().unwrap().clone() {
                return Ok(conn);
            }
            if let Some(err) = state.error.lock().unwrap().clone() {
                return Err(err);
            }
        }
        if Instant::now() >= deadline {
            return Err("timed out waiting for the daemon to start".into());
        }
        tokio::time::sleep(CONNECT_POLL).await;
    }
}

/// Whether something is answering on `port`.
///
/// Only asks "is a server there?". It cannot tell a free port from one that is
/// bound but refusing connections — use
/// [`probe_port`](labalaba_daemon::infrastructure::net::probe_port) where that
/// distinction matters, i.e. before deciding to spawn a daemon.
pub(crate) fn is_listening(port: u16) -> bool {
    labalaba_daemon::infrastructure::net::is_connectable(port)
}

/// Request a graceful shutdown and wait for the listener to close. A daemon
/// that recorded its port removes the file after its server has drained.
pub(crate) fn stop_daemon(port: u16) -> anyhow::Result<()> {
    if !is_listening(port) {
        return Ok(());
    }
    if tauri::async_runtime::block_on(labalaba_daemon::daemon_health(port)).is_none() {
        ensure!(
            !is_listening(port),
            "Port {port} did not respond as a Labalaba daemon. Free the port and try again."
        );
        return Ok(());
    }

    let port_file = labalaba_daemon::data_dir().join("daemon.port");
    let recorded_port = || {
        std::fs::read_to_string(&port_file)
            .ok()
            .and_then(|value| value.trim().parse::<u16>().ok())
    };
    let wait_for_record = recorded_port() == Some(port);
    let requested =
        tauri::async_runtime::block_on(labalaba_daemon::cleanup::stop_daemon_on_port(port));
    if is_listening(port) {
        requested.with_context(|| format!("Could not stop the Labalaba daemon on port {port}"))?;
        bail!("The Labalaba daemon is still listening on port {port}. Stop it and try again.");
    }

    if wait_for_record {
        let deadline = Instant::now() + SHUTDOWN_WAIT;
        while recorded_port() == Some(port) {
            ensure!(
                Instant::now() < deadline,
                "The Labalaba daemon on port {port} is still shutting down. Wait for it to exit and try again."
            );
            std::thread::sleep(CONNECT_POLL);
        }
    }
    Ok(())
}

fn daemon_name() -> &'static str {
    if cfg!(windows) {
        "labalaba-daemon.exe"
    } else {
        "labalaba-daemon"
    }
}

pub(crate) fn resolve_daemon_bin() -> Option<PathBuf> {
    if let Ok(val) = std::env::var("LABALABA_DAEMON_BIN") {
        if !val.is_empty() {
            let p = PathBuf::from(val);
            if p.exists() {
                return Some(p);
            }
        }
    }

    if let Some(p) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.join(daemon_name())))
    {
        if p.exists() {
            return Some(p);
        }
    }

    None
}

pub fn start_or_connect_daemon() -> anyhow::Result<(DaemonConnection, Option<Child>)> {
    let deadline = Instant::now() + STARTUP_WAIT;
    let token_path = labalaba_daemon::data_dir().join("daemon.token");
    let active_port = tauri::async_runtime::block_on(labalaba_daemon::connection_port());
    let version = tauri::async_runtime::block_on(labalaba_daemon::daemon_health(active_port));
    ensure!(
        version.is_some() || !is_listening(active_port),
        "Port {active_port} did not respond as a Labalaba daemon. Free the port or change daemon_port in settings.yaml, then try again."
    );

    let (port, token, child) = if version.as_deref() == Some(BUNDLED_VERSION) {
        (active_port, read_token_with_retry(&token_path)?, None)
    } else {
        // A saved port change takes effect when the replacement starts.
        let port = tauri::async_runtime::block_on(labalaba_daemon::load_settings())
            .0
            .daemon_port;
        let bin = resolve_daemon_bin().ok_or_else(|| {
            anyhow::anyhow!(
                "daemon binary not found; set LABALABA_DAEMON_BIN or place labalaba-daemon next to the app"
            )
        })?;
        if let Some(version) = version {
            eprintln!(
                "daemon on port {active_port} reports version {version}, expected {BUNDLED_VERSION}"
            );
            stop_daemon_for_replacement(active_port, port)?;
        }

        ensure_spawn_port_available(port)?;

        let mut cmd = Command::new(bin);
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x08000000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = cmd.spawn()?;
        let token = match wait_for_daemon(&mut child, port, deadline)
            .and_then(|()| read_token_with_retry(&token_path))
        {
            Ok(token) => token,
            Err(err) => {
                // Reap only the child created by this startup attempt.
                let _ = child.kill();
                let _ = child.wait();
                return Err(err);
            }
        };
        (port, token, Some(child))
    };

    Ok((
        DaemonConnection {
            base_url: format!("http://127.0.0.1:{port}"),
            ws_url: format!("ws://127.0.0.1:{port}"),
            token,
            port,
        },
        child,
    ))
}

fn stop_daemon_for_replacement(active_port: u16, configured_port: u16) -> anyhow::Result<()> {
    if configured_port != active_port {
        ensure_spawn_port_available(configured_port)?;
    }
    stop_daemon(active_port)
}

fn ensure_spawn_port_available(port: u16) -> anyhow::Result<()> {
    match probe_port(port) {
        PortState::Free => Ok(()),
        PortState::Serving => bail!(
            "Port {port} is in use. Free the port or change daemon_port in settings.yaml, then try again."
        ),
        PortState::Blocked => bail!(
            "Port {port} is reserved but refusing connections. A running task may still hold the listener from an earlier daemon. Set daemon_port to a free port in settings.yaml and restart Labalaba."
        ),
    }
}

fn wait_for_daemon(child: &mut Child, port: u16, deadline: Instant) -> anyhow::Result<()> {
    while Instant::now() < deadline {
        let version = tauri::async_runtime::block_on(async {
            tokio::time::timeout_at(deadline.into(), labalaba_daemon::daemon_health(port))
                .await
                .ok()
                .flatten()
        });
        if let Some(status) = child.try_wait()? {
            bail!("The Labalaba daemon exited during startup ({status}) on port {port}.");
        }
        if let Some(version) = version {
            ensure!(
                version == BUNDLED_VERSION,
                "The daemon on port {port} reports version {version}. This GUI requires version {BUNDLED_VERSION}."
            );
            return Ok(());
        }
        std::thread::sleep(CONNECT_POLL);
    }
    bail!("The Labalaba daemon did not become ready on port {port}.");
}

fn read_token_with_retry(path: &Path) -> anyhow::Result<String> {
    for _ in 0..10 {
        if let Ok(content) = std::fs::read_to_string(path) {
            let trimmed = content.trim().to_string();
            if !trimmed.is_empty() {
                return Ok(trimmed);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    anyhow::bail!("failed to read daemon token from {}", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_keeps_the_current_daemon_while_its_port_is_listening() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let state = DaemonHandle::default();
        *state.connection.lock().unwrap() = Some(DaemonConnection {
            base_url: format!("http://127.0.0.1:{port}"),
            ws_url: format!("ws://127.0.0.1:{port}"),
            token: "current-token".into(),
            port,
        });

        start_daemon_if_needed(&state, || panic!("started another daemon")).unwrap();

        assert_eq!(state.connected_port(), Some(port));
        let connection = state.connection.lock().unwrap();
        assert_eq!(connection.as_ref().unwrap().token, "current-token");
        assert!(state.child.lock().unwrap().is_none());
    }

    #[test]
    fn occupied_port_prevents_a_spawn() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let err = ensure_spawn_port_available(port).unwrap_err();

        assert!(err.to_string().contains(&format!("Port {port} is in use")));
        assert!(is_listening(port));
    }

    #[test]
    fn occupied_replacement_port_keeps_the_active_daemon() {
        let active = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let configured = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let active_port = active.local_addr().unwrap().port();
        let configured_port = configured.local_addr().unwrap().port();

        let err = stop_daemon_for_replacement(active_port, configured_port).unwrap_err();

        assert!(err
            .to_string()
            .contains(&format!("Port {configured_port} is in use")));
        assert!(is_listening(active_port));
    }

    #[cfg(unix)]
    #[test]
    fn spawned_daemon_requires_the_bundled_version() {
        use std::io::{BufRead, BufReader, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let mut child = Command::new("sleep").arg("10").spawn().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request_line = String::new();
            BufReader::new(&stream)
                .read_line(&mut request_line)
                .unwrap();
            assert!(request_line.starts_with("GET /api/health "));
            let body = r#"{"data":{"version":"0.0.0"}}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });

        let result = wait_for_daemon(&mut child, port, Instant::now() + Duration::from_secs(3));
        let _ = child.kill();
        child.wait().unwrap();

        let err = result.unwrap_err().to_string();
        assert!(err.contains("reports version 0.0.0"));
        assert!(err.contains(&format!("requires version {BUNDLED_VERSION}")));
        server.join().unwrap();
    }
}
