# Installation

Install the desktop app for your platform or build Labalaba from source for desktop or terminal use.

## Download a pre-built release

Choose the installer or package that matches your operating system and processor. [GitHub Releases](https://github.com/rizquuula/Labalaba/releases/latest)

| Platform | Architecture | Desktop package |
| --- | --- | --- |
| Windows | x64 or x86 | `-setup.exe` or `.msi` |
| Linux | x64 (`amd64` or `x86_64`) or ARM64 (`aarch64` or `arm64`) | `.AppImage`, `.deb`, or `.rpm` |
| macOS | Apple silicon (`aarch64`) | `.dmg` |

### Windows

Run the matching `-setup.exe` or `.msi`, follow the installer prompts, and open **Labalaba** from the Start menu.

### Linux

For an AppImage, open a terminal in the download folder. Replace `Labalaba.AppImage` with the downloaded filename in both commands.

```sh
chmod +x ./Labalaba.AppImage
./Labalaba.AppImage
```

For a `.deb` or `.rpm`, install the package with your distribution's package manager. If an AppImage fails to mount, follow the guidance for your distribution or use a native package. [AppImage FUSE documentation](https://docs.appimage.org/user-guide/troubleshooting/fuse.html)

### macOS

Open the `.dmg`, drag **Labalaba** to **Applications**, and launch it from there.

## First launch

The desktop app starts or connects to its bundled background daemon automatically. When the footer shows **Daemon running**, use **New Task** to add a program. [Getting started](./getting-started.md)

## Build from source

For the desktop app, install stable Rust and Cargo, Node.js 22 with npm, `make`, and the system dependencies for your platform. The release workflow uses Node.js 22. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

```sh
git clone https://github.com/rizquuula/Labalaba.git
cd Labalaba
make install
make dev
```

`make dev` builds the companion binaries, runs the desktop app with hot reload, and uses the repository root as its data directory.

To create a local desktop package without updater artifacts, run the following in a POSIX shell. Bundles appear under `target/release/bundle/` by default.

```sh
make sidecar
npm --prefix gui run tauri build -- --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

## Build the CLI and daemon

For a terminal-only build, run the following from the repository root with Rust and Cargo.

```sh
cargo build --locked --release -p labalaba-daemon --bins
```

Cargo writes `labalaba-cli` and `labalaba-daemon` to `target/release/` by default, with an `.exe` suffix on Windows. Keep the two binaries together. Desktop builds from the current source also bundle both binaries. The published v1.2.10 installers predate the CLI. [Command-line guide](./command-line.md)

## Where your data is stored

Open **Settings** and find **Data Location** to see the active folder. A standard installation uses the current user's data directory.

| Platform | Default data directory |
| --- | --- |
| Windows | `%APPDATA%\labalaba` |
| Linux | `$XDG_DATA_HOME/labalaba`, or `~/.local/share/labalaba` by default |
| macOS | `~/Library/Application Support/labalaba` |

By default this folder contains `tasks.yaml`, `settings.yaml`, and `logs/`. To use another location, set `LABALABA_DATA_DIR` before starting Labalaba or configure portable mode on Windows. [Configuration files](./configuration-files.md)
