# Frequently asked questions

## Is Labalaba open source?

Yes. The source is available under the MIT License, which permits use, modification, and distribution under its terms.

## Which platforms can I install it on?

The release workflow builds Windows packages for x64 and x86, Linux packages for x64 and ARM64, and macOS packages for Apple silicon. Choose the package that matches your computer. [Installation](./installation.md)

## Can I use Labalaba without the desktop app?

Yes. The desktop app starts or connects to the bundled daemon for you. To work entirely in a terminal, keep the CLI and companion daemon together and run `labalaba-cli daemon start`. They use a local connection on `127.0.0.1` and the same task files as the desktop app under the same user account. [Command line](./command-line.md)

## What happens when I close the window?

Closing the window hides it in the system tray. The running daemon continues to monitor tasks and run schedules. **Quit** from the tray exits the desktop app and shuts down the daemon if the app started it. A separately started daemon can continue running.

Stopping the daemon leaves managed processes running and pauses scheduling and crash recovery. When started again, the daemon checks saved process IDs and resumes monitoring verified survivors. Restart a recovered task when convenient to capture its new output. [Background service](./background-service.md)

## Where are tasks and logs stored?

The default is a per-user data folder. Open **Settings** and select **Reveal** under **Data Location** to find the active task file or data folder. Custom task and log paths can point elsewhere. [Configuration files](./configuration-files.md#data-directory)

## Can I move my setup to another computer?

Yes. Back up and copy your task file and settings, and copy the log directory if you need the history. Update paths for the new machine and clear saved process IDs in the destination copy before starting Labalaba. [Edit or back up your configuration](./configuration-files.md#edit-or-back-up-your-configuration)

## What do Stopped and Crashed mean?

**Stopped** includes manual stops, tasks that have yet to start, and captured exits with code 0. **Crashed** indicates an unexpected failure or a previously tracked process that the daemon could no longer find during recovery. [Managing tasks](./managing-tasks.md)

## Why are logs missing for an elevated task?

When **Run as Admin** starts a Windows task through UAC, Labalaba can track the process but cannot capture its stdout or stderr. Check the application's own log files if it writes them. [Admin elevation](./admin-elevation.md)

## Can I run Python without changing PATH?

Yes. For a `.py` or `.pyw` script, choose **Custom...** under **Python Runner** and use an absolute interpreter path without spaces, such as `/opt/example/.venv/bin/python`. If the interpreter path contains spaces, select the interpreter as the executable and pass the script path as an argument instead. Named presets such as `python` and `uv run` require the first command to be on the daemon's PATH. [Creating tasks](./creating-tasks.md)

## Can I run tasks on a schedule?

Yes. Set **Cron Schedule** under **Advanced** in the task form. Labalaba accepts standard five-field cron and six-field cron with seconds first. Schedules use UTC, for example `0 9 * * *` runs every day at 09:00 UTC. [Scheduling](./scheduling.md)

## How do tasks resume after a reboot?

Enable **Launch at login** under **Settings**, in **Notifications**, to start the daemon at login. Scheduled tasks wait for their next matching time. To start a specific task at login, configure your OS to run `labalaba-cli daemon start` followed by `labalaba-cli start "Task name"`. Use **Auto-restart** to retry crashes while the daemon is running. [Background service](./background-service.md)
