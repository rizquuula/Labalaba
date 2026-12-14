# Notifications and updates

Check task status in the desktop app and install the latest Labalaba release from **Settings → Updates**.

## Check task status

The **Desktop Notifications** switch is present under **Settings → Notifications**. Native alerts for task stops and crashes are unavailable in the current build. Check the status on the task card or run `labalaba-cli list` to find stopped or crashed tasks. Open [the task's logs](./logs.md) to review its output.

## Check for updates

**Auto-check for Updates** is on by default. The daemon checks shortly after startup and then about once every 24 hours with the default settings. The desktop app shows the current version, the available version and release notes when available. Choose **Remind Me Later** to dismiss the dialog.

To check on demand, open **Settings → Updates** and choose **Check for Updates Now**. To turn off periodic checks, turn off **Auto-check for Updates** and choose **Save Settings**. Manual checks remain available.

## Install an update

Use the package that matches your current installation so the desktop app, daemon and CLI come from the same release.

| Current installation | Update method |
| --- | --- |
| Windows NSIS, Linux AppImage or supported macOS app bundle | Use **Install Update** when offered. Labalaba verifies the downloaded package before stopping the daemon. |
| Windows MSI | Choose **View Release** or **Download Update** and use the matching MSI. Update under the same Windows account and keep the install folder. |
| Debian or RPM package | Install the matching package with the same package manager. |

If a check or install fails, see [Troubleshooting](./troubleshooting.md). The [command-line guide](./command-line.md#versions-and-desktop-updates) covers downloading and installing from the CLI.

## What happens to running tasks

1. Before updating an installation you rely on, back up your [task and settings files](./configuration-files.md). Record task names and PIDs with `labalaba-cli list`.
2. The update stops the old daemon. Graceful shutdown leaves task processes alone and flushes buffered logs. Monitoring, scheduled starts and automatic restarts pause while the daemon is offline. Programs that rely on a terminal or output pipe may exit when it closes, and a computer reboot ends the running processes.
3. Reopen Labalaba under the same account and compare the task PIDs with your earlier list. The new daemon checks saved PIDs and resumes monitoring surviving processes. On Windows, a task can show **Starting** while the daemon retries a process lookup. Wait for recovery before launching another copy.
4. Open **View logs** to read history already on disk. A recovered process keeps its original PID, but the daemon cannot reopen the old output stream. Restart an individual task when convenient to resume live log capture.

If an interruption would be costly, use a maintenance window to update and verify that your tasks have recovered.
