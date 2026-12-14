use anyhow::{bail, ensure, Context, Result};
use labalaba_daemon::infrastructure::net::{is_connectable, probe_port, PortState};
use labalaba_shared::{api::ApiResponse, task::TaskRequest};
use reqwest::{redirect::Policy, Method};
use serde::de::DeserializeOwned;
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    time::Duration,
};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

pub struct Client {
    http: reqwest::Client,
    pub port: u16,
    token: String,
}

impl Client {
    pub async fn connect(start: bool) -> Result<Self> {
        let base = labalaba_daemon::data_dir();
        let port = labalaba_daemon::connection_port().await;
        if start && probe_port(port) == PortState::Free {
            start_daemon(port).await?;
        }
        ensure!(labalaba_daemon::daemon_health(port).await.is_some(),
            "No responsive Labalaba daemon on port {port}. Run labalaba-cli daemon start or check {}.",
            base.join("settings.yaml").display());
        let token = std::fs::read_to_string(base.join("daemon.token")).with_context(|| {
            format!(
                "Cannot read daemon.token in {}. Check LABALABA_DATA_DIR.",
                base.display()
            )
        })?;
        ensure!(!token.trim().is_empty(), "The daemon token is empty.");
        Ok(Self {
            http: reqwest::Client::builder()
                .no_proxy()
                .redirect(Policy::none())
                .connect_timeout(Duration::from_secs(3))
                .build()?,
            port,
            token: token.trim().to_owned(),
        })
    }

    pub async fn request<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<&TaskRequest>,
        delay_ms: u64,
    ) -> Result<T> {
        let mut req = self
            .http
            .request(method, format!("http://127.0.0.1:{}/api/{path}", self.port))
            .bearer_auth(&self.token)
            .timeout(Duration::from_secs(15) + Duration::from_millis(delay_ms));
        if let Some(body) = body {
            req = req.json(body);
        }
        let response = req.send().await.context("Could not reach the daemon")?;
        let status = response.status();
        if status == reqwest::StatusCode::UNAUTHORIZED {
            bail!("Daemon authentication failed. Check LABALABA_DATA_DIR and the running user's account.");
        }
        let result: ApiResponse<serde_json::Value> = response
            .json()
            .await
            .with_context(|| format!("Invalid daemon response (HTTP {status})"))?;
        ensure!(
            status.is_success() && result.success,
            "{}",
            result
                .error
                .unwrap_or_else(|| format!("Daemon request failed (HTTP {status})"))
        );
        serde_json::from_value(result.data.unwrap_or_default())
            .context("Unexpected daemon response data")
    }

    pub async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        self.request(Method::GET, path, None, 0).await
    }

    // Successful stop and delete responses contain JSON null.
    pub async fn empty(&self, method: Method, path: &str) -> Result<()> {
        self.request::<()>(method, path, None, 0).await
    }

    pub async fn shutdown(&self) -> Result<()> {
        self.empty(Method::POST, "system/shutdown").await?;
        for _ in 0..50 {
            sleep(Duration::from_millis(100)).await;
            if !is_connectable(self.port) {
                return Ok(());
            }
        }
        bail!("The daemon is still listening on port {}.", self.port)
    }

    pub async fn subscribe(
        &self,
        id: &labalaba_shared::task::TaskId,
    ) -> Result<WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>> {
        let mut url = reqwest::Url::parse(&format!("ws://127.0.0.1:{}/ws/logs/{id}", self.port))?;
        url.query_pairs_mut().append_pair("token", &self.token);
        // The URL contains credentials. Keep it out of diagnostics.
        let (socket, _) = timeout(Duration::from_secs(5), connect_async(url.as_str()))
            .await
            .context("Timed out connecting to the log stream")?
            .map_err(|_| anyhow::anyhow!("Cannot connect to the log stream."))?;
        Ok(socket)
    }
}

async fn start_daemon(port: u16) -> Result<()> {
    let executable = match std::env::var_os("LABALABA_DAEMON_BIN").filter(|p| !p.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => std::env::current_exe()?
            .with_file_name(format!("labalaba-daemon{}", std::env::consts::EXE_SUFFIX)),
    };
    let mut cmd = Command::new(&executable);
    // Pin the data directory to prevent legacy migration from an arbitrary
    // shell working directory. Detach all handles so pipelines can finish.
    cmd.env("LABALABA_DATA_DIR", labalaba_daemon::data_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .spawn()
        .with_context(|| format!("Cannot launch {}", executable.display()))?;
    for _ in 0..100 {
        sleep(Duration::from_millis(100)).await;
        if is_connectable(port) {
            return Ok(());
        }
        if let Some(status) = child.try_wait()? {
            bail!(
                "Daemon exited during startup ({status}). Run {} in the foreground for details.",
                executable.display()
            );
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    bail!("Daemon did not start on port {port} within 10 seconds.")
}
