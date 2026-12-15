//! Local vault health analysis. Secrets never leave memory and only aggregate
//! counts are returned.

use std::collections::HashMap;

use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::model::{ItemData, Vault};

/// Number of days before a login password is considered old.
pub const OLD_PASSWORD_DAYS: i64 = 180;

/// Aggregate health metrics for the vault.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HealthReport {
    /// Number of login items analyzed.
    pub total_logins: usize,
    /// Logins with a weak password (score below 2).
    pub weak: usize,
    /// Logins sharing a password with another login.
    pub reused: usize,
    /// Logins not updated in the last [`OLD_PASSWORD_DAYS`] days.
    pub old: usize,
    /// Logins without a configured TOTP secret.
    pub missing_totp: usize,
    /// Overall health score from 0 to 100.
    pub score: u8,
}

/// Computes a simple strength score (0-4) used by the UI and health report.
///
/// This is a heuristic for user feedback, not a cryptographic entropy measure.
pub fn password_strength_score(password: &str) -> u8 {
    if password.is_empty() {
        return 0;
    }
    let length = password.chars().count();
    let mut score = 0u8;
    if length >= 8 {
        score += 1;
    }
    if length >= 12 {
        score += 1;
    }
    if length >= 16 {
        score += 1;
    }
    let mut classes = 0u8;
    if password.chars().any(|c| c.is_ascii_lowercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_ascii_uppercase()) {
        classes += 1;
    }
    if password.chars().any(|c| c.is_ascii_digit()) {
        classes += 1;
    }
    if password.chars().any(|c| !c.is_ascii_alphanumeric()) {
        classes += 1;
    }
    if classes >= 3 {
        score += 1;
    }
    score.min(4)
}

/// Analyzes a decrypted vault without exposing secret values.
pub fn analyze_health(vault: &Vault) -> HealthReport {
    let cutoff = Utc::now() - Duration::days(OLD_PASSWORD_DAYS);
    let mut hashes: HashMap<[u8; 32], usize> = HashMap::new();
    let mut login_secrets: Vec<([u8; 32], bool, bool, bool)> = Vec::new();
    let mut total_logins = 0usize;

    for item in &vault.items {
        let ItemData::Login(login) = &item.data else {
            continue;
        };
        total_logins += 1;
        let secret = login.password.expose();
        let mut hasher = Sha256::new();
        hasher.update(secret.as_bytes());
        let digest: [u8; 32] = hasher.finalize().into();
        *hashes.entry(digest).or_insert(0) += 1;

        let weak = secret.is_empty() || password_strength_score(secret) < 2;
        let old = item.updated_at < cutoff;
        let missing_totp = login
            .totp_secret
            .as_ref()
            .is_none_or(|secret| secret.is_empty());
        login_secrets.push((digest, weak, old, missing_totp));
    }

    let mut weak = 0usize;
    let mut reused = 0usize;
    let mut old = 0usize;
    let mut missing_totp = 0usize;
    for (digest, is_weak, is_old, no_totp) in login_secrets {
        if is_weak {
            weak += 1;
        }
        if hashes.get(&digest).copied().unwrap_or(0) > 1 {
            reused += 1;
        }
        if is_old {
            old += 1;
        }
        if no_totp {
            missing_totp += 1;
        }
    }

    let mut score = 100i32;
    if total_logins > 0 {
        let penalties = weak * 12 + reused * 10 + old * 4 + missing_totp * 2;
        score -= penalties.min(100) as i32;
    }

    HealthReport {
        total_logins,
        weak,
        reused,
        old,
        missing_totp,
        score: score.clamp(0, 100) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Item, ItemData, LoginData, SecretString, Vault};
    use chrono::Utc;
    use uuid::Uuid;

    fn login(title: &str, password: &str, totp: bool, updated_at: chrono::DateTime<Utc>) -> Item {
        let mut data = LoginData::new(
            title,
            SecretString::new(password),
            vec!["https://example.test".to_string()],
        );
        if totp {
            data.totp_secret = Some(SecretString::new("JBSWY3DPEHPK3PXP"));
        }
        Item {
            id: Uuid::new_v4(),
            title: title.to_string(),
            favorite: false,
            tags: Vec::new(),
            notes: None,
            data: ItemData::Login(data),
            created_at: updated_at,
            updated_at,
        }
    }

    fn vault_with(items: Vec<Item>) -> Vault {
        let mut vault = Vault::new("Test");
        vault.items = items;
        vault
    }

    #[test]
    fn strength_score_is_monotonic() {
        assert_eq!(password_strength_score(""), 0);
        assert_eq!(password_strength_score("short"), 0);
        assert!(password_strength_score("longer-password") >= 2);
        assert_eq!(password_strength_score("Very-Long-Passw0rd!2026"), 4);
    }

    #[test]
    fn health_detects_weak_reused_old_and_missing_totp() {
        let now = Utc::now();
        let old_date = now - Duration::days(OLD_PASSWORD_DAYS + 10);
        let fresh = login("Fresh", "Very-Long-Passw0rd!2026", true, now);
        let weak = login("Weak", "short", true, now);
        let reused_a = login("Reused A", "Shared-Passw0rd!2026", false, old_date);
        let reused_b = login("Reused B", "Shared-Passw0rd!2026", false, now);
        let report = analyze_health(&vault_with(vec![fresh, weak, reused_a, reused_b]));
        assert_eq!(report.total_logins, 4);
        assert_eq!(report.weak, 1);
        assert_eq!(report.reused, 2);
        assert_eq!(report.old, 1);
        assert_eq!(report.missing_totp, 2);
        assert!(report.score < 100);
    }

    #[test]
    fn empty_vault_has_perfect_health() {
        let report = analyze_health(&vault_with(Vec::new()));
        assert_eq!(report.total_logins, 0);
        assert_eq!(report.score, 100);
        assert_eq!(report.weak, 0);
    }

    #[test]
    fn valid_health_report_serializes() {
        let report = analyze_health(&vault_with(Vec::new()));
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("\"score\":100"));
    }
}
