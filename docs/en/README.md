# Labalaba overview

Labalaba runs programs on your computer. Save a server, worker or script as a task, then manage it from the desktop app or the terminal. Both clients use the same background daemon.

## Choose a starting point

| I want to… | Start here |
| --- | --- |
| Download the right package for my machine | [Installation](./installation.md) |
| Run a local test server and see a request in the logs | [Your first task](./getting-started.md) |
| Manage tasks in PowerShell, a shell script or an SSH session | [Command line](./command-line.md) |
| Update an installation with running tasks | [Updates and recovery](./notifications-and-updates.md) |

## How the pieces fit together

- **A task** stores the program, arguments, working directory and launch options. Saving a task leaves it stopped until you start it or a schedule triggers.
- **The daemon** starts processes, remembers their IDs, collects resource samples and writes captured output to disk. It also runs schedules and handles automatic restarts.
- **The desktop app and CLI** talk to the local daemon. Use the same OS account and data directory for both. To manage another computer, connect to it over SSH and run the CLI there.

Closing the desktop window hides it in the tray. If you quit the app entirely, a daemon started by that window can shut down. Learn how to [run the daemon independently](./background-service.md).

## Manage tasks

[Choose a command and arguments](./creating-tasks.md), [monitor or control a process](./managing-tasks.md), and [read saved and live logs](./logs.md). Windows users can also [request administrator privileges](./admin-elevation.md).

A recovered process can show CPU and memory while its live logs stay quiet. The original output stream closes with the daemon. [Check what survives an upgrade](./notifications-and-updates.md#what-happens-to-running-tasks) before scheduling maintenance.

## Automate work

Use [cron schedules](./scheduling.md) for recurring jobs, [auto-restart](./auto-restart.md) for unexpected exits and [startup delays](./dependencies.md) to stagger launches.

## Configure and troubleshoot

Review [desktop settings](./settings.md) and [configuration files](./configuration-files.md). If a process fails to start, check [troubleshooting](./troubleshooting.md) and the [FAQ](./faq.md).

## Develop and integrate

[Build from source](./development.md) or connect your own tools to the [local HTTP and WebSocket API](./api.md).
