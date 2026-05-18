//! React Native (bare RN) detector module.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 3 + sec 10 sub-commit
//! 4i (bead jk-369.16 — 4.10), this module ships
//! `HLT-051-MOBILE-A11Y`: a heuristic `accessibilityLabel` coverage check
//! on RN screens. Interactive primitives (`TouchableOpacity`, `Pressable`,
//! `Button`, `TouchableHighlight`, `TouchableWithoutFeedback`,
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

use super::catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};
use super::mobile_common::detect_mobile_surface;
use crate::audit::helpers::AuditContext;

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

const MOBILE_A11Y_RULES: &[LanguageRule] = &[LanguageRule {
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
}];

/// React Native (bare RN, non-Expo) rule catalog. Currently single-element
/// (HLT-051) — additional RN-specific rules (HLT-048 legacy architecture)
/// land in subsequent beads.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_A11Y_RULES
}

/// React Native (bare RN, non-Expo) detector entrypoint.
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
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, None);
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
    //! Per-detector summary for HLT-051-MOBILE-A11Y per
    //! `docs/decisions/mobile_app_support_plan.md` sec 6.6 §C
    //! `per_detector_summary` convention: pin the rule_id, severity floor,
    //! hardness, confidence, and gate predicate at the module boundary so
    //! a rebase that perturbs any of those four facets fails locally
    //! before integration tests run.
    use super::*;

    #[test]
    fn hlt051_catalog_pins_severity_low_soft_medium() {
        let cat = catalog();
        assert_eq!(cat.len(), 1, "HLT-051 single-rule catalog");
        let rule = &cat[0];
        assert_eq!(rule.hlt_rule_id, "HLT-051-MOBILE-A11Y");
        assert_eq!(rule.severity, "low");
        assert_eq!(rule.confidence, ConfidencePolicy::Medium);
        assert_eq!(rule.lane, "fast");
        assert_eq!(rule.category, "a11y");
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
        assert_eq!(hits.len(), 2, "expected two hits (Touchable + Button); got {hits:?}");
        let names: Vec<&str> = hits.iter().map(|h| h.element).collect();
        assert!(names.contains(&"TouchableOpacity"));
        assert!(names.contains(&"Button"));
        assert!(!names.contains(&"Pressable"), "Pressable carries accessibilityLabel and must be silent");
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
        assert!(hits.is_empty(), "must not flag non-registered identifiers, got {hits:?}");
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
