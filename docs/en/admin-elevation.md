# Run a task as administrator

Use **Run as Admin** on Windows when a trusted program needs to modify protected files or manage Windows services without elevating the rest of Labalaba.

## Enable elevation

1. Create or edit the task and open the **Advanced** tab.
2. Turn on **Run as Admin**.
3. Choose **Create Task** or **Save Changes**.
4. Start the task and approve the Windows User Account Control (UAC) prompt. If the task is already running, restart it to use the new setting.

The task card displays an **Admin** tag. Each new launch can require approval, including a [scheduled run](./scheduling.md) or an [automatic restart](./auto-restart.md). Use an interactive Windows session where you can respond to the prompt.

## Check an elevated task

On Windows, the displayed PID belongs to the PowerShell process that launches and waits for the elevated program. Labalaba cannot capture the elevated program's standard output or standard error. Configure the program to write to its own log file if you need to inspect its output. See [Logs](./logs.md).

On Linux and macOS, **Run as Admin** has no effect. Tasks run under the daemon's account unless the command itself uses an operating-system elevation mechanism. Labalaba does not provide an interactive terminal for entering passwords.
