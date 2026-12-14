use serde_json::Value;
use std::{fs, net::TcpListener, process::Command};
use tempfile::TempDir;

struct Sandbox(TempDir);

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

impl Sandbox {
    fn new() -> Self {
        let sandbox = Self(tempfile::tempdir().unwrap());
        sandbox.set_port(free_port());
        sandbox
    }

    fn set_port(&self, port: u16) {
        fs::write(
            self.0.path().join("settings.yaml"),
            format!("daemon_port: {port}\nauto_check_updates: false\n"),
        )
        .unwrap();
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_labalaba-cli"));
        cmd.current_dir(self.0.path())
            .env("LABALABA_DATA_DIR", self.0.path())
            .env_remove("LABALABA_DAEMON_BIN");
        cmd
    }

    fn json(&self, args: &[&str]) -> Value {
        let out = self.command().arg("--json").args(args).output().unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap()
    }

    fn error(&self, args: &[&str]) -> String {
        let out = self.command().args(args).output().unwrap();
        assert!(!out.status.success(), "{args:?} unexpectedly succeeded");
        assert!(out.stdout.is_empty());
        String::from_utf8(out.stderr).unwrap()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        if self.0.path().join("daemon.port").exists() {
            let _ = self.command().args(["daemon", "stop"]).output();
        }
    }
}

#[test]
fn cli_shares_the_daemon_and_preserves_task_configuration() {
    let app = Sandbox::new();
    assert!(app.error(&["list"]).contains("daemon start"));
    assert!(!app.0.path().join("daemon.token").exists());
    let live = app.json(&["daemon", "start"]);
    assert_eq!(live["running"], true);
    assert_eq!(app.json(&["daemon", "start"]), live);
    assert_eq!(app.json(&["list"]), serde_json::json!([]));

    let added = app.json(&[
        "add",
        "Job One",
        "--env",
        "TOKEN=secret=value",
        "--auto-restart",
        "--cron",
        "0 0 1 1 *",
        "--",
        "my program.exe",
        "--json",
        "one two",
        "",
    ]);
    let id = added["id"].as_str().unwrap();
    assert!(!added.to_string().contains("secret"));
    assert_eq!(app.json(&["status", "Job One"]), added);
    assert_eq!(app.json(&["status"])["total"], 1);
    assert!(app
        .error(&["edit", id, "--cron", "invalid"])
        .contains("Invalid cron"));
    app.json(&["edit", id, "--name", "Renamed", "--auto-restart=false"]);
    let store: Value =
        serde_yaml::from_str(&fs::read_to_string(app.0.path().join("tasks.yaml")).unwrap())
            .unwrap();
    let task = &store["tasks"][0];
    assert_eq!(
        task["arguments"],
        serde_json::json!(["--json", "one two", ""])
    );
    assert_eq!(task["environment"]["TOKEN"], "secret=value");
    assert_eq!(task["schedule"]["cron"], "0 0 1 1 *");
    assert_eq!(task["auto_restart"], false);
    assert_eq!(app.json(&["status", id])["name"], "Renamed");

    let port = free_port();
    app.set_port(port);
    assert_eq!(app.json(&["daemon", "status"]), live);
    assert_eq!(app.json(&["daemon", "start"]), live);
    app.json(&["daemon", "stop"]);
    assert_eq!(app.json(&["daemon", "start"])["port"], port);
    assert_eq!(app.json(&["list"])[0]["id"], id);
    app.json(&["add", "Renamed", "--", "other.exe"]);
    assert!(app.error(&["start", "Renamed"]).contains(id));
    assert!(app.error(&["remove", id]).contains("--yes"));
    app.json(&["remove", id, "--yes"]);
    assert_eq!(app.json(&["list"]).as_array().unwrap().len(), 1);
    assert!(app.error(&["logs", id]).contains("No task"));

    let token_file = app.0.path().join("daemon.token");
    let saved = fs::read(&token_file).unwrap();
    fs::write(&token_file, "wrong-token").unwrap();
    let error = app.error(&["list"]);
    fs::write(token_file, saved).unwrap();
    assert!(error.contains("authentication failed"));
    assert!(!error.contains("wrong-token"));
    app.json(&["daemon", "stop"]);
}

#[test]
fn cli_controls_a_live_process_and_reads_its_logs() {
    let app = Sandbox::new();
    app.json(&["daemon", "start"]);
    #[cfg(unix)]
    let command = ["/bin/sh", "-c", "echo ready; exec sleep 25"];
    #[cfg(windows)]
    let command = [
        "powershell.exe",
        "-NoProfile",
        "-Command",
        "Write-Output ready; Start-Sleep 25",
    ];
    let mut args = vec!["add", "worker", "--"];
    args.extend(command);
    let task = app.json(&args);
    let id = task["id"].as_str().unwrap();
    let pid = app.json(&["start", "worker"])["pid"].as_u64().unwrap();
    assert_eq!(app.json(&["status", id])["pid"], pid);
    assert!(app
        .error(&["remove", id, "--yes"])
        .contains("Stop the task"));
    let restart = app.json(&["restart", id]);
    assert!(restart["pid"].is_number());
    let mut logs = Value::Null;
    for _ in 0..40 {
        logs = app.json(&["logs", "worker", "--lines", "1"]);
        if logs[0]["line"].is_string() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert_eq!(logs[0]["line"].as_str().unwrap(), "ready");
    assert_eq!(app.json(&["stop", id])["stopped"], true);
    assert_eq!(app.json(&["status", id])["status"], "stopped");
    app.json(&["remove", "worker", "--yes"]);
    app.json(&["daemon", "stop"]);
}

#[test]
fn version_and_update_options_work_without_a_daemon() {
    let app = Sandbox::new();
    assert_eq!(
        app.json(&["version"]),
        serde_json::json!({"version":env!("CARGO_PKG_VERSION")})
    );
    for args in [
        &["versions", "--limit", "0"][..],
        &["releases", "--limit", "101"],
        &["update", "--check", "--yes"],
        &["update", "--download", ".", "--yes"],
        &["update", "--download", ".", "--check"],
    ] {
        let output = app.command().args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
    }
    assert!(!app.0.path().join("daemon.token").exists());
    assert!(!app.0.path().join("daemon.port").exists());
}

#[test]
fn daemon_upgrade_recovers_the_same_process_and_resumes_monitoring() {
    use std::time::{Duration, Instant};

    let app = Sandbox::new();
    app.json(&["daemon", "start"]);
    // Use a bounded workload that stays alive after losing its terminal.
    #[cfg(unix)]
    let command = ["/bin/sh", "-c", "trap '' HUP; echo ready; sleep 40"];
    #[cfg(windows)]
    let command = [
        "powershell.exe",
        "-NoProfile",
        "-Command",
        "Write-Output ready; Start-Sleep 40",
    ];
    let mut args = vec!["add", "survivor", "--"];
    args.extend(command);
    app.json(&args);
    let original = app.json(&["start", "survivor"])["pid"].clone();
    assert!(original.is_number());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !app
        .json(&["logs", "survivor"])
        .to_string()
        .contains("ready")
    {
        assert!(Instant::now() < deadline, "test task did not start");
        std::thread::sleep(Duration::from_millis(100));
    }
    app.json(&["daemon", "stop"]);
    app.json(&["daemon", "start"]);

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let task = app.json(&["status", "survivor"]);
        assert_eq!(task["status"], "running");
        assert_eq!(task["pid"], original);
        if task["memory_bytes"].as_u64().unwrap_or_default() > 0 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "resource sampling did not resume"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(app
        .error(&["start", "survivor"])
        .contains("already running"));
    app.json(&["stop", "survivor"]);
    assert_eq!(app.json(&["status", "survivor"])["status"], "stopped");
}
