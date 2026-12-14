# Control Labalaba from the terminal

`labalaba-cli` uses the same local daemon, tasks, schedules and logs as the desktop app. You can run it while the GUI is open or start the daemon from the terminal alone.

Release v1.2.10 predates the CLI. If you cannot find the executable, [build the CLI and daemon](./installation.md#build-the-cli-and-daemon) or use a newer release that includes both.

## Start in PowerShell

Open PowerShell in the folder containing `labalaba-cli.exe` and `labalaba-daemon.exe`. If you built from source, open `target/release/`.

```powershell
.\labalaba-cli.exe daemon start
.\labalaba-cli.exe list
.\labalaba-cli.exe add "Network check" -- ping.exe -t 127.0.0.1
.\labalaba-cli.exe start "Network check"
.\labalaba-cli.exe status "Network check"
.\labalaba-cli.exe logs "Network check" --lines 10
.\labalaba-cli.exe stop "Network check"
```

`daemon start` reuses a running daemon. Run the `add` command just once to keep the task name unique. To repeat the test later, run `start "Network check"` on the saved task. Use `remove "Network check" --yes` to delete the example and its logs.

To use the shorter commands below, put the directory containing both executables on your PATH or replace `labalaba-cli` with its full path. In PowerShell, use `& "C:\Path With Spaces\labalaba-cli.exe" list` for a quoted executable path.

## Linux, macOS and source builds

On Linux, use the installed binary or run `./labalaba-cli` from the extracted directory. On macOS, look inside `Labalaba.app/Contents/MacOS/`. For an AppImage, use the binaries in the extracted image under `usr/bin/`, or build the two console executables from source with Rust and Cargo.

```sh
cargo build --locked --release -p labalaba-daemon --bins
./target/release/labalaba-cli daemon start
./target/release/labalaba-cli list
```

For a quick test on Linux or macOS, save and run a one-time command. The shell passes the quoted text as one argument.

```sh
labalaba-cli add greeting -- /bin/echo "Hello from Labalaba"
labalaba-cli start greeting
labalaba-cli logs greeting
```

## Versions and desktop updates

These commands work with the GUI closed and the daemon stopped.

```sh
labalaba-cli version
labalaba-cli versions --limit 5
labalaba-cli update --check --json
labalaba-cli update --download .
```

- `version` shows the local CLI build offline. The bundled desktop app and CLI ship together. Use `daemon status` to see the version of a running daemon.
- `versions` (alias `releases`) lists published GitHub releases with dates, links and prerelease labels. The default is 20 entries. Set `--limit` from 1 to 100.
- `update` and `update --check` compare this build with the latest stable release. Both are read-only. With `--json`, check `available`, `current_version` and `latest_version`.
- `update --download DIR` saves a newer signed desktop package in an existing directory. It leaves existing files intact. If the CLI is already current, the command reports that and skips the download.

### Install the latest stable release

Quit the desktop app, including its tray icon. Use the CLI from the installation you want to update. Installation requires `--yes`. The CLI verifies the package with the desktop updater’s public key before replacing any files or stopping a daemon.

| Installation | Command |
|---|---|
| Windows, current-user NSIS installer | `.\labalaba-cli.exe update --yes` |
| Linux AppImage | `labalaba-cli update --yes --appimage "$HOME/Applications/Labalaba.AppImage"` |
| Apple silicon, writable app bundle | `/Applications/Labalaba.app/Contents/MacOS/labalaba-cli update --yes` |

On Windows, the CLI checks the registered install folder, stops the daemon if needed and starts the installer. The JSON status `installer_started` confirms the handoff. Let the installer finish, then run `version` again. If installation fails, reopen Labalaba or run `daemon start`.

On Linux, supply the actual AppImage file. Its signature must match the CLI version and architecture. After replacement, launch the updated AppImage and refresh any CLI copy extracted from it. Restart the app after a macOS update as well.

For Windows MSI, download the matching `.msi` from the [release assets](https://github.com/rizquuula/Labalaba/releases). The Windows package from `update --download` is an NSIS installer. For Debian or RPM installations, use the original package manager. For a standalone CLI or an older release without a signed manifest, use the release assets or rebuild from source. The CLI installs only newer stable releases.

### Verify a desktop upgrade

1. Before quitting Labalaba, record the PIDs from `labalaba-cli list` or the desktop app. Back up `tasks.yaml` and `settings.yaml`.
2. For a manual Windows upgrade, choose **Quit** in the tray. If the daemon is still running, use `labalaba-cli daemon stop` from the same account before replacing files. Keep the original install folder.
3. Reopen Labalaba under the same account. Compare `labalaba-cli version` and `labalaba-cli daemon status`, then check the PIDs with `labalaba-cli list`. If a task is still being verified, avoid starting a second copy. See [what happens to running tasks](./notifications-and-updates.md#what-happens-to-running-tasks).

## Commands

Use an exact, case-sensitive task name or a full task UUID. When names repeat, use the ID from `list`. A matching UUID takes priority. Run `labalaba-cli <command> --help` for all options.

| Command | Effect |
|---|---|
| `daemon start` | Start the companion daemon in the background or connect to the existing one. |
| `daemon status` | Check authentication and show the running version and port. |
| `daemon stop` | Shut down the daemon without sending a stop request to tasks. Schedules, monitoring and automatic restarts pause. |
| `list` or `ls` | Print task IDs, states, process IDs and names. |
| `status` | Count running, stopped and crashed tasks. |
| `status TASK` | Show one task's state, executable, PID and available resource or exit information. |
| `add NAME [OPTIONS] -- PROGRAM [ARGS...]` | Save a task. Use `start` to launch it manually. |
| `edit TASK [OPTIONS] [-- PROGRAM ARGS...]` | Update selected fields. A supplied command replaces the program and its entire argument list. |
| `start TASK`, `stop TASK`, `restart TASK` | Control the task through the daemon. |
| `logs TASK -n 100` | Print the latest 100 lines in chronological order. The default is 50 and the maximum is 50,000. |
| `logs TASK --follow` | Stream new lines only. Press Ctrl+C to leave the stream. The task keeps running. |
| `remove TASK --yes` | Permanently delete an inactive task and its logs. Stop a running task first. |

## Configure a task

Put Labalaba options before `--`. Everything after it belongs to the program, including flags like `--help` or `--json`. Quote paths and arguments containing spaces using your shell's normal rules. For a script, supply its interpreter explicitly.

```powershell
labalaba-cli add "Daily report" --cwd "C:\My Jobs" --cron "0 8 * * *" -- powershell.exe -NoProfile -File "Daily Report.ps1"
labalaba-cli edit "Daily report" --env MODE=summary --delay-ms 1500
labalaba-cli edit "Daily report" --name "Weekly report" --cron "0 8 * * MON"
labalaba-cli edit "Weekly report" --cron none --unset-env MODE
```

- New tasks default to the terminal's current working directory. Set `--cwd` to an existing directory. Use an absolute executable path if the daemon has a different PATH.
- Repeat `--env KEY=VALUE` or `--unset-env KEY` as needed. Shell history and process listings can expose command-line arguments. Keep secrets out of commands.
- Enable crash recovery with `--auto-restart` or turn it off with `--auto-restart=false`. Set `--admin` on Windows to request elevation or `--admin=false` to disable it. Elevated tasks need an interactive UAC prompt and do not provide live output.
- Use `--runner "uv run"` for a runner prefix, or `--runner none` to remove it. Use `--cron` for a UTC schedule. Editing preserves unspecified fields, including task dependencies. Restart an already running task to apply command changes.

## Manage a remote host over SSH

Connect to the host using the account that owns the tasks. Run the CLI on that computer so it can use the same data directory and local token. Leave the HTTP listener on loopback.

For example, to inspect a Linux host where the CLI is on the SSH user’s PATH, replace `my-server` with your SSH alias.

```sh
ssh my-server labalaba-cli daemon status
ssh my-server labalaba-cli list --json
```

On a Windows host, start an interactive SSH session and use PowerShell from the installation folder. Check `daemon status` before starting a new daemon. An SSH session can have a different environment and desktop session from the signed-in user. Start desktop programs and tasks that need a UAC prompt from the interactive desktop.

## Use in scripts

Add `--json` before the program separator. Successful commands write JSON to stdout. Task summaries omit argument lists and environment values. `logs --follow --json` emits one JSON object per line. Errors go to stderr. Exit code 0 means success, 1 means the operation failed, and 2 indicates invalid command syntax.

```powershell
$tasks = labalaba-cli list --json | ConvertFrom-Json
$tasks | Where-Object { $_.status -eq 'crashed' } | Select-Object id, name
```

## Connection and data location

The CLI connects to the local daemon through 127.0.0.1. It reads the token from the same data folder as the GUI. A saved port change takes effect after a daemon restart. The running daemon records its active port in `daemon.port` so new terminal sessions can still connect.

- If the daemon is offline, run `labalaba-cli daemon start`. Other commands leave it stopped. Starting it resumes configured schedules.
- If the task list differs from the GUI, check that both run under the same user and use the same data folder. For Windows portable mode, keep the CLI beside the GUI and portable marker or set `$env:LABALABA_DATA_DIR` to the existing portable `data` directory.
- For `make dev`, set `LABALABA_DATA_DIR` to the repository root in the terminal running the CLI. The normal installed app uses the platform's per-user folder.
- If the companion binary is elsewhere, set `LABALABA_DAEMON_BIN` to its full path. Use the CLI and daemon from the same build.
