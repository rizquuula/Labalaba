# Troubleshooting

## Daemon connection or startup failure

Check the daemon status bar at the bottom of the desktop window. If it says **Daemon stopped**, select **Start**. From the terminal, use the CLI from the same installation and user account.

```sh
labalaba-cli daemon status
labalaba-cli daemon start
labalaba-cli list
```

If the issue persists, check the startup error.

| Symptom | What to check |
|---|---|
| Port is occupied or the listener did not respond as Labalaba | The default local port is `27015`. Free it if you control the listener, or set `daemon_port` in the active `settings.yaml` to an unused port between 1024 and 65535. If a healthy daemon is connected, save the new port through Settings and select **Restart** in the status bar. |
| A saved port keeps showing the previous value | The daemon continues to listen on the previous port until restarted. Restart it from the status bar or run `labalaba-cli daemon stop`, then `labalaba-cli daemon start`. |
| Daemon binary is missing | Restore the companion executable beside the CLI or app. Use both binaries from the same release. If the binary is elsewhere, set `LABALABA_DAEMON_BIN` to its full path before launching. |
| Authentication failed or `daemon.token` cannot be read | Check the user account and `LABALABA_DATA_DIR` in both processes. For Windows portable mode, run the CLI beside the portable marker or set the override to the active portable data folder. |
| Daemon exits during startup | Quit the desktop app and run the companion daemon in the foreground with `LABALABA_DATA_DIR` set to the active data folder. Confirm the daemon is offline first. Read the error in the terminal and use Ctrl+C to stop the foreground daemon when finished. |

If the desktop app cannot connect, quit it from the tray before editing `settings.yaml`. Open the file in the active data directory, preserve the other settings, and relaunch Labalaba after saving. [Data directory](./configuration-files.md#data-directory)

On Windows, run `.\labalaba-cli.exe` or `.\labalaba-daemon.exe` from the installation folder if those binaries are outside your PATH. [Command line](./command-line.md)

## Task fails to start or crashes

1. Check **Executable or script path** and confirm the file exists. Use an absolute path if a program works in your terminal but the daemon cannot find it.
2. Check **Working Directory** under **Advanced**. Set it to the folder containing files the program reads through relative paths.
3. Check **Arguments** and **Environment Variables**. Use double quotes around a single argument with spaces in the desktop form. In the CLI, use shell quoting and put program arguments after `--`.
4. Check the task's logs for startup errors. If needed, run the same command with the same working directory from a terminal to see what it prints.
5. For a program that you own and intend to execute directly on Linux or macOS, make it executable with `chmod +x /path/to/program`. For a script, verify that its interpreter is installed and accessible to the daemon.

If the task is **Starting**, check its configured startup delay. After a daemon restart, a task can also show **Starting** while the daemon verifies saved process IDs. Allow that check to finish before starting the same program separately. [Creating tasks](./creating-tasks.md)

## Logs are empty or stop updating

- **The task was recovered after a daemon restart.** View saved history, then restart the task when convenient to resume live capture.
- **The task runs elevated on Windows.** UAC-elevated tasks have no captured stdout or stderr. Check whether the program writes its own logs. [Admin elevation](./admin-elevation.md)
- **The program has produced little or no output.** Check whether it buffers output or requires a verbosity flag. Run it in a terminal to compare.
- **The log directory changed.** Look in the previous directory for older files. Restart the task to open a writer in the new location. [Task logs](./logs.md)

## Scheduled task did not run

Check **Cron Schedule** under **Advanced**. For 09:00 UTC daily, use `0 9 * * *` or `0 0 9 * * *`. The six-field form adds seconds at the start. Convert your desired local time to UTC.

The daemon must be running at the scheduled time. Missed runs are skipped, and a scheduled start does not launch a second copy of a running task. Check the daemon status bar, and check the task's working directory and logs if it launches and immediately exits. [Scheduling](./scheduling.md)

## A task keeps restarting

When repeated crashes exhaust the five automatic restart attempts, the task stays **Crashed**. Check the first error in its logs, correct the command or its environment, and start the task manually to verify the fix. [Auto-restart](./auto-restart.md)

## Tasks are missing after a configuration change

1. Compare **Settings**, **Data Location** with the CLI environment. Confirm that both are reading the same directory and the `config_path` points to the expected task file.
2. If you switched portable mode, check the previous directory. The switch preserves existing destination files, so a task file already there takes precedence over the source copy.
3. If YAML edits caused the problem, quit the app from the tray and stop the daemon. Work from a separate copy of the current file or restore a known good backup. Check indentation, UUIDs, string values, and the `schedule.cron` structure.
4. If the daemon could only read some entries, look beside the task file for `tasks.yaml.corrupt-backup` or the equivalent backup for a custom filename. Copy it to a safe location before making further changes. The daemon attempts to preserve the original and recover entries it can parse.
5. Start the daemon again and verify the task names with `labalaba-cli list` before editing tasks in the app.

If a hand-edited settings file appears to have no effect, check that the YAML parses and relaunch the daemon. Unreadable settings fall back to defaults. [Configuration files](./configuration-files.md)

## Update check or installation fails

Run **Check for Updates Now** under **Updates** in Settings. If the request fails, confirm the machine can reach GitHub over HTTPS. To check with the GUI closed, run `labalaba-cli update --check`.

If your package lacks **Install Update**, or the installer reports an error, use the installation method for your package and verify the running version afterward. [Update from the command line](./command-line.md#versions-and-desktop-updates)
