# Notifications & Updates

Stay informed when tasks need attention and keep Labalaba itself up to date.

---

## Desktop notifications

Labalaba can send a native desktop alert any time a task crashes or stops unexpectedly, so you don't have to keep the window open to know when something goes wrong.

**To enable or disable notifications:**

1. Open Settings (gear icon in the top bar).
2. Go to the **Notifications** section.
3. Toggle **Desktop Notifications** on or off.
4. Click **Save Settings**.

When notifications are on, you will receive an alert whenever a task:

- Exits with a non-zero (error) code — the task shows as **crashed**.
- Stops in any other unexpected way.

> **Note:** You will not get an alert when you stop a task manually — notifications are for unexpected stops only.

---

## Staying up to date

### Automatic update checks

When **Auto-check for Updates** is turned on (the default), Labalaba quietly checks for a new version roughly once every 24 hours. You don't have to do anything.

When a new release is available, the dialog shows the current version, the new version and release notes. Choose **Remind Me Later** to postpone the update.

### Updating the desktop app and daemon

Open **Settings → Updates → Check for Updates Now**. Install the GUI, daemon and CLI from the same release so their versions match.

- For Windows NSIS, Linux AppImage and supported macOS bundles, **Install Update** verifies the download before stopping the daemon.
- For Windows MSI, choose **View Release** or **Download Update** and use the matching MSI. Keep the original install folder and Windows account. For Debian or RPM, use the matching package through your package manager.
- For a critical installation, back up the task and settings files first. Record running PIDs so you can compare them after the update. See the [CLI guide](./command-line.md#versions-and-desktop-updates).

### What happens to running tasks

A normal daemon shutdown leaves managed processes running. The replacement daemon reads the saved PIDs, checks process identity and resumes monitoring surviving tasks. If Windows temporarily denies a lookup, the task stays in **Starting** while the daemon retries. Avoid launching another copy manually during recovery.

Schedules and automatic restarts pause while the daemon is offline. Applications that depend on a terminal or a continuous output pipe may exit when it closes. A reboot ends running processes. Use a maintenance window if any interruption would be unacceptable.

After reopening Labalaba, compare the running tasks and PIDs with the original list. A recovered task can be monitored and stopped. Its old output stream cannot be reopened. Restart that task when convenient to resume live logs.

### Turning off automatic checks

1. Open Settings.
2. Under **Updates**, toggle **Auto-check for Updates** off.
3. Click **Save Settings**.

You can still check manually at any time using **Check for Updates Now**.

> **Tip:** If the update check fails, make sure you have an active internet connection and that your firewall allows Labalaba to reach `github.com`. See [Troubleshooting](./troubleshooting.md) for more detail.

---

## Related

- [Settings](./settings.md)
- [Troubleshooting](./troubleshooting.md)
- [Back to home](./README.md)
