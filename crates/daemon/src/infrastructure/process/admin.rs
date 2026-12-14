#[cfg(windows)]
use crate::domain::process::entity::{ProcessHandle, ProcessWaiter};
use crate::domain::task::entity::Task;
use std::process::Command as StdCommand;
#[cfg(windows)]
use tokio::process::Command;

use super::spawner::resolve_command;

const START_PROCESS_SCRIPT: &str = r#"
$launch = @{ FilePath = $env:LABALABA_ELEVATED_FILE; Verb = 'RunAs'; Wait = $true }
if ($env:LABALABA_ELEVATED_ARGUMENTS) {
    $launch.ArgumentList = $env:LABALABA_ELEVATED_ARGUMENTS
}
if ($env:LABALABA_ELEVATED_WORKING_DIRECTORY) {
    $launch.WorkingDirectory = $env:LABALABA_ELEVATED_WORKING_DIRECTORY
}
Remove-Item Env:LABALABA_ELEVATED_FILE, Env:LABALABA_ELEVATED_ARGUMENTS, Env:LABALABA_ELEVATED_WORKING_DIRECTORY -ErrorAction SilentlyContinue
Start-Process @launch
"#;

// Start-Process forwards ArgumentList as a single Windows command line. Escape
// each argument so the target still receives the original argument boundaries.
fn windows_command_line(arguments: &[String]) -> String {
    let mut command_line = String::new();
    for (index, argument) in arguments.iter().enumerate() {
        if index > 0 {
            command_line.push(' ');
        }
        let quoted = argument.is_empty() || argument.contains([' ', '\t']);
        if quoted {
            command_line.push('"');
        }

        let mut backslashes = 0;
        for character in argument.chars() {
            if character == '\\' {
                backslashes += 1;
                continue;
            }
            if character == '"' {
                backslashes = backslashes * 2 + 1;
            }
            command_line.extend(std::iter::repeat_n('\\', backslashes));
            command_line.push(character);
            backslashes = 0;
        }
        if quoted {
            command_line.extend(std::iter::repeat_n('\\', backslashes * 2));
            command_line.push('"');
        } else {
            command_line.extend(std::iter::repeat_n('\\', backslashes));
        }
    }
    command_line
}

fn elevated_command(task: &Task) -> StdCommand {
    let (executable, arguments) = resolve_command(task);
    let arguments = windows_command_line(&arguments);
    let mut command = StdCommand::new("powershell");
    // Pass task values as data so PowerShell never parses them as script syntax.
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            START_PROCESS_SCRIPT,
        ])
        .env("LABALABA_ELEVATED_FILE", executable);
    if arguments.is_empty() {
        command.env_remove("LABALABA_ELEVATED_ARGUMENTS");
    } else {
        command.env("LABALABA_ELEVATED_ARGUMENTS", arguments);
    }
    if let Some(directory) = &task.working_directory {
        command.env("LABALABA_ELEVATED_WORKING_DIRECTORY", directory);
    } else {
        command.env_remove("LABALABA_ELEVATED_WORKING_DIRECTORY");
    }
    command
}

/// Launch a task through the standard Windows UAC prompt and track its wrapper.
#[cfg(windows)]
pub async fn spawn_as_admin(task: &Task) -> anyhow::Result<ProcessHandle> {
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let child = Command::from(elevated_command(task))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;

    let pid = child
        .id()
        .ok_or_else(|| anyhow::anyhow!("Failed to get PID for elevated process"))?;

    tracing::info!(
        "Launched elevated process via PowerShell, wrapper PID={}",
        pid
    );
    // Elevated processes run in a separate session; we do not capture their
    // output live (no PTY), so `output` is None and we wait via the tokio child.
    Ok(ProcessHandle {
        pid,
        output: None,
        waiter: ProcessWaiter::Tokio(child),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use labalaba_shared::task::TaskId;

    fn elevated_task() -> Task {
        Task {
            id: TaskId::new(),
            description: "Elevated task".into(),
            executable: r"C:\Daily Jobs\it's ready.py".into(),
            arguments: vec!["--config".into(), r"C:\Work Files\config.yaml".into()],
            working_directory: Some(r"C:\Daily Jobs".into()),
            environment: Default::default(),
            run_as_admin: true,
            auto_restart: false,
            schedule: None,
            startup_delay_ms: 0,
            depends_on: Vec::new(),
            runner_prefix: Some("uv run".into()),
            pids: Vec::new(),
        }
    }

    fn launch_environment(command: &StdCommand) -> std::collections::HashMap<&str, Option<&str>> {
        command
            .get_envs()
            .map(|(name, value)| {
                (
                    name.to_str().unwrap(),
                    value.map(|value| value.to_str().unwrap()),
                )
            })
            .collect()
    }

    #[test]
    fn elevated_command_forwards_runner_arguments_and_working_directory() {
        let command = elevated_command(&elevated_task());
        let environment = launch_environment(&command);

        assert_eq!(command.get_program(), "powershell");
        assert_eq!(environment["LABALABA_ELEVATED_FILE"], Some("uv"));
        assert_eq!(
            environment["LABALABA_ELEVATED_WORKING_DIRECTORY"],
            Some(r"C:\Daily Jobs")
        );
        assert_eq!(
            environment["LABALABA_ELEVATED_ARGUMENTS"],
            Some(r#"run "C:\Daily Jobs\it's ready.py" --config "C:\Work Files\config.yaml""#)
        );
    }

    #[test]
    fn elevated_command_omits_unconfigured_arguments_and_working_directory() {
        let mut task = elevated_task();
        task.arguments.clear();
        task.runner_prefix = None;
        task.working_directory = None;
        let command = elevated_command(&task);
        let environment = launch_environment(&command);

        assert_eq!(
            environment["LABALABA_ELEVATED_FILE"],
            Some(task.executable.as_str())
        );
        assert_eq!(environment["LABALABA_ELEVATED_ARGUMENTS"], None);
        assert_eq!(environment["LABALABA_ELEVATED_WORKING_DIRECTORY"], None);
    }

    #[test]
    fn windows_command_line_preserves_empty_arguments_quotes_and_backslashes() {
        let arguments = [
            "",
            r#"say "hello""#,
            r"C:\Work Files\",
            r#"a\"b"#,
            r"C:\bin\",
        ]
        .map(str::to_owned);
        assert_eq!(
            windows_command_line(&arguments),
            r#""" "say \"hello\"" "C:\Work Files\\" a\\\"b C:\bin\"#
        );
    }
}
