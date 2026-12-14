# Configuration files

The daemon stores task definitions and settings as YAML. Find their active location under **Settings**, in **Data Location**. The desktop app and command-line client use the same files when they run as the same user with the same data directory. [Command line](./command-line.md)

## Data directory

Labalaba selects the first applicable location.

1. The path in a non-empty `LABALABA_DATA_DIR` environment variable.
2. The `data` folder beside the Windows executable when portable mode is enabled.
3. The platform's per-user data directory.
4. The current working directory if the platform data directory is unavailable.

| Platform | Usual per-user data directory |
|---|---|
| Windows | `%APPDATA%\labalaba` |
| Linux | `$XDG_DATA_HOME/labalaba` when set, otherwise `~/.local/share/labalaba` |
| macOS | `~/Library/Application Support/labalaba` |

| Default entry | Contents |
|---|---|
| `settings.yaml` | App and daemon preferences. |
| `tasks.yaml` | Task definitions, schedules, and saved process IDs. |
| `logs/` | Current and rotated task logs. |
| `daemon.token` | Local authentication credential. Keep it private. |
| `daemon.port` | Port of the active daemon, recorded during startup. |

### Use a custom data directory

Set `LABALABA_DATA_DIR` to an absolute path in the terminal before you launch Labalaba. Use the same value for the desktop app, daemon, and CLI if they should share data. A daemon that is already running keeps its current data directory.

On Linux or macOS, set it in your shell.

```sh
export LABALABA_DATA_DIR="$HOME/LabalabaData"
```

On Windows, set it in PowerShell.

```powershell
$env:LABALABA_DATA_DIR = Join-Path $env:LOCALAPPDATA 'LabalabaData'
```

### Portable mode on Windows

Open **Settings**, go to **Data Location**, and turn on **Keep data next to the app**. Labalaba needs write access to the installation directory. The option is unavailable when a development override such as `LABALABA_DATA_DIR` is set.

The switch stops the daemon, copies settings and data at relative task and log paths, updates the `labalaba.portable` marker beside the executable, and restarts the daemon. The destination keeps any files already there, so it may open a different task list. The source copy stays available. Turning portable mode off switches back to the per-user directory. Files specified by absolute paths stay where they are.

## Task file

`tasks.yaml` is a mapping with a top-level `tasks` list. This example runs a short command daily at 09:00 UTC on Linux or macOS. Use a program and working directory that exist on your machine.

```yaml
tasks:
  - id: "550e8400-e29b-41d4-a716-446655440000"
    description: "Daily greeting"
    executable: "/bin/echo"
    arguments: ["Hello from Labalaba"]
    working_directory: "/tmp"
    environment:
      LANG: "C"
    run_as_admin: false
    auto_restart: false
    schedule:
      cron: "0 9 * * *"
    startup_delay_ms: 0
    depends_on: []
    runner_prefix: null
    pids: []
```

| Field | Format and behavior |
|---|---|
| `id` | Unique UUID. Keep existing IDs when editing or restoring tasks. |
| `description` | Name shown in the desktop app and CLI. |
| `executable` | Program or script path. An absolute path avoids differences between terminal and daemon environments. Single-quote literal Windows paths in YAML, such as `'C:\Tools\example.exe'`. |
| `arguments` | List of strings, one entry per argument. Use `[]` for no arguments. |
| `working_directory` | Directory the process starts in. A blank setting uses the daemon's launch context. Use an explicit path when the program needs relative files. |
| `environment` | Mapping of names to string values. Quote numbers and booleans to keep them as strings. |
| `run_as_admin` | Requests UAC elevation when `true` on Windows. See [Admin elevation](./admin-elevation.md). |
| `auto_restart` | Whether to retry after an unexpected exit. See [Auto-restart](./auto-restart.md). |
| `schedule` | Mapping with a `cron` string, or `null` for no schedule. See [Scheduling](./scheduling.md). |
| `startup_delay_ms` | Milliseconds to wait after requesting a start. The default is `0`. |
| `depends_on` | List of task UUIDs. The current daemon preserves this field as metadata. See [Dependencies](./dependencies.md). |
| `runner_prefix` | Interpreter or runner command, such as `"uv run"`, or `null` to invoke the configured executable directly. |
| `pids` | Process IDs managed by the daemon. Use `[]` for new tasks and when copying tasks to another computer. |

An empty task file can be written as `tasks: []`.

## Settings file

`settings.yaml` is a mapping. These are the defaults the daemon uses for a fresh data directory. The root `settings.yaml` in a source checkout can contain different values.

```yaml
theme: dark
daemon_port: 27015
log_buffer_lines: 5000
config_path: ./tasks.yaml
notifications_enabled: true
auto_check_updates: true
update_check_interval_hours: 24
launch_on_startup: false
log_dir: ./logs
log_max_file_size_mb: 8
log_max_rotated_files: 3
```

| Key | Behavior |
|---|---|
| `theme` | Stores the theme selected and saved in Settings, `dark` or `light`. The top bar theme toggle persists separately in the desktop app. |
| `daemon_port` | Local daemon port. Restart the daemon to apply a change. |
| `log_buffer_lines` | Page size and recent live line buffer for the desktop log viewer. |
| `config_path` | Task file path. Restart the daemon to switch task files. |
| `notifications_enabled` | Saved preference for desktop alerts. |
| `auto_check_updates` | Enables periodic checks for newer releases. |
| `update_check_interval_hours` | Time between automatic checks. The daemon uses a minimum of one hour. |
| `launch_on_startup` | Saved login preference. Use **Launch at login** in Settings to update the actual OS registration. |
| `log_dir` | Directory used by new log writers. |
| `log_max_file_size_mb` | Rotation size threshold. |
| `log_max_rotated_files` | Rotated log retention setting. |

Relative `config_path` and `log_dir` values resolve from the data directory. Absolute paths point directly to the file or directory you specify. [Settings controls and ranges](./settings.md)

## Edit or back up your configuration

1. Quit the desktop app from the tray and check that the daemon is stopped. If it is still running, use `labalaba-cli daemon stop` from the same user account and data directory.
2. Back up `settings.yaml` and the task file named by `config_path`. Copy the configured log directory if you want to keep history. Treat the copies as private if task arguments, environment variables, or logs contain sensitive data.
3. Make your edits while the daemon is stopped. Use spaces for YAML indentation and keep each argument or environment value a string.
4. Reopen Labalaba or run `labalaba-cli daemon start`. Check the task list and settings before making further changes.

To move to another computer, copy the saved files to its active data directory, update executable and working directory paths, and clear the saved `pids` in the destination copy. Keep the original configuration until you verify the new setup. Start the destination daemon to generate its own connection files. [Recover an unreadable task file](./troubleshooting.md#tasks-are-missing-after-a-configuration-change)
