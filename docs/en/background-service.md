# Background service

The Labalaba daemon starts and monitors tasks, runs schedules and captures logs. The desktop app connects to the daemon on your computer and starts a copy if one is needed.

## Close the window or quit the app

Closing the window hides it in the system tray. The desktop app and daemon keep running regardless of the **Launch at login** setting. Select **Show** from the tray menu to reopen the window.

Choose **Quit** in the tray menu to exit the desktop app. If the app started the daemon, it shuts down that daemon when it quits. A daemon started separately, such as by the operating system at login, can keep running with the desktop app closed.

## Start the daemon at login

1. Open **Settings** using the gear icon.
2. Under **Notifications**, turn on **Launch at login**.
3. Choose **Save Settings**.

The operating system starts the daemon for your account. The setting is off by default. On Windows, the startup entry runs at your next sign-in. If you enable the setting while the desktop app is already managing a daemon, the current instance may still stop when you quit the app.

| Platform | Startup mechanism |
| --- | --- |
| Linux | `systemd` user service named `labalaba-daemon.service` |
| macOS | `launchd` user agent at `~/Library/LaunchAgents/com.rizquuula.labalaba.daemon.plist` |
| Windows | `Labalaba Daemon` entry in the current user's Run registry key |

A computer restart ends the running task processes. Login starts the daemon, which registers saved [schedules](./scheduling.md) for their next run. Tasks start when a schedule fires or when you start them manually.

## Control the daemon

Use **Start**, **Stop** or **Restart** in the status bar at the bottom of the desktop app. You can also use the [command line](./command-line.md#commands) to start or stop the daemon without opening the app.

A graceful daemon shutdown leaves task processes alone. The daemon checks the saved process IDs when it starts and resumes monitoring processes that survived. A program that needs its terminal or output pipe may exit when the old daemon closes it. While the daemon is offline, task monitoring, scheduled starts and automatic restarts pause. See [what happens to running tasks](./notifications-and-updates.md#what-happens-to-running-tasks) for recovery and live log behavior.

To stop the daemon and remove its login entry, open **Settings**, find **Danger Zone** and choose **Remove Background Service**. Leave the data deletion checkbox off to keep your tasks, settings and logs.
