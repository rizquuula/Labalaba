# Local API

The desktop app and CLI connect to the same Rust daemon on `127.0.0.1`. Use the [CLI](./command-line.md) for most scripts. Use the HTTP API when you need the full task configuration or want to build a local integration.

## Check the connection

The default port is `27015`. Run `labalaba-cli daemon status` to find the active port. If you saved a port change, the current daemon keeps its original port until restart.

```sh
curl --noproxy '*' http://127.0.0.1:27015/api/health
```

This public health check returns the daemon's build version. A typical reply looks like this.

```json
{"success":true,"data":{"status":"ok","version":"1.2.10"},"error":null}
```

## Authenticate requests

Every other HTTP endpoint requires `Authorization: Bearer <token>`. Read the token from `daemon.token` in the [active data directory](./configuration-files.md). Anyone with this token and access to the local listener can launch commands as the daemon user. Keep it out of source control, console output and shared logs.

The following PowerShell example reads the task counts from a default Windows installation. Set `$base` to your active data directory if you use portable mode or a custom path.

```powershell
$base = Join-Path $env:APPDATA 'labalaba'
$port = 27015
$token = (Get-Content -Raw (Join-Path $base 'daemon.token')).Trim()
$headers = @{ Authorization = "Bearer $token" }
$reply = Invoke-RestMethod -Uri "http://127.0.0.1:$port/api/stats" -Headers $headers
$reply.data
```

Check the HTTP status and the JSON `success` flag. A successful response puts its value in `data`. A failure can include an explanation in `error`. An invalid or missing bearer token returns HTTP 401. If the daemon restarts, read its active port and token again.

## Tasks and metrics

Use the full UUID in `config.id` for `{id}`. A task response includes its saved `config`, status, PID information, timestamps, exit code and available resource samples. Treat raw responses as private because configuration can include environment variables.

| Method | Path | Result |
| --- | --- | --- |
| GET | `/api/tasks` | All tasks with their runtime state |
| GET | `/api/tasks/{id}` | One task |
| POST | `/api/tasks` | Save a task without starting it |
| PUT | `/api/tasks/{id}` | Replace the saved configuration and preserve managed PIDs |
| POST | `/api/tasks/{id}/start` | Start the task and return its PID |
| POST | `/api/tasks/{id}/stop` | Stop the task and its process tree |
| POST | `/api/tasks/{id}/restart` | Stop and start the task, then return the new PID |
| DELETE | `/api/tasks/{id}` | Remove an inactive task and its saved logs |
| GET | `/api/stats` | Counts for total, running, stopped and crashed tasks |
| GET | `/api/tasks/{id}/stats` | Sampled `cpu_percent` and `memory_bytes` for a monitored task |

For creation, send JSON with `Content-Type: application/json`. This example saves a one-shot command for a Unix machine.

```json
{
  "description": "Greeting",
  "executable": "/bin/echo",
  "arguments": ["Hello from Labalaba"]
}
```

Optional fields include `working_directory`, `environment`, `run_as_admin`, `auto_restart`, `schedule`, `startup_delay_ms`, `depends_on` and `runner_prefix`. Leave PID management to the daemon. Read the existing configuration before a PUT because omitted fields can reset to defaults. A changed command takes effect at the next start.

## Logs

`GET /api/logs/{id}?lines=50&offset=0` returns `data.logs` in chronological order. The default is 500 lines. Increase `offset` to skip recent lines and load older history.

For live output, open `ws://127.0.0.1:27015/ws/logs/{id}?token=<token>` with a URL-encoded token. Keep the complete URL out of diagnostics. Messages contain `task_id`, `timestamp`, `stream` and `line`. The socket delivers new entries only. Reconnect after a connection loss and load history to check for missed lines. A [recovered process](./logs.md) needs a task restart before Labalaba can capture new output.

## Settings and maintenance

| Method | Path | Result |
| --- | --- | --- |
| GET | `/api/settings` | Current settings |
| PUT | `/api/settings` | Replace and persist settings. Send the complete settings object |
| GET | `/api/app/version` | Authenticated version check |
| GET | `/api/update/pending` | Pending update information or `null` |
| POST | `/api/update/check` | Check for a newer release |
| POST | `/api/system/detect-interpreter` | Look up an interpreter by `kind` |
| POST | `/api/system/shutdown` | Request graceful daemon shutdown |

Shutdown acknowledges the request before the process exits. Allow the daemon to release its port and executable before replacing files. Review [upgrade and recovery behavior](./notifications-and-updates.md#what-happens-to-running-tasks) first.
