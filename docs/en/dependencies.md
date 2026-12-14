# Task startup order

Labalaba starts each task independently. If a task needs a database, local service or other prerequisite, start that prerequisite and check its readiness before starting the task that uses it.

## Set a startup delay

1. Create or edit the task and open the **Advanced** tab.
2. Set **Startup Delay (ms)** to the time Labalaba should wait before launching it. Use `5000` for five seconds or `0` to launch immediately.
3. Choose **Create Task** or **Save Changes**.

The task shows **Starting** during the delay. Labalaba waits before manual starts, scheduled starts and automatic restarts. A fixed delay gives another program time to initialize if you have already started it. Check the prerequisite itself if the dependent task needs to know it is ready.

## Coordinate multiple tasks

For a manual start, start the prerequisite first and check its logs or application status. Once it is ready, start the task that uses it. For unattended starts, give the dependent application its own readiness check or configure a launcher script that waits for the prerequisite before starting the application.

Labalaba stores the `depends_on` field in `tasks.yaml`. The current daemon starts and stops tasks independently of that field. [Configuration files](./configuration-files.md)
