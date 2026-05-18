//! Android (native target) detector module.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 6.3 + sec 10 sub-commit
//! 4c (bead jk-369.7 — 4.3a), this module ships the **Android half** of
//! `HLT-045-MOBILE-PERMISSIONS`: it scans the repository's
//! `AndroidManifest.xml` files and emits one finding per declared
//! `<uses-permission>` whose `android:name` attribute has no matching
//! `[[permission]]` stanza in `agent/mobile-permissions.toml`.
//!
//! This module is the **first XPath consumer of `RedactedEvidence::ManifestKey`**
//! per the sec 10 invariant: evidence pointers use
//! [`PointerFormat::Xpath`], validated through
//! [`crate::audit::xpath::compile_check`] before the finding is emitted.
//!
//! Three module halves return the **canonical** `HLT-045-MOBILE-PERMISSIONS`
//! rule_id (NOT split IDs `HLT-045-IOS`/`HLT-045-ANDROID`/etc.) per sec C
//! catalog assertion.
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
    id: "mobile.android.permissions.missing-justification",
    language: Language::Rust,
    hlt_rule_id: HLT_045_RULE_ID,
    severity: "high",
    category: "security",
    lane: "fast",
    confidence: ConfidencePolicy::High,
    // The detector body in `findings()` does a bespoke XML scan;
    // the Matcher enum is too coarse to encode AndroidManifest traversal.
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem: "Android permission declared in AndroidManifest.xml with no matching justification stanza",
    fix: "add a `[[permission]]` stanza with platform = \"android\" to agent/mobile-permissions.toml (owner, reason, proof_path, expires) — or remove the unused permission",
}];

/// Android (native target — `android/` directory or Expo Android package)
/// rule catalog. Single-element slice for HLT-045 — the per-rule catalog
/// entries for HLT-050 land in later beads.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_PERMISSIONS_RULES
}

/// Android (native target) detector entrypoint.
///
/// Gates on `MobileSurface::has_android_target`. Scans every checked-in
/// `AndroidManifest.xml` and emits one [`LanguageFinding`] per declared
/// `<uses-permission android:name="..."/>` whose `android:name` has no
/// matching `[[permission]]` stanza (`platform = "android"`, matching
/// `key`) in `agent/mobile-permissions.toml`.
///
/// Per §7.1 evidence contract the pointer carries an XPath of the form
/// `/manifest/uses-permission[@android:name='<KEY>']`, validated via
/// [`crate::audit::xpath::compile_check`] (which has the `android`
/// namespace pre-bound).
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, None);
    if !surface.has_android_target {
        return Vec::new();
    }
    let permissions = MobilePermissions::load(&ctx.root);
    let mut out = Vec::new();
    for file in &ctx.all_files {
        if !is_android_manifest_path(&file.rel_path) {
            continue;
        }
        if file.is_generated {
            continue;
        }
        for key in scan_uses_permissions(&file.text) {
            if permissions.has_android_stanza(&key) {
                continue;
            }
            let pointer = format!("/manifest/uses-permission[@android:name='{key}']");
            let path = Path::new(&file.rel_path);
            let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
                path,
                format: PointerFormat::Xpath,
                pointer: &pointer,
            })
            .expect("uses-permission xpath always compiles for android:name attribute selectors");
            evidence.push("mode: missing-justification".to_string());
            evidence.push("mobile_platform: android".to_string());
            evidence.push("severity: high".to_string());
            evidence.push("hardness: hard".to_string());
            let problem = format!(
                "Android permission `{key}` declared in `{}` lacks a matching justification stanza in agent/mobile-permissions.toml",
                file.rel_path
            );
            out.push(LanguageFinding::new(
                HLT_045_RULE_ID,
                "android-permission-missing-justification",
                file.rel_path.clone(),
                None,
                problem.clone(),
                problem,
                "every mobile permission must be paired with an audited justification stanza (owner, reason, proof_path, expires) so a regression that adds a permission is reviewable in one place",
                "add a `[[permission]]` stanza with platform = \"android\" matching the declared permission to agent/mobile-permissions.toml — or remove the unused permission",
                evidence,
            ));
        }
    }
    out
}

/// True iff `rel_path` looks like an Android `AndroidManifest.xml`
/// checked into the repo. Accepts both repo-root and monorepo sub-root
/// layouts; rejects `docs/` examples, build outputs, and node_modules
/// vendored copies.
fn is_android_manifest_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    if !lower.ends_with("/androidmanifest.xml") && lower != "androidmanifest.xml" {
        return false;
    }
    if lower.starts_with("docs/")
        || lower.starts_with("paper/")
        || lower.starts_with("reference/")
        || lower.starts_with("tips/")
        || lower.starts_with("node_modules/")
        || lower.contains("/build/")
        || lower.contains("/intermediates/")
        || lower.contains("/node_modules/")
    {
        return false;
    }
    // Must live inside an `android/` directory.
    lower.contains("/android/") || lower.starts_with("android/")
}

/// Scan an AndroidManifest.xml body and return every `android:name`
/// attribute value on a `<uses-permission ... />` element. Hand-rolled
/// to avoid an XML parser dependency for an attribute-only scan.
fn scan_uses_permissions(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"<!--") {
            if let Some(end) = find_subslice(&bytes[i + 4..], b"-->") {
                i = i + 4 + end + 3;
                continue;
            } else {
                break;
            }
        }
        if bytes[i..].starts_with(b"<uses-permission")
            && bytes
                .get(i + b"<uses-permission".len())
                .map(|c| matches!(*c, b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>'))
                .unwrap_or(false)
        {
            let element_start = i;
            // Find the closing `>` of this element (we don't need to balance
            // children; uses-permission is empty-element shaped).
            if let Some(rel_end) = find_subslice(&bytes[element_start..], b">") {
                let element_end = element_start + rel_end;
                let element = &bytes[element_start..element_end];
                if let Some(name) = extract_android_name(element) {
                    out.push(name);
                }
                i = element_end + 1;
                continue;
            } else {
                break;
            }
        }
        i += 1;
    }
    out
}

fn extract_android_name(element: &[u8]) -> Option<String> {
    let needles: &[&[u8]] = &[b"android:name=\"", b"android:name='"];
    for needle in needles {
        if let Some(start) = find_subslice(element, needle) {
            let value_start = start + needle.len();
            let quote = needle[needle.len() - 1];
            if let Some(rel_end) = find_subslice(&element[value_start..], &[quote]) {
                let value_end = value_start + rel_end;
                if let Ok(s) = std::str::from_utf8(&element[value_start..value_end]) {
                    return Some(s.trim().to_string());
                }
            }
        }
    }
    None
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
    fn android_manifest_path_classifier_accepts_canonical_locations() {
        assert!(is_android_manifest_path("android/AndroidManifest.xml"));
        assert!(is_android_manifest_path(
            "android/app/src/main/AndroidManifest.xml"
        ));
        assert!(is_android_manifest_path(
            "apps/mobile/android/AndroidManifest.xml"
        ));
    }

    #[test]
    fn android_manifest_path_classifier_rejects_examples_and_build_artifacts() {
        assert!(!is_android_manifest_path("docs/android/AndroidManifest.xml"));
        assert!(!is_android_manifest_path(
            "android/app/build/intermediates/merged_manifests/AndroidManifest.xml"
        ));
        assert!(!is_android_manifest_path("docs/AndroidManifest.xml"));
    }

    #[test]
    fn scan_uses_permissions_extracts_names_and_skips_comments() {
        let manifest = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.example.app">
    <uses-permission android:name="android.permission.CAMERA"/>
    <!-- <uses-permission android:name="android.permission.FAKE_IN_COMMENT"/> -->
    <uses-permission android:name="android.permission.ACCESS_FINE_LOCATION" />
    <uses-permission   android:name='android.permission.RECORD_AUDIO'   />
    <application/>
</manifest>
"#;
        let names = scan_uses_permissions(manifest);
        assert!(names.contains(&"android.permission.CAMERA".to_string()));
        assert!(names.contains(&"android.permission.ACCESS_FINE_LOCATION".to_string()));
        assert!(names.contains(&"android.permission.RECORD_AUDIO".to_string()));
        assert!(!names.contains(&"android.permission.FAKE_IN_COMMENT".to_string()));
    }
}
