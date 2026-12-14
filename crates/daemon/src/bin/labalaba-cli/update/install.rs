use super::package::Verified;
use anyhow::{ensure, Context, Result};
use std::path::PathBuf;

pub struct Outcome {
    pub status: &'static str,
    pub message: &'static str,
}

#[cfg(target_os = "linux")]
pub fn target(path: Option<PathBuf>) -> Result<PathBuf> {
    use std::io::Read;
    let path = path.context(
        "Use --appimage FILE for a Labalaba AppImage. For .deb or .rpm, use your package manager.",
    )?;
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Choose a regular AppImage file."
    );
    let mut header = [0; 11];
    std::fs::File::open(&path)?.read_exact(&mut header)?;
    ensure!(
        header.starts_with(b"\x7fELF") && &header[8..11] == b"AI\x02",
        "Expected a type 2 AppImage."
    );
    Ok(path)
}

#[cfg(target_os = "linux")]
pub async fn apply(package: Verified, path: PathBuf) -> Result<Outcome> {
    // Recheck the destination after the download. Never replace the CLI itself.
    let path = target(Some(path))?;
    super::package::verify_installed(&path).await.context(
        "Cannot verify this AppImage against the CLI version. Use the matching CLI or --download DIR."
    )?;
    package.save(&path, true)?;
    Ok(Outcome {
        status: "installed",
        message: "AppImage replaced. Restart Labalaba to use the update.",
    })
}

#[cfg(windows)]
pub fn target() -> Result<PathBuf> {
    use sysinfo::{ProcessExt, System, SystemExt};
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    // Only the current-user NSIS installation can be updated by this installer.
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Labalaba")
        .context(
            "No Labalaba NSIS installation found. Use --download DIR or your original installer.",
        )?;
    let location: String = key.get_value("InstallLocation")?;
    let installed: String = key.get_value("DisplayVersion")?;
    let binary: String = key.get_value("MainBinaryName")?;
    let dir = PathBuf::from(location.trim_matches('"')).canonicalize()?;
    let gui = dir.join(&binary);
    ensure!(
        installed == env!("CARGO_PKG_VERSION")
            && std::env::current_exe()?.canonicalize()? == dir.join("labalaba-cli.exe")
            && gui.parent() == Some(dir.as_path())
            && gui.is_file()
            && dir.join("labalaba-daemon.exe").is_file(),
        "Run the matching CLI from the installed desktop app or use --download DIR."
    );
    let mut system = System::new();
    system.refresh_processes();
    ensure!(
        !system
            .processes()
            .values()
            .any(|p| p.name().eq_ignore_ascii_case(&binary)
                && p.exe().canonicalize().is_ok_and(|path| path == gui)),
        "Quit Labalaba from the system tray before installing."
    );
    Ok(gui)
}

#[cfg(windows)]
pub async fn apply(package: Verified, gui: PathBuf) -> Result<Outcome> {
    use crate::client::Client;
    use labalaba_daemon::infrastructure::{autostart, net::is_connectable};
    use std::process::{Command, Stdio};

    let staging = tempfile::tempdir()?;
    let installer = staging.path().join("Labalaba-setup.exe");
    package.save(&installer, false)?;
    ensure!(target()? == gui, "Installation changed while downloading.");
    // The NSIS uninstall hook removes the autostart entry. The desktop app
    // consumes this marker when the installer relaunches it.
    let marker = labalaba_daemon::data_dir().join("autostart.pending");
    let running = is_connectable(labalaba_daemon::connection_port().await);
    let client = if running {
        Some(Client::connect(false).await?)
    } else {
        None
    };
    let restore = autostart::is_installed() && !marker.exists();
    if restore {
        std::fs::create_dir_all(labalaba_daemon::data_dir())?;
        std::fs::write(&marker, "1")?;
    }
    if let Some(client) = client {
        if let Err(err) = client.shutdown().await {
            if restore {
                let _ = std::fs::remove_file(&marker);
            }
            return Err(err);
        }
    }
    // Use the desktop updater's passive NSIS arguments. Waiting here would
    // keep the installed labalaba-cli.exe locked during its own replacement.
    let started = Command::new(&installer)
        .args(["/P", "/R", "/UPDATE", "/ARGS"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    if let Err(err) = started {
        if restore {
            let _ = std::fs::remove_file(&marker);
        }
        if running {
            Client::connect(true).await.with_context(|| {
                format!("Installer launch failed ({err}) and daemon restart failed")
            })?;
        }
        return Err(err).context("Cannot start the Windows installer");
    }
    let _ = staging.keep();
    Ok(Outcome {
        status: "installer_started",
        message: "Windows installer started. Wait for it to finish before reopening Labalaba.",
    })
}

#[cfg(target_os = "macos")]
pub fn target() -> Result<PathBuf> {
    let cli = std::env::current_exe()?;
    let bundle = cli
        .ancestors()
        .nth(3)
        .context("Missing application bundle")?;
    ensure!(
        bundle.extension().is_some_and(|ext| ext == "app")
            && cli == bundle.join("Contents/MacOS/labalaba-cli")
            && bundle.join("Contents/Info.plist").is_file(),
        "Run the CLI inside Labalaba.app or use --download DIR."
    );
    validate_bundle(bundle, env!("CARGO_PKG_VERSION"))?;
    Ok(bundle.to_owned())
}

#[cfg(target_os = "macos")]
fn validate_bundle(bundle: &std::path::Path, version: &str) -> Result<()> {
    let metadata = bundle.join("Contents/Info.plist");
    for (key, expected) in [
        ("CFBundleIdentifier", "com.rizquuula.labalaba"),
        ("CFBundleShortVersionString", version),
    ] {
        let value = std::process::Command::new("/usr/bin/plutil")
            .args(["-extract", key, "raw", "-o", "-"])
            .arg(&metadata)
            .output()?;
        ensure!(
            value.status.success() && String::from_utf8(value.stdout)?.trim() == expected,
            "Run the CLI from the matching Labalaba app bundle."
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub async fn apply(package: Verified, bundle: PathBuf, version: &str) -> Result<Outcome> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt, process::Command};
    let staging = tempfile::tempdir_in(bundle.parent().context("Missing application directory")?)?;
    let archive = staging.path().join("Labalaba.app.tar.gz");
    package.save(&archive, false)?;
    let extracted = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(&archive)
        .current_dir(staging.path())
        .status()?;
    let next = staging.path().join("Labalaba.app");
    ensure!(
        extracted.success()
            && next.join("Contents/Info.plist").is_file()
            && next.join("Contents/MacOS/labalaba-cli").is_file(),
        "Invalid application archive"
    );
    validate_bundle(&next, version)?;
    ensure!(
        target()? == bundle,
        "Installation changed while downloading."
    );
    // Both directories are on the same volume. A single swap leaves the old
    // app in staging and never leaves the installed path missing.
    let from = CString::new(next.as_os_str().as_bytes())?;
    let to = CString::new(bundle.as_os_str().as_bytes())?;
    // SAFETY: both paths are live NUL-terminated strings for this call.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } != 0 {
        return Err(std::io::Error::last_os_error())
            .context("Cannot replace the application bundle");
    }
    Ok(Outcome {
        status: "installed",
        message: "Application replaced. Restart Labalaba to use the update.",
    })
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn target() -> Result<PathBuf> {
    anyhow::bail!("Automatic updates are unavailable on this platform.")
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub async fn apply(_: Verified, _: PathBuf) -> Result<Outcome> {
    anyhow::bail!("Automatic updates are unavailable on this platform.")
}
