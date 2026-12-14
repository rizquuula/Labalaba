use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::Deserialize;
use std::{collections::HashMap, io::Write, path::Path, time::Duration};

const DOWNLOADS: &str = "https://github.com/rizquuula/Labalaba/releases/download";
const DESKTOP_CONFIG: &str = include_str!("../../../../../../gui/src-tauri/tauri.conf.json");

pub struct Platform {
    pub key: &'static str,
    pub suffix: &'static str,
    arch: &'static str,
}

impl Platform {
    fn signed_name(&self, version: &Version) -> String {
        if self.key == "darwin-aarch64" {
            // Tauri signs the bundle before tauri-action adds its architecture.
            "Labalaba.app.tar.gz".into()
        } else {
            format!("Labalaba_{version}_{}{}", self.arch, self.suffix)
        }
    }
}

pub fn platform() -> Option<Platform> {
    use std::env::consts::{ARCH, OS};
    let (key, arch, suffix) = match (OS, ARCH) {
        ("windows", "x86_64") => ("windows-x86_64", "x64", "-setup.exe"),
        ("windows", "x86") => ("windows-i686", "x86", "-setup.exe"),
        ("linux", "x86_64") => ("linux-x86_64", "amd64", ".AppImage"),
        ("linux", "aarch64") => ("linux-aarch64", "aarch64", ".AppImage"),
        ("macos", "aarch64") => ("darwin-aarch64", "aarch64", ".app.tar.gz"),
        _ => return None,
    };
    Some(Platform { key, arch, suffix })
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    platforms: HashMap<String, Asset>,
}

#[derive(Deserialize)]
struct Asset {
    url: String,
    signature: String,
}

impl Manifest {
    fn asset(&self, version: &Version, platform: &Platform) -> Result<&Asset> {
        ensure!(
            self.version == version.to_string(),
            "Unexpected manifest version"
        );
        let asset = self
            .platforms
            .get(platform.key)
            .with_context(|| format!("No signed package for {}", platform.key))?;
        let name = asset
            .url
            .strip_prefix(&format!("{DOWNLOADS}/v{version}/"))
            .context("Unexpected download source")?;
        ensure!(
            !name.contains(['/', '\\', '?', '#']) && name.ends_with(platform.suffix),
            "Unexpected package for {}",
            platform.key
        );
        Ok(asset)
    }
}

async fn fetch(http: &reqwest::Client, url: &str, limit: usize) -> Result<Vec<u8>> {
    let mut response = http.get(url).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= limit,
            "Update exceeds the download limit"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn client() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(concat!("labalaba-cli/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()?)
}

async fn manifest(http: &reqwest::Client, version: &Version) -> Result<Manifest> {
    // Pin both requests to the release we checked even if a new one is published.
    let url = format!("{DOWNLOADS}/v{version}/latest.json");
    Ok(serde_json::from_slice(
        &fetch(http, &url, 1024 * 1024).await?,
    )?)
}

fn desktop_key() -> Result<String> {
    let config: serde_json::Value = serde_json::from_str(DESKTOP_CONFIG)?;
    Ok(config["plugins"]["updater"]["pubkey"]
        .as_str()
        .context("Missing updater key")?
        .to_owned())
}

pub async fn download(version: &Version, platform: &Platform) -> Result<Verified> {
    let http = client()?;
    let manifest = manifest(&http, version).await?;
    let asset = manifest.asset(version, platform)?;
    let signature = decode_signature(&asset.signature, &platform.signed_name(version))?;
    let bytes = fetch(&http, &asset.url, 512 * 1024 * 1024).await?;
    verify(bytes, &signature, &desktop_key()?).context("Update signature verification failed")
}

// An extracted CLI can outlive its AppImage. Verify the existing file against
// this build's release to avoid replacing a different app, version or CPU.
#[cfg(target_os = "linux")]
pub async fn verify_installed(path: &Path) -> Result<()> {
    use std::io::Read;
    let version = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let manifest = manifest(&client()?, &version).await?;
    let platform = platform().context("Unsupported architecture")?;
    let asset = manifest.asset(&version, &platform)?;
    let key = PublicKey::decode(&String::from_utf8(STANDARD.decode(desktop_key()?)?)?)?;
    let signature = decode_signature(&asset.signature, &platform.signed_name(&version))?;
    let mut verifier = key.verify_stream(&signature)?;
    let mut file = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        verifier.update(&buf[..n]);
    }
    Ok(verifier.finalize()?)
}

// Tauri wraps both Minisign documents in base64. Only verified bytes may
// reach the installer or a user-selected destination.
fn decode_signature(encoded: &str, filename: &str) -> Result<Signature> {
    let signature = Signature::decode(&String::from_utf8(STANDARD.decode(encoded.trim())?)?)?;
    // Minisign authenticates this comment along with the artifact bytes.
    ensure!(
        signature
            .trusted_comment()
            .split('\t')
            .any(|field| field.strip_prefix("file:") == Some(filename)),
        "Signature does not identify {filename}"
    );
    Ok(signature)
}

fn verify(bytes: Vec<u8>, signature: &Signature, key: &str) -> Result<Verified> {
    let key = PublicKey::decode(&String::from_utf8(STANDARD.decode(key)?)?)?;
    key.verify(&bytes, signature, true)?;
    Ok(Verified(bytes))
}

pub struct Verified(Vec<u8>);

impl Verified {
    pub fn save(&self, path: &Path, replace: bool) -> Result<()> {
        let mut file =
            tempfile::NamedTempFile::new_in(path.parent().context("Missing parent directory")?)?;
        file.write_all(&self.0)?;
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::fs::PermissionsExt;
            file.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o755))?;
        }
        file.as_file().sync_all()?;
        if replace {
            file.persist(path)?;
        } else {
            file.persist_noclobber(path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Generated with the Tauri signer and a disposable test key.
    const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDNCQ0NCOTEyQzRENkQwMjgKUldRbzBOYkVFcm5NTzhJVGIyVWdCUHRhVjRRZ0o5RkhhZHpZYk9aS2taK0pLd1hmbGpHL2hGOWgK";
    const SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVRbzBOYkVFcm5NTzJCalVMMHp3UUxydHBKSDBxV2kvYzBsWG5oSVpZakdGdllvS2pSMWZmWGNocHNvaFRnamtpN1p5QnUzMkF2Tkh2UkxJMXFNSVEvUldLNmx4NUtuRlFVPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk3MjA4NjIyCWZpbGU6dXBkYXRlCkR3d1EvVGhHQlpoOFpUaTVad1RXcUV5bTlnQyt1d2M4K0ZNYzJGY0UwNEI3Q2FUcVBiem5oSW5DOXJmTXIrOEFnbXYrc0x4S3lDdzFwd3FmUVRuK0F3PT0K";

    #[test]
    fn only_authentic_packages_can_be_saved() {
        let data = b"Labalaba test update".to_vec();
        assert!(decode_signature(SIG, "another-release").is_err());
        let signature = decode_signature(SIG, "update").unwrap();
        let signed = verify(data.clone(), &signature, KEY).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("download");
        signed.save(&path, false).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        std::fs::write(&path, "original").unwrap();
        assert!(signed.save(&path, false).is_err());
        assert!(verify(b"tampered".to_vec(), &signature, KEY).is_err());
        let config: serde_json::Value = serde_json::from_str(DESKTOP_CONFIG).unwrap();
        let real_key = config["plugins"]["updater"]["pubkey"].as_str().unwrap();
        assert!(verify(data, &signature, real_key).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
    }

    #[test]
    fn manifest_must_match_version_platform_and_download_source() {
        let platform = Platform {
            key: "windows-i686",
            arch: "x86",
            suffix: "-setup.exe",
        };
        let v = Version::new(2, 3, 4);
        let mut manifest = Manifest {
            version: v.to_string(),
            platforms: HashMap::new(),
        };
        assert!(manifest.asset(&v, &platform).is_err());
        for (url, valid) in [
            (format!("{DOWNLOADS}/v2.3.4/Labalaba-setup.exe"), true),
            (format!("{DOWNLOADS}/v2.3.4/Labalaba.AppImage"), false),
            (format!("{DOWNLOADS}/v2.3.3/Labalaba-setup.exe"), false),
            ("https://example.com/Labalaba-setup.exe".to_owned(), false),
        ] {
            manifest.platforms.insert(
                platform.key.into(),
                Asset {
                    url,
                    signature: SIG.into(),
                },
            );
            assert_eq!(manifest.asset(&v, &platform).is_ok(), valid);
            assert!(manifest.asset(&Version::new(2, 3, 3), &platform).is_err());
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn appimage_install_requires_an_explicit_regular_appimage() {
        use crate::update::install;
        use std::os::unix::fs::{symlink, PermissionsExt};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Labalaba.AppImage");
        assert!(install::target(None).is_err());
        std::fs::write(&path, b"unrelated content").unwrap();
        assert!(install::target(Some(path.clone())).is_err());
        let header = b"\x7fELF\x02\x01\x01\x00AI\x02";
        std::fs::write(&path, header).unwrap();
        let link = dir.path().join("Labalaba-link.AppImage");
        symlink(&path, &link).unwrap();
        assert!(install::target(Some(link)).is_err());
        let next = [header.as_slice(), b"next"].concat();
        Verified(next.clone()).save(&path, true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), next);
        assert_ne!(path.metadata().unwrap().permissions().mode() & 0o100, 0);
    }
}
