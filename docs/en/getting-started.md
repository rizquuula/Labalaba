# Getting started

A task is a saved command that Labalaba can start, stop, and monitor. Create a task for a local Python HTTP server to try the desktop workflow. You need Python 3 and an empty folder for the test.

## Create a task

1. Open Labalaba and select **New Task**. You can also use **Add your first task** in the v1.2.10 empty state.
2. On the **Basic** tab, enter the values below. The v1.2.10 form calls the first two fields **Description** and **Executable / Script Path**.

   | Field | Value |
   | --- | --- |
   | **Task name** | `Local Python server` |
   | **Executable or script path** | The full path to your Python 3 executable, or `python3` on Linux and macOS or `python` on Windows if available to the app on `PATH` |
   | **Arguments** | `-m http.server 8000 --bind 127.0.0.1` |

3. On the **Advanced** tab, set **Working Directory** to your test folder. This is the folder Python will serve.
4. Select **Create Task**. The saved task appears in the list with a `stopped` badge.

## Start the task and view its output

1. Select **Start** on the task card. When the server starts, the badge shows `running` and the card displays its process ID.
2. Select **View logs**, the terminal icon on the card. The output panel shows recent lines and streams new ones.
3. Open <http://127.0.0.1:8000/> in your browser. The directory listing loads and the request appears in the log panel. If the logs show that port `8000` is already in use, edit the task to use a different port and open the corresponding URL.

## Stop the task

On the task card, select **Stop** and confirm. The badge returns to `stopped`. Use **Start** again whenever you want to run the same saved command. [Managing tasks](./managing-tasks.md)
