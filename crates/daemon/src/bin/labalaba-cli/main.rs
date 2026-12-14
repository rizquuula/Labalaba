mod client;
mod task;
mod update;

use anyhow::{ensure, Result};
use clap::{Parser, Subcommand};
use client::Client;
use futures_util::StreamExt;
use labalaba_shared::{
    api::LogEntry,
    task::{TaskDto, TaskStats, TaskStatus},
};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    io::{self, Write},
    process::ExitCode,
};
use task::{Options, Summary};

/// Manage Labalaba tasks and desktop app updates.
#[derive(Parser)]
#[command(
    name = "labalaba-cli",
    version,
    after_help = "Use a full task ID or an exact, unique task name.\nFor task commands without the GUI, run labalaba-cli daemon start first."
)]
struct Cli {
    /// Print JSON for scripts. Live logs emit one JSON object per line.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Show the version of this Labalaba build offline.
    Version,
    /// List published GitHub releases, newest first.
    #[command(visible_alias = "releases")]
    Versions {
        /// Maximum number of releases to show.
        #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(u8).range(1..=100))]
        limit: u8,
    },
    /// Check for a stable release, download it or install it.
    Update(update::Options),
    #[command(flatten)]
    Connected(Command),
}

#[derive(Subcommand)]
enum Command {
    /// Start, check or stop the background daemon.
    Daemon {
        #[command(subcommand)]
        action: Daemon,
    },
    /// List task IDs, statuses, process IDs and names.
    #[command(visible_alias = "ls")]
    List,
    /// Show a task's status, or totals across all tasks.
    Status { task: Option<String> },
    /// Save a new task without starting it.
    #[command(
        visible_alias = "create",
        after_help = "labalaba-cli add api -- python -m http.server 8000 --bind 127.0.0.1"
    )]
    Add {
        name: String,
        #[command(flatten)]
        options: Options,
        /// Executable followed by its arguments. Pass these after --.
        #[arg(last = true, required = true, num_args = 1..)]
        command: Vec<String>,
    },
    /// Update only the supplied settings. A new command replaces all arguments.
    Edit {
        task: String,
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        options: Options,
        #[arg(last = true, num_args = 1..)]
        command: Vec<String>,
    },
    /// Start a saved task.
    Start { task: String },
    /// Stop a running task.
    Stop { task: String },
    /// Stop and start a task.
    Restart { task: String },
    /// Delete an inactive task and its logs.
    #[command(visible_alias = "delete")]
    Remove {
        task: String,
        /// Confirm permanent deletion.
        #[arg(long, short, required = true)]
        yes: bool,
    },
    /// Read recent output or stream new lines.
    Logs {
        task: String,
        /// Number of recent lines to show (default 50).
        #[arg(short = 'n', long, value_parser = clap::value_parser!(u32).range(1..=50000))]
        lines: Option<u32>,
        /// Stream new lines until Ctrl+C, without history.
        #[arg(short, long, conflicts_with = "lines")]
        follow: bool,
    },
}

#[derive(Subcommand)]
enum Daemon {
    /// Start the bundled daemon in the background or reuse the running daemon.
    Start,
    /// Check the authenticated connection and show the active port.
    Status,
    /// Stop the daemon. Running tasks remain alive.
    Stop,
}

#[derive(Deserialize)]
struct History {
    logs: Vec<LogEntry>,
}

#[derive(Deserialize)]
struct Version {
    version: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    match Cli::parse().run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e)
            if e.downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("Error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn output(json: bool, data: &impl Serialize, text: impl std::fmt::Display) -> Result<()> {
    if json {
        writeln!(io::stdout(), "{}", serde_json::to_string(data)?)?;
    } else {
        writeln!(io::stdout(), "{text}")?;
    }
    Ok(())
}

async fn lookup(client: &Client, selector: &str) -> Result<TaskDto> {
    task::resolve(client.get("tasks").await?, selector)
}

impl Cli {
    async fn run(self) -> Result<()> {
        let json = self.json;
        let command = match self.command {
            Action::Version => {
                let version = env!("CARGO_PKG_VERSION");
                return output(
                    json,
                    &json!({"version":version}),
                    format_args!("Labalaba {version}"),
                );
            }
            Action::Versions { limit } => return update::versions(json, limit).await,
            Action::Update(options) => return options.run(json).await,
            Action::Connected(command) => command,
        };
        let start = matches!(
            command,
            Command::Daemon {
                action: Daemon::Start
            }
        );
        let client = Client::connect(start).await?;
        match command {
            Command::Daemon { action } => {
                let port = client.port;
                if matches!(action, Daemon::Stop) {
                    client.shutdown().await?;
                    return output(
                        json,
                        &json!({"running":false,"port":port}),
                        "Daemon stopped.",
                    );
                }
                let Version { version } = client.get("app/version").await?;
                output(
                    json,
                    &json!({"running":true,"version":version,"port":port}),
                    format_args!("Labalaba {version} is running on 127.0.0.1:{port}."),
                )
            }
            Command::List => {
                let tasks: Vec<TaskDto> = client.get("tasks").await?;
                let rows: Vec<_> = tasks.iter().map(Summary::from).collect();
                if json {
                    return output(true, &rows, "");
                }
                if rows.is_empty() {
                    writeln!(
                        io::stdout(),
                        "No tasks yet. Run labalaba-cli add --help to create one."
                    )?;
                } else {
                    writeln!(
                        io::stdout(),
                        "{:<36}  {:<9} {:>7}  NAME",
                        "ID",
                        "STATUS",
                        "PID"
                    )?;
                    for row in rows {
                        writeln!(io::stdout(), "{}", row.row())?;
                    }
                }
                Ok(())
            }
            Command::Status { task: None } => {
                let stats: TaskStats = client.get("stats").await?;
                output(
                    json,
                    &stats,
                    format_args!(
                        "{} total, {} running, {} stopped, {} crashed",
                        stats.total, stats.running, stats.stopped, stats.crashed
                    ),
                )
            }
            Command::Status { task: Some(task) } => {
                let task = lookup(&client, &task).await?;
                let summary = Summary::from(&task);
                output(json, &summary, summary.details())
            }
            Command::Add {
                name,
                options,
                command,
            } => {
                let req = options.request(None, Some(name), command)?;
                let task: TaskDto = client.request(Method::POST, "tasks", Some(&req), 0).await?;
                output(
                    json,
                    &Summary::from(&task),
                    format_args!("Added {} ({})", task.config.description, task.config.id),
                )
            }
            Command::Edit {
                task,
                name,
                options,
                command,
            } => {
                let old = lookup(&client, &task).await?;
                let path = format!("tasks/{}", old.config.id);
                let req = options.request(Some(old), name, command)?;
                let task: TaskDto = client.request(Method::PUT, &path, Some(&req), 0).await?;
                output(
                    json,
                    &Summary::from(&task),
                    format_args!("Updated {} ({})", task.config.description, task.config.id),
                )
            }
            Command::Start { ref task } | Command::Restart { ref task } => {
                let task = lookup(&client, task).await?;
                let action = if matches!(command, Command::Start { .. }) {
                    "start"
                } else {
                    "restart"
                };
                let id = task.config.id;
                let pid: u32 = client
                    .request(
                        Method::POST,
                        &format!("tasks/{id}/{action}"),
                        None,
                        task.config.startup_delay_ms,
                    )
                    .await?;
                output(
                    json,
                    &json!({"id":id,"pid":pid}),
                    format_args!("{} started (PID {pid}).", task.config.description),
                )
            }
            Command::Stop { task } => {
                let task = lookup(&client, &task).await?;
                let id = task.config.id;
                client
                    .empty(Method::POST, &format!("tasks/{id}/stop"))
                    .await?;
                output(
                    json,
                    &json!({"id":id,"stopped":true}),
                    format_args!("Stopped {}.", task.config.description),
                )
            }
            Command::Remove { task, yes: _ } => {
                let task = lookup(&client, &task).await?;
                ensure!(
                    matches!(task.status, TaskStatus::Stopped | TaskStatus::Crashed)
                        && task.pids.is_empty(),
                    "Stop the task before removing it."
                );
                let id = task.config.id;
                client.empty(Method::DELETE, &format!("tasks/{id}")).await?;
                output(
                    json,
                    &json!({"id":id,"removed":true}),
                    format_args!("Removed {}.", task.config.description),
                )
            }
            Command::Logs {
                task,
                lines,
                follow,
            } => {
                let id = lookup(&client, &task).await?.config.id;
                if follow {
                    let mut socket = client.subscribe(&id).await?;
                    while let Some(message) = socket.next().await {
                        if let tokio_tungstenite::tungstenite::Message::Text(text) = message? {
                            let entry: LogEntry = serde_json::from_str(&text)?;
                            output(json, &entry, &entry.line)?;
                        }
                    }
                } else {
                    let History { mut logs } = client
                        .get(&format!("logs/{id}?lines={}", lines.unwrap_or(50)))
                        .await?;
                    // History includes the separator after the log file's
                    // stream tag. Live entries contain only the task output.
                    for entry in &mut logs {
                        if entry.line.starts_with(' ') {
                            entry.line.remove(0);
                        }
                    }
                    if json {
                        return output(true, &logs, "");
                    }
                    for entry in logs {
                        writeln!(io::stdout(), "{}", entry.line)?;
                    }
                }
                Ok(())
            }
        }
    }
}
