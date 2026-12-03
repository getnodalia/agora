//! A read-only check for a stable server release. This never downloads or installs code.
//!
//! It asks where `releases/latest` redirects, like `self_update` does, so GitHub's hourly API
//! limit never applies.

use crate::self_update::{latest_tag, newer};
use semver::Version;
use std::time::Duration;

fn newer_release(tag: &str, current: &str) -> Result<Option<Version>, Box<dyn std::error::Error>> {
    let installed = Version::parse(current)?;
    let version = Version::parse(
        tag.strip_prefix('v')
            .ok_or("release tag must begin with v")?,
    )?;
    if !version.pre.is_empty() || !version.build.is_empty() {
        return Err("release tag is not a stable version".into());
    }
    Ok(newer(tag, &installed))
}

pub async fn check() -> Result<String, Box<dyn std::error::Error>> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("agora-server/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()?;
    let tag = latest_tag(&client).await?;
    let installed = env!("CARGO_PKG_VERSION");
    Ok(match newer_release(&tag, installed)? {
        Some(version) => {
            format!("Installed: {installed}; latest stable: {version}. No update was installed.")
        }
        None => format!("Installed: {installed}; no newer stable release found."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_numerically_and_ignores_older_releases() {
        assert_eq!(
            newer_release("v0.10.0", "0.9.0").ok().flatten(),
            Version::parse("0.10.0").ok()
        );
        assert!(matches!(newer_release("v0.10.0", "0.10.0"), Ok(None)));
        assert!(matches!(newer_release("v0.10.0", "0.11.0"), Ok(None)));
    }

    #[test]
    fn rejects_unstable_or_invalid_tags() {
        for tag in ["v0.2.0-rc.1", "0.2.0", "v0.2", "", "latest"] {
            assert!(newer_release(tag, "0.1.3").is_err(), "{tag}");
        }
    }
}
