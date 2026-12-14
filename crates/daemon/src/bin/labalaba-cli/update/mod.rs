mod install;
mod package;

use super::output;
use anyhow::{ensure, Context, Result};
use clap::Args;
use labalaba_daemon::infrastructure::updater::github_updater::GithubUpdater;
use semver::Version;
use serde_json::json;
use std::{
    io::{self, Write},
    path::PathBuf,
};

#[derive(Args)]
pub struct Options {
    /// Only check for updates (the default).
    #[arg(long, conflicts_with_all = ["yes", "download"])]
    check: bool,
    /// Save the verified desktop update in an existing directory without installing.
    #[arg(long, value_name = "DIR", conflicts_with = "yes")]
    download: Option<PathBuf>,
    /// Install the latest signed desktop release. Quit the desktop app first.
    #[arg(long, short)]
    yes: bool,
    /// Replace this Labalaba AppImage. Required for installation on Linux.
    #[cfg(target_os = "linux")]
    #[arg(long, value_name = "FILE", requires = "yes")]
    appimage: Option<PathBuf>,
}

pub async fn versions(json: bool, limit: u8) -> Result<()> {
    let releases = GithubUpdater::new().releases(limit.into()).await?;
    if json {
        return output(true, &releases, "");
    }
    if releases.is_empty() {
        return output(false, &releases, "No published versions found.");
    }
    let mut out = io::stdout().lock();
    writeln!(out, "{:<18}  {:<10}  RELEASE", "VERSION", "PUBLISHED")?;
    for release in releases {
        let date = release
            .published_at
            .as_deref()
            .and_then(|s| s.get(..10))
            .unwrap_or("-");
        let current = if release.version == env!("CARGO_PKG_VERSION") {
            " (current)"
        } else {
            ""
        };
        let preview = if release.prerelease {
            " (prerelease)"
        } else {
            ""
        };
        writeln!(
            out,
            "{:<18}  {:<10}  {}{current}{preview}",
            release.version, date, release.url
        )?;
    }
    Ok(())
}

impl Options {
    pub async fn run(self, json: bool) -> Result<()> {
        let info = GithubUpdater::new().check().await?;
        let latest = Version::parse(
            info.latest_version
                .as_deref()
                .context("Missing release version")?,
        )?;
        ensure!(
            latest.pre.is_empty() && latest.build.is_empty(),
            "Expected a stable release version."
        );
        let current = &info.current_version;
        let link = info.release_url.as_deref().unwrap_or_default();
        if !info.available {
            return output(
                json,
                &info,
                format_args!("No update available. Current {current}, latest {latest}."),
            );
        }
        if !self.yes && self.download.is_none() {
            return output(json, &info, format_args!("Update available from {current} to {latest}\n{link}\nRun labalaba-cli update --help for installation options."));
        }

        let platform = package::platform()
            .with_context(|| format!("No automatic update for this platform. See {link}"))?;
        let downloading = self.download.is_some();
        let path = if let Some(dir) = self.download {
            ensure!(dir.is_dir(), "Choose an existing download directory.");
            let path = dir.join(format!(
                "Labalaba-{latest}-{}{}",
                platform.key, platform.suffix
            ));
            ensure!(!path.exists(), "{} already exists.", path.display());
            path
        } else {
            install::target(
                #[cfg(target_os = "linux")]
                self.appimage,
            )
            .with_context(|| format!("Cannot install this update. See {link}"))?
        };

        if !json {
            eprintln!("Downloading and verifying Labalaba {latest}...");
        }
        let package = package::download(&latest, &platform)
            .await
            .with_context(|| format!("Cannot verify a signed download for {latest}. See {link}"))?;
        if downloading {
            package.save(&path, false)?;
            return output(
                json,
                &json!({"version":latest.to_string(),"downloaded":path}),
                format_args!("Verified and saved {}", path.display()),
            );
        }
        let result = install::apply(
            package,
            path,
            #[cfg(target_os = "macos")]
            &latest.to_string(),
        )
        .await?;
        output(
            json,
            &json!({"version":latest.to_string(),"status":result.status}),
            format_args!("Labalaba {latest} — {}", result.message),
        )
    }
}
