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
//!
//! Per sec 10 sub-commit 4i.b (bead jk-i7k — 4.9b), this module additionally
//! ships the **Android half** of `HLT-050-MOBILE-DEEPLINK-TRUST`: it scans
//! the repository for `assetlinks.json` files (Google's Digital Asset Links
//! manifest at `/.well-known/assetlinks.json`) and emits one finding per
//! file that fails any v1 validity check: JSON parse + `relation` /
//! `target` required-key presence on each association entry. Two module
//! halves (this Android half plus the iOS `apple-app-site-association`
//! half in `mobile_ios.rs` — bead jk-369.15, 4.9a) both return the
//! **canonical** `HLT-050-MOBILE-DEEPLINK-TRUST` rule_id (NOT split IDs
//! like `HLT-050-ANDROID` / `HLT-050-IOS`) per sec C catalog assertion.
//! The Android half emits XPath evidence pointers (`PointerFormat::Xpath`)
//! citing the AndroidManifest declared `package` attribute, validated via
//! [`crate::audit::xpath::compile_check`] before emission.
//!
//! HLT-050 v1 scope (this bead): local file presence + JSON parseability +
//! `relation` / `target` required-key presence (`severity: medium`,
//! `hardness: soft`, `confidence: medium` per sec 3 v1 downgrade — matches
//! the iOS half). Live CDN/HTTPS fetch + cert-fingerprint validation are
//! deferred to v2 per sec 6.7 promotion criterion. The
//! `--validate-deeplink-trust=live` flag is intentionally **not added in
//! v1** to keep the §7.1 "no off-device network calls in the mobile
//! family" promise unconditional.
//!
//! Required-field gate: `MobileSurface::has_android_target == true`.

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

// HLT-050 Android half catalog entry per sec 10 sub-commit 4i.b (bead jk-i7k).
// Two module halves (Android `assetlinks.json` here, iOS
// `apple-app-site-association` in `mobile_ios.rs`) share the canonical
// `HLT-050-MOBILE-DEEPLINK-TRUST` hlt_rule_id; this single-element slice is
// the Android half's contribution to the language-rules catalog union.
const MOBILE_DEEPLINK_TRUST_RULES: &[LanguageRule] = &[LanguageRule {
    id: "mobile.android.deeplink-trust.assetlinks-malformed",
    language: Language::Rust,
    hlt_rule_id: HLT_050_RULE_ID,
    // §3 v1 downgrade: severity medium / confidence medium until §6.7
    // validity contract lands. Drives hardness soft via
    // FindingBuilder::hardness_for_severity.
    severity: "medium",
    category: "security",
    lane: "fast",
    confidence: ConfidencePolicy::Medium,
    // Bespoke assetlinks.json + AndroidManifest scan in
    // `findings_hlt050()`; the Matcher enum cannot encode JSON-parse +
    // required-key traversal coupled with XML attribute extraction.
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem:
        "Android Digital Asset Links manifest is missing required-key data or fails to parse as JSON",
    fix: "fix the assetlinks.json so it parses cleanly and every association entry contains both a `relation` array and a `target` object with `namespace` / `package_name` (see docs/BAD_ANDROID.md for the OS-level App-Link verification contract)",
}];

/// Android (native target — `android/` directory or Expo Android package)
/// rule catalog. Covers `HLT-045-MOBILE-PERMISSIONS` (Android half — manifest
/// `<uses-permission>` scan) and `HLT-050-MOBILE-DEEPLINK-TRUST` Android
/// half (`assetlinks.json` validity + AndroidManifest XPath cite).
pub fn catalog() -> &'static [LanguageRule] {
    static CATALOG: Lazy<Vec<LanguageRule>> = Lazy::new(|| {
        let mut out: Vec<LanguageRule> = Vec::new();
        out.extend_from_slice(MOBILE_PERMISSIONS_RULES);
        out.extend_from_slice(MOBILE_DEEPLINK_TRUST_RULES);
        out
    });
    CATALOG.as_slice()
}

/// Android (native target) detector entrypoint.
///
/// Gates on `MobileSurface::has_android_target`. Runs HLT-045 (Android
/// permission-justification scan) and HLT-050 Android half (assetlinks.json
/// validity scan) against the audit context.
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    if !surface.has_android_target {
        return Vec::new();
    }
    let mut out = Vec::new();
    out.extend(hlt045_findings(ctx));
    out.extend(findings_hlt050(ctx));
    out
}

/// HLT-045 Android detector body.
///
/// Scans every checked-in `AndroidManifest.xml` and emits one
/// [`LanguageFinding`] per declared `<uses-permission android:name="..."/>`
/// whose `android:name` has no matching `[[permission]]` stanza
/// (`platform = "android"`, matching `key`) in `agent/mobile-permissions.toml`.
///
/// Per §7.1 evidence contract the pointer carries an XPath of the form
/// `/manifest/uses-permission[@android:name='<KEY>']`, validated via
/// [`crate::audit::xpath::compile_check`] (which has the `android`
/// namespace pre-bound).
fn hlt045_findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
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

/// HLT-050-MOBILE-DEEPLINK-TRUST Android-half detector entrypoint per sec 10
/// sub-commit 4i.b (bead jk-i7k — 4.9b).
///
/// Gates on `MobileSurface::has_android_target`. Scans every checked-in
/// `assetlinks.json` file (Google's Digital Asset Links manifest, canonically
/// hosted at `/.well-known/assetlinks.json`) and emits one
/// [`LanguageFinding`] per file that fails any v1 validity check:
///
///   1. **JSON parse** — file content fails `serde_json::from_str` →
///      finding carries `reason: malformed-json`.
///   2. **Top-level array shape** — JSON root is not an array → finding
///      carries `reason: not-an-array`.
///   3. **Empty top-level array** — root array is empty → finding carries
///      `reason: empty-assetlinks-array`.
///   4. **`relation` required-key** — at least one entry lacks the
///      `relation` array (or it is empty / not an array) → finding carries
///      `reason: missing-relation`.
///   5. **`target` required-key** — at least one entry lacks the `target`
///      object (or it is empty / not an object) → finding carries
///      `reason: missing-target`.
///
/// All five modes share the canonical `HLT-050-MOBILE-DEEPLINK-TRUST`
/// rule_id (NOT split IDs like `HLT-050-ANDROID-MALFORMED`) per sec C
/// catalog assertion.
///
/// Evidence uses `PointerFormat::Xpath` (this module is also the first
/// XPath consumer for HLT-050; HLT-045's Android half already exercises
/// the layer). The pointer cites the **AndroidManifest declared
/// `package`** attribute via `/manifest/@package` (or a wildcard form
/// when no AndroidManifest is in scope) so the audit artifact pivots on
/// the Android-side identity that the broken assetlinks.json fails to
/// associate with. All pointers are validated through
/// [`FindingBuilder::evidence_redacted`] before emission, so a malformed
/// pointer would fail at the call site rather than emit a malformed
/// audit artifact.
///
/// Per §7.1 redaction contract the assetlinks.json file's contents are
/// intentionally **not** copied into `problem` / `text` / `evidence` —
/// assetlinks files can embed customer package names and SHA-256 cert
/// fingerprints that some adopters treat as sensitive. The pointer is the
/// stable identifier the audit artifact pivots on.
pub fn findings_hlt050(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    if !surface.has_android_target {
        return Vec::new();
    }
    // Resolve the AndroidManifest declared `package` (best-effort: pick
    // the first non-generated AndroidManifest in scope). When no manifest
    // is found the pointer falls back to the wildcard `/manifest/@package`
    // — still well-formed XPath, still cites the Android-side identity
    // contract, but without the literal package value embedded.
    let declared_package = ctx
        .all_files
        .iter()
        .filter(|f| !f.is_generated)
        .filter(|f| is_android_manifest_path(&f.rel_path))
        .find_map(|f| extract_manifest_package(&f.text));

    let mut out = Vec::new();
    for file in &ctx.all_files {
        if !is_assetlinks_json_path(&file.rel_path) {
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
                    declared_package.as_deref(),
                    "malformed-json",
                    format!(
                        "assetlinks.json at `{}` fails to parse as JSON",
                        file.rel_path
                    ),
                ));
                continue;
            }
        };
        // (2) Top-level array shape.
        let Some(entries) = parsed.as_array() else {
            out.push(emit_hlt050_finding(
                path,
                &file.rel_path,
                declared_package.as_deref(),
                "not-an-array",
                format!(
                    "assetlinks.json at `{}` is not a top-level JSON array as required by Google's Digital Asset Links schema",
                    file.rel_path
                ),
            ));
            continue;
        };
        // (3) Empty top-level array.
        if entries.is_empty() {
            out.push(emit_hlt050_finding(
                path,
                &file.rel_path,
                declared_package.as_deref(),
                "empty-assetlinks-array",
                format!(
                    "assetlinks.json at `{}` is an empty array (no associations declared)",
                    file.rel_path
                ),
            ));
            continue;
        }
        // (4) + (5) Required-key sweep across every entry. First miss wins
        // per entry — we want one finding per failure mode per file rather
        // than a finding-per-entry explosion that would re-emit the same
        // contract in slightly different shapes.
        let mut missing_relation = false;
        let mut missing_target = false;
        for entry in entries {
            let obj = match entry.as_object() {
                Some(o) => o,
                None => {
                    missing_relation = true;
                    missing_target = true;
                    continue;
                }
            };
            let relation_ok = obj
                .get("relation")
                .and_then(|v| v.as_array())
                .map(|arr| !arr.is_empty())
                .unwrap_or(false);
            if !relation_ok {
                missing_relation = true;
            }
            let target_ok = obj
                .get("target")
                .and_then(|v| v.as_object())
                .map(|tgt| !tgt.is_empty())
                .unwrap_or(false);
            if !target_ok {
                missing_target = true;
            }
        }
        if missing_relation {
            out.push(emit_hlt050_finding(
                path,
                &file.rel_path,
                declared_package.as_deref(),
                "missing-relation",
                format!(
                    "assetlinks.json at `{}` has at least one association entry missing the required `relation` array",
                    file.rel_path
                ),
            ));
        }
        if missing_target {
            out.push(emit_hlt050_finding(
                path,
                &file.rel_path,
                declared_package.as_deref(),
                "missing-target",
                format!(
                    "assetlinks.json at `{}` has at least one association entry missing the required `target` object",
                    file.rel_path
                ),
            ));
        }
    }
    out
}

/// Build a single HLT-050 Android-half finding with the v1 downgrade evidence
/// labels (severity medium / hardness soft / confidence medium).
///
/// The evidence pointer is an XPath into the AndroidManifest citing the
/// declared `package` attribute. When `declared_package` is `Some(pkg)`
/// the pointer is `/manifest[@package='<pkg>']/@package`; when no manifest
/// package was discoverable the pointer falls back to the wildcard
/// `/manifest/@package`. Both forms compile through
/// [`crate::audit::xpath::compile_check`] (the `android:` namespace is
/// not referenced — `@package` is in the default namespace per Google's
/// AndroidManifest schema).
fn emit_hlt050_finding(
    path: &Path,
    rel_path: &str,
    declared_package: Option<&str>,
    reason: &str,
    problem: String,
) -> LanguageFinding {
    let pointer = match declared_package {
        Some(pkg) => format!("/manifest[@package='{pkg}']/@package"),
        None => "/manifest/@package".to_string(),
    };
    let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
        path,
        format: PointerFormat::Xpath,
        pointer: &pointer,
    })
    .expect("HLT-050 Android half emits xpath pointers fixed at construction");
    evidence.push(format!("reason: {reason}"));
    evidence.push("mobile_platform: android".to_string());
    // §3 v1 downgrade evidence labels — adopters routing by severity see
    // the downgrade explicitly even though rules.rs already pins
    // severity: medium on the underlying RuleSpec.
    evidence.push("severity: medium".to_string());
    evidence.push("hardness: soft".to_string());
    evidence.push("confidence: medium".to_string());
    LanguageFinding::new(
        HLT_050_RULE_ID,
        "android-deeplink-trust-assetlinks-invalid",
        rel_path.to_string(),
        None,
        problem.clone(),
        problem,
        "Android App-Link verification fails silently in production when the Digital Asset Links manifest is missing required-key data — the OS falls back to the deep-link disambiguation dialog and the verified-link feature is effectively broken",
        "fix the assetlinks.json so it parses cleanly and every association entry contains both a non-empty `relation` array (e.g. `delegate_permission/common.handle_all_urls`) and a `target` object naming the Android package + SHA-256 cert fingerprints (see docs/BAD_ANDROID.md for the OS-level App-Link verification contract); the v1 detector is presence-only — a passing fixture still requires §6.7 live-CDN validation before promotion to hard",
        evidence,
    )
}

/// True iff `rel_path` looks like an Android `assetlinks.json` (Google's
/// Digital Asset Links manifest) checked into the repo. The canonical
/// hosting location is `/.well-known/assetlinks.json`, but adopters
/// sometimes commit the file under `apps/<mobile>/.well-known/` or
/// `public/.well-known/` for CDN configurations (Next.js, Hugo, raw Nginx,
/// etc.). Bundled framework copies, build artifacts, and docs examples
/// are rejected to keep the detector focused on the active, served
/// manifest.
fn is_assetlinks_json_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    let basename = lower.rsplit('/').next().unwrap_or(lower.as_str());
    if basename != "assetlinks.json" {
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
        || lower.contains("/pods/")
    {
        return false;
    }
    // Require the canonical `.well-known/` parent directory — adopters who
    // host the manifest elsewhere are not yet in scope for the v1 detector,
    // and a stray `assetlinks.json` checked into a random sub-tree should
    // not trip the rule.
    lower.contains("/.well-known/") || lower.starts_with(".well-known/")
}

/// Extract the value of the `package="…"` attribute on the `<manifest>`
/// root element of an `AndroidManifest.xml` body. Returns `None` when the
/// attribute is absent (manifest-merger-driven projects sometimes hoist
/// the package into the Gradle `namespace` instead) or unparseable.
///
/// Hand-rolled to avoid pulling in an XML parser for a single attribute
/// read; we only need the package literal for the XPath evidence pointer.
fn extract_manifest_package(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i..].starts_with(b"<!--") {
            if let Some(end) = find_subslice(&bytes[i + 4..], b"-->") {
                i = i + 4 + end + 3;
                continue;
            } else {
                return None;
            }
        }
        if bytes[i..].starts_with(b"<manifest")
            && bytes
                .get(i + b"<manifest".len())
                .map(|c| matches!(*c, b' ' | b'\t' | b'\n' | b'\r' | b'/' | b'>'))
                .unwrap_or(false)
        {
            let element_start = i;
            if let Some(rel_end) = find_subslice(&bytes[element_start..], b">") {
                let element_end = element_start + rel_end;
                let element = &bytes[element_start..element_end];
                return extract_package_attribute(element);
            } else {
                return None;
            }
        }
        i += 1;
    }
    None
}

fn extract_package_attribute(element: &[u8]) -> Option<String> {
    let needles: &[&[u8]] = &[b"package=\"", b"package='"];
    for needle in needles {
        if let Some(start) = find_subslice(element, needle) {
            // Make sure the byte preceding `package=` is whitespace so we
            // don't catch e.g. `androidpackage="…"`. (No real-world
            // AndroidManifest does that, but the guard is cheap.)
            if start > 0 {
                let prev = element[start - 1];
                if !matches!(prev, b' ' | b'\t' | b'\n' | b'\r') {
                    continue;
                }
            }
            let value_start = start + needle.len();
            let quote = needle[needle.len() - 1];
            if let Some(rel_end) = find_subslice(&element[value_start..], &[quote]) {
                let value_end = value_start + rel_end;
                if let Ok(s) = std::str::from_utf8(&element[value_start..value_end]) {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }
    None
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
        assert!(!is_android_manifest_path(
            "docs/android/AndroidManifest.xml"
        ));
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

    #[test]
    fn assetlinks_path_classifier_accepts_canonical_locations() {
        // Canonical Google-documented path under `.well-known/`.
        assert!(is_assetlinks_json_path(".well-known/assetlinks.json"));
        // Common Next.js / Hugo CDN-served path.
        assert!(is_assetlinks_json_path(
            "public/.well-known/assetlinks.json"
        ));
        // Monorepo mobile sub-root.
        assert!(is_assetlinks_json_path(
            "apps/mobile/.well-known/assetlinks.json"
        ));
    }

    #[test]
    fn assetlinks_path_classifier_rejects_examples_and_build_artifacts() {
        assert!(!is_assetlinks_json_path("docs/.well-known/assetlinks.json"));
        assert!(!is_assetlinks_json_path(
            "paper/.well-known/assetlinks.json"
        ));
        assert!(!is_assetlinks_json_path(
            "node_modules/some-dep/.well-known/assetlinks.json"
        ));
        assert!(!is_assetlinks_json_path(
            "apps/mobile/android/build/intermediates/.well-known/assetlinks.json"
        ));
        // Adjacent files with similar names do not classify.
        assert!(!is_assetlinks_json_path(".well-known/assetlinks.json.bak"));
        // A stray assetlinks.json outside `.well-known/` does not classify.
        assert!(!is_assetlinks_json_path("apps/mobile/assetlinks.json"));
    }

    #[test]
    fn extract_manifest_package_reads_attribute() {
        let manifest = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.example.deeplink">
    <application/>
</manifest>
"#;
        assert_eq!(
            extract_manifest_package(manifest).as_deref(),
            Some("com.example.deeplink")
        );
    }

    #[test]
    fn extract_manifest_package_returns_none_when_absent() {
        let manifest = r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application/>
</manifest>
"#;
        assert!(extract_manifest_package(manifest).is_none());
    }

    #[test]
    fn extract_manifest_package_skips_commented_manifest() {
        let manifest = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- <manifest package="commented.out"/> -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.example.real">
    <application/>
</manifest>
"#;
        assert_eq!(
            extract_manifest_package(manifest).as_deref(),
            Some("com.example.real")
        );
    }

    // Per-detector summary per sec 10 sub-commit invariant: a single
    // smoke that enumerates the catalog and asserts the documented
    // shape so future sub-commits adding new Android-half entries fail
    // loudly if the catalog drift checks lag.
    #[test]
    fn catalog_entries_match_documented_shape() {
        let entries = catalog();
        assert_eq!(
            entries.len(),
            2,
            "v1 ships HLT-045 (Android half) + HLT-050 (Android half) from mobile_android.rs"
        );
        let hlt045 = entries
            .iter()
            .find(|e| e.hlt_rule_id == HLT_045_RULE_ID)
            .expect("HLT-045 entry present");
        assert_eq!(hlt045.category, "security");
        assert_eq!(hlt045.confidence, ConfidencePolicy::High);
        let hlt050 = entries
            .iter()
            .find(|e| e.hlt_rule_id == HLT_050_RULE_ID)
            .expect("HLT-050 entry present");
        assert_eq!(hlt050.category, "security");
        assert_eq!(hlt050.confidence, ConfidencePolicy::Medium);
    }
}
