use anyhow::Context;
use labalaba_shared::api::UpdateInfo;
use reqwest::{Client, Response, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::Duration;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_RELEASES_API: &str = "https://api.github.com/repos/rizquuula/Labalaba/releases";

#[derive(Debug, Serialize)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub published_at: Option<String>,
    pub prerelease: bool,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

impl GithubRelease {
    fn into_published_release(self) -> Option<Release> {
        if self.draft {
            return None;
        }

        let version = self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name);
        semver::Version::parse(version).ok()?;

        Some(Release {
            version: version.to_owned(),
            url: self.html_url,
            published_at: self.published_at,
            prerelease: self.prerelease,
        })
    }
}

pub struct GithubUpdater {
    client: Client,
    releases_url: String,
    manifest_url: String,
}

impl GithubUpdater {
    pub fn new() -> Self {
        let client = Client::builder()
            .user_agent(format!("labalaba/{}", CURRENT_VERSION))
            .timeout(Duration::from_secs(15))
            .build()
            .expect("Failed to build HTTP client");
        Self {
            client,
            releases_url: GITHUB_RELEASES_API.to_owned(),
            manifest_url:
                "https://github.com/rizquuula/Labalaba/releases/latest/download/latest.json".into(),
        }
    }

    pub async fn check(&self) -> anyhow::Result<UpdateInfo> {
        let response = self
            .client
            .get(format!("{}/latest", self.releases_url))
            .send()
            .await
            .context("Update check request failed")?;
        let (latest, url, notes) = if rate_limited(&response) {
            // Release downloads are separate from the rate-limited REST API.
            #[derive(Deserialize)]
            struct DesktopManifest {
                version: String,
                notes: Option<String>,
            }
            let response = self
                .client
                .get(&self.manifest_url)
                .send()
                .await
                .context("Cannot reach the desktop update manifest")?;
            let manifest: DesktopManifest = github_response(response, "Update manifest").await?;
            semver::Version::parse(&manifest.version)?;
            let url = format!(
                "https://github.com/rizquuula/Labalaba/releases/tag/v{}",
                manifest.version
            );
            (manifest.version, url, manifest.notes)
        } else {
            let release: GithubRelease = github_response(response, "Update check").await?;
            (
                release.tag_name.trim_start_matches('v').to_string(),
                release.html_url,
                release.body,
            )
        };
        let available = is_newer(&latest, CURRENT_VERSION);

        Ok(UpdateInfo {
            available,
            current_version: CURRENT_VERSION.to_string(),
            latest_version: Some(latest),
            release_url: Some(url),
            release_notes: notes,
        })
    }

    pub async fn releases(&self, limit: usize) -> anyhow::Result<Vec<Release>> {
        let mut releases = Vec::new();
        let per_page = limit.clamp(30, 100);
        let mut page = 1;

        while releases.len() < limit {
            let request = self
                .client
                .get(&self.releases_url)
                .query(&[("per_page", per_page), ("page", page)]);
            let response = request
                .send()
                .await
                .context("Release history request failed")?;
            let entries: Vec<GithubRelease> = github_response(response, "Release history").await?;
            let has_more = entries.len() == per_page;
            releases.extend(
                entries
                    .into_iter()
                    .filter_map(GithubRelease::into_published_release)
                    .take(limit - releases.len()),
            );

            if !has_more {
                break;
            }
            page += 1;
        }

        Ok(releases)
    }
}

fn rate_limited(response: &Response) -> bool {
    response.status() == StatusCode::TOO_MANY_REQUESTS
        || (response.status() == StatusCode::FORBIDDEN
            && response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|n| n == "0"))
}

async fn github_response<T: DeserializeOwned>(
    response: Response,
    operation: &str,
) -> anyhow::Result<T> {
    if rate_limited(&response) {
        let retry = response
            .headers()
            .get("x-ratelimit-reset")
            .and_then(|v| v.to_str().ok()?.parse().ok())
            .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
            .map(|at| format!("after {at}"))
            .unwrap_or_else(|| "later".to_owned());
        anyhow::bail!("GitHub API rate limit reached. Retry {retry}.");
    }
    let status = response.status();
    if !status.is_success() {
        anyhow::bail!("{} failed: GitHub returned HTTP {}", operation, status);
    }

    response
        .json()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to parse GitHub release response: {}", e))
}

/// True only when `latest` is a valid semver strictly greater than `current`.
/// Unparseable tags are treated as "no update" (with a warning) rather than
/// being flagged as an update by a naive string comparison.
fn is_newer(latest: &str, current: &str) -> bool {
    let latest_ver = match semver::Version::parse(latest) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!(
                "Ignoring unparseable latest version tag '{}': {}",
                latest,
                e
            );
            return false;
        }
    };
    let current_ver = match semver::Version::parse(current) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("Ignoring unparseable current version '{}': {}", current, e);
            return false;
        }
    };
    latest_ver > current_ver
}

impl Default for GithubUpdater {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{is_newer, GithubUpdater};
    use axum::{extract::Query, http::StatusCode, routing::get, Json, Router};
    use serde_json::{json, Value};
    use std::{collections::HashMap, time::Duration};

    async fn mock_updater(app: Router) -> GithubUpdater {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        GithubUpdater {
            client: reqwest::Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(5))
                .build()
                .unwrap(),
            releases_url: format!("http://{address}/releases"),
            manifest_url: format!("http://{address}/latest.json"),
        }
    }

    fn release_fixture(tag: &str) -> Value {
        json!({
            "tag_name": tag,
            "html_url": format!("https://example.com/releases/{tag}"),
            "published_at": "2026-12-14T10:00:00Z",
            "draft": false,
            "prerelease": false,
        })
    }

    #[tokio::test]
    async fn rate_limit_uses_desktop_manifest_and_reports_history_retry_time() {
        async fn limited() -> impl axum::response::IntoResponse {
            (
                StatusCode::FORBIDDEN,
                [
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", "1797211201"),
                ],
            )
        }
        let updater = mock_updater(
            Router::new()
                .route("/releases/latest", get(limited))
                .route("/releases", get(limited))
                .route(
                    "/latest.json",
                    get(|| async { Json(json!({"version":"999.0.0"})) }),
                ),
        )
        .await;
        let info = updater.check().await.unwrap();
        assert!(info.available);
        assert_eq!(info.latest_version.as_deref(), Some("999.0.0"));
        assert!(updater
            .releases(1)
            .await
            .unwrap_err()
            .to_string()
            .contains("01:20:01 UTC"));
    }

    #[tokio::test]
    async fn release_history_filters_entries_and_keeps_api_order_across_pages() {
        let app = Router::new().route(
            "/releases",
            get(|Query(query): Query<HashMap<String, usize>>| async move {
                let entries = match query["page"] {
                    1 => {
                        let mut draft = release_fixture("v3.0.0");
                        draft["draft"] = json!(true);
                        let mut entries = vec![
                            draft,
                            release_fixture("nightly"),
                            release_fixture("vv2.0.0"),
                            release_fixture("v1.4.0"),
                        ];
                        entries.resize(query["per_page"], release_fixture("build"));
                        entries
                    }
                    2 => {
                        let mut prerelease = release_fixture("v2.0.0-rc.1");
                        prerelease["prerelease"] = json!(true);
                        prerelease["published_at"] = Value::Null;
                        vec![
                            prerelease,
                            release_fixture("1.3.0"),
                            release_fixture("v1.2.0"),
                        ]
                    }
                    _ => Vec::new(),
                };
                Json(entries)
            }),
        );
        let updater = mock_updater(app).await;

        let releases = updater.releases(3).await.unwrap();
        let versions: Vec<_> = releases.iter().map(|release| &release.version).collect();
        assert_eq!(versions, ["1.4.0", "2.0.0-rc.1", "1.3.0"]);
        assert_eq!(releases[0].url, "https://example.com/releases/v1.4.0");
        assert_eq!(
            releases[0].published_at.as_deref(),
            Some("2026-12-14T10:00:00Z")
        );
        assert!(!releases[0].prerelease);
        assert!(releases[1].prerelease);
        assert_eq!(releases[1].published_at, None);
    }

    #[tokio::test]
    async fn release_history_reports_http_and_response_errors() {
        for (status, message) in [
            (StatusCode::FORBIDDEN, "GitHub returned HTTP 403"),
            (StatusCode::OK, "Failed to parse GitHub release response"),
        ] {
            let app = Router::new().route(
                "/releases",
                get(move || async move { (status, "invalid JSON") }),
            );
            let updater = mock_updater(app).await;

            let error = updater.releases(1).await.unwrap_err();
            assert!(error.to_string().contains(message), "{error}");
        }
    }

    #[test]
    fn newer_latest_is_update() {
        assert!(is_newer("1.0.3", "1.0.2"));
        assert!(is_newer("2.0.0", "1.9.9"));
        assert!(is_newer("1.1.0", "1.0.9"));
    }

    #[test]
    fn older_latest_is_not_update() {
        assert!(!is_newer("1.0.1", "1.0.2"));
        assert!(!is_newer("0.9.0", "1.0.0"));
    }

    #[test]
    fn equal_version_is_not_update() {
        assert!(!is_newer("1.0.2", "1.0.2"));
    }

    #[test]
    fn prerelease_is_older_than_release() {
        // A pre-release of the same version is NOT newer than the release.
        assert!(!is_newer("1.0.2-rc.1", "1.0.2"));
        // But a pre-release of a higher version still counts.
        assert!(is_newer("1.1.0-rc.1", "1.0.2"));
    }

    #[test]
    fn garbage_tag_is_not_update() {
        assert!(!is_newer("not-a-version", "1.0.2"));
        assert!(!is_newer("latest", "1.0.2"));
        assert!(!is_newer("", "1.0.2"));
    }
}
