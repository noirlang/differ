//! Application version, update check, minisign-verified self-update, and restart.

use std::io::Write;
use std::path::Path;
use std::process::Command;

use minisign_verify::{PublicKey, Signature};

use crate::core::*;

pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Public key matching releases/latest/download/latest.json (.sig signatures).
pub const UPDATER_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDIzMjE3MDQxRTNENTg1MDQKUldRRWhkWGpRWEFoSXpWM0dQVTZvMW9BWFVvOHNUZXYveVdFQVJjZXZrR2RMTU1xbllDU3J0NWEK";
pub const UPDATER_MANIFEST_URL: &str =
    "https://github.com/noirlang/differ/releases/latest/download/latest.json";

pub fn get_app_version() -> String {
    CURRENT_APP_VERSION.to_string()
}

pub fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v
        .trim()
        .trim_start_matches('v')
        .trim_start_matches("commit-");
    let parts: Vec<&str> = clean.split('.').collect();
    let major = parts.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts
        .get(2)
        .and_then(|s| s.split('-').next().unwrap_or("0").parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

pub fn is_version_newer(latest: &str, current: &str) -> bool {
    let (l_maj, l_min, l_pat) = parse_semver(latest);
    let (c_maj, c_min, c_pat) = parse_semver(current);
    if l_maj != c_maj {
        return l_maj > c_maj;
    }
    if l_min != c_min {
        return l_min > c_min;
    }
    l_pat > c_pat
}

pub fn check_app_update(state: &Mutex<AppState>) -> Result<AppUpdateInfo, String> {
    let repo_path = current_repo_path(state)?;
    let cwd = repo_path.as_deref().map(Path::new);

    let gh_res = run_gh(
        &[
            "release",
            "view",
            "--repo",
            "noirlang/differ",
            "--json",
            "tagName,name,body,url,publishedAt,assets",
        ],
        cwd,
    );

    let json_str = match gh_res {
        Ok(out) => out,
        Err(_) => {
            let curl_out = Command::new("curl")
                .args([
                    "-s",
                    "-L",
                    "-H",
                    "User-Agent: differ-app",
                    "https://api.github.com/repos/noirlang/differ/releases/latest",
                ])
                .output()
                .map_err(|e| format!("Could not check updates: {}", e))?;
            if !curl_out.status.success() {
                return Err("Failed to fetch release information from GitHub".to_string());
            }
            String::from_utf8_lossy(&curl_out.stdout).to_string()
        }
    };

    let v: serde_json::Value = serde_json::from_str(&json_str)
        .map_err(|e| format!("Could not parse release JSON: {}", e))?;

    if v.is_null() || v.get("message").and_then(|m| m.as_str()) == Some("Not Found") {
        return Ok(AppUpdateInfo {
            current_version: CURRENT_APP_VERSION.to_string(),
            latest_version: CURRENT_APP_VERSION.to_string(),
            tag_name: format!("v{}", CURRENT_APP_VERSION),
            release_name: "No releases found on github.com/noirlang/differ".to_string(),
            release_notes: "App is running the latest version.".to_string(),
            html_url: "https://github.com/noirlang/differ".to_string(),
            has_update: false,
            published_at: String::new(),
            assets: vec![],
            can_self_update: can_self_update(),
        });
    }

    let tag_name = v["tagName"]
        .as_str()
        .or_else(|| v["tag_name"].as_str())
        .unwrap_or("")
        .to_string();
    let release_name = v["name"].as_str().unwrap_or(&tag_name).to_string();
    let release_notes = v["body"].as_str().unwrap_or("").to_string();
    let html_url = v["url"]
        .as_str()
        .or_else(|| v["html_url"].as_str())
        .unwrap_or("https://github.com/noirlang/differ")
        .to_string();
    let published_at = v["publishedAt"]
        .as_str()
        .or_else(|| v["published_at"].as_str())
        .unwrap_or("")
        .to_string();

    let mut assets = Vec::new();
    if let Some(arr) = v["assets"].as_array() {
        for a in arr {
            let name = a["name"].as_str().unwrap_or("").to_string();
            let download_url = a["url"]
                .as_str()
                .or_else(|| a["browser_download_url"].as_str())
                .unwrap_or("")
                .to_string();
            let size = a["size"].as_u64().unwrap_or(0);
            let is_update_metadata = name.ends_with(".sig") || name == "latest.json";
            if !name.is_empty() && !download_url.is_empty() && !is_update_metadata {
                assets.push(ReleaseAsset {
                    name,
                    download_url,
                    size,
                });
            }
        }
    }

    let clean_tag = tag_name.trim_start_matches('v').to_string();
    let latest_version = if clean_tag.is_empty() {
        release_name.clone()
    } else {
        clean_tag.clone()
    };
    let has_update = is_version_newer(&latest_version, CURRENT_APP_VERSION);

    Ok(AppUpdateInfo {
        current_version: CURRENT_APP_VERSION.to_string(),
        latest_version,
        tag_name,
        release_name,
        release_notes,
        html_url,
        has_update,
        published_at,
        assets,
        can_self_update: can_self_update(),
    })
}

pub fn can_self_update() -> bool {
    if cfg!(target_os = "linux") {
        std::env::var_os("APPIMAGE").is_some()
    } else {
        cfg!(target_os = "windows")
    }
}

fn current_platform_key() -> &'static str {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x86_64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-aarch64"
    } else if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "windows-x86_64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "darwin-aarch64"
    } else {
        "darwin-x86_64"
    }
}

/// Verifies a minisign signature (base64-encoded `.sig` file) against raw artifact bytes.
pub fn verify_minisign_signature(data: &[u8], sig_b64: &str) -> Result<(), String> {
    let pubkey_bytes = base64_decode_simple(UPDATER_PUBKEY_B64)?;
    let pubkey_str =
        String::from_utf8(pubkey_bytes).map_err(|e| format!("Invalid public key UTF-8: {}", e))?;
    let pk = PublicKey::decode(&pubkey_str).map_err(|e| format!("Invalid public key: {}", e))?;

    let sig_bytes = base64_decode_simple(sig_b64.trim())?;
    let sig_str =
        String::from_utf8(sig_bytes).map_err(|e| format!("Invalid signature UTF-8: {}", e))?;
    let sig = Signature::decode(&sig_str).map_err(|e| format!("Invalid signature: {}", e))?;

    pk.verify(data, &sig, false)
        .map_err(|e| format!("Signature verification failed: {}", e))
}

fn base64_decode_simple(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return Err("Invalid base64 character".to_string()),
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// Downloads, verifies via minisign, and installs the latest release.
/// Invokes `on_progress` with `(downloaded, total)` updates.
pub fn install_update<F>(mut on_progress: F) -> Result<String, String>
where
    F: FnMut(UpdateProgress),
{
    if !can_self_update() {
        return Err("This installation is managed by the system package manager".to_string());
    }

    let manifest_out = Command::new("curl")
        .args([
            "-sSfL",
            "-H",
            "User-Agent: differ-app",
            UPDATER_MANIFEST_URL,
        ])
        .output()
        .map_err(|e| format!("Update check failed: {}", e))?;
    if !manifest_out.status.success() {
        return Err("Could not fetch update manifest".to_string());
    }
    let manifest: serde_json::Value = serde_json::from_slice(&manifest_out.stdout)
        .map_err(|e| format!("Invalid update manifest JSON: {}", e))?;

    let version = manifest["version"]
        .as_str()
        .ok_or("Manifest missing version")?
        .to_string();
    if !is_version_newer(&version, CURRENT_APP_VERSION) {
        return Err("No update is available".to_string());
    }

    let platform = &manifest["platforms"][current_platform_key()];
    let url = platform["url"]
        .as_str()
        .ok_or("No release package for this platform")?;
    let signature = platform["signature"]
        .as_str()
        .ok_or("Missing release signature")?;

    on_progress(UpdateProgress {
        downloaded: 0,
        total: None,
    });

    let dl_out = Command::new("curl")
        .args(["-sSfL", "-H", "User-Agent: differ-app", url])
        .output()
        .map_err(|e| format!("Download failed: {}", e))?;
    if !dl_out.status.success() {
        return Err("Failed to download update package".to_string());
    }

    let bytes = dl_out.stdout;
    let total = Some(bytes.len() as u64);
    on_progress(UpdateProgress {
        downloaded: bytes.len() as u64,
        total,
    });

    verify_minisign_signature(&bytes, signature)?;

    #[cfg(target_os = "linux")]
    {
        let appimage =
            std::env::var_os("APPIMAGE").ok_or("APPIMAGE environment variable is not set")?;
        let target = Path::new(&appimage);
        let tmp = target.with_extension("AppImage.new");
        let mut f = std::fs::File::create(&tmp)
            .map_err(|e| format!("Could not write update file: {}", e))?;
        f.write_all(&bytes)
            .map_err(|e| format!("Could not write update file: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755));
        }
        std::fs::rename(&tmp, target).map_err(|e| format!("Could not replace AppImage: {}", e))?;
    }

    #[cfg(target_os = "windows")]
    {
        let tmp = std::env::temp_dir().join(format!("differ-{}-update.msi", version));
        let mut f =
            std::fs::File::create(&tmp).map_err(|e| format!("Could not write installer: {}", e))?;
        f.write_all(&bytes)
            .map_err(|e| format!("Could not write installer: {}", e))?;
        Command::new("msiexec")
            .args(["/i", &tmp.to_string_lossy(), "/passive"])
            .spawn()
            .map_err(|e| format!("Could not launch MSI installer: {}", e))?;
    }

    Ok(version)
}

/// Spawns a fresh instance of differ (respecting `$APPIMAGE` on Linux) so the caller can quit GPUI.
pub fn spawn_restart() -> Result<(), String> {
    let exe = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or("Could not determine executable path")?;
    Command::new(exe)
        .spawn()
        .map_err(|e| format!("Could not restart application: {}", e))?;
    Ok(())
}
