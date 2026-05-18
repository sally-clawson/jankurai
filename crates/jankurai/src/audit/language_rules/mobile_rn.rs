//! React Native (bare RN) detector module.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 10 sub-commit 4a:
//! the four `mobile_*.rs` files landed as **empty-`catalog()` skeletons**
//! (NOT `unimplemented!()`). Per-rule detector bodies and catalog entries
//! land in subsequent sub-commits (4b–4i) as the HLT-044..051 rules are
//! introduced one at a time alongside their fixtures and tests.
//!
//! ## Per-detector summary
//!
//! ### HLT-048-MOBILE-NATIVE-ARCH (sub-commit 4f / bead jk-369.11)
//!
//! Fires when **React Native >= 0.82** is declared in `package.json`
//! *and* the project ships either
//!
//! - the New Architecture **disabled** (`expo.newArchEnabled == false` in
//!   `app.json`, or `newArchEnabled == false` at the top level), or
//! - Hermes **not enabled** (`expo.jsEngine != "hermes"` — including the
//!   explicit `"jsc"` choice and the case where no `jsEngine` key is
//!   declared at all on a project that already opted into the New
//!   Architecture flag, signaling drift between the two surfaces).
//!
//! Per sec 3 the rule ships at `hardness: soft, confidence: high`; the
//! `RuleSpec` in `audit/rules.rs` encodes this via
//! `severity: "medium"` + `confidence_policy: ConfidencePolicy::High`
//! (severity drives hardness via `hardness_for_severity`; the explicit
//! `confidence_policy` field overrides the severity-derived confidence
//! per `FindingBuilder::add_with_rule`).
//!
//! Required-field gate (sec 6.1 line 800): `has_rn`. The detector
//! short-circuits to an empty `Vec` when `MobileSurface::has_rn` is
//! false, so non-RN repos (Capacitor / Cordova, web React, plain Rust)
//! pay only the surface-detection cost.
//!
//! Path classification: `HLT-048` reports against the `package.json`
//! the version was read from (the contract is RN-config-level, not
//! per-source-line). `mobile_platform` semantically resolves to
//! `"cross"` per sec 6.6 line 1630 — RN config is not
//! platform-specific.

use serde_json::Value as JsonValue;
use std::path::Path;

use super::catalog::{ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow};
use super::mobile_common::detect_mobile_surface;
use crate::audit::helpers::AuditContext;

const HLT_048_RULE_ID: &str = "HLT-048-MOBILE-NATIVE-ARCH";

const MOBILE_RN_RULES: &[LanguageRule] = &[LanguageRule {
    id: "mobile.rn.native-arch",
    language: Language::Rust,
    hlt_rule_id: HLT_048_RULE_ID,
    // Severity is the **floor** per sec 3 (`medium`); `FindingBuilder`
    // derives `hardness: soft` from this via `hardness_for_severity`.
    severity: "medium",
    category: "security",
    lane: "fast",
    // Per sec 3 the rule's emission confidence is **high** even though
    // severity is medium — the matcher reads two well-defined keys
    // (`newArchEnabled`, `jsEngine`) in machine-readable config files,
    // so there is no ambiguity about whether the surface is risky.
    confidence: ConfidencePolicy::High,
    // Matcher is descriptive only — the detector body in `findings()`
    // runs a bespoke JSON parse of `package.json` + `app.json`. The
    // Matcher enum is too coarse to encode the "version-gated AND-of-ORs"
    // shape. Catalog tests
    // (`mobile_catalog_entries_reference_stable_hlt_rules`) only require
    // the entry to exist with the canonical `hlt_rule_id`.
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem: "React Native >= 0.82 ships with legacy architecture or non-Hermes JS engine",
    fix: "set `newArchEnabled: true` in app.json (or `expo.newArchEnabled: true`) and ensure Hermes is the active JS engine (`expo.jsEngine: \"hermes\"` or remove the `jsc` override)",
}];

/// React Native (bare RN, non-Expo) rule catalog. Sub-commit 4f appends
/// the `HLT-048-MOBILE-NATIVE-ARCH` entry; further rules (HLT-049/050/051)
/// land in 4g/4h/4i.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_RN_RULES
}

/// React Native (bare RN, non-Expo) detector entrypoint.
///
/// Currently dispatches to `findings_hlt048` only — additional per-rule
/// bodies (HLT-049 / HLT-050 / HLT-051) land in sub-commits 4g–4i and
/// chain via `out.extend(findings_hlt049(ctx))` etc.
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let mut out = Vec::new();
    out.extend(findings_hlt048(ctx));
    out
}

/// HLT-048-MOBILE-NATIVE-ARCH: RN >= 0.82 with legacy architecture or
/// non-Hermes JS engine.
///
/// Per sec 6.1 line 800, gated by `MobileSurface::has_rn`. Reads
/// `<root>/package.json` for the `react-native` version and
/// `<root>/app.json` for the `newArchEnabled` and `jsEngine` declarations
/// (under either the top-level keys or the `expo` sub-block per sec 3 +
/// `docs/BAD_RN.md`).
fn findings_hlt048(ctx: &AuditContext) -> Vec<LanguageFinding> {
    // Required-field gate: `has_rn` must be true. `detect_mobile_surface`
    // already does the empirical read against `package.json`; we reuse
    // it so the gating semantics match HLT-044/047 exactly.
    let surface = detect_mobile_surface(&ctx.root, None);
    if !surface.has_rn {
        return Vec::new();
    }

    // Resolve the mobile root: when `MobileSurface` auto-detected a
    // sub-root (e.g. `apps/mobile`), `package.json` and `app.json` live
    // there; when it didn't, they live at the repo root.
    let mobile_root_abs = match surface.mobile_root.as_ref() {
        Some(rel) => ctx.root.join(rel),
        None => ctx.root.clone(),
    };
    let package_json_path = mobile_root_abs.join("package.json");
    let app_json_path = mobile_root_abs.join("app.json");

    let rn_version = match read_react_native_version(&package_json_path) {
        Some(v) => v,
        None => return Vec::new(),
    };

    // Version gate: only fire when react-native >= 0.82. The plan's
    // §3 entry pins this — pre-0.82 projects predate the New
    // Architecture default and are out of scope for HLT-048.
    if !rn_version_at_least_0_82(&rn_version) {
        return Vec::new();
    }

    let app_json = read_json(&app_json_path);
    let new_arch_enabled = read_new_arch_enabled(app_json.as_ref());
    let hermes_enabled = read_hermes_enabled(app_json.as_ref());

    // Risk predicate per sec 3: (newArchEnabled == false) OR
    // (Hermes not enabled). Missing keys are treated as **risky**
    // (the New Architecture and Hermes are RN-recommended defaults on
    // >= 0.82; the absence of an explicit opt-in is the legacy state
    // the rule guards against).
    let new_arch_risky = !new_arch_enabled;
    let hermes_risky = !hermes_enabled;
    if !(new_arch_risky || hermes_risky) {
        return Vec::new();
    }

    // Build the redacted evidence array. No secret material — but we
    // mirror the §7.1 contract structurally (path, marker, label) so
    // adopters get a uniform shape across mobile rules.
    let pkg_rel = relative_path_string(&ctx.root, &package_json_path);
    let app_rel = relative_path_string(&ctx.root, &app_json_path);
    let mut evidence: Vec<String> = Vec::new();
    evidence.push(format!("file: {pkg_rel}"));
    evidence.push(format!("react-native-version: {rn_version}"));
    evidence.push(format!("app-json: {app_rel}"));
    evidence.push(format!("newArchEnabled: {}", bool_label(new_arch_enabled)));
    evidence.push(format!("jsEngine-hermes: {}", bool_label(hermes_enabled)));
    if new_arch_risky {
        evidence.push("trigger: new-arch-disabled".to_string());
    }
    if hermes_risky {
        evidence.push("trigger: hermes-disabled".to_string());
    }
    // Per sec 6.6 line 1630: HLT-048 maps to `"cross"`. The
    // `mobile_platform` field is not yet wired through the schema
    // (lands across commits 2 + 4b..4i); evidence-label encoding
    // here keeps the semantic available for adopters and future
    // schema work.
    evidence.push("mobile_platform: cross".to_string());

    let problem = format!(
        "React Native {rn_version} ships with legacy architecture or non-Hermes JS engine"
    );

    vec![LanguageFinding::new(
        HLT_048_RULE_ID,
        "rn-native-arch",
        pkg_rel,
        None,
        problem.clone(),
        problem,
        "RN >= 0.82 expects the New Architecture (Fabric + TurboModules) and Hermes by default; legacy bridge / JSC configurations are advisory-blocked until a dated migration ticket lands",
        "set `newArchEnabled: true` in app.json (top-level or under `expo`) and ensure the Hermes JS engine (`expo.jsEngine: \"hermes\"` or remove the explicit `jsc` choice)",
        evidence,
    )]
}

/// Read `react-native` version from `<package.json>`. Looks at both
/// `dependencies` and `devDependencies`. Returns the raw string (with
/// any leading `^`/`~`/`>=` stripped). `None` when the file is missing,
/// unparseable, or has no `react-native` dependency.
fn read_react_native_version(package_json: &Path) -> Option<String> {
    let value = read_json(package_json)?;
    let map = value.as_object()?;
    for key in ["dependencies", "devDependencies"] {
        if let Some(deps) = map.get(key).and_then(|v| v.as_object()) {
            if let Some(raw) = deps.get("react-native").and_then(|v| v.as_str()) {
                let trimmed = raw.trim();
                // Strip leading semver range prefixes (`^`, `~`, `>=`,
                // `>`, `=`) — the version-gate compare only cares about
                // the major.minor pair.
                let stripped = trimmed
                    .trim_start_matches(['^', '~', '>', '=', '<', ' ', 'v'])
                    .trim();
                if !stripped.is_empty() {
                    return Some(stripped.to_string());
                }
            }
        }
    }
    None
}

/// True iff the parsed `react-native` version string is `>= 0.82.x`.
///
/// Conservative parser: extracts the **major.minor** numeric pair from
/// the leading `[0-9]+\.[0-9]+` segment. Anything that doesn't parse
/// (`nightly`, git SHAs, empty strings) is treated as `false` — RN
/// projects pinning to a non-numeric reference are deliberately out of
/// the rule's scope (sec 3 row pins the contract to a `>=` predicate
/// over a numeric RN version).
fn rn_version_at_least_0_82(version: &str) -> bool {
    let mut parts = version.split(['.', '-', '+']);
    let Some(major_str) = parts.next() else {
        return false;
    };
    let Ok(major) = major_str.parse::<u32>() else {
        return false;
    };
    let Some(minor_str) = parts.next() else {
        return false;
    };
    let Ok(minor) = minor_str.parse::<u32>() else {
        return false;
    };
    if major > 0 {
        return true;
    }
    minor >= 82
}

/// Read `newArchEnabled` from `app.json`. Looks first under
/// `expo.newArchEnabled` (Expo's documented surface), then at the
/// top-level `newArchEnabled` (bare RN convention). Returns the
/// declared boolean. **Missing or absent ⇒ `false`** — the New
/// Architecture is opt-in on RN >= 0.82, so the absence of an
/// explicit `true` is the legacy state the rule guards against.
fn read_new_arch_enabled(app_json: Option<&JsonValue>) -> bool {
    let Some(value) = app_json else {
        return false;
    };
    let Some(map) = value.as_object() else {
        return false;
    };
    if let Some(expo) = map.get("expo").and_then(|v| v.as_object()) {
        if let Some(v) = expo.get("newArchEnabled").and_then(|v| v.as_bool()) {
            return v;
        }
    }
    if let Some(v) = map.get("newArchEnabled").and_then(|v| v.as_bool()) {
        return v;
    }
    false
}

/// True iff Hermes is the declared JS engine. Looks first under
/// `expo.jsEngine == "hermes"`, then at the top-level `jsEngine ==
/// "hermes"`. Returns `false` for `"jsc"` and for missing keys —
/// Hermes is the RN-recommended default on >= 0.82, so the absence
/// of an explicit opt-in is the risky state.
fn read_hermes_enabled(app_json: Option<&JsonValue>) -> bool {
    let Some(value) = app_json else {
        return false;
    };
    let Some(map) = value.as_object() else {
        return false;
    };
    if let Some(expo) = map.get("expo").and_then(|v| v.as_object()) {
        if let Some(engine) = expo.get("jsEngine").and_then(|v| v.as_str()) {
            return engine.eq_ignore_ascii_case("hermes");
        }
    }
    if let Some(engine) = map.get("jsEngine").and_then(|v| v.as_str()) {
        return engine.eq_ignore_ascii_case("hermes");
    }
    false
}

fn read_json(path: &Path) -> Option<JsonValue> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn relative_path_string(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .ok()
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|| path.to_string_lossy().replace('\\', "/"))
}

fn bool_label(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rn_version_gate_pins_0_82_floor() {
        // Versions below 0.82 are out of scope per sec 3.
        assert!(!rn_version_at_least_0_82("0.74.0"));
        assert!(!rn_version_at_least_0_82("0.81.5"));
        assert!(!rn_version_at_least_0_82("0.81.99"));
        // 0.82 and above are in scope.
        assert!(rn_version_at_least_0_82("0.82.0"));
        assert!(rn_version_at_least_0_82("0.83.1"));
        assert!(rn_version_at_least_0_82("0.99.0"));
        assert!(rn_version_at_least_0_82("1.0.0"));
        // Pre-release / build-metadata suffixes don't change the gate.
        assert!(rn_version_at_least_0_82("0.82.0-rc.1"));
        // Unparseable references stay outside the gate (nightly, SHAs).
        assert!(!rn_version_at_least_0_82("nightly"));
        assert!(!rn_version_at_least_0_82(""));
    }
}
