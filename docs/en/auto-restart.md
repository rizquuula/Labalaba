# Automatic restart after a crash

Enable **Auto-restart on crash** for a long-running program that should recover from an unexpected exit while the [daemon](./background-service.md) is running.

## Enable automatic restart

1. Create or edit the task and open the **Advanced** tab.
2. Turn on **Auto-restart on crash**.
3. Choose **Create Task** or **Save Changes**. If the task is already running, restart it to use the new setting.

Labalaba treats a nonzero exit code or an unexpected termination without an exit code as a crash. A normal exit with code 0 or a deliberate **Stop** ends the run without triggering a new one. If the daemon recovered an existing process after starting up, it can detect when that process disappears but cannot retrieve its exit code.

## Retry delays

Labalaba waits before retrying so a task that fails immediately does not launch continuously.

| Automatic retry | Wait after the crash |
| --- | --- |
| 1 | 3 seconds |
| 2 | 6 seconds |
| 3 | 12 seconds |
| 4 | 24 seconds |
| 5 | 48 seconds |

Before the retry limit is reached, a crash after at least 30 seconds of uptime resets the backoff to three seconds. A task that exhausts the five retries stays **Crashed**. A failure to launch the executable can also leave a task **Crashed** without further retries.

## Recover from repeated failures

Open [the task's logs](./logs.md) to check why it exits. Verify that the executable, working directory and environment values are available to the daemon. Correct the problem, then choose **Start** on the task card to test the fix. The retry count is kept in memory and clears when the daemon restarts. For jobs that should run at specific times, configure a [schedule](./scheduling.md).
