//! HLT-010 secret-pattern definitions, extracted for stable identifier reuse
//! (mobile_app_support_plan.md §3 footnote + §7.1 evidence redaction).
//!
//! Per the §7.1 redaction contract, mobile-rule evidence (HLT-044) must carry a
//! **stable pattern-id**, never the matched substring. This module is the
//! single source of truth for those identifiers; the scan/dispatch logic
//! continues to live at `audit/scan.rs:secret_hits` (HLT-010 dispatcher at
//! `audit/mod.rs` around the `HLT-010-SECRET-SPRAWL` registration) and
//! re-imports the pattern table from here.
//!
//! Extraction choice (epic-quality-pass option (b)): pattern *definitions*
//! live in this module so consumer beads can `use crate::audit::secret_patterns::{
//! SecretPatternId, ...}` without depending on the scan dispatcher's internals.
//! The matching/scanning logic stays in `scan.rs`.

/// Stable identifier for the secret-pattern matcher that fired.
///
/// These IDs are **evidence-bearing**: they appear in mobile findings'
/// `evidence` array as `pattern: <id>` lines. Adding/removing/renaming a
/// variant is a normative §7.1 edit, not a refactor — adopter-facing
/// `docs/BAD_MOBILE.md` enumerates the IDs and their remediation guidance
/// per §7.1's Remediation-subsection requirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SecretPatternId {
    /// `AKIA…` — AWS access key ID (root account or IAM user).
    AwsAccessKeyId,
    /// `ghp_…` — GitHub personal access token.
    GitHubToken,
    /// `xoxb-…` — Slack bot user OAuth token.
    SlackTokenBot,
    /// `xoxa-…` — Slack legacy app token.
    SlackTokenLegacy,
    /// `xoxp-…` — Slack user OAuth token.
    SlackTokenUser,
    /// `sk-…` — Stripe or OpenAI secret (or look-alike, pattern is shared).
    StripeOrOpenAiSecret,
    /// `-----BEGIN …` — PEM-block private key header.
    BeginPemBlock,
    /// JWT-shaped material (`eyJ` payload mixed with `token` identifier on
    /// the same line — the original HLT-010 dispatcher's third arm).
    JwtLike,
    /// Heuristic match on `<word>: <value>` or `<word> = <value>` lines
    /// where the word is one of `api_key`, `access_token`, `client_secret`,
    /// `private_key`, `password`, `secret`, and the value passes
    /// `secret_assignment_value_is_secret_like`.
    GenericCredentialAssignment,
}

impl SecretPatternId {
    /// Stable string form used in evidence emission. **Do not rename without
    /// a §7.1 edit and a `docs/BAD_MOBILE.md` companion change.**
    pub const fn as_str(self) -> &'static str {
        match self {
            SecretPatternId::AwsAccessKeyId => "aws_access_key_id",
            SecretPatternId::GitHubToken => "github_token",
            SecretPatternId::SlackTokenBot => "slack_token_bot",
            SecretPatternId::SlackTokenLegacy => "slack_token_legacy",
            SecretPatternId::SlackTokenUser => "slack_token_user",
            SecretPatternId::StripeOrOpenAiSecret => "stripe_or_openai_secret",
            SecretPatternId::BeginPemBlock => "begin_pem_block",
            SecretPatternId::JwtLike => "jwt_like",
            SecretPatternId::GenericCredentialAssignment => "generic_credential_assignment",
        }
    }
}

/// High-entropy prefixes preserved from the scan.rs dispatcher.
///
/// The original list lived inline in `audit/scan.rs:HIGH_ENTROPY_PREFIXES`.
/// Kept synchronized here so mobile detectors (jk-369.5 HLT-044) can compute
/// the matching `SecretPatternId` from a hit without re-importing scan-side
/// internals.
pub const HIGH_ENTROPY_PREFIXES: &[(&str, SecretPatternId)] = &[
    ("AKIA", SecretPatternId::AwsAccessKeyId),
    ("ghp_", SecretPatternId::GitHubToken),
    ("xoxb-", SecretPatternId::SlackTokenBot),
    ("xoxa-", SecretPatternId::SlackTokenLegacy),
    ("xoxp-", SecretPatternId::SlackTokenUser),
    ("sk-", SecretPatternId::StripeOrOpenAiSecret),
    ("-----BEGIN ", SecretPatternId::BeginPemBlock),
];

/// Word-list shared by the `SECRET_ASSIGNMENT` regex in `scan.rs`. Stored as
/// raw strings here (no regex dep) so consumer modules can reuse the list
/// without compiling the regex.
pub const ASSIGNMENT_KEYWORDS: &[&str] = &[
    "api_key",
    "apikey",
    "api-key",
    "access_token",
    "access-token",
    "client_secret",
    "client-secret",
    "private_key",
    "private-key",
    "password",
    "secret",
];

/// Classify a raw matched prefix back to its stable pattern ID.
///
/// Returns `None` if the prefix is not in [`HIGH_ENTROPY_PREFIXES`]. The
/// `JwtLike` and `GenericCredentialAssignment` variants are not prefix-based
/// and have no entry in the table — those are produced by the dispatcher
/// directly when its corresponding arm fires.
pub fn classify_prefix(prefix: &str) -> Option<SecretPatternId> {
    HIGH_ENTROPY_PREFIXES
        .iter()
        .find(|(p, _)| *p == prefix)
        .map(|(_, id)| *id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_ids_have_stable_string_form() {
        // Spot-check that as_str is the documented stable form.
        assert_eq!(
            SecretPatternId::AwsAccessKeyId.as_str(),
            "aws_access_key_id"
        );
        assert_eq!(SecretPatternId::GitHubToken.as_str(), "github_token");
        assert_eq!(
            SecretPatternId::StripeOrOpenAiSecret.as_str(),
            "stripe_or_openai_secret"
        );
        assert_eq!(SecretPatternId::BeginPemBlock.as_str(), "begin_pem_block");
        assert_eq!(SecretPatternId::JwtLike.as_str(), "jwt_like");
        assert_eq!(
            SecretPatternId::GenericCredentialAssignment.as_str(),
            "generic_credential_assignment"
        );
    }

    #[test]
    fn classify_prefix_round_trips_known_prefixes() {
        assert_eq!(
            classify_prefix("AKIA"),
            Some(SecretPatternId::AwsAccessKeyId)
        );
        assert_eq!(classify_prefix("ghp_"), Some(SecretPatternId::GitHubToken));
        assert_eq!(
            classify_prefix("sk-"),
            Some(SecretPatternId::StripeOrOpenAiSecret)
        );
        assert_eq!(
            classify_prefix("-----BEGIN "),
            Some(SecretPatternId::BeginPemBlock)
        );
        assert_eq!(classify_prefix("not_a_known_prefix"), None);
    }

    #[test]
    fn high_entropy_prefix_table_is_consistent_with_scan_dispatcher() {
        // Sentinel test: the scan.rs dispatcher uses the same 7 prefixes
        // (AKIA, ghp_, xoxb-, xoxa-, xoxp-, sk-, -----BEGIN ). If you update
        // one side, update the other. We don't import scan.rs here to keep
        // this module dep-free.
        let prefixes: Vec<&str> = HIGH_ENTROPY_PREFIXES.iter().map(|(p, _)| *p).collect();
        assert_eq!(
            prefixes,
            vec![
                "AKIA",
                "ghp_",
                "xoxb-",
                "xoxa-",
                "xoxp-",
                "sk-",
                "-----BEGIN "
            ]
        );
    }
}
