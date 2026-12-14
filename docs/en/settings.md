# Settings

Select the gear icon in the top bar to open **Settings**. Select **Save Settings** to apply preferences or **Cancel** to discard edits. The app adjusts numeric values to the supported ranges when you save.

## Appearance

**Theme** offers **Dark** and **Light**. Dark is the default. The sun or moon button in the top bar switches immediately and remembers your choice in the desktop app.

## Daemon

| Setting | Default | Behavior |
|---|---|---|
| **Daemon Port** | `27015` | Local port on `127.0.0.1`. Enter a value from 1024 to 65535. |
| **Config File Path** | `./tasks.yaml` | Task file. Relative paths resolve from the data folder. |
| **Log Buffer (lines)** | `5000` | Number of lines loaded when you open the log viewer and number of recent live lines it keeps. Enter a value from 100 to 50,000. **Load older** can show additional history. |

After changing the port or task file path, save and select **Restart** in the daemon status bar. Close and reopen the log viewer to pick up a new buffer size. If a port conflict prevents the daemon from starting, follow the file-based recovery steps. [Troubleshooting](./troubleshooting.md#daemon-connection-or-startup-failure)

## Data location

**Data folder** shows the active directory. Select **Reveal** to find it or the task file in your file manager. On Windows, **Keep data next to the app** switches between your user profile and a writable folder beside the executable. The switch takes effect when you confirm it and restarts the daemon. [Portable mode](./configuration-files.md#portable-mode-on-windows)

## Logs

| Setting | Default | Behavior |
|---|---|---|
| **Log Directory** | `./logs` | Directory for per-task log files. Relative paths resolve from the data folder. |
| **Max File Size (MB)** | `8` | Size threshold for rotation. Enter a value from 1 to 1024. |
| **Max Rotated Files** | `3` | Retention setting for rotated logs. Enter a value from 0 to 100. |

The daemon applies rotation settings on subsequent writes. A new log directory applies when a writer opens. Restart a task to start writing there immediately. Look in the previous directory for earlier logs. [Task logs](./logs.md)

## Notifications and login

**Launch at login** is off by default. Turning it on registers the background daemon to start with your user session. It can run schedules with the desktop window closed. [Background service](./background-service.md)

**Desktop Notifications** is on by default and saves a preference for crash and stop alerts. The current build saves this preference without sending those alerts. Check task status and logs for failures. [Managing tasks](./managing-tasks.md)

## Updates

**Auto-check for Updates** is on by default. The daemon checks shortly after startup and then every 24 hours by default. Select **Check for Updates Now** to check immediately. A newer release offers **Install Update** when the current package supports in-app installation. Otherwise the panel can offer **View Release**. [Notifications and updates](./notifications-and-updates.md)

## Remove the background service

**Remove Background Service** in the **Danger Zone** stops the daemon and removes its login entry. Monitoring, scheduling, and automatic restarts pause until you start the daemon again. Leave **Also delete all tasks, settings, and logs** off to keep your data. Turning that option on permanently deletes the configured task file, settings, and log directory when you confirm. [Back up your configuration](./configuration-files.md#edit-or-back-up-your-configuration)
