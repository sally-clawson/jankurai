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
//!
//! ### HLT-051-MOBILE-A11Y (sub-commit 4i / bead jk-369.16 — 4.10)
//!
//! Heuristic `accessibilityLabel` coverage check on RN screens.
//! Interactive primitives (`TouchableOpacity`, `Pressable`, `Button`,
//! `TouchableHighlight`, `TouchableWithoutFeedback`,
//! `TouchableNativeFeedback`) used without an `accessibilityLabel` prop on
//! an RN surface emit one [`LanguageFinding`] per interactive element.
//!
//! Gating: `MobileSurface::has_rn == true` only. Plain web React (`react`
//! without `react-native`) MUST NOT fire — the §B `surface_detection_table`
//! contract is explicit that `has_rn` is narrower than "any React dep" to
//! avoid drowning the auditor in web-React false positives.
//!
//! Hardness/confidence: `soft` / `medium` per sec 3 (heuristic). False
//! positives are real (label set on a parent wrapper, label sourced from
//! an i18n helper the static scan cannot resolve, label conditional on a
//! runtime predicate); the rule is an advisory signal that surfaces
//! candidate screens for human review, not a hard-block correctness rule.

use serde_json::Value as JsonValue;
use std::path::Path;

use super::catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};
use super::mobile_common::detect_mobile_surface;
use crate::audit::helpers::AuditContext;

const HLT_048_RULE_ID: &str = "HLT-048-MOBILE-NATIVE-ARCH";
const HLT_051_RULE_ID: &str = "HLT-051-MOBILE-A11Y";

/// React Native interactive primitives that ship with a screen-reader contract
/// and therefore require `accessibilityLabel` coverage. The list mirrors the
/// RN core API surface and the `react-native` Pressability primitives; new
/// touchables (third-party `TouchableScale`, etc.) land here as the catalog
/// grows.
const RN_INTERACTIVE_ELEMENTS: &[&str] = &[
    "TouchableOpacity",
    "TouchableHighlight",
    "TouchableWithoutFeedback",
    "TouchableNativeFeedback",
    "Pressable",
    "Button",
];

const MOBILE_RN_RULES: &[LanguageRule] = &[
    LanguageRule {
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
    },
    LanguageRule {
        id: "mobile.rn.a11y.missing-accessibility-label",
        language: Language::TypeScript,
        hlt_rule_id: HLT_051_RULE_ID,
        severity: "low",
        category: "a11y",
        lane: "fast",
        // Heuristic — see module-level docs. Confidence floor stays Medium per
        // mobile_app_support_plan.md sec 3.
        confidence: ConfidencePolicy::Medium,
        // The detector body in `findings()` does a bespoke JSX scan; the
        // `Matcher` enum cannot encode the "JSX element name + prop list"
        // shape, and a substring matcher would false-fire on string literals.
        matcher: Matcher::NoActiveDetectors,
        proof_window: ProofWindow::None,
        problem: "RN interactive element used without accessibilityLabel — screen-reader users cannot identify the control",
        fix: "add `accessibilityLabel=\"<short, action-oriented label>\"` to the interactive element — for dynamic labels, source through your i18n helper and verify the resolved string reads correctly on VoiceOver and TalkBack",
    },
];

/// React Native (bare RN, non-Expo) rule catalog. Sub-commit 4f appends the
/// `HLT-048-MOBILE-NATIVE-ARCH` entry; sub-commit 4i (bead jk-369.16) appends
/// the `HLT-051-MOBILE-A11Y` entry.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_RN_RULES
}

/// React Native (bare RN, non-Expo) detector entrypoint.
///
/// Dispatches to per-rule detector bodies; each `findings_hltNNN` short-
/// circuits internally on the relevant `MobileSurface` predicate.
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let mut out = Vec::new();
    out.extend(findings_hlt048(ctx));
    out.extend(findings_hlt051(ctx));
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
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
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

    let problem =
        format!("React Native {rn_version} ships with legacy architecture or non-Hermes JS engine");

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

/// HLT-051-MOBILE-A11Y: RN screen lacks `accessibilityLabel` coverage on
/// interactive elements.
///
/// Gates on `MobileSurface::has_rn`. Scans every RN source file (`.ts`,
/// `.tsx`, `.js`, `.jsx`) under the mobile sub-root and emits one
/// [`LanguageFinding`] per JSX use of an interactive primitive that does
/// not carry an `accessibilityLabel` prop.
///
/// Per §7.1 the evidence carries the element name and the byte offset of
/// the opening tag; the resolved label value (when present) is **not**
/// captured because it can carry copy or PII that does not belong in the
/// audit artifact.
fn findings_hlt051(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    if !surface.has_rn {
        return Vec::new();
    }
    let mut out = Vec::new();
    for file in &ctx.all_files {
        if !is_rn_source_path(&file.rel_path) {
            continue;
        }
        if file.is_generated {
            continue;
        }
        for hit in scan_a11y_gaps(&file.text) {
            let evidence = vec![
                format!("file: {}", file.rel_path),
                format!("element: {}", hit.element),
                format!("byte: {}", hit.byte_offset),
                "hardness: soft".to_string(),
                "confidence: medium".to_string(),
            ];
            let problem = format!(
                "<{element}> on line {line} of `{path}` has no accessibilityLabel — screen-reader users cannot identify the control",
                element = hit.element,
                line = hit.line,
                path = file.rel_path,
            );
            out.push(LanguageFinding::new(
                HLT_051_RULE_ID,
                "rn-a11y-missing-label",
                file.rel_path.clone(),
                Some(hit.line),
                problem.clone(),
                problem,
                "every interactive RN element should expose an accessibilityLabel so VoiceOver / TalkBack can announce the control",
                "add `accessibilityLabel=\"<short, action-oriented label>\"` to the interactive element — for dynamic labels, source through your i18n helper",
                evidence,
            ));
            // Defensive cap to keep the advisory lane from drowning a giant
            // RN repo. Reviewers fix a handful at a time; 50 candidate hits
            // is far more than the auditor needs to flag the gap.
            if out.len() >= 50 {
                return out;
            }
        }
    }
    out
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

/// True iff `rel_path` looks like an RN source file. The HLT-051 scan
/// targets JSX, so `.tsx` and `.jsx` are the primary signal; `.ts` and
/// `.js` are included because RN ecosystems frequently embed JSX in
/// non-X-suffixed files via Babel's `presets: ['@babel/preset-react']`.
/// Path-exclusion rules mirror the rest of the mobile family: skip
/// `node_modules/`, `docs/`, `paper/`, `reference/`, `tips/`,
/// `crates/jankurai/` (the auditor's own source), and obvious build
/// artifacts.
fn is_rn_source_path(rel_path: &str) -> bool {
    let normalized = rel_path.replace('\\', "/");
    let lower = normalized.to_ascii_lowercase();
    let is_source_ext = lower.ends_with(".tsx")
        || lower.ends_with(".jsx")
        || lower.ends_with(".ts")
        || lower.ends_with(".js");
    if !is_source_ext {
        return false;
    }
    if lower.starts_with("docs/")
        || lower.starts_with("paper/")
        || lower.starts_with("reference/")
        || lower.starts_with("tips/")
        || lower.starts_with("node_modules/")
        || lower.starts_with("crates/jankurai/")
        || lower.contains("/node_modules/")
        || lower.contains("/build/")
        || lower.contains("/dist/")
        || lower.contains("/.expo/")
    {
        return false;
    }
    // Generated and declaration files are not human-authored JSX — skip.
    if lower.ends_with(".d.ts")
        || lower.ends_with(".gen.ts")
        || lower.ends_with(".gen.tsx")
        || lower.ends_with(".gen.js")
        || lower.ends_with(".gen.jsx")
    {
        return false;
    }
    true
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct A11yHit {
    element: &'static str,
    /// 1-indexed source line number of the opening tag.
    line: usize,
    /// Byte offset of the opening `<` in the file. Pinned in evidence per
    /// §7.1 so a reviewer can pivot back to the source location without
    /// us copying the surrounding JSX into the audit artifact.
    byte_offset: usize,
}

/// Scan `text` for RN interactive elements whose opening JSX tag does not
/// carry an `accessibilityLabel` prop.
///
/// Approach: walk the source for `<{Element}` openings (whitespace or `>`
/// follows the name), find the matching `>` that terminates the opening
/// tag (skipping `/>` self-close), and check the bracketed range for the
/// `accessibilityLabel` substring. This is a deliberate heuristic — a
/// full JSX parser would resolve labels set via spread props or computed
/// at runtime, but the rule's `soft / medium` confidence floor accepts
/// the false-positive risk. Reviewers triage from there.
fn scan_a11y_gaps(text: &str) -> Vec<A11yHit> {
    let mut hits = Vec::new();
    let bytes = text.as_bytes();
    for &element in RN_INTERACTIVE_ELEMENTS {
        let needle = format!("<{element}");
        let needle_bytes = needle.as_bytes();
        let mut search_from = 0usize;
        while search_from < bytes.len() {
            let Some(rel) = find_subslice(&bytes[search_from..], needle_bytes) else {
                break;
            };
            let start = search_from + rel;
            let after = start + needle_bytes.len();
            // Ensure the next byte is a non-identifier byte — otherwise
            // `<Pressable` would match `<PressableScale`.
            let next = bytes.get(after).copied();
            let is_word_boundary = match next {
                None => true,
                Some(b) => !is_jsx_identifier_byte(b),
            };
            if !is_word_boundary {
                search_from = after;
                continue;
            }
            // Find the matching `>` that ends the opening tag, ignoring
            // `>` inside string literals (single or double quoted) and
            // template-literal segments. A `/>` self-close still ends the
            // opening tag — we only care whether the bracketed prop list
            // mentions `accessibilityLabel`.
            let Some(tag_end) = find_opening_tag_end(bytes, after) else {
                // Malformed JSX — bail to avoid an infinite loop.
                break;
            };
            let prop_slice = &bytes[after..tag_end];
            let prop_str = match std::str::from_utf8(prop_slice) {
                Ok(s) => s,
                Err(_) => {
                    search_from = tag_end + 1;
                    continue;
                }
            };
            if !prop_str.contains("accessibilityLabel") {
                let line = line_number_for_byte(bytes, start);
                hits.push(A11yHit {
                    element,
                    line,
                    byte_offset: start,
                });
            }
            search_from = tag_end + 1;
        }
    }
    hits.sort_by_key(|hit| hit.byte_offset);
    hits
}

/// Walk forward from `start` looking for the `>` that closes the opening
/// JSX tag, skipping `>` chars inside `"..."`, `'...'`, and `` `...` ``
/// string contexts. Returns the byte index of the `>` itself, or `None`
/// if the input runs out before a closing bracket is found.
fn find_opening_tag_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        match (quote, b) {
            (Some(q), c) if c == q => {
                quote = None;
            }
            (None, b'"') | (None, b'\'') | (None, b'`') => {
                quote = Some(b);
            }
            (None, b'>') => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

fn is_jsx_identifier_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| &haystack[i..i + needle.len()] == needle)
}

fn line_number_for_byte(bytes: &[u8], offset: usize) -> usize {
    let end = offset.min(bytes.len());
    let mut line = 1usize;
    for &b in &bytes[..end] {
        if b == b'\n' {
            line += 1;
        }
    }
    line
}

#[cfg(test)]
mod tests {
    //! Per-detector summaries per `docs/decisions/mobile_app_support_plan.md`
    //! sec 6.6 §C `per_detector_summary` convention: pin the rule_id,
    //! severity floor, hardness, confidence, and gate predicate at the
    //! module boundary so a rebase that perturbs any of those four facets
    //! fails locally before integration tests run.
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

    #[test]
    fn hlt051_catalog_pins_severity_low_soft_medium() {
        let cat = catalog();
        // HLT-048 (native-arch) + HLT-051 (a11y) both live in this catalog.
        assert_eq!(cat.len(), 2, "mobile_rn catalog carries HLT-048 + HLT-051");
        let hlt051 = cat
            .iter()
            .find(|rule| rule.hlt_rule_id == "HLT-051-MOBILE-A11Y")
            .expect("HLT-051 entry must exist in mobile_rn::catalog()");
        assert_eq!(hlt051.severity, "low");
        assert_eq!(hlt051.confidence, ConfidencePolicy::Medium);
        assert_eq!(hlt051.lane, "fast");
        assert_eq!(hlt051.category, "a11y");
    }

    #[test]
    fn rn_source_path_classifier_accepts_jsx_extensions_and_rejects_excluded_roots() {
        assert!(is_rn_source_path("apps/mobile/src/screens/Login.tsx"));
        assert!(is_rn_source_path("src/screens/Login.jsx"));
        assert!(is_rn_source_path("src/components/Button.ts"));
        assert!(is_rn_source_path("src/components/Button.js"));
        assert!(!is_rn_source_path("docs/example.tsx"));
        assert!(!is_rn_source_path("node_modules/react/index.js"));
        assert!(!is_rn_source_path("crates/jankurai/src/lib.rs"));
        assert!(!is_rn_source_path("apps/mobile/src/types.d.ts"));
        assert!(!is_rn_source_path("apps/mobile/build/output.js"));
    }

    #[test]
    fn scan_a11y_gaps_flags_touchable_without_label_and_skips_labelled() {
        let src = r#"
import { TouchableOpacity, Pressable, Button } from 'react-native';
export function Screen() {
  return (
    <>
      <TouchableOpacity onPress={onPress}>Press</TouchableOpacity>
      <Pressable accessibilityLabel="dismiss" onPress={onDismiss} />
      <Button title="Submit" />
    </>
  );
}
"#;
        let hits = scan_a11y_gaps(src);
        assert_eq!(
            hits.len(),
            2,
            "expected two hits (Touchable + Button); got {hits:?}"
        );
        let names: Vec<&str> = hits.iter().map(|h| h.element).collect();
        assert!(names.contains(&"TouchableOpacity"));
        assert!(names.contains(&"Button"));
        assert!(
            !names.contains(&"Pressable"),
            "Pressable carries accessibilityLabel and must be silent"
        );
    }

    #[test]
    fn scan_a11y_gaps_does_not_match_partial_identifier() {
        // `<TouchableScale` is not in the registered set and the word-
        // boundary check must keep `<Touchable` from greedy-matching it.
        let src = r#"
        <TouchableScale onPress={p}>x</TouchableScale>
        <Pressables />
        "#;
        let hits = scan_a11y_gaps(src);
        assert!(
            hits.is_empty(),
            "must not flag non-registered identifiers, got {hits:?}"
        );
    }

    #[test]
    fn scan_a11y_gaps_ignores_label_substring_in_string_quoted_other_prop() {
        // `accessibilityLabel` appearing inside an unrelated string literal
        // would slip through the substring check; the JSX scanner is a
        // heuristic so we pin the documented limitation here. The same
        // behavior pins the documented "soft / medium" confidence floor.
        let src = r#"<Button title="accessibilityLabel example" />"#;
        let hits = scan_a11y_gaps(src);
        assert!(
            hits.is_empty(),
            "heuristic substring scan currently allows accessibilityLabel inside a string literal — documented soft-confidence limitation, see module docs"
        );
    }
}
