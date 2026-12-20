//! Application version, update check, tar.gz/zip self-update, and restart.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use minisign_verify::{PublicKey, Signature};

use crate::core::*;

pub const CURRENT_APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Public key matching releases/latest/download/latest.json (.sig signatures).
pub const UPDATER_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDIzMjE3MDQxRTNENTg1MDQKUldRRWhkWGpRWEFoSXpWM0dQVTZvMW9BWFVvOHNUZXYveVdFQVJjZXZrR2RMTU1xbllDU3J0NWEK";
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/noirlang/differ/releases/latest";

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
                    GITHUB_LATEST_RELEASE_API,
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

fn target_executable_path() -> Option<PathBuf> {
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        return Some(PathBuf::from(appimage));
    }
    let exe = std::env::current_exe().ok()?;
    Some(exe.canonicalize().unwrap_or(exe))
}

fn dir_is_writable(dir: &Path) -> bool {
    let probe = dir.join(format!(".differ-write-check-{}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

pub fn can_self_update() -> bool {
    let Some(target) = target_executable_path() else {
        return false;
    };
    let Some(parent) = target.parent() else {
        return false;
    };
    if cfg!(target_os = "linux") || cfg!(target_os = "windows") || cfg!(target_os = "macos") {
        dir_is_writable(parent)
    } else {
        false
    }
}

/// Picks the best release asset for the current OS/architecture.
pub fn select_platform_asset<'a>(
    assets: &'a [ReleaseAsset],
    target_os: &str,
    target_arch: &str,
) -> Option<&'a ReleaseAsset> {
    let exact = match (target_os, target_arch) {
        ("linux", "x86_64") => "differ-linux-x64.tar.gz",
        ("linux", "aarch64") => "differ-linux-arm64.tar.gz",
        ("windows", "x86_64") => "differ-windows-x64.zip",
        ("macos", "aarch64") => "differ-macos-arm64.tar.gz",
        ("macos", "x86_64") => "differ-macos-x64.tar.gz",
        _ => "",
    };
    if !exact.is_empty() {
        if let Some(a) = assets.iter().find(|a| a.name == exact) {
            return Some(a);
        }
    }
    // Fallback heuristic
    assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        match target_os {
            "linux" => lower.contains("linux") && lower.ends_with(".tar.gz"),
            "windows" => lower.contains("windows") && lower.ends_with(".zip"),
            "macos" => {
                (lower.contains("macos") || lower.contains("darwin")) && lower.ends_with(".tar.gz")
            }
            _ => false,
        }
    })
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

fn find_extracted_binary(dir: &Path, binary_name: &str) -> Option<PathBuf> {
    let direct = dir.join(binary_name);
    if direct.is_file() {
        return Some(direct);
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_extracted_binary(&path, binary_name) {
                return Some(found);
            }
        }
    }
    None
}

/// Extracts `binary_name` from a `.tar.gz` archive byte buffer into `work_dir` and returns its path.
pub fn extract_binary_from_tar_gz(
    archive_bytes: &[u8],
    work_dir: &Path,
    binary_name: &str,
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(work_dir)
        .map_err(|e| format!("Could not create temp update directory: {}", e))?;
    let archive_path = work_dir.join("update.tar.gz");
    let mut f = std::fs::File::create(&archive_path)
        .map_err(|e| format!("Could not write downloaded archive: {}", e))?;
    f.write_all(archive_bytes)
        .map_err(|e| format!("Could not write downloaded archive: {}", e))?;

    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(&archive_path)
        .arg("-C")
        .arg(work_dir)
        .status()
        .map_err(|e| format!("Could not execute tar: {}", e))?;
    if !status.success() {
        return Err("Failed to extract tar.gz update archive".to_string());
    }

    find_extracted_binary(work_dir, binary_name)
        .ok_or_else(|| format!("Updated binary '{}' not found inside archive", binary_name))
}

/// Atomically replaces `target_exe` with `new_binary` (preserving executable permissions on Unix).
pub fn replace_executable_atomic(new_binary: &Path, target_exe: &Path) -> Result<(), String> {
    let parent = target_exe
        .parent()
        .ok_or("Could not determine installation directory")?;
    let staged = parent.join(format!(".differ.new.{}", std::process::id()));
    std::fs::copy(new_binary, &staged)
        .map_err(|e| format!("Could not stage updated binary: {}", e))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Could not set executable permissions: {}", e))?;
    }

    #[cfg(target_os = "windows")]
    {
        let backup = target_exe.with_extension("exe.old");
        let _ = std::fs::remove_file(&backup);
        let _ = std::fs::rename(target_exe, &backup);
    }

    std::fs::rename(&staged, target_exe).map_err(|e| {
        let _ = std::fs::remove_file(&staged);
        format!("Could not replace executable: {}", e)
    })
}

/// Downloads the latest GitHub release archive (`differ-linux-x64.tar.gz` or `differ-windows-x64.zip`),
/// verifies optional `.sig` signature if present, extracts the binary, and atomically replaces the
/// current executable.
pub fn install_update<F>(mut on_progress: F) -> Result<String, String>
where
    F: FnMut(UpdateProgress),
{
    if !can_self_update() {
        return Err(
            "This installation directory is read-only (system package). Update via package manager or install to ~/.local/bin/differ.".to_string(),
        );
    }

    let target_exe = target_executable_path().ok_or("Could not determine executable path")?;

    let release_out = Command::new("curl")
        .args([
            "-sSfL",
            "-H",
            "User-Agent: differ-app",
            GITHUB_LATEST_RELEASE_API,
        ])
        .output()
        .map_err(|e| format!("Update check failed: {}", e))?;
    if !release_out.status.success() {
        return Err("Could not fetch latest release from GitHub".to_string());
    }
    let release: serde_json::Value = serde_json::from_slice(&release_out.stdout)
        .map_err(|e| format!("Invalid GitHub release JSON: {}", e))?;

    let tag_name = release["tag_name"].as_str().unwrap_or("");
    let version = tag_name.trim_start_matches('v').to_string();
    if version.is_empty() {
        return Err("Latest release is missing tag_name".to_string());
    }
    if !is_version_newer(&version, CURRENT_APP_VERSION) {
        return Err("No update is available".to_string());
    }

    let mut all_assets = Vec::new();
    let mut sig_url: Option<String> = None;
    if let Some(arr) = release["assets"].as_array() {
        for a in arr {
            let name = a["name"].as_str().unwrap_or("").to_string();
            let download_url = a["browser_download_url"].as_str().unwrap_or("").to_string();
            let size = a["size"].as_u64().unwrap_or(0);
            if !name.is_empty() && !download_url.is_empty() {
                all_assets.push(ReleaseAsset {
                    name,
                    download_url,
                    size,
                });
            }
        }
    }

    let asset = select_platform_asset(&all_assets, std::env::consts::OS, std::env::consts::ARCH)
        .ok_or_else(|| {
            format!(
                "No release archive found for {}-{}",
                std::env::consts::OS,
                std::env::consts::ARCH
            )
        })?
        .clone();

    // Optional minisign signature if the release publishes `<asset>.sig`
    let sig_name = format!("{}.sig", asset.name);
    if let Some(s) = all_assets.iter().find(|a| a.name == sig_name) {
        sig_url = Some(s.download_url.clone());
    }

    on_progress(UpdateProgress {
        downloaded: 0,
        total: if asset.size > 0 {
            Some(asset.size)
        } else {
            None
        },
    });

    let dl_out = Command::new("curl")
        .args(["-sSfL", "-H", "User-Agent: differ-app", &asset.download_url])
        .output()
        .map_err(|e| format!("Download failed: {}", e))?;
    if !dl_out.status.success() {
        return Err(format!("Failed to download {}", asset.name));
    }

    let bytes = dl_out.stdout;
    on_progress(UpdateProgress {
        downloaded: bytes.len() as u64,
        total: Some(bytes.len() as u64),
    });

    if let Some(s_url) = sig_url {
        let sig_out = Command::new("curl")
            .args(["-sSfL", "-H", "User-Agent: differ-app", &s_url])
            .output()
            .map_err(|e| format!("Signature download failed: {}", e))?;
        if sig_out.status.success() {
            let sig_str = String::from_utf8_lossy(&sig_out.stdout);
            verify_minisign_signature(&bytes, &sig_str)?;
        }
    }

    let work_dir = std::env::temp_dir().join(format!("differ-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work_dir);

    let install_result = (|| -> Result<(), String> {
        if asset.name.ends_with(".tar.gz") {
            let extracted = extract_binary_from_tar_gz(&bytes, &work_dir, "differ")?;
            replace_executable_atomic(&extracted, &target_exe)?;
            Ok(())
        } else if asset.name.ends_with(".zip") {
            std::fs::create_dir_all(&work_dir)
                .map_err(|e| format!("Could not create temp directory: {}", e))?;
            let zip_path = work_dir.join("update.zip");
            let mut f = std::fs::File::create(&zip_path)
                .map_err(|e| format!("Could not write zip archive: {}", e))?;
            f.write_all(&bytes)
                .map_err(|e| format!("Could not write zip archive: {}", e))?;

            #[cfg(target_os = "windows")]
            {
                let status = Command::new("powershell")
                    .args([
                        "-NoProfile",
                        "-Command",
                        &format!(
                            "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                            zip_path.display(),
                            work_dir.display()
                        ),
                    ])
                    .status()
                    .map_err(|e| format!("Could not run Expand-Archive: {}", e))?;
                if !status.success() {
                    return Err("Failed to extract zip update archive".to_string());
                }
            }
            let extracted = find_extracted_binary(&work_dir, "differ.exe")
                .ok_or("Updated binary 'differ.exe' not found inside zip")?;
            replace_executable_atomic(&extracted, &target_exe)?;
            Ok(())
        } else {
            Err(format!("Unsupported update archive format: {}", asset.name))
        }
    })();

    let _ = std::fs::remove_dir_all(&work_dir);
    install_result?;

    Ok(version)
}

/// Spawns a fresh instance of differ so the caller can quit GPUI.
pub fn spawn_restart() -> Result<(), String> {
    let exe = target_executable_path().ok_or("Could not determine executable path")?;
    Command::new(exe)
        .spawn()
        .map_err(|e| format!("Could not restart application: {}", e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_linux_tar_gz_and_windows_zip_assets() {
        let assets = vec![
            ReleaseAsset {
                name: "differ-linux-x64.tar.gz".to_string(),
                download_url: "https://example.com/differ-linux-x64.tar.gz".to_string(),
                size: 100,
            },
            ReleaseAsset {
                name: "differ-windows-x64.zip".to_string(),
                download_url: "https://example.com/differ-windows-x64.zip".to_string(),
                size: 200,
            },
        ];
        assert_eq!(
            select_platform_asset(&assets, "linux", "x86_64").map(|a| a.name.as_str()),
            Some("differ-linux-x64.tar.gz")
        );
        assert_eq!(
            select_platform_asset(&assets, "windows", "x86_64").map(|a| a.name.as_str()),
            Some("differ-windows-x64.zip")
        );
    }

    #[cfg(unix)]
    #[test]
    fn extracts_tar_gz_and_replaces_binary_atomically() {
        let base = std::env::temp_dir().join(format!("differ-selfupd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let src_dir = base.join("src");
        let extract_dir = base.join("extract");
        let install_dir = base.join("install");
        std::fs::create_dir_all(&src_dir).unwrap();
        std::fs::create_dir_all(&install_dir).unwrap();

        let new_bin = src_dir.join("differ");
        std::fs::write(&new_bin, b"#!/bin/sh\necho v0.0.13\n").unwrap();

        let archive = base.join("differ-linux-x64.tar.gz");
        let status = Command::new("tar")
            .args(["-czf"])
            .arg(&archive)
            .arg("-C")
            .arg(&src_dir)
            .arg("differ")
            .status()
            .unwrap();
        assert!(status.success());

        let bytes = std::fs::read(&archive).unwrap();
        let extracted = extract_binary_from_tar_gz(&bytes, &extract_dir, "differ").unwrap();

        let target = install_dir.join("differ");
        std::fs::write(&target, b"old-binary").unwrap();
        replace_executable_atomic(&extracted, &target).unwrap();

        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"#!/bin/sh\necho v0.0.13\n"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
