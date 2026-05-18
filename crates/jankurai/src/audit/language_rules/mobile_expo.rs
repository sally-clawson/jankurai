//! Expo (managed and bare) detector module.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 6.3 + sec 10 sub-commit
//! 4c (bead jk-369.7 — 4.3a), this module ships the **Expo `app.json` half**
//! of `HLT-045-MOBILE-PERMISSIONS`: it scans Expo `app.json` files for
//! permission declarations under `expo.ios.infoPlist.*UsageDescription`,
//! `expo.android.permissions[]`, and a small allow-list of `expo.plugins`
//! entries that imply native permissions, emitting one finding per declared
//! permission that has no matching `[[permission]]` stanza in
//! `agent/mobile-permissions.toml`.
//!
//! Three module halves return the **canonical** `HLT-045-MOBILE-PERMISSIONS`
//! rule_id (NOT split IDs `HLT-045-IOS`/`HLT-045-ANDROID`/etc.) per sec C
//! catalog assertion. The Expo half uses `PointerFormat::JsonPointer`
//! evidence pointers per RFC 6901.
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
use serde_json::Value;
use std::path::Path;

const HLT_045_RULE_ID: &str = "HLT-045-MOBILE-PERMISSIONS";

const MOBILE_PERMISSIONS_RULES: &[LanguageRule] = &[LanguageRule {
    id: "mobile.expo.permissions.missing-justification",
    language: Language::Rust,
    hlt_rule_id: HLT_045_RULE_ID,
    severity: "high",
    category: "security",
    lane: "fast",
    confidence: ConfidencePolicy::High,
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem: "Expo app.json permission declared with no matching justification stanza",
    fix: "add a `[[permission]]` stanza with platform = \"expo\" to agent/mobile-permissions.toml (owner, reason, proof_path, expires) — or remove the unused permission from app.json",
}];

/// Expo (managed and bare) rule catalog. Single-element slice for HLT-045
/// (Expo half) — additional Expo per-rule catalog entries land in later beads.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_PERMISSIONS_RULES
}

/// Expo (managed and bare) detector entrypoint.
///
/// Gates on `MobileSurface::has_expo_managed || has_expo_bare`. Scans every
/// `app.json` file under a mobile sub-root and emits one
/// [`LanguageFinding`] per declared permission whose stanza is missing.
///
/// Permission sources (sec 6.3):
///   - `expo.ios.infoPlist.<KEY>` for every `*UsageDescription` key.
///   - `expo.android.permissions[]` entries.
///   - `expo.plugins[]` entries naming a known permission-implying plugin
///     (currently `expo-camera`, `expo-location`, `expo-image-picker`,
///     `expo-media-library`, `expo-notifications`, `expo-contacts`,
///     `expo-calendar`, `expo-tracking-transparency`).
///
/// Pointers are RFC 6901 JSON Pointers, validated by
/// [`FindingBuilder::evidence_redacted`].
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    if !(surface.has_expo_managed || surface.has_expo_bare) {
        return Vec::new();
    }
    let permissions = MobilePermissions::load(&ctx.root);
    let mut out = Vec::new();
    for file in &ctx.all_files {
        if !is_expo_app_json_path(&file.rel_path) {
            continue;
        }
        if file.is_generated {
            continue;
        }
        let parsed: Value = match serde_json::from_str(&file.text) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let Some(expo) = parsed.get("expo") else {
            continue;
        };
        let path = Path::new(&file.rel_path);

        // expo.ios.infoPlist.*UsageDescription
        if let Some(info_plist) = expo.pointer("/ios/infoPlist").and_then(|v| v.as_object()) {
            for key in info_plist.keys() {
                if !is_ios_permission_key(key) {
                    continue;
                }
                if permissions.has_expo_stanza(key) {
                    continue;
                }
                let pointer = format!("/expo/ios/infoPlist/{}", json_pointer_escape(key));
                out.push(build_finding(path, &file.rel_path, key, &pointer));
            }
        }

        // expo.android.permissions[<idx>]
        if let Some(perms) = expo
            .pointer("/android/permissions")
            .and_then(|v| v.as_array())
        {
            for (idx, perm) in perms.iter().enumerate() {
                let Some(name) = perm.as_str() else { continue };
                if permissions.has_expo_stanza(name) {
                    continue;
                }
                let pointer = format!("/expo/android/permissions/{idx}");
                out.push(build_finding(path, &file.rel_path, name, &pointer));
            }
        }

        // expo.plugins[<idx>] (string form OR ["plugin-name", {...}] form)
        if let Some(plugins) = expo.pointer("/plugins").and_then(|v| v.as_array()) {
            for (idx, plugin) in plugins.iter().enumerate() {
                let Some(name) = plugin_name(plugin) else {
                    continue;
                };
                if !is_permission_implying_plugin(name) {
                    continue;
                }
                if permissions.has_expo_stanza(name) {
                    continue;
                }
                let pointer = format!("/expo/plugins/{idx}");
                out.push(build_finding(path, &file.rel_path, name, &pointer));
            }
        }
    }
    out
}

fn build_finding(path: &Path, rel_path: &str, key: &str, pointer: &str) -> LanguageFinding {
    let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
        path,
        format: PointerFormat::JsonPointer,
        pointer,
    })
    .expect("Expo JSON pointer always validates for canonical permission paths");
    evidence.push("mode: missing-justification".to_string());
    // Per sec 6.6 mapping, Expo `app.json` half ⇒ `mobile_platform: "cross"`
    // (the manifest declares both platforms in one file).
    evidence.push("mobile_platform: cross".to_string());
    evidence.push("severity: high".to_string());
    evidence.push("hardness: hard".to_string());
    let problem = format!(
        "Expo permission `{key}` declared in `{rel_path}` lacks a matching justification stanza in agent/mobile-permissions.toml"
    );
    LanguageFinding::new(
        HLT_045_RULE_ID,
        "expo-permission-missing-justification",
        rel_path.to_string(),
        None,
        problem.clone(),
        problem,
        "every mobile permission must be paired with an audited justification stanza (owner, reason, proof_path, expires) so a regression that adds a permission is reviewable in one place",
        "add a `[[permission]]` stanza with platform = \"expo\" matching the declared permission to agent/mobile-permissions.toml — or remove the unused permission",
        evidence,
    )
}

/// True iff `rel_path` looks like an Expo `app.json` checked into the repo.
/// Mirrors the §6.1 detection logic: an Expo `app.json` lives at the
/// repo root or at the mobile sub-root, never under `docs/` / `paper/` /
/// `node_modules/`.
fn is_expo_app_json_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    if !(lower.ends_with("/app.json") || lower == "app.json") {
        return false;
    }
    if lower.starts_with("docs/")
        || lower.starts_with("paper/")
        || lower.starts_with("reference/")
        || lower.starts_with("tips/")
        || lower.starts_with("node_modules/")
        || lower.contains("/node_modules/")
        || lower.contains("/build/")
    {
        return false;
    }
    true
}

fn is_ios_permission_key(key: &str) -> bool {
    key.starts_with("NS") && key.ends_with("UsageDescription")
}

/// Allow-list of Expo config-plugins that imply native permissions. New
/// permission-implying plugins land here as Expo introduces them. Adopters
/// who use a plugin outside this list still get coverage via the
/// `expo.ios.infoPlist` / `expo.android.permissions` direct declarations
/// the plugin emits at prebuild time, so the v1 list is the conservative
/// "we know this plugin always implies a permission" set.
fn is_permission_implying_plugin(name: &str) -> bool {
    matches!(
        name,
        "expo-camera"
            | "expo-location"
            | "expo-image-picker"
            | "expo-media-library"
            | "expo-notifications"
            | "expo-contacts"
            | "expo-calendar"
            | "expo-tracking-transparency"
    )
}

/// Extract the plugin name from an `expo.plugins[]` entry. Entries are
/// either bare strings (`"expo-camera"`) or `["expo-camera", { ... }]`
/// arrays per the Expo config schema.
fn plugin_name(value: &Value) -> Option<&str> {
    match value {
        Value::String(s) => Some(s.as_str()),
        Value::Array(arr) => arr.first().and_then(|v| v.as_str()),
        _ => None,
    }
}

/// RFC 6901 reference-token escape: `~` → `~0`, `/` → `~1`.
fn json_pointer_escape(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn expo_app_json_path_classifier_accepts_canonical_locations() {
        assert!(is_expo_app_json_path("app.json"));
        assert!(is_expo_app_json_path("apps/mobile/app.json"));
    }

    #[test]
    fn expo_app_json_path_classifier_rejects_examples_and_vendored_copies() {
        assert!(!is_expo_app_json_path("docs/app.json"));
        assert!(!is_expo_app_json_path("node_modules/some-pkg/app.json"));
        assert!(!is_expo_app_json_path("apps/mobile/build/app.json"));
    }

    #[test]
    fn plugin_name_extracts_string_and_array_forms() {
        let bare = json!("expo-camera");
        assert_eq!(plugin_name(&bare), Some("expo-camera"));
        let with_options = json!(["expo-location", {"locationAlwaysAndWhenInUsePermission": "ok"}]);
        assert_eq!(plugin_name(&with_options), Some("expo-location"));
        let object = json!({"name": "expo-camera"});
        assert_eq!(plugin_name(&object), None);
    }

    #[test]
    fn json_pointer_escape_handles_tilde_and_slash() {
        assert_eq!(json_pointer_escape("foo/bar"), "foo~1bar");
        assert_eq!(json_pointer_escape("foo~bar"), "foo~0bar");
        assert_eq!(json_pointer_escape("foo~/bar"), "foo~0~1bar");
    }

    #[test]
    fn ios_permission_key_classifier() {
        assert!(is_ios_permission_key("NSCameraUsageDescription"));
        assert!(!is_ios_permission_key("CFBundleIdentifier"));
    }

    #[test]
    fn permission_implying_plugin_allowlist() {
        assert!(is_permission_implying_plugin("expo-camera"));
        assert!(is_permission_implying_plugin("expo-location"));
        assert!(!is_permission_implying_plugin("expo-router"));
    }
}
