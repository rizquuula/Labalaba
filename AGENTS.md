# Working on Labalaba

Labalaba manages local processes on Windows, Linux and macOS. The desktop app and CLI are clients of the same Rust daemon. A task is a saved command. Its running process can outlive both clients and the daemon.

## Start here

- Read the relevant code, tests and [user guides](docs/en/README.md) before editing. Check `git status --short` and preserve unrelated work.
- Keep the change focused. Use English for code comments, UI text and documentation. Keep scratch files, test data and local plans under the ignored `tmp/` directory.
- Use the [development guide](docs/en/development.md) for prerequisites. Run commands below from the workspace root with stable Rust. Desktop development also needs Node.js 22, npm, Make, a POSIX shell and the Tauri platform dependencies.
- Run checks locally. GitHub Actions is reserved for releases.

## Where to change behavior

| Area | Start with | Keep in sync |
| --- | --- | --- |
| Task lifecycle | [Daemon use cases](crates/daemon/src/application/task/) | Domain validation, runtime state, saved PIDs, scheduler and resource monitor |
| API and persistence | [Shared Rust types](crates/shared/src/), [routes](crates/daemon/src/interface/http/router.rs) | [TypeScript client](gui/src/lib/api/client.ts), CLI output, YAML compatibility and [API reference](docs/en/api.md) |
| CLI | [Command entry point](crates/daemon/src/bin/labalaba-cli/main.rs) | [Integration tests](crates/daemon/tests/cli.rs) and [command guide](docs/en/command-line.md) |
| Desktop | [Svelte components](gui/src/lib/components/), [stores](gui/src/lib/stores/) | [Native commands](gui/src-tauri/src/commands/) for daemon lifecycle, portable mode and autostart |
| Updates | [GUI installer](gui/src/lib/stores/selfUpdate.ts), [CLI updater](crates/daemon/src/bin/labalaba-cli/update/) | [Tauri configuration](gui/src-tauri/tauri.conf.json), [installer hooks](gui/src-tauri/installer-hooks.nsh) and release assets |
| Documentation | [English Markdown](docs/en/), [site configuration](docs/.vitepress/config.mts) | [README](README.md), guide index, sidebar and the `/Labalaba/` Pages path |

Keep task control in the daemon. Trace a request from its HTTP handler through the application use case to the domain and infrastructure. The Tauri shell starts or connects to a compatible daemon. Adding a second task implementation to the shell would bypass the CLI.

## Develop without touching running workloads

`make dev` stages both companion binaries and starts the desktop app with hot reload. It sets `LABALABA_DATA_DIR` to the repository root and `LABALABA_DAEMON_BIN` to the debug daemon. The root `settings.yaml` is tracked. Review its diff after testing and keep local settings out of commits.

For process tests, follow the `Sandbox` helper in [cli.rs](crates/daemon/tests/cli.rs). Use a fresh data directory, a free loopback port and disposable tasks. Disable automatic update checks in test settings. Set the same data directory for every test client. A separate folder alone does not isolate a listener on the default port.

- Use `labalaba-cli daemon status` to check the active port and version. Use authenticated shutdown for the daemon you started. Avoid `make stop` on shared machines because the Windows script force-stops processes by name and port.
- Keep the listener on `127.0.0.1`. Only `GET /api/health` is public. Protect the bearer token and WebSocket query token. Redact credentials, command arguments, environment values and private paths from examples and diagnostics.
- Resolve relative task and log paths against `data_dir()`. An explicit `LABALABA_DATA_DIR` takes precedence over Windows portable mode, then the per-user directory. Keep migrations non-destructive and preserve existing destination files.
- Keep deployments, real task restarts, data deletion and release tags separate from routine verification. Perform them only when requested.

## Behavior to preserve

### Processes and recovery

- Persist task configuration and PIDs in YAML. Rebuild runtime state on startup. Verify saved process identity before adopting a PID. On an inconclusive Windows lookup, retain the PID, retry and prevent duplicate launches.
- Use `probe_port` in [net.rs](crates/daemon/src/infrastructure/net.rs) to distinguish free, serving and blocked ports. Check daemon health and version before reuse. Never kill an unrelated process or managed task to free a port.
- On Windows, disable listener handle inheritance immediately after binding. Preserve the Windows pipe and Unix PTY launch paths. Test argument boundaries, spaces, empty arguments and backslashes when changing [command parsing](gui/src/lib/taskCommand.ts).
- Closing the window hides it in the tray. Tray **Quit** shuts down a daemon launched by that GUI. An independently launched daemon can stay online. Schedules and automatic restarts require a running daemon.

### Logs and upgrades

- Flush buffered output on idle, rotation and shutdown. Test a short burst followed by silence. Read history from the configured log directory.
- A replacement daemon can resume monitoring a surviving process. It cannot reopen the original output stream. Saved history stays available and live capture resumes after a task restart. Programs that rely on an open terminal or pipe may exit during a daemon change.
- For recovery changes, run a disposable task across a daemon restart. Confirm the PID stays the same, memory readings resume and a second start is rejected. Check that an idle task stays stopped and that you can still stop the recovered task.
- Verify signed downloads before interrupting the daemon. Preserve autostart choices and recovery after failed installation. Keep MSI upgrades on MSI and NSIS upgrades on NSIS. See [updates and recovery](docs/en/notifications-and-updates.md).
- Preserve the CLI contract. Use stdout for results, stderr for failures and valid JSON for `--json`. Keep `version`, `versions` and `update --check` usable with the daemon stopped.

## Verify the change

Choose the checks that exercise the affected behavior. Install frontend and documentation dependencies with `npm --prefix gui ci` and `npm --prefix docs ci` respectively when needed.

| Change | Local checks |
| --- | --- |
| Daemon or shared types | `cargo test --locked -p labalaba-daemon -p labalaba-shared` |
| CLI lifecycle or recovery | `cargo test --locked -p labalaba-daemon --test cli` |
| CLI and daemon binaries | `cargo build --locked --release -p labalaba-daemon --bins` |
| Desktop or shared behavior | `make sidecar-dev` then `cargo test --locked --workspace` |
| Frontend | `npm --prefix gui test`, `make check` and `npm --prefix gui run build` |
| Documentation | `npm --prefix docs run build` and `npm --prefix docs run preview` |
| Release workflow | `actionlint` and a review of triggers, permissions and job dependencies |

For UI changes, check the affected flow at the default 800 × 600 window size, keyboard navigation and both themes. For site changes, check mobile navigation, search and deep links under `/Labalaba/`. Use sample data for screenshots. Distinguish native platform tests from cross-compilation in the handoff.

## Delivery and releases

- Update the relevant guides when behavior changes. Keep Markdown links relative so they work on GitHub and Pages. Follow the [site build instructions](docs/README.md) and leave generated output untracked.
- Review the staged diff and run `git diff --cached --check`. Commit only scoped files. Push to the configured upstream without pushing tags. Report checks run, any limitations and the resulting commit.
- Keep [release.yml](.github/workflows/release.yml) restricted to newly created stable `vMAJOR.MINOR.PATCH` tags. Branch pushes, pull requests and manual dispatches must stay free of Actions runs. Do not create a tag to test CI.
- Preserve the five-target draft build, signature-based asset matching and validation of the combined `latest.json` before publication. The documentation job depends on successful publication. Keep signing keys in repository secrets and preserve compatibility with installed clients.
