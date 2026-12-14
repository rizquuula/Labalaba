# Creating tasks

Select **New Task** to open the task form. The v1.2.10 empty list uses **Add your first task**. Use **Basic** to set the command and **Advanced** to control how it runs. With focus on either tab, use the left or right arrow to switch tabs.

## Basic tab

| Field | What to enter |
| --- | --- |
| **Task name** | A display name for the task. This field is required. |
| **Executable or script path** | The path to a program or script. Type it or select **Browse**. This field is required. |
| **Python Runner** | The command that launches a `.py` or `.pyw` file. |
| **Arguments** | The arguments to pass to the program. Use double quotes to keep a value with spaces together. |

In v1.2.10, **Task name** is labeled **Description**, and **Executable or script path** is labeled **Executable / Script Path**.

### Arguments and paths

Use an absolute executable path when the daemon may have a different `PATH` from your terminal. In the current desktop build, `--config "My Folder/config.yaml"` passes the option and a single path argument. `""` passes an empty argument. Labalaba passes these arguments directly to the program. To use shell features such as pipes, run a script through the appropriate shell.

### Script runners

For a Python script, choose `python`, `pythonw`, `uv run`, `pipenv run python`, `poetry run python`, or **Custom...** in **Python Runner**. For example, with `uv run` as the runner, `app.py` as the script, and `--verbose` as the argument, Labalaba launches `uv run app.py --verbose`. Use **Custom Runner Command** for a command such as `python3` or a path such as `/home/user/.venv/bin/python`. Custom runner commands are split on whitespace. To use a Python executable whose path contains spaces, enter that executable in **Executable or script path** and pass the script path as a quoted argument.

**Browse** looks for an interpreter for shell scripts on macOS and Linux and for PowerShell or batch files on Windows. When it finds one, Labalaba fills in the interpreter, the script arguments, and the script's working directory. If you enter a non-Python script by hand and it requires an interpreter, set the interpreter as the executable and include the script path in **Arguments**.

## Advanced tab

| Field | What it controls |
| --- | --- |
| **Working Directory** | The folder the program starts in. The form fills it from the executable or script path when possible and preserves a folder you choose explicitly. |
| **Environment Variables** | Extra variables for the launched process. Enter one `KEY=VALUE` pair per line. The first `=` separates the key from the value, so values can contain `=`. |
| **Cron Schedule** | A recurring UTC start time, for example `0 2 * * *` for 02:00 UTC every day. Leave it blank to disable scheduled starts. [Scheduling](./scheduling.md) |
| **Startup Delay (ms)** | How long Labalaba waits before each launch. Enter `5000` for a five-second delay. [Startup delay](./dependencies.md) |
| **Run as Admin** | Requests administrator privileges through Windows UAC. [Administrator privileges](./admin-elevation.md) |
| **Auto-restart on crash** | Queues a restart after an unexpected process exit, subject to retry limits. A normal exit or a manual stop ends the run. [Auto-restart](./auto-restart.md) |

## Worked example

To run a Node.js script from a project folder, set **Executable or script path** to the path to `node`, such as `/usr/bin/node`. Enter `server.js --port 3000` in **Arguments**, select the folder containing `server.js` for **Working Directory**, and enter `NODE_ENV=production` in **Environment Variables** if the script needs it.

## Save the task

Select **Create Task** to add the task, or **Save Changes** when editing. If the form reports an error, correct the field and save again. Select **Cancel** or press Escape to discard unsaved edits. To create tasks from a terminal, see the [command-line guide](./command-line.md).
