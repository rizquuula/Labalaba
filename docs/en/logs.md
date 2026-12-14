# Task logs

Labalaba streams task output to the desktop app and writes it to per-task files. Use the log viewer to watch a running command or read the output from a previous run.

## Read task output

Select **View logs** on the task card. The viewer loads recent lines from disk and displays new output as it arrives.

- Turn off **Auto-scroll** to keep your place while new lines arrive.
- Select **Load older lines** at the top of the viewer to read another page of retained output.
- Use **Clear** to empty the viewer. The files stay on disk. Reopen the viewer to load the recent history again.

The viewer shows timestamps in UTC. Labalaba combines standard output and standard error into a single stream and labels the newly captured output `stdout`.

In a terminal, use `labalaba-cli logs "Daily report" -n 100` to read the latest 100 lines or `labalaba-cli logs "Daily report" --follow` to watch new output. Replace `Daily report` with the task's exact name or ID. [Command-line guide](./command-line.md#commands)

## Find files and set retention

By default, the current file is `<data directory>/logs/<task-id>.log`. Use **Settings → Data Location → Reveal** to find the data directory and `labalaba-cli list` to look up the task ID. A relative **Log Directory** path resolves from the data directory. [Configuration files](./configuration-files.md)

An entry includes the timestamp, stream label and text.

```text
[2026-06-13T09:00:00+00:00] [stdout] Report generation started
```

Labalaba rotates the file at the configured size threshold. The most recent older file ends in `.log.1`, with higher numbers for older output. Rotation removes old output as new files accumulate. Copy files you need to keep before they rotate out or you delete the task.

| Setting | Fresh-install default | Controls |
| --- | --- | --- |
| **Log Directory** | `./logs` | Where the daemon opens new per-task logs |
| **Max File Size (MB)** | 8 MB | When a per-task file rotates |
| **Max Rotated Files** | 3 | Number of rotated files the viewer reads and the limit used by rotation |
| **Log Buffer (lines)** | 5,000 | Initial history page size and the live tail kept in the viewer |

Existing installations may use different values. Changing **Log Directory** applies to newly opened log files. Restart an active task when you are ready for its new output to go to the new directory.

## Missing live output

- **After a daemon restart or update.** Logs already written to disk remain available. If the task survived, the new daemon can recover its PID but cannot reconnect to the original output stream. Restart the task when convenient to capture live output again. See [what happens to running tasks](./notifications-and-updates.md#what-happens-to-running-tasks).
- **Windows administrator tasks.** Labalaba cannot capture the elevated program's output. Enable file logging in the program itself and open that file directly. See [Run a task as administrator](./admin-elevation.md).
- **Output arrives in batches.** Some programs buffer their own output. Configure the program to flush each line or use its unbuffered output option.
