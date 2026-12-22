//! Talking to GitHub.

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use sha2::{Digest, Sha256};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::{App, Asset, Error, Result};

fn agent(app: &App) -> Agent {
    let provider = if cfg!(windows) { TlsProvider::NativeTls } else { TlsProvider::Rustls };
    // The system's certificates, so that it also works behind a company's
    // proxy.
    let tls = TlsConfig::builder().provider(provider).root_certs(RootCerts::PlatformVerifier).build();
    Agent::config_builder()
        .tls_config(tls)
        .https_only(app.api.starts_with("https://"))
        // GitHub wants a name.
        .user_agent(format!("{}/{} tidy-update", app.name(), app.version))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .build()
        .new_agent()
}

fn failed(app: &App, e: ureq::Error) -> Error {
    Error(match e {
        ureq::Error::StatusCode(404) => format!("There are no published releases of {}.", app.repo),
        ureq::Error::StatusCode(403 | 429) => {
            "GitHub does not answer more requests for now. Try again in an hour.".into()
        }
        ureq::Error::StatusCode(code) => format!("GitHub answered with error {code}."),
        ureq::Error::HostNotFound | ureq::Error::ConnectionFailed | ureq::Error::Timeout(_) => {
            "GitHub cannot be reached. Check the internet connection.".into()
        }
        e => format!("GitHub cannot be reached: {e}"),
    })
}

pub(crate) fn text(app: &App, url: &str) -> Result<String> {
    let mut answer = agent(app)
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| failed(app, e))?;
    answer.body_mut().read_to_string().map_err(|e| failed(app, e))
}

/// Downloads a file, and fails unless it is the one GitHub has.
pub(crate) fn download(
    app: &App,
    asset: &Asset,
    sums: Option<&Asset>,
    to: &Path,
    progress: &dyn Fn(u64),
) -> Result<()> {
    let expected = match (&asset.sha256, sums) {
        (Some(sum), _) => sum.clone(),
        (None, Some(sums)) => sum_of(&text(app, &sums.url)?, &asset.name)
            .ok_or_else(|| Error(format!("The release has no checksum for {}.", asset.name)))?,
        (None, None) => return Err(Error(format!("The release has no checksum for {}.", asset.name))),
    };
    let mut answer = agent(app).get(&asset.url).call().map_err(|e| failed(app, e))?;
    let mut body = answer.body_mut().with_config().limit(asset.size.saturating_add(1)).reader();
    let disk = |e: std::io::Error| Error(format!("The download cannot be saved: {e}"));
    let mut file = std::fs::File::create(to).map_err(disk)?;
    let (mut hash, mut done, mut told) = (Sha256::new(), 0u64, 0u64);
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let n = body.read(&mut buffer).map_err(|e| Error(format!("The download stopped: {e}")))?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(disk)?;
        done += n as u64;
        // Not for each piece.
        if done - told >= asset.size / 200 {
            told = done;
            progress(done);
        }
    }
    file.sync_all().map_err(disk)?;
    let found: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if done != asset.size || found != expected {
        return Err(Error(format!("{} arrived damaged. Try again.", asset.name)));
    }
    Ok(())
}

/// From a file as `sha256sum` writes it.
pub(crate) fn sum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (sum, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim().trim_start_matches('*');
        let good = sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit());
        (good && file == name).then(|| sum.to_ascii_lowercase())
    })
}
