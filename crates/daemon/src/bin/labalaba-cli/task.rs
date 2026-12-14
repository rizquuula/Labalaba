use anyhow::{bail, ensure, Context, Result};
use clap::Args;
use labalaba_daemon::domain::scheduler::schedule::ValidatedSchedule;
use labalaba_shared::task::{Schedule, TaskDto, TaskId, TaskRequest, TaskStatus};
use serde::Serialize;
use uuid::Uuid;

#[derive(Args, Debug, Default, PartialEq)]
pub struct Options {
    /// Working directory (defaults to the current directory for new tasks).
    #[arg(long)]
    cwd: Option<String>,
    /// Set an environment variable. Repeat for multiple variables.
    #[arg(long, value_name = "KEY=VALUE")]
    env: Vec<String>,
    /// Remove an environment variable.
    #[arg(long, value_name = "KEY")]
    unset_env: Vec<String>,
    /// Restart on crash. Use --auto-restart=false to disable.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", require_equals = true)]
    auto_restart: Option<bool>,
    /// Request Windows elevation. Use --admin=false to disable.
    #[arg(long, num_args = 0..=1, default_missing_value = "true", require_equals = true)]
    admin: Option<bool>,
    /// Cron schedule in UTC, or "none" to clear it.
    #[arg(long)]
    cron: Option<String>,
    /// Wait this many milliseconds before starting.
    #[arg(long)]
    delay_ms: Option<u64>,
    /// Runner prefix such as "uv run", or "none" to clear it.
    #[arg(long)]
    runner: Option<String>,
}

impl Options {
    pub fn request(
        self,
        original: Option<TaskDto>,
        name: Option<String>,
        command: Vec<String>,
    ) -> Result<TaskRequest> {
        ensure!(
            name.is_some() || !command.is_empty() || self != Self::default(),
            "Specify a change. See labalaba-cli edit --help."
        );
        let is_new = original.is_none();
        let mut req = match original {
            Some(task) => {
                let c = task.config;
                TaskRequest {
                    description: c.description,
                    executable: c.executable,
                    arguments: c.arguments,
                    working_directory: c.working_directory,
                    environment: c.environment,
                    run_as_admin: c.run_as_admin,
                    auto_restart: c.auto_restart,
                    schedule: c.schedule,
                    startup_delay_ms: c.startup_delay_ms,
                    depends_on: c.depends_on,
                    runner_prefix: c.runner_prefix,
                    pids: vec![],
                }
            }
            None => TaskRequest::default(),
        };
        if let Some(name) = name {
            req.description = name.trim().to_owned();
        }
        if !command.is_empty() {
            let mut parts = command.into_iter();
            req.executable = parts.next().unwrap();
            req.arguments = parts.collect();
        }
        if is_new || self.cwd.is_some() {
            // canonicalize() adds a verbatim prefix on Windows that cmd.exe
            // and other programs may reject as their working directory.
            let mut cwd = std::env::current_dir()?;
            if let Some(path) = self.cwd {
                cwd.push(path);
            }
            ensure!(cwd.is_dir(), "Working directory must be a directory.");
            req.working_directory = Some(
                cwd.into_os_string()
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("Working directory must be valid Unicode."))?,
            );
        }
        for key in self.unset_env {
            req.environment.remove(&key);
        }
        for pair in self.env {
            let (key, value) = pair
                .split_once('=')
                .filter(|(k, _)| !k.trim().is_empty())
                .context("Expected --env KEY=VALUE with a nonempty key.")?;
            req.environment.insert(key.to_owned(), value.to_owned());
        }
        if let Some(cron) = self.cron {
            req.schedule = if cron == "none" {
                None
            } else {
                ValidatedSchedule::parse(&cron)?;
                Some(Schedule { cron })
            };
        }
        if let Some(runner) = self.runner {
            ensure!(!runner.trim().is_empty(), "Runner cannot be empty.");
            req.runner_prefix = (runner != "none").then_some(runner);
        }
        if let Some(admin) = self.admin {
            ensure!(!admin || cfg!(windows), "--admin requires Windows.");
            req.run_as_admin = admin;
        }
        req.auto_restart = self.auto_restart.unwrap_or(req.auto_restart);
        req.startup_delay_ms = self.delay_ms.unwrap_or(req.startup_delay_ms);
        Ok(req)
    }
}

pub fn resolve(mut tasks: Vec<TaskDto>, selector: &str) -> Result<TaskDto> {
    if let Ok(id) = Uuid::parse_str(selector) {
        if let Some(index) = tasks.iter().position(|t| t.config.id.0 == id) {
            return Ok(tasks.swap_remove(index));
        }
    }
    tasks.retain(|t| t.config.description == selector);
    match tasks.len() {
        0 => bail!("No task named {selector:?} or with that ID. Run labalaba-cli list."),
        1 => Ok(tasks.pop().unwrap()),
        _ => {
            let ids = tasks
                .iter()
                .map(|t| t.config.id.to_string())
                .collect::<Vec<_>>();
            bail!(
                "Multiple tasks named {selector:?}. Use a full ID: {}",
                ids.join(", ")
            )
        }
    }
}

// Never include environment variables or command arguments in routine output.
#[derive(Serialize)]
pub struct Summary<'a> {
    id: &'a TaskId,
    name: &'a str,
    status: &'a TaskStatus,
    pid: Option<u32>,
    executable: &'a str,
    cpu_percent: Option<f32>,
    memory_bytes: Option<u64>,
    exit_code: Option<i32>,
}

impl<'a> From<&'a TaskDto> for Summary<'a> {
    fn from(task: &'a TaskDto) -> Self {
        Self {
            id: &task.config.id,
            name: &task.config.description,
            status: &task.status,
            pid: task.pid,
            executable: &task.config.executable,
            cpu_percent: task.cpu_percent,
            memory_bytes: task.memory_bytes,
            exit_code: task.exit_code,
        }
    }
}

impl Summary<'_> {
    pub fn row(&self) -> String {
        let status = format!("{:?}", self.status).to_lowercase();
        let pid = self.pid.map_or_else(|| "-".into(), |p| p.to_string());
        format!("{}  {status:<9} {pid:>7}  {}", self.id, self.name)
    }

    pub fn details(&self) -> String {
        let mut text = format!("{}\n  Executable: {}", self.row(), self.executable);
        if self.pid.is_some() {
            text.push_str(&format!(
                "\n  CPU: {:.1}%  Memory: {:.1} MiB",
                self.cpu_percent.unwrap_or_default(),
                self.memory_bytes.unwrap_or_default() as f64 / 1_048_576.0
            ));
        } else if let Some(code) = self.exit_code {
            text.push_str(&format!("\n  Exit code: {code}"));
        }
        text
    }
}
