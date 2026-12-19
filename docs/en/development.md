# Build and contribute

Use Rust and Cargo for the daemon and CLI. The desktop app adds a Tauri shell, a SvelteKit frontend and the native webview for your platform.

## Get the source

```sh
git clone https://github.com/rizquuula/Labalaba.git
cd Labalaba
```

Choose a stable Rust toolchain. To reproduce a published version, check out its tag before building. A checkout of `main` can include features that haven't shipped yet.

## Build the command-line tools

```sh
cargo build --locked --release -p labalaba-daemon --bins
```

Keep `labalaba-cli` and `labalaba-daemon` together in `target/release/`. Windows adds the `.exe` extension. These tools can run without the desktop app.

## Run the desktop app

Install Node.js 22 with npm, Make and the [Tauri platform prerequisites](https://v2.tauri.app/start/prerequisites/). The Makefile uses a POSIX shell. On Windows, use a shell such as Git Bash with Make available.

```sh
npm --prefix gui ci
make dev
```

`make dev` builds the two Rust executables, stages them for Tauri and runs the UI with hot reload. It sets `LABALABA_DATA_DIR` to the repository root. To connect to the same development daemon in another terminal, run the following from the repository root.

```sh
LABALABA_DATA_DIR="$PWD" ./target/debug/labalaba-cli list
```

Use a separate free `daemon_port` in the development copy of `settings.yaml` if an installed daemon is already running. Keep the two data directories separate and avoid launching multiple desktop instances.

## Find the implementation

| Area | Source |
| --- | --- |
| Task lifecycle, scheduling, logs and storage | [Daemon crate](https://github.com/rizquuula/Labalaba/tree/main/crates/daemon/src) |
| Terminal commands and updates | [CLI](https://github.com/rizquuula/Labalaba/tree/main/crates/daemon/src/bin/labalaba-cli) |
| API types, settings and task models | [Shared crate](https://github.com/rizquuula/Labalaba/tree/main/crates/shared/src) |
| Desktop views and client state | [Svelte frontend](https://github.com/rizquuula/Labalaba/tree/main/gui/src) |
| Native commands, tray and daemon startup | [Tauri shell](https://github.com/rizquuula/Labalaba/tree/main/gui/src-tauri/src) |

## Test changes

Run these commands from the repository root after installing the desktop prerequisites. Staging the sidecars first gives the Tauri tests the companion binaries they need.

```sh
make sidecar-dev
cargo test --locked --workspace
npm --prefix gui test
make check
npm --prefix gui run build
```

For a daemon-only change, use `cargo test --locked -p labalaba-daemon -p labalaba-shared`. For documentation changes, follow the [site build instructions](https://github.com/rizquuula/Labalaba/blob/main/docs/README.md).

## Report a problem or submit a change

See the [contributor guide](https://github.com/rizquuula/Labalaba/blob/main/CONTRIBUTING.md) for bug reports and pull requests. Include reproduction steps, the platform, expected behavior and the checks you ran. Remove tokens, command arguments, environment values and private paths from logs or screenshots.

For suspected vulnerabilities, use the [private reporting channel](https://github.com/rizquuula/Labalaba/security/advisories/new). The [security policy](https://github.com/rizquuula/Labalaba/blob/main/SECURITY.md) explains what to include.

## Release process

Only a new stable version tag such as `v1.2.10` triggers the [release workflow](https://github.com/rizquuula/Labalaba/blob/main/.github/workflows/release.yml). It builds five desktop targets, verifies updater assets and publishes a combined `latest.json` before deploying these docs. Run checks locally before submitting changes. Pushes to `main` and pull requests do not start CI.
