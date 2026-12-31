use serde::Deserialize;
use std::process::{Command, Stdio};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_URL_PREFIX: &str = "https://github.com/TKrT0/cat-cursor-custom/";
pub const REPO_RELEASES_URL: &str = "https://github.com/TKrT0/cat-cursor-custom/releases/latest";
pub const REPO_RELEASES_API: &str =
    "https://api.github.com/repos/TKrT0/cat-cursor-custom/releases/latest";

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Parses a `vX.Y.Z` or `X.Y.Z` version string into `(major, minor, patch)`.
/// Returns `None` for invalid strings or pre-release suffixes (`-alpha`, `-rc.1`).
pub fn parse_stable_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() || trimmed.contains('-') {
        return None;
    }
    let core = trimmed.split('+').next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Returns true iff `candidate` is a valid stable release strictly newer than `current`.
pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    let Some(cur) = parse_stable_semver(current) else {
        return false;
    };
    let Some(cand) = parse_stable_semver(candidate) else {
        return false;
    };
    cand > cur
}

/// Ensures any opened release URL belongs strictly to this project's GitHub repository.
pub fn sanitize_release_url(url: &str) -> String {
    let trimmed = url.trim();
    if trimmed.starts_with(REPO_URL_PREFIX)
        && !trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        trimmed.to_string()
    } else {
        REPO_RELEASES_URL.to_string()
    }
}

pub fn parse_github_release_json(body: &str, current_version: &str) -> Option<UpdateInfo> {
    let rel: GithubRelease = serde_json::from_str(body).ok()?;
    if rel.draft || rel.prerelease {
        return None;
    }
    let (maj, min, pat) = parse_stable_semver(&rel.tag_name)?;
    let normalized = format!("{maj}.{min}.{pat}");
    if !is_newer_version(current_version, &normalized) {
        return None;
    }
    Some(UpdateInfo {
        version: normalized,
        url: sanitize_release_url(&rel.html_url),
    })
}

fn fetch_release_json() -> Option<String> {
    let ua = format!("CatCursor/{CURRENT_VERSION}");

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let out = Command::new("curl.exe")
            .args([
                "-fsSL",
                "--max-time",
                "8",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                &format!("User-Agent: {ua}"),
                REPO_RELEASES_API,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        if out.status.success() {
            return String::from_utf8(out.stdout).ok();
        }
        None
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(out) = Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "8",
                "-H",
                "Accept: application/vnd.github+json",
                "-H",
                &format!("User-Agent: {ua}"),
                REPO_RELEASES_API,
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                if let Ok(text) = String::from_utf8(out.stdout) {
                    return Some(text);
                }
            }
        }

        if let Ok(out) = Command::new("wget")
            .args([
                "-qO-",
                "--timeout=8",
                "--header=Accept: application/vnd.github+json",
                &format!("--user-agent={ua}"),
                REPO_RELEASES_API,
            ])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        {
            if out.status.success() {
                if let Ok(text) = String::from_utf8(out.stdout) {
                    return Some(text);
                }
            }
        }
        None
    }
}

/// Checks GitHub Releases in a blocking call (intended for a background thread).
pub fn fetch_latest_release() -> Option<UpdateInfo> {
    let body = fetch_release_json()?;
    parse_github_release_json(&body, CURRENT_VERSION)
}

/// Opens the verified GitHub Releases page in the user's default browser.
pub fn open_release_url(url: &str) {
    let safe_url = sanitize_release_url(url);

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &safe_url])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open")
            .arg(&safe_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }

    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open")
            .arg(&safe_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

#[cfg(target_os = "linux")]
pub fn send_linux_desktop_notification(title: &str, body: &str) {
    let _ = Command::new("notify-send")
        .args(["-a", "Cat Cursor", "-i", "cat-cursor", title, body])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_numeric_versions() {
        assert!(is_newer_version("1.0.0", "v1.1.0"));
        assert!(is_newer_version("1.2.0", "1.10.0"));
        assert!(is_newer_version("1.1.0", "2.0.0"));
        assert!(!is_newer_version("1.1.0", "v1.1.0"));
        assert!(!is_newer_version("1.2.0", "v1.1.9"));
        assert!(!is_newer_version("1.1.0", "v1.2.0-beta.1"));
    }

    #[test]
    fn parses_github_release_and_sanitizes_url() {
        let json = r#"{
            "tag_name": "v1.2.0",
            "html_url": "https://github.com/TKrT0/cat-cursor-custom/releases/tag/v1.2.0",
            "draft": false,
            "prerelease": false
        }"#;
        let info = parse_github_release_json(json, "1.1.0").expect("should detect update");
        assert_eq!(info.version, "1.2.0");
        assert_eq!(
            info.url,
            "https://github.com/TKrT0/cat-cursor-custom/releases/tag/v1.2.0"
        );

        let evil = r#"{
            "tag_name": "v1.2.0",
            "html_url": "https://evil.example/payload",
            "draft": false,
            "prerelease": false
        }"#;
        let info2 = parse_github_release_json(evil, "1.1.0").expect("should sanitize url");
        assert_eq!(info2.url, REPO_RELEASES_URL);

        let pre = r#"{
            "tag_name": "v1.3.0",
            "html_url": "https://github.com/TKrT0/cat-cursor-custom/releases/tag/v1.3.0",
            "draft": false,
            "prerelease": true
        }"#;
        assert!(parse_github_release_json(pre, "1.1.0").is_none());
    }
}
