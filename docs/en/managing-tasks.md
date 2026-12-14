# Managing tasks

The **Tasks** list shows each saved command, its state, and its available controls. The top bar counts running, stopped, crashed, and total tasks across the full list. The list updates about every two seconds.

![The task list with three running example processes and one stopped task](../../assets/dashboard-dark.png)

## Find and monitor a task

Use **Search tasks** to match any part of a task name or executable path. Narrow the results with **All statuses**, **Running**, **Stopped**, or **Crashed**. Use **Clear filters** if your search returns no matches in the current desktop build.

Each card shows its status, executable path, and any **Admin** or **Auto-restart** flags. A running task shows its process ID and available CPU and memory measurements. The card requests fresh measurements about every five seconds.

## Status badge meanings

| Status | Meaning |
| --- | --- |
| `stopped` | The task is idle, was stopped manually, or exited successfully. |
| `starting` | A launch is in progress, a startup delay is active, or the daemon is verifying a saved process ID during recovery. The top bar includes this state in its running count. |
| `running` | The monitored process is active. |
| `stopping` | The daemon is processing a stop request. |
| `crashed` | The process failed to launch or exited unexpectedly. If auto-restart is enabled, the task can show this state while waiting for a retry. |

## Start, stop, or restart a task

| Action | How to use it |
| --- | --- |
| **Start** | Launch a stopped or crashed task. |
| **Stop** | Stop a running task. Select **Stop** again in the confirmation dialog. |
| **Restart** | Stop and start a running task. Confirm with **Restart** to apply changes to the saved command or reload files the program reads on startup. |

If an action fails, the card shows an error below the task details. Select **View logs**, the terminal icon, to inspect recent output and follow new lines. Use **Close logs** in the panel when you finish. [Viewing logs](./logs.md)

## Edit a task

Select **Edit** on the task card, change the fields, and select **Save Changes**. Changes to the executable, arguments, working directory, and environment take effect the next time the task starts. [Task form reference](./creating-tasks.md)

## Delete a task

Stop the task if it is running. Export any logs you want to keep before selecting **Delete** and confirming. Labalaba permanently removes the task definition, cancels its schedule, and attempts to remove its log files. [Log file locations](./logs.md)

## Connection states

| Message | What it means |
| --- | --- |
| **Connecting to daemon…** | The task list is waiting for the background daemon. |
| **Cannot connect to daemon** | The desktop app could not load the task list. |
| **Connection lost — showing last known state** | The connection dropped and the visible task data may be stale. |

If the footer shows **Daemon stopped**, select **Start** in the footer to reconnect. For persistent errors, use the [troubleshooting guide](./troubleshooting.md).
