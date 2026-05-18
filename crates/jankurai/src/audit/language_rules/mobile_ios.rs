//! iOS (native target) detector module.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 6.3 + sec 10 sub-commit
//! 4c (bead jk-369.7 — 4.3a), this module ships the **iOS half** of
//! `HLT-045-MOBILE-PERMISSIONS`: it scans the repository's `Info.plist` files
//! and emits one finding per declared `*UsageDescription` permission key that
//! has no matching `[[permission]]` stanza in `agent/mobile-permissions.toml`.
//!
//! Three module halves return the **canonical** `HLT-045-MOBILE-PERMISSIONS`
//! rule_id (NOT split IDs `HLT-045-IOS`/`HLT-045-ANDROID`/etc.) per sec C
//! catalog assertion. The iOS half uses `PointerFormat::PlistKeyPath` evidence
//! pointers; the Android half (`mobile_android.rs`) uses `PointerFormat::Xpath`;
//! the Expo `app.json` half (`mobile_expo.rs`) uses `PointerFormat::JsonPointer`.
//!
//! v1 scope (this bead): **missing-justification mode only** (`severity: high`,
//! `hardness: hard`). Modes `overdue`/`unknown-owner`/`owner-map-absent` +
//! HLT-003 composition are deferred to 4.3b (jk-blv).
//!
//! Per sec 10 sub-commit 4i.a (bead jk-369.15 — 4.9a), this module also ships
//! the **iOS half** of `HLT-050-MOBILE-DEEPLINK-TRUST`: it scans the
//! repository for `apple-app-site-association` (AASA) files and emits one
//! finding per file that fails any v1 validity check (JSON parse +
//! `applinks.details` required-key). Two module halves (this iOS half plus
//! the Android `assetlinks.json` half in `mobile_android.rs` — bead jk-i7k,
//! 4.9b) both return the **canonical** `HLT-050-MOBILE-DEEPLINK-TRUST`
//! rule_id (NOT split IDs `HLT-050-IOS`/`HLT-050-ANDROID`) per sec C catalog
//! assertion. The iOS half uses `PointerFormat::JsonPointer` evidence
//! pointers, validated through [`FindingBuilder::evidence_redacted`].
//!
//! HLT-050 v1 scope (this bead): local file presence + JSON parseability +
//! `applinks.details` required-key (`severity: medium`, `hardness: soft`,
//! `confidence: medium` per sec 3 v1 downgrade). Live CDN/HTTPS fetch +
//! `appIDs`-vs-`Info.plist` bundle-identifier matching + cert-fingerprint
//! validation are deferred to v2 per sec 6.7 promotion criterion. The
//! `--validate-deeplink-trust=live` flag is intentionally **not added in
//! v1** to keep the §7.1 "no off-device network calls in the mobile
//! family" promise unconditional.

use super::catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};
use super::mobile_common::{detect_mobile_surface, MobilePermissions};
use crate::audit::finding_builder::{FindingBuilder, PointerFormat, RedactedEvidence};
use crate::audit::helpers::AuditContext;
use once_cell::sync::Lazy;
use serde_json::Value;
use std::path::Path;

const HLT_045_RULE_ID: &str = "HLT-045-MOBILE-PERMISSIONS";
const HLT_050_RULE_ID: &str = "HLT-050-MOBILE-DEEPLINK-TRUST";

const MOBILE_PERMISSIONS_RULES: &[LanguageRule] = &[LanguageRule {
    id: "mobile.ios.permissions.missing-justification",
    language: Language::Rust,
    hlt_rule_id: HLT_045_RULE_ID,
    severity: "high",
    category: "security",
    lane: "fast",
    confidence: ConfidencePolicy::High,
    // The detector body in `findings()` does a bespoke Info.plist key scan;
    // the Matcher enum is too coarse to encode the plist-XML traversal.
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem: "iOS permission declared in Info.plist with no matching justification stanza",
    fix: "add a `[[permission]]` stanza with platform = \"ios\" to agent/mobile-permissions.toml (owner, reason, proof_path, expires) — or remove the unused permission key",
}];

// HLT-050 iOS half catalog entry per sec 10 sub-commit 4i.a (bead jk-369.15).
// Two module halves (iOS AASA here, Android `assetlinks.json` in
// `mobile_android.rs` — bead jk-i7k) share the canonical
// `HLT-050-MOBILE-DEEPLINK-TRUST` hlt_rule_id; this single-element slice is
// the iOS half's contribution to the language-rules catalog union.
const MOBILE_DEEPLINK_TRUST_RULES: &[LanguageRule] = &[LanguageRule {
    id: "mobile.ios.deeplink-trust.aasa-malformed",
    language: Language::Rust,
    hlt_rule_id: HLT_050_RULE_ID,
    // §3 v1 downgrade: severity medium / confidence medium until §6.7
    // validity contract lands. Drives hardness soft via
    // FindingBuilder::hardness_for_severity.
    severity: "medium",
    category: "security",
    lane: "fast",
    confidence: ConfidencePolicy::Medium,
    // Bespoke AASA scan in `findings_hlt050()`; the Matcher enum cannot
    // encode JSON-parse + required-key traversal.
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem:
        "apple-app-site-association manifest is missing required-key data or fails to parse as JSON",
    fix: "fix the apple-app-site-association JSON so it parses cleanly and contains a non-empty `applinks.details` array (see docs/BAD_IOS.md for the OS-level Universal-Link verification contract)",
}];

/// iOS (native target — `ios/` directory or Expo iOS bundle identifier)
/// rule catalog. Covers both `HLT-045-MOBILE-PERMISSIONS` (Info.plist
/// permission keys) and `HLT-050-MOBILE-DEEPLINK-TRUST` iOS half
/// (`apple-app-site-association` manifest validity). The HLT-050 Android
/// half lands in 4.9b (bead jk-i7k) via `mobile_android.rs::catalog()`,
/// also returning the canonical `HLT-050-MOBILE-DEEPLINK-TRUST` rule_id.
pub fn catalog() -> &'static [LanguageRule] {
    static CATALOG: Lazy<Vec<LanguageRule>> = Lazy::new(|| {
        let mut out: Vec<LanguageRule> = Vec::new();
        out.extend_from_slice(MOBILE_PERMISSIONS_RULES);
        out.extend_from_slice(MOBILE_DEEPLINK_TRUST_RULES);
        out
    });
    CATALOG.as_slice()
}

/// iOS (native target) detector entrypoint.
///
/// Gates on `MobileSurface::has_ios_target`. Scans every checked-in
/// `Info.plist` file and emits one [`LanguageFinding`] per declared
/// `*UsageDescription` key that has no matching `[[permission]]` stanza
/// (`platform = "ios"`, matching `key`) in `agent/mobile-permissions.toml`.
///
/// Per §7.1 redaction contract the evidence carries the plist key-path
/// pointer (`PlistKeyPath` grammar), not the substring value (usage
/// descriptions can contain customer-facing copy and are not part of the
/// redaction footprint, but the pointer is the stable identifier the
/// audit artifact should pivot on).
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, None);
    if !surface.has_ios_target {
        return Vec::new();
    }
    let permissions = MobilePermissions::load(&ctx.root);
    let mut out = Vec::new();
    for file in &ctx.all_files {
        if !is_info_plist_path(&file.rel_path) {
            continue;
        }
        if file.is_generated {
            continue;
        }
        for key in scan_info_plist_keys(&file.text) {
            if !is_ios_permission_key(&key) {
                continue;
            }
            if permissions.has_ios_stanza(&key) {
                continue;
            }
            let path = Path::new(&file.rel_path);
            let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
                path,
                format: PointerFormat::PlistKeyPath,
                pointer: &key,
            })
            .expect("plist key path always validates for *UsageDescription keys");
            evidence.push("mode: missing-justification".to_string());
            evidence.push("mobile_platform: ios".to_string());
            evidence.push("severity: high".to_string());
            evidence.push("hardness: hard".to_string());
            let problem = format!(
                "iOS permission `{key}` declared in `{}` lacks a matching justification stanza in agent/mobile-permissions.toml",
                file.rel_path
            );
            out.push(LanguageFinding::new(
                HLT_045_RULE_ID,
                "ios-permission-missing-justification",
                file.rel_path.clone(),
                None,
                problem.clone(),
                problem,
                "every mobile permission must be paired with an audited justification stanza (owner, reason, proof_path, expires) so a regression that adds a permission is reviewable in one place",
                "add a `[[permission]]` stanza with platform = \"ios\" matching the declared key to agent/mobile-permissions.toml — or remove the unused permission key",
                evidence,
            ));
        }
    }
    // HLT-050 iOS half — apple-app-site-association validity per bead
    // jk-369.15 (4.9a). Shares the `has_ios_target` surface gate already
    // computed above. The Android half (assetlinks.json) lands in 4.9b
    // (jk-i7k) via `mobile_android::findings_hlt050`; this iOS half is
    // unaffected by Android-target presence.
    out.extend(findings_hlt050(ctx));
    out
}

/// HLT-050-MOBILE-DEEPLINK-TRUST iOS-half detector entrypoint per sec 10
/// sub-commit 4i.a (bead jk-369.15 — 4.9a).
///
/// Gates on `MobileSurface::has_ios_target`. Scans every checked-in
/// `apple-app-site-association` file and emits one
/// [`LanguageFinding`] per file that fails any v1 validity check:
///
///   1. **JSON parse** — file content fails `serde_json::from_str` →
///      finding carries `reason: malformed-json`.
///   2. **Top-level `applinks` object present** — JSON root is not an
///      object or has no `applinks` key → finding carries
///      `reason: missing-applinks`.
///   3. **`applinks.details` required-key non-empty** — `applinks.details`
///      is absent / not an array / empty → finding carries
///      `reason: missing-applinks-details`.
///
/// All three modes share the canonical
/// `HLT-050-MOBILE-DEEPLINK-TRUST` rule_id (NOT split IDs like
/// `HLT-050-IOS-MALFORMED`) per sec C catalog assertion. Evidence uses
/// `PointerFormat::JsonPointer` (RFC 6901): the malformed-JSON case
/// points at the document root `""`, the missing-applinks case points at
/// `/applinks`, and the missing-details case points at `/applinks/details`.
/// All three are validated by [`FindingBuilder::evidence_redacted`]
/// before emission, so a malformed pointer would fail at the call site
/// rather than emit a malformed audit artifact.
///
/// Per §7.1 redaction contract the AASA file's contents are intentionally
/// **not** copied into `problem` / `text` / `evidence` — AASA files can
/// embed customer-bundle identifiers and team prefixes that some adopters
/// treat as sensitive. The pointer is the stable identifier the audit
/// artifact pivots on.
pub fn findings_hlt050(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, None);
    if !surface.has_ios_target {
        return Vec::new();
    }
    let mut out = Vec::new();
    for file in &ctx.all_files {
        if !is_apple_app_site_association_path(&file.rel_path) {
            continue;
        }
        if file.is_generated {
            continue;
        }
        let path = Path::new(&file.rel_path);
        // (1) JSON parse.
        let parsed: Value = match serde_json::from_str(&file.text) {
            Ok(v) => v,
            Err(_) => {
                out.push(emit_hlt050_finding(
                    path,
                    &file.rel_path,
                    "",
                    "malformed-json",
                    format!(
                        "apple-app-site-association at `{}` fails to parse as JSON",
                        file.rel_path
                    ),
                ));
                continue;
            }
        };
        // (2) Top-level `applinks` object.
        let applinks = match parsed.as_object().and_then(|root| root.get("applinks")) {
            Some(v) => v,
            None => {
                out.push(emit_hlt050_finding(
                    path,
                    &file.rel_path,
                    "/applinks",
                    "missing-applinks",
                    format!(
                        "apple-app-site-association at `{}` is missing the top-level `applinks` object required for Universal-Link verification",
                        file.rel_path
                    ),
                ));
                continue;
            }
        };
        // (3) `applinks.details` required-key — must be a non-empty array.
        let details_ok = applinks
            .as_object()
            .and_then(|obj| obj.get("details"))
            .and_then(|v| v.as_array())
            .map(|arr| !arr.is_empty())
            .unwrap_or(false);
        if !details_ok {
            out.push(emit_hlt050_finding(
                path,
                &file.rel_path,
                "/applinks/details",
                "missing-applinks-details",
                format!(
                    "apple-app-site-association at `{}` lacks the required `applinks.details` array (or the array is empty)",
                    file.rel_path
                ),
            ));
        }
    }
    out
}

/// Build a single HLT-050 iOS-half finding with the v1 downgrade evidence
/// labels (severity medium / hardness soft / confidence medium).
fn emit_hlt050_finding(
    path: &Path,
    rel_path: &str,
    pointer: &str,
    reason: &str,
    problem: String,
) -> LanguageFinding {
    let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
        path,
        format: PointerFormat::JsonPointer,
        pointer,
    })
    .expect("HLT-050 iOS half emits RFC 6901 pointers fixed at construction");
    evidence.push(format!("reason: {reason}"));
    evidence.push("mobile_platform: ios".to_string());
    // §3 v1 downgrade evidence labels — adopters routing by severity see
    // the downgrade explicitly even though rules.rs already pins
    // severity: medium on the underlying RuleSpec.
    evidence.push("severity: medium".to_string());
    evidence.push("hardness: soft".to_string());
    evidence.push("confidence: medium".to_string());
    LanguageFinding::new(
        HLT_050_RULE_ID,
        "ios-deeplink-trust-aasa-invalid",
        rel_path.to_string(),
        None,
        problem.clone(),
        problem,
        "Universal-Link verification fails silently in production when the apple-app-site-association manifest is missing required-key data — the OS falls back to web links and the deep-link feature is effectively broken",
        "fix the apple-app-site-association JSON so it parses cleanly and contains a non-empty `applinks.details` array (see docs/BAD_IOS.md for the OS-level Universal-Link verification contract); the v1 detector is presence-only — a passing fixture still requires §6.7 live-CDN validation before promotion to hard",
        evidence,
    )
}

/// True iff `rel_path` looks like an iOS Universal-Link
/// `apple-app-site-association` (AASA) manifest checked into the repo.
///
/// The canonical name is `apple-app-site-association` (no extension), per
/// Apple's "Supporting associated domains" reference. A `.json` suffix is
/// also tolerated — adopters occasionally rename the file for editor
/// affinity / linter tooling, and the manifest is JSON regardless of
/// suffix. Bundled framework copies, build artifacts, and docs examples
/// are rejected to keep the detector focused on the active, served
/// manifest. The file commonly lives under `.well-known/`, `public/`, or
/// an iOS bundle root; the path classifier deliberately does not require
/// a specific parent directory because adopters host the AASA from
/// arbitrary CDN configurations (Hugo, Next.js, raw Nginx, etc.).
fn is_apple_app_site_association_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    let basename = lower.rsplit('/').next().unwrap_or(lower.as_str());
    if basename != "apple-app-site-association" && basename != "apple-app-site-association.json"
    {
        return false;
    }
    if lower.starts_with("docs/")
        || lower.starts_with("paper/")
        || lower.starts_with("reference/")
        || lower.starts_with("tips/")
        || lower.starts_with("node_modules/")
        || lower.contains("/build/")
        || lower.contains("/deriveddata/")
        || lower.contains(".framework/")
        || lower.contains("/node_modules/")
        || lower.contains("/pods/")
    {
        return false;
    }
    true
}

/// True iff `rel_path` looks like an iOS `Info.plist` checked into the repo.
/// Accepts both repo-root and monorepo sub-root layouts; rejects bundled
/// frameworks (`*.framework/Info.plist`), build artifacts under `build/`
/// or `DerivedData/`, and `docs/` examples.
fn is_info_plist_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    if !lower.ends_with("/info.plist") && lower != "info.plist" {
        return false;
    }
    if lower.starts_with("docs/")
        || lower.starts_with("paper/")
        || lower.starts_with("reference/")
        || lower.starts_with("tips/")
        || lower.starts_with("node_modules/")
        || lower.contains("/build/")
        || lower.contains("/deriveddata/")
        || lower.contains(".framework/")
        || lower.contains("/node_modules/")
        || lower.contains("/pods/")
    {
        return false;
    }
    // Must live inside an `ios/` directory or at the canonical
    // `<root>/ios/Info.plist` location. Reject loose stray plists.
    lower.contains("/ios/") || lower.starts_with("ios/")
}

/// True iff `key` is a recognised iOS permission `*UsageDescription` key
/// (Apple-documented permission consent strings). The list mirrors the
/// public Apple "Information Property List" reference; new permissions
/// land here as Apple introduces them.
fn is_ios_permission_key(key: &str) -> bool {
    // Conservative open-ended classifier: any `Ns*UsageDescription` key is
    // a permission consent string per the Apple Info.plist convention.
    // Strict prefix avoids false positives like `NSAppTransportSecurity`.
    key.starts_with("NS") && key.ends_with("UsageDescription")
}

/// Scan an `Info.plist` XML body and return every `<key>...</key>` value.
/// Hand-rolled: avoids pulling in a plist parser for a key-only scan
/// (sec 7.1 evidence contract only needs the key string, not the value).
/// Comment-stripping is approximate but sufficient for the audit-time
/// scan target — adopters who hand-write Info.plist comments around
/// permission keys are not the failure mode the rule targets.
fn scan_info_plist_keys(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    let key_open = b"<key>";
    let key_close = b"</key>";
    while i < bytes.len() {
        // Skip XML comments to avoid grabbing `<!-- <key>... </key> -->`.
        if bytes[i..].starts_with(b"<!--") {
            if let Some(end) = find_subslice(&bytes[i + 4..], b"-->") {
                i = i + 4 + end + 3;
                continue;
            } else {
                break;
            }
        }
        if bytes[i..].starts_with(key_open) {
            let start = i + key_open.len();
            if let Some(rel_end) = find_subslice(&bytes[start..], key_close) {
                let end = start + rel_end;
                if let Ok(s) = std::str::from_utf8(&bytes[start..end]) {
                    out.push(s.trim().to_string());
                }
                i = end + key_close.len();
                continue;
            } else {
                break;
            }
        }
        i += 1;
    }
    out
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| &haystack[i..i + needle.len()] == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ios_permission_key_classifier() {
        assert!(is_ios_permission_key("NSCameraUsageDescription"));
        assert!(is_ios_permission_key("NSLocationWhenInUseUsageDescription"));
        assert!(!is_ios_permission_key("NSAppTransportSecurity"));
        assert!(!is_ios_permission_key("CFBundleIdentifier"));
    }

    #[test]
    fn info_plist_path_classifier_accepts_canonical_locations() {
        assert!(is_info_plist_path("ios/Info.plist"));
        assert!(is_info_plist_path("apps/mobile/ios/Info.plist"));
        assert!(is_info_plist_path("ios/MyApp/Info.plist"));
    }

    #[test]
    fn info_plist_path_classifier_rejects_examples_and_build_artifacts() {
        assert!(!is_info_plist_path("docs/ios/Info.plist"));
        assert!(!is_info_plist_path("paper/Info.plist"));
        assert!(!is_info_plist_path("apps/mobile/ios/build/Foo.framework/Info.plist"));
        assert!(!is_info_plist_path("crates/jankurai/Info.plist"));
        // Non-iOS plist (e.g. Android resource asset) does not classify as iOS.
        assert!(!is_info_plist_path("apps/mobile/android/Info.plist"));
    }

    #[test]
    fn scan_info_plist_extracts_keys_and_skips_comments() {
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>com.example.app</string>
  <!-- <key>NSFakeKeyInComment</key> -->
  <key>NSCameraUsageDescription</key>
  <string>scanning checkout QR codes</string>
  <key>NSLocationWhenInUseUsageDescription</key>
  <string>show nearby stores</string>
</dict>
</plist>
"#;
        let keys = scan_info_plist_keys(plist);
        assert!(keys.contains(&"CFBundleIdentifier".to_string()));
        assert!(keys.contains(&"NSCameraUsageDescription".to_string()));
        assert!(keys.contains(&"NSLocationWhenInUseUsageDescription".to_string()));
        assert!(!keys.contains(&"NSFakeKeyInComment".to_string()));
    }

    #[test]
    fn aasa_path_classifier_accepts_canonical_locations() {
        // Canonical Apple-documented path under `.well-known/`.
        assert!(is_apple_app_site_association_path(
            ".well-known/apple-app-site-association"
        ));
        // Common Next.js / Hugo CDN-served path.
        assert!(is_apple_app_site_association_path(
            "public/.well-known/apple-app-site-association"
        ));
        // Adopter renamed the file with a `.json` suffix for editor /
        // linter affinity — still classifies as AASA.
        assert!(is_apple_app_site_association_path(
            "apps/mobile/ios/apple-app-site-association.json"
        ));
        // Bare repo-root AASA (some monorepos host it at root).
        assert!(is_apple_app_site_association_path(
            "apple-app-site-association"
        ));
    }

    #[test]
    fn aasa_path_classifier_rejects_examples_and_build_artifacts() {
        assert!(!is_apple_app_site_association_path(
            "docs/apple-app-site-association"
        ));
        assert!(!is_apple_app_site_association_path(
            "paper/apple-app-site-association"
        ));
        assert!(!is_apple_app_site_association_path(
            "node_modules/some-dep/apple-app-site-association"
        ));
        assert!(!is_apple_app_site_association_path(
            "apps/mobile/ios/build/apple-app-site-association"
        ));
        assert!(!is_apple_app_site_association_path(
            "apps/mobile/ios/Foo.framework/apple-app-site-association"
        ));
        // Adjacent files with similar names do not classify.
        assert!(!is_apple_app_site_association_path(
            ".well-known/apple-app-site-association.bak"
        ));
        assert!(!is_apple_app_site_association_path(
            "AndroidManifest.xml"
        ));
    }
}
