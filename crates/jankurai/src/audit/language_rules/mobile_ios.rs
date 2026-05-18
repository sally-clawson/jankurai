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
//! Scope: **missing-justification mode only** (`severity: high`,
//! `hardness: hard`). Modes `overdue`/`unknown-owner`/`owner-map-absent` +
//! HLT-003 composition land in 4.3b (jk-blv) inside
//! `mobile_common::permission_governance_findings`, which reads
//! `agent/mobile-permissions.toml` directly and emits per-stanza findings
//! under the canonical rule_id alongside this manifest-side detector.

use super::catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};
use super::mobile_common::{detect_mobile_surface, MobilePermissions};
use crate::audit::finding_builder::{FindingBuilder, PointerFormat, RedactedEvidence};
use crate::audit::helpers::AuditContext;
use std::path::Path;

const HLT_045_RULE_ID: &str = "HLT-045-MOBILE-PERMISSIONS";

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

/// iOS (native target — `ios/` directory or Expo iOS bundle identifier)
/// rule catalog. Single-element slice for HLT-045 — the per-rule catalog
/// entries for HLT-046 / HLT-050 land in later beads.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_PERMISSIONS_RULES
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
    out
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
}
