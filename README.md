<div align="center">

<img src="assets/labalaba-logo.jpg" alt="" width="76" height="76">

# Labalaba

**Manage processes from your desktop or terminal on Windows, Linux and macOS.**

[![Latest release](https://img.shields.io/github/v/release/rizquuula/Labalaba?style=flat-square&color=4055cc)](https://github.com/rizquuula/Labalaba/releases/latest)
[![Release asset downloads](https://img.shields.io/github/downloads/rizquuula/Labalaba/total?style=flat-square&label=asset%20downloads&color=286797)](https://github.com/rizquuula/Labalaba/releases "Includes packages, signatures and update manifests across releases")
[![License](https://img.shields.io/badge/license-MIT-168264?style=flat-square)](LICENSE)
[![Documentation](https://img.shields.io/badge/docs-GitHub%20Pages-35415a?style=flat-square)](https://rizquuula.github.io/Labalaba/)

[**Download**](https://github.com/rizquuula/Labalaba/releases/latest) · [**Documentation**](https://rizquuula.github.io/Labalaba/) · [CLI reference](docs/en/command-line.md) · [Contribute](CONTRIBUTING.md) · [Report an issue](https://github.com/rizquuula/Labalaba/issues)

</div>

Save a server, worker or script as a **task**. Launch it from the desktop, check its CPU and memory from an SSH session, or follow its output in a terminal. The GUI and CLI share one local daemon, so both see the same tasks and logs.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/dashboard-dark.png">
    <img src="assets/dashboard-light.png" alt="Labalaba dashboard showing three running example services, their PIDs, CPU and memory usage, and a stopped daily report" width="900">
  </picture>
</p>

## Install

Choose a package from the [latest release](https://github.com/rizquuula/Labalaba/releases/latest). For upgrades, stick with the installer type you already use.

| Platform | Architecture | Package |
| --- | --- | --- |
| Windows | x64 or x86 | NSIS `-setup.exe` or `.msi` |
| Linux | x64 or ARM64 | `.AppImage`, `.deb` or `.rpm` |
| macOS | Apple silicon | `.dmg` |

Using v1.2.10 or earlier? Those packages predate the CLI. To use the terminal examples, [build the CLI and daemon](#build-from-source) or install a newer package that includes both.

## Run your first task

### Desktop

1. Open Labalaba and choose **New Task**. The desktop app starts or connects to the daemon automatically.
2. Give the task a name, choose a program and enter its arguments. Open **Advanced** to set the working directory or environment.
3. Choose **Create Task**, then **Start**. Select **View logs** on the task card to follow its output.

Try the [local Python server walkthrough](docs/en/getting-started.md) for a working example.

### Terminal

Run the CLI on the computer that hosts the tasks, under the same account as the desktop app. Over SSH, run these commands in the remote shell. The dashboard can stay closed.

**Windows PowerShell** · Open the folder containing `labalaba-cli.exe` and `labalaba-daemon.exe`.

```powershell
.\labalaba-cli.exe daemon start
.\labalaba-cli.exe add "Network check" -- ping.exe -t 127.0.0.1
.\labalaba-cli.exe start "Network check"
.\labalaba-cli.exe logs "Network check" --lines 10
.\labalaba-cli.exe stop "Network check"
```

**Linux and macOS** · With `labalaba-cli` on your `PATH`, run a one-time command and read its saved output.

```sh
labalaba-cli daemon start
labalaba-cli add greeting -- /bin/echo "Hello from Labalaba"
labalaba-cli start greeting
labalaba-cli logs greeting
```

`daemon start` reuses a running daemon. Run `add` once per example. Use the saved name or the UUID from `list` for later commands.

| Goal | Command |
| --- | --- |
| List tasks and PIDs | `labalaba-cli list` |
| Get counts for a script | `labalaba-cli status --json` |
| Stream new output until Ctrl+C | `labalaba-cli logs "Inventory API" --follow` |
| Check the CLI and daemon versions | `labalaba-cli version` and `labalaba-cli daemon status` |
| List recent releases | `labalaba-cli versions --limit 5` |
| Check for a newer release | `labalaba-cli update --check` |

## Keep tasks running

Closing the window hides Labalaba in the tray. Choosing **Quit** can also shut down a daemon the GUI started. For unattended use, enable **Launch at login** or start the daemon independently before opening the GUI. [Background operation](docs/en/background-service.md)

- [Schedule jobs](docs/en/scheduling.md) with cron in UTC or enable [automatic restarts](docs/en/auto-restart.md) for unexpected exits.
- [Monitor tasks](docs/en/managing-tasks.md) by PID, CPU and memory. Read [saved logs](docs/en/logs.md) or follow live output from either client.
- [Configure storage](docs/en/configuration-files.md) in the per-user data directory, use Windows portable mode or set `LABALABA_DATA_DIR` for both clients.

## Upgrade and recover

Back up `tasks.yaml` and `settings.yaml`, record the running PIDs and install matching versions of the GUI, daemon and CLI. Windows MSI users should use the matching MSI. See the [update methods for each platform](docs/en/command-line.md#install-the-latest-stable-release).

**Monitoring and live logs recover differently.** A graceful daemon shutdown leaves managed processes alone, though programs that depend on an open terminal or output pipe may exit. The replacement daemon verifies saved PIDs and resumes monitoring surviving processes. Saved logs remain readable. To capture new output from a recovered task, restart that task when convenient.

[Upgrade checklist](docs/en/command-line.md#verify-a-desktop-upgrade) · [Troubleshooting](docs/en/troubleshooting.md) · [FAQ](docs/en/faq.md)

## Build from source

With stable Rust and Cargo installed, build the CLI and daemon without the desktop toolchain.

```sh
git clone https://github.com/rizquuula/Labalaba.git
cd Labalaba
cargo build --locked --release -p labalaba-daemon --bins
```

Keep the two executables together in `target/release/`. For the desktop app, install Node.js 22, npm, Make and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), then run `make install` and `make dev` from a POSIX shell.

## Contribute

Start with the [contributor guide](CONTRIBUTING.md) to report a bug or prepare a pull request. For a suspected vulnerability, follow the [private reporting instructions](SECURITY.md).

The desktop app uses Tauri, SvelteKit and TypeScript. The Rust daemon serves a [local HTTP and WebSocket API](docs/en/api.md) on `127.0.0.1`. The [development guide](docs/en/development.md) covers project structure, local tests and pull requests. To improve a guide, edit [the Markdown sources](docs/README.md).

GitHub Actions runs on new stable release tags only. The [release workflow](.github/workflows/release.yml) publishes the desktop packages and updater manifest, then deploys the documentation. Run checks locally before opening a pull request.

## License

[MIT](LICENSE) © Muhammad Razif Rizqullah
