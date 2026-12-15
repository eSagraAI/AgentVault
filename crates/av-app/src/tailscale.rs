//! Best-effort Tailscale Serve automation for the remote MCP listener.
//!
//! When remote MCP mode is enabled in Settings, AgentVault detects the local
//! Tailscale client, publishes the loopback HTTP listener with
//! `tailscale serve --bg --https=<port>` and returns the tailnet HTTPS URL.
//! Nothing here touches the vault; failures degrade to a visible message so
//! the user can fall back to Cloudflare Tunnel or manual setup.

use std::{path::PathBuf, process::Command};

/// Detected local Tailscale node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TailscaleInfo {
    /// Resolved `tailscale` CLI binary.
    pub binary: PathBuf,
    /// MagicDNS name without trailing dot.
    pub dns_name: String,
    /// First Tailscale IPv4 address.
    pub ipv4: String,
}

/// Locates the Tailscale CLI across common installation paths or `PATH`.
pub fn find_binary() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("AGENTVAULT_TAILSCALE_BIN")
        && !path.is_empty()
        && PathBuf::from(&path).is_file()
    {
        return Some(PathBuf::from(path));
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        candidates.push(PathBuf::from(r"C:\Program Files\Tailscale\tailscale.exe"));
        candidates.push(PathBuf::from(
            r"C:\Program Files (x86)\Tailscale\tailscale.exe",
        ));
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from(
            "/Applications/Tailscale.app/Contents/MacOS/Tailscale",
        ));
        candidates.push(PathBuf::from("/opt/homebrew/bin/tailscale"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/bin/tailscale"));
        candidates.push(PathBuf::from("/usr/local/bin/tailscale"));
        candidates.push(PathBuf::from("/bin/tailscale"));
    }
    for candidate in candidates {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    let status = Command::new("tailscale").arg("version").output().ok()?;
    if status.status.success() {
        Some(PathBuf::from("tailscale"))
    } else {
        None
    }
}

fn parse_status_json(bytes: &[u8]) -> Option<(String, String)> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let me = value.get("Self")?;
    let dns_name = me
        .get("DNSName")?
        .as_str()?
        .trim()
        .trim_end_matches('.')
        .to_string();
    let ipv4 = me
        .get("TailscaleIPs")?
        .as_array()?
        .iter()
        .filter_map(|value| value.as_str())
        .find(|ip| ip.contains('.'))?
        .to_string();
    if dns_name.is_empty() || ipv4.is_empty() {
        return None;
    }
    Some((dns_name, ipv4))
}

/// Detects the local Tailscale node and MagicDNS name.
pub fn detect() -> Option<TailscaleInfo> {
    let binary = find_binary()?;
    let output = Command::new(&binary)
        .args(["status", "--json"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let (dns_name, ipv4) = parse_status_json(&output.stdout)?;
    Some(TailscaleInfo {
        binary,
        dns_name,
        ipv4,
    })
}

/// Publishes the local loopback listener through `tailscale serve`.
///
/// Returns the remote HTTPS MCP URL (`https://<node>.<tailnet>.ts.net:<port>/mcp`).
pub fn enable_serve(port: u16, https_port: u16) -> Result<String, String> {
    let info = detect().ok_or_else(|| {
        "Tailscale no está instalado o no ha iniciado sesión en este equipo.".to_string()
    })?;
    let target = format!("http://127.0.0.1:{port}");
    let https_flag = format!("--https={https_port}");
    let output = Command::new(&info.binary)
        .args(["serve", "--bg", "--yes", &https_flag, &target])
        .output()
        .map_err(|err| format!("no se pudo ejecutar tailscale serve: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(if detail.is_empty() {
            "tailscale serve falló (puede requerir permisos de administrador).".to_string()
        } else {
            format!("tailscale serve falló: {detail}")
        });
    }
    let host = if https_port == 443 {
        info.dns_name
    } else {
        format!("{}:{https_port}", info.dns_name)
    };
    Ok(format!("https://{host}/mcp"))
}

/// Best-effort removal of the serve rule created by [`enable_serve`].
pub fn disable_serve(https_port: u16) {
    let Some(binary) = find_binary() else {
        return;
    };
    let https_flag = format!("--https={https_port}");
    let _ = Command::new(binary)
        .args(["serve", "--bg", "--yes", &https_flag, "off"])
        .output();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tailscale_status_json() {
        let json = br#"{
            "Self": {
                "DNSName": "workstation.tail1234.ts.net.",
                "TailscaleIPs": ["fd7a:115c:a1e0::1", "100.64.1.10"]
            }
        }"#;
        let (dns, ip) = parse_status_json(json).unwrap();
        assert_eq!(dns, "workstation.tail1234.ts.net");
        assert_eq!(ip, "100.64.1.10");
        assert!(parse_status_json(b"{}").is_none());
    }
}
