# Schedule a task

Use a cron expression to start a saved task at recurring times. Labalaba evaluates schedules in **UTC**.

## Set or remove a schedule

1. Create or edit the task and open the **Advanced** tab.
2. Enter an expression in **Cron Schedule**.
3. Choose **Create Task** or **Save Changes**.

To remove a schedule, clear **Cron Schedule** and save. You can still start the task manually. If an expression is invalid, the daemon logs a warning. An existing schedule stays active until you replace it with a valid expression or clear the field.

## Cron format

The five-field form starts at second zero of the selected minute.

| Position | Field | Values |
| --- | --- | --- |
| 1 | Minute | `0`–`59` |
| 2 | Hour | `0`–`23` |
| 3 | Day of month | `1`–`31` |
| 4 | Month | `1`–`12` |
| 5 | Day of week | `1` (Sunday) through `7` (Saturday), or names such as `MON` |

Use `*` for any value, `*/n` for intervals, `2-6` for a range or `2,4,6` for a list. When you restrict both the day of month and the day of week, both must match. You can add a leading seconds field (`0`–`59`) and, in that form, an optional trailing year.

| Expression | When it starts (UTC) |
| --- | --- |
| `0 */6 * * *` | Every six hours |
| `*/30 * * * *` | Every 30 minutes |
| `0 9 * * 2-6` | Weekdays at 09:00 |
| `0 0 * * 1` | Sundays at midnight |
| `0 2 * * *` | Daily at 02:00, which is 09:00 at UTC+07:00 |
| `30 0 * * * *` | At 30 seconds past the hour |

A UTC schedule remains fixed when your local time zone switches to or from daylight saving time. Check the UTC offset you want to use.

## How scheduled runs work

- The [daemon](./background-service.md) must be running when the schedule fires. When it starts again, it waits for the next scheduled time and skips occurrences that passed while it was offline.
- A trigger skips a task that is already **Running** or **Starting**. **Stop** ends the active run. To prevent future scheduled starts, clear the schedule and save.
- [Startup Delay](./dependencies.md#set-a-startup-delay) applies after a schedule triggers. A job that exits with code 0 is available for its next scheduled run.
- Labalaba does not support `@reboot`. **Launch at login** starts the daemon and loads recurring schedules.
