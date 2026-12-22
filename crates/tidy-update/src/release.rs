//! What GitHub knows about the releases.

use semver::Version;
use serde::Deserialize;

use crate::{App, Error, Result, net};

/// A release of the app.
#[derive(Debug, Clone)]
pub struct Release {
    /// Its tag, such as `v1.2.0`.
    pub tag: String,
    /// What the tag says, if it is a version.
    pub version: Option<Version>,
    /// Not for everyone yet: marked so on GitHub, or by its version, such as
    /// `1.2.0-beta.1`.
    pub preview: bool,
    /// The day it came out: `2026-12-31`.
    pub date: String,
    /// What is new, in Markdown.
    pub notes: String,
    /// Its page on GitHub.
    pub page: String,
    /// Its files.
    pub assets: Vec<Asset>,
}

impl Release {
    /// Its name for people: the version, or else the tag.
    pub fn name(&self) -> String {
        self.version.as_ref().map_or_else(|| self.tag.clone(), Version::to_string)
    }
}

/// A file of a release.
#[derive(Debug, Clone)]
pub struct Asset {
    /// Its file name.
    pub name: String,
    /// Where to download it.
    pub url: String,
    /// In bytes.
    pub size: u64,
    /// As GitHub reports it, in lower-case hexadecimal.
    pub sha256: Option<String>,
}

impl Asset {
    /// A list of the SHA-256 of the other files.
    pub(crate) fn is_sums(&self) -> bool {
        let name = self.name.to_ascii_lowercase();
        name.starts_with("sha256sums") || name.starts_with("checksums")
    }
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    published_at: Option<String>,
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<File>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

/// The version in a tag: `v1.2.0`, `1.2`, `my-app-v1.2.0-beta.1`.
pub(crate) fn version(tag: &str, app: &str) -> Option<Version> {
    let tag = match tag.get(..app.len()) {
        Some(start) if start.eq_ignore_ascii_case(app) => {
            tag[app.len()..].trim_start_matches(['-', '_', '/'])
        }
        _ => tag,
    };
    let tag = tag.strip_prefix(['v', 'V']).unwrap_or(tag);
    let end = tag.find(['-', '+']).unwrap_or(tag.len());
    let (numbers, rest) = tag.split_at(end);
    let missing = 2usize.checked_sub(numbers.matches('.').count())?;
    Version::parse(&format!("{numbers}{}{rest}", ".0".repeat(missing))).ok()
}

/// The last 100 releases, the newest first.
pub(crate) fn list(app: &App) -> Result<Vec<Release>> {
    let url = format!("{}/repos/{}/releases?per_page=100", app.api, app.repo);
    parse(&net::text(app, &url)?, app.name())
}

pub(crate) fn parse(text: &str, app: &str) -> Result<Vec<Release>> {
    let answers: Vec<Answer> =
        serde_json::from_str(text).map_err(|e| Error(format!("GitHub's answer cannot be read: {e}")))?;
    let mut releases: Vec<Release> = answers
        .into_iter()
        .filter(|a| !a.draft)
        .map(|a| {
            let version = version(&a.tag_name, app);
            Release {
                preview: a.prerelease || version.as_ref().is_some_and(|v| !v.pre.is_empty()),
                version,
                tag: a.tag_name,
                date: a.published_at.unwrap_or_default().chars().take(10).collect(),
                notes: a.body.unwrap_or_default(),
                page: a.html_url,
                assets: a.assets.into_iter().map(Asset::from).collect(),
            }
        })
        .collect();
    releases.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.version.cmp(&a.version)));
    Ok(releases)
}

impl From<File> for Asset {
    fn from(f: File) -> Self {
        let sha256 = f.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase);
        Self { name: f.name, url: f.browser_download_url, size: f.size, sha256 }
    }
}
