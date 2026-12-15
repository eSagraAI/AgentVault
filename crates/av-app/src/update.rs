//! GitHub Releases update detection and Windows installer launcher.
//!
//! Network access only happens when the user enables update checks (default
//! on) or presses "Check for updates". Assets are downloaded from the official
//! repository and verified against the release `SHA256SUMS.txt` before launch.
#[cfg(target_os = "windows")]
use std::process::Command;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

pub(crate) const RELEASES_API_URL: &str =
    "https://api.github.com/repos/eSagraAI/AgentVault/releases/latest";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AvailableUpdate {
    pub version: String,
    pub html_url: String,
    pub installer_url: Option<String>,
    pub checksums_url: Option<String>,
    pub notes: String,
}

pub(crate) fn parse_version(input: &str) -> (u64, u64, u64) {
    let core = input.trim().trim_start_matches('v');
    let core = core.split(['-', '+']).next().unwrap_or(core);
    let mut parts = core.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub(crate) fn is_newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

pub(crate) fn find_sha256_for(checksums: &str, file_name: &str) -> Option<String> {
    checksums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?;
        if name.trim_start_matches('*') == file_name && hash.len() == 64 {
            Some(hash.to_ascii_lowercase())
        } else {
            None
        }
    })
}

pub(crate) fn check_for_update(current_version: &str) -> Result<Option<AvailableUpdate>, String> {
    let response = ureq::get(RELEASES_API_URL)
        .set("User-Agent", "AgentVault-Desktop")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|err| format!("no se pudo consultar GitHub: {err}"))?;
    let payload: serde_json::Value = serde_json::from_reader(response.into_reader())
        .map_err(|err| format!("respuesta de GitHub no válida: {err}"))?;
    let tag = payload["tag_name"]
        .as_str()
        .ok_or_else(|| "la release no tiene tag_name".to_string())?;
    let version = tag.trim_start_matches('v').to_string();
    if !is_newer(&version, current_version) {
        return Ok(None);
    }
    let html_url = payload["html_url"]
        .as_str()
        .unwrap_or("https://github.com/eSagraAI/AgentVault/releases/latest")
        .to_string();
    let notes = payload["body"].as_str().unwrap_or_default().to_string();
    let installer_name = format!("AgentVault-Setup-{version}.exe");
    let mut installer_url = None;
    let mut checksums_url = None;
    if let Some(assets) = payload["assets"].as_array() {
        for asset in assets {
            let name = asset["name"].as_str().unwrap_or_default();
            let url = asset["browser_download_url"].as_str().map(str::to_string);
            if name == installer_name {
                installer_url = url;
            } else if name == "SHA256SUMS.txt" {
                checksums_url = url;
            }
        }
    }
    Ok(Some(AvailableUpdate {
        version,
        html_url,
        installer_url,
        checksums_url,
        notes,
    }))
}

fn sha256_hex(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|err| err.to_string())?;
    let digest = Sha256::digest(&bytes);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Downloads `url` to `dest`, checking the expected lowercase SHA-256.
pub(crate) fn download_verified(
    url: &str,
    expected_sha256: &str,
    dest: &Path,
) -> Result<(), String> {
    let response = ureq::get(url)
        .set("User-Agent", "AgentVault-Desktop")
        .call()
        .map_err(|err| format!("no se pudo descargar la actualización: {err}"))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    }
    let part = dest.with_extension("part");
    let mut file = fs::File::create(&part).map_err(|err| err.to_string())?;
    io::copy(&mut response.into_reader(), &mut file).map_err(|err| err.to_string())?;
    file.flush().map_err(|err| err.to_string())?;
    drop(file);
    let actual = sha256_hex(&part)?;
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "checksum inválido para la actualización (esperado {expected_sha256}, obtenido {actual})"
        ));
    }
    fs::rename(&part, dest).map_err(|err| err.to_string())?;
    Ok(())
}

/// Downloads the installer and its checksum file, verifies them, and launches
/// the NSIS installer silently. Returns the downloaded installer path.
pub(crate) fn download_update(update: &AvailableUpdate) -> Result<PathBuf, String> {
    let installer_url = update
        .installer_url
        .as_deref()
        .ok_or_else(|| "esta release no incluye instalador para Windows".to_string())?;
    let checksums_url = update
        .checksums_url
        .as_deref()
        .ok_or_else(|| "esta release no incluye SHA256SUMS.txt".to_string())?;
    let checksums = ureq::get(checksums_url)
        .set("User-Agent", "AgentVault-Desktop")
        .call()
        .map_err(|err| format!("no se pudo descargar SHA256SUMS.txt: {err}"))?
        .into_string()
        .map_err(|err| err.to_string())?;
    let file_name = format!("AgentVault-Setup-{}.exe", update.version);
    let expected = find_sha256_for(&checksums, &file_name)
        .ok_or_else(|| format!("no se encontró el checksum de {file_name}"))?;
    let dest = std::env::temp_dir().join(&file_name);
    download_verified(installer_url, &expected, &dest)?;
    Ok(dest)
}

#[cfg(target_os = "windows")]
pub(crate) fn launch_downloaded_installer(path: &Path) -> Result<(), String> {
    Command::new(path)
        .arg("/S")
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("no se pudo iniciar el instalador: {err}"))
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn launch_downloaded_installer(_path: &Path) -> Result<(), String> {
    Err("la instalación automática solo está disponible en Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_semantically() {
        assert!(is_newer("0.2.0", "0.1.1"));
        assert!(is_newer("0.1.10", "0.1.9"));
        assert!(!is_newer("0.1.1", "0.1.1"));
        assert!(!is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("v1.0.0", "0.9.9"));
    }

    #[test]
    fn finds_checksum_entry() {
        let sums = "abc  file.txt\n719179c18ba883545fa74b8e834fbd2b10525283aa0f4d5202b8b45d5d609d26  AgentVault-Setup-0.1.1.exe\n";
        assert_eq!(
            find_sha256_for(sums, "AgentVault-Setup-0.1.1.exe").as_deref(),
            Some("719179c18ba883545fa74b8e834fbd2b10525283aa0f4d5202b8b45d5d609d26")
        );
        assert_eq!(find_sha256_for(sums, "missing.exe"), None);
    }
}
