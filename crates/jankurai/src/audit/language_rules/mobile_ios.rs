//! iOS (native target) detector module.
//!
//! Hosts two iOS-half detectors:
//!
//! **HLT-045-MOBILE-PERMISSIONS (iOS half)** — per
//! `docs/decisions/mobile_app_support_plan.md` sec 6.3 + sec 10 sub-commit
//! 4c (bead jk-369.7 — 4.3a). Scans the repository's `Info.plist` files and
//! emits one finding per declared `*UsageDescription` permission key that
//! has no matching `[[permission]]` stanza in `agent/mobile-permissions.toml`.
//!
//! Three module halves return the **canonical** `HLT-045-MOBILE-PERMISSIONS`
//! rule_id (NOT split IDs `HLT-045-IOS`/`HLT-045-ANDROID`/etc.) per sec C
//! catalog assertion. The iOS half uses `PointerFormat::PlistKeyPath` evidence
//! pointers; the Android half (`mobile_android.rs`) uses `PointerFormat::Xpath`;
//! the Expo `app.json` half (`mobile_expo.rs`) uses `PointerFormat::JsonPointer`.
//!
//! v1 scope for HLT-045 iOS (jk-369.7): **missing-justification mode only**
//! (`severity: high`, `hardness: hard`). Modes
//! `overdue`/`unknown-owner`/`owner-map-absent` + HLT-003 composition are
//! deferred to 4.3b (jk-blv).
//!
//! **HLT-046-MOBILE-PRIVACY-MANIFEST** — per sec 10 sub-commit 4d
//! (jk-369.8). Ships the v1 detector at `hardness: soft, confidence: medium`
//! per the §3 v1 downgrade. The v1 detector checks PrivacyInfo.xcprivacy
//! file presence + plist XML parseability + `NSPrivacyAccessedAPITypes`
//! array non-emptiness. API-call coverage (cross-checking declared
//! required-reason APIs against iOS code that actually calls them) is the
//! v2 promotion criterion per §6.7 and intentionally NOT checked here.
//!
//! Required-field gate (both detectors): `MobileSurface::has_ios_target ==
//! true`. A repo without an iOS app target (no `ios/` directory, no Expo
//! `expo.ios.bundleIdentifier`) does not surface either rule even if it
//! ships `react-native` for Android-only — HLT-046 is iOS-only by design
//! (sec 3, BAD_IOS.md §1).
//!
//! Evidence shape: each finding consumes
//! [`RedactedEvidence::ManifestKey`] with [`PointerFormat::PlistKeyPath`]
//! so the cite is a stable plist key pointer, not the file's matched
//! substring (sec 7.1 redaction contract).

use std::path::{Path, PathBuf};

use super::catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};
use super::mobile_common::{detect_mobile_surface, MobilePermissions, MobileSurface};
use crate::audit::finding_builder::{FindingBuilder, PointerFormat, RedactedEvidence};
use crate::audit::helpers::AuditContext;

const HLT_045_RULE_ID: &str = "HLT-045-MOBILE-PERMISSIONS";
pub(crate) const HLT_046_RULE_ID: &str = "HLT-046-MOBILE-PRIVACY-MANIFEST";

/// Canonical PrivacyInfo.xcprivacy basename per Apple's "Privacy
/// manifest files" docs. Sec 6.7 pins the file at the iOS target root
/// (`ios/PrivacyInfo.xcprivacy` for RN-bare, `<mobile_root>/ios/
/// PrivacyInfo.xcprivacy` for Expo monorepo).
const PRIVACY_MANIFEST_BASENAME: &str = "PrivacyInfo.xcprivacy";

/// The plist key whose `<array>` MUST be non-empty in v1 per §6.7.
const REQUIRED_API_TYPES_KEY: &str = "NSPrivacyAccessedAPITypes";

const HLT_045_CATALOG_ENTRY: LanguageRule = LanguageRule {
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
};

const HLT_046_CATALOG_ENTRY: LanguageRule = LanguageRule {
    id: "mobile.ios.privacy-manifest",
    language: Language::Rust,
    hlt_rule_id: HLT_046_RULE_ID,
    // Severity here is descriptive — the canonical `RuleSpec` in
    // `audit::rules` pins severity at `medium` (per §3 v1 downgrade)
    // and the audit-emit path reads from there. The catalog field is
    // mirrored for the `language_rules::all()` enumeration.
    severity: "medium",
    category: "mobile-platform",
    lane: "mobile-fast",
    confidence: ConfidencePolicy::Medium,
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem: "iOS PrivacyInfo.xcprivacy missing, unparseable, or declares no required-reason APIs",
    fix: "add a PrivacyInfo.xcprivacy file at the iOS target root that parses as a plist and declares the required-reason APIs your code actually calls under NSPrivacyAccessedAPITypes",
};

const MOBILE_IOS_RULES: &[LanguageRule] = &[HLT_045_CATALOG_ENTRY, HLT_046_CATALOG_ENTRY];

/// iOS (native target — `ios/` directory or Expo iOS bundle identifier)
/// rule catalog. Carries HLT-045 (iOS half) + HLT-046 (privacy manifest).
/// Remaining iOS-half rules (e.g. HLT-050 iOS) land in later sub-commits.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_IOS_RULES
}

/// iOS (native target) detector entrypoint.
///
/// Gates on `MobileSurface::has_ios_target`. Runs both HLT-045 (iOS
/// permission-justification scan) and HLT-046 (privacy manifest scan)
/// against the audit context.
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, None);
    if !surface.has_ios_target {
        return Vec::new();
    }
    let mut out = Vec::new();
    out.extend(hlt045_findings(ctx));
    out.extend(hlt046_findings(ctx, &surface));
    out
}

/// HLT-045 iOS detector body.
///
/// Scans every checked-in `Info.plist` file and emits one
/// [`LanguageFinding`] per declared `*UsageDescription` key that has no
/// matching `[[permission]]` stanza (`platform = "ios"`, matching `key`)
/// in `agent/mobile-permissions.toml`.
///
/// Per §7.1 redaction contract the evidence carries the plist key-path
/// pointer (`PlistKeyPath` grammar), not the substring value (usage
/// descriptions can contain customer-facing copy and are not part of the
/// redaction footprint, but the pointer is the stable identifier the
/// audit artifact should pivot on).
fn hlt045_findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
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

/// Resolve the expected PrivacyInfo.xcprivacy file path relative to
/// the repo root. With `mobile_root = Some("apps/mobile")` the
/// expected path is `apps/mobile/ios/PrivacyInfo.xcprivacy`; with
/// `mobile_root = None` (RN-bare layout at repo root) it is
/// `ios/PrivacyInfo.xcprivacy`.
fn expected_manifest_rel_path(surface: &MobileSurface) -> PathBuf {
    let mut p = PathBuf::new();
    if let Some(root) = surface.mobile_root.as_ref() {
        p.push(root);
    }
    p.push("ios");
    p.push(PRIVACY_MANIFEST_BASENAME);
    p
}

/// Run the v1 HLT-046 detector. Three sub-conditions per §6.7:
/// (1) file presence, (2) plist XML parseability, (3)
/// `NSPrivacyAccessedAPITypes` array non-empty. Each failure emits a
/// single finding tagged with a `condition:` evidence label so a
/// reviewer can see which check tripped without re-reading the file.
fn hlt046_findings(ctx: &AuditContext, surface: &MobileSurface) -> Vec<LanguageFinding> {
    let mut out = Vec::new();
    let expected_rel = expected_manifest_rel_path(surface);
    let expected_rel_str = normalize_rel(&expected_rel);
    let manifest_file = ctx
        .all_files
        .iter()
        .find(|f| f.rel_path == expected_rel_str);

    // Condition (1): file presence.
    let Some(file) = manifest_file else {
        out.push(emit_hlt046(
            &expected_rel,
            "file-missing",
            "PrivacyInfo.xcprivacy file is missing at the iOS target root",
            "add a PrivacyInfo.xcprivacy at the iOS target root declaring the required-reason APIs your code actually calls",
        ));
        return out;
    };

    // Condition (2): plist XML parseability (well-formedness — tag
    // balance + plist root). A v1 contract: the file must be
    // well-formed XML and contain a top-level `<plist>` element.
    let parse_result = parse_plist_xml(&file.text);
    let Ok(parsed) = parse_result else {
        out.push(emit_hlt046(
            &expected_rel,
            "plist-unparseable",
            "PrivacyInfo.xcprivacy is not well-formed plist XML",
            "fix the XML so the plist parses cleanly under `plutil -lint` — close every tag and remove stray bytes",
        ));
        return out;
    };

    // Condition (3): `NSPrivacyAccessedAPITypes` array non-empty.
    if !parsed.required_api_types_non_empty {
        out.push(emit_hlt046(
            &expected_rel,
            "required-api-types-empty",
            "PrivacyInfo.xcprivacy declares an empty or missing NSPrivacyAccessedAPITypes array",
            "list the required-reason API categories your code actually uses (e.g. NSPrivacyAccessedAPICategoryUserDefaults) under NSPrivacyAccessedAPITypes with matching NSPrivacyAccessedAPITypeReasons codes",
        ));
    }

    out
}

/// Construct one HLT-046 finding for the supplied condition label.
///
/// The evidence vector starts with the manifest-key pointer produced
/// by [`FindingBuilder::evidence_redacted`] (anchoring §7.1's redaction
/// contract: stable identifier, no matched substring), then appends a
/// human-readable `condition:` label so the three sub-conditions are
/// distinguishable in `evidence`. A `mobile_platform: ios` label is
/// added so adopters can route findings to the iOS half even before
/// the dedicated `Finding::mobile_platform` field lands (sec 6.6 §C
/// future-extension hook).
fn emit_hlt046(
    rel_path: &Path,
    condition: &'static str,
    problem: &str,
    fix: &str,
) -> LanguageFinding {
    let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
        path: rel_path,
        format: PointerFormat::PlistKeyPath,
        pointer: REQUIRED_API_TYPES_KEY,
    })
    .expect("PlistKeyPath pointer is a literal valid key segment");
    evidence.push(format!("condition: {condition}"));
    evidence.push("mobile_platform: ios".to_string());

    let path_str = normalize_rel(rel_path);
    LanguageFinding::new(
        HLT_046_RULE_ID,
        "privacy-manifest",
        path_str,
        None,
        problem.to_string(),
        problem.to_string(),
        "iOS App Store Connect requires a populated PrivacyInfo.xcprivacy that declares the required-reason APIs the app actually uses; v1 ships at hardness: soft, confidence: medium pending API-call coverage in v2",
        fix.to_string(),
        evidence,
    )
}

/// Forward-slash relative path string, identical normalisation to
/// `mobile_common::normalize_path_str` so the matched `rel_path` in
/// `AuditContext::all_files` (already forward-slashed on POSIX/Windows)
/// compares stably.
fn normalize_rel(path: &Path) -> String {
    let s = path.to_string_lossy().to_string();
    s.replace('\\', "/")
}

// ---- Minimal plist XML parser --------------------------------------------
//
// A v1 contract: the manifest must (a) be well-formed XML in the tag-
// balance sense and (b) contain a `<plist>` root that surfaces a
// non-empty `<array>` value for the `<key>NSPrivacyAccessedAPITypes
// </key>` entry. We hand-roll the scanner rather than pulling in
// `quick-xml` because the surface area is two checks and the dep
// budget for `mobile-fast` is tight.

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedPlist {
    required_api_types_non_empty: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PlistParseError {
    Malformed,
    NoPlistRoot,
}

/// Parse a PrivacyInfo.xcprivacy plist body.
///
/// Returns `Err(Malformed)` for unbalanced or otherwise malformed XML,
/// `Err(NoPlistRoot)` when no `<plist>` element exists, and
/// `Ok(ParsedPlist)` for well-formed plists (with
/// `required_api_types_non_empty` reflecting condition 3).
fn parse_plist_xml(text: &str) -> Result<ParsedPlist, PlistParseError> {
    // Stack of currently-open element names. A self-closing tag (`<foo/>`)
    // never pushes; an end tag pops and must match the top.
    let mut stack: Vec<String> = Vec::new();
    let mut saw_plist_root = false;

    // Cursor through the body. We skip XML decl (`<?xml ... ?>`),
    // doctype (`<!DOCTYPE ...>`), comments (`<!-- ... -->`), and CDATA
    // (`<![CDATA[ ... ]]>`). Everything else must be a tag or text.
    let bytes = text.as_bytes();
    let mut i = 0usize;

    // Track the position immediately after the
    // `<key>NSPrivacyAccessedAPITypes</key>` opening so we can decide
    // whether its sibling element is a non-empty `<array>`.
    let mut required_api_types_non_empty = false;

    while i < bytes.len() {
        // Find next `<`.
        let Some(rel) = find_byte(&bytes[i..], b'<') else {
            // No more tags — remaining text is fine; bail out.
            break;
        };
        let tag_start = i + rel;
        i = tag_start + 1;
        if i >= bytes.len() {
            return Err(PlistParseError::Malformed);
        }
        let next = bytes[i];
        if next == b'?' {
            // XML decl `<?...?>` — find `?>`.
            let Some(rel_close) = find_seq(&bytes[i..], b"?>") else {
                return Err(PlistParseError::Malformed);
            };
            i += rel_close + 2;
            continue;
        }
        if next == b'!' {
            // Comment, CDATA, or DOCTYPE.
            if starts_with(&bytes[i..], b"!--") {
                let Some(rel_close) = find_seq(&bytes[i + 3..], b"-->") else {
                    return Err(PlistParseError::Malformed);
                };
                i += 3 + rel_close + 3;
                continue;
            }
            if starts_with(&bytes[i..], b"![CDATA[") {
                let Some(rel_close) = find_seq(&bytes[i + 8..], b"]]>") else {
                    return Err(PlistParseError::Malformed);
                };
                i += 8 + rel_close + 3;
                continue;
            }
            // DOCTYPE or any other `<!...>` directive — close on `>`.
            let Some(rel_close) = find_byte(&bytes[i..], b'>') else {
                return Err(PlistParseError::Malformed);
            };
            i += rel_close + 1;
            continue;
        }
        if next == b'/' {
            // End tag `</name>`.
            i += 1;
            let Some(rel_close) = find_byte(&bytes[i..], b'>') else {
                return Err(PlistParseError::Malformed);
            };
            let name_raw = &bytes[i..i + rel_close];
            let name = std::str::from_utf8(name_raw)
                .map_err(|_| PlistParseError::Malformed)?
                .trim();
            let top = stack.pop().ok_or(PlistParseError::Malformed)?;
            if top != name {
                return Err(PlistParseError::Malformed);
            }
            i += rel_close + 1;
            continue;
        }
        // Open tag (possibly self-closing).
        let Some(rel_close) = find_byte(&bytes[i..], b'>') else {
            return Err(PlistParseError::Malformed);
        };
        let raw = &bytes[i..i + rel_close];
        let raw_str = std::str::from_utf8(raw).map_err(|_| PlistParseError::Malformed)?;
        let trimmed = raw_str.trim_end();
        let self_closing = trimmed.ends_with('/');
        let inner = if self_closing {
            &trimmed[..trimmed.len() - 1]
        } else {
            trimmed
        };
        let name = inner
            .split_whitespace()
            .next()
            .ok_or(PlistParseError::Malformed)?
            .to_string();
        if name.is_empty() {
            return Err(PlistParseError::Malformed);
        }
        if name == "plist" {
            saw_plist_root = true;
        }
        i += rel_close + 1;
        let is_array_open = !self_closing && name == "array";
        if !self_closing {
            stack.push(name);
        }

        // After every open tag we re-evaluate whether this is the
        // `<key>NSPrivacyAccessedAPITypes</key>` followed-by-`<array>`
        // shape. We do this by snapshotting the stream after a `</key>`
        // end tag whose preceding text equals the target. To keep the
        // scanner single-pass we re-examine the open we just pushed:
        // if it's an `<array>` immediately after a key matching
        // `NSPrivacyAccessedAPITypes`, check whether the array body
        // (up to `</array>`) contains any nested open tag.
        if is_array_open && last_key_was_required_api_types(text, tag_start) {
            // Find the matching `</array>` from i. Since plist arrays
            // can nest, do a depth count.
            if let Some(end_of_array) = find_balanced_close(&bytes[i..], "array") {
                let body = &bytes[i..i + end_of_array];
                // Non-empty iff there is any `<` inside the body that
                // opens a child element (any tag is fine: `<dict>`,
                // `<string>`, etc.).
                if has_child_element(body) {
                    required_api_types_non_empty = true;
                }
            }
            // Continue normal scanning; the `</array>` will pop in
            // due course.
        }
    }

    if !stack.is_empty() {
        return Err(PlistParseError::Malformed);
    }
    if !saw_plist_root {
        return Err(PlistParseError::NoPlistRoot);
    }
    Ok(ParsedPlist {
        required_api_types_non_empty,
    })
}

/// Scan backward from `tag_start` (the `<` byte of an `<array>` open
/// tag) to determine whether the immediately preceding element was
/// `<key>NSPrivacyAccessedAPITypes</key>`. Whitespace/newlines between
/// the `</key>` close and the `<array>` open are skipped.
fn last_key_was_required_api_types(text: &str, tag_start: usize) -> bool {
    let bytes = text.as_bytes();
    // Scan back over whitespace to find the previous `>`.
    let mut j = tag_start;
    while j > 0 && bytes[j - 1].is_ascii_whitespace() {
        j -= 1;
    }
    if j < "</key>".len() {
        return false;
    }
    let end_slice = &bytes[..j];
    if !end_slice.ends_with(b"</key>") {
        return false;
    }
    // Locate the matching `<key>` open earlier in the slice.
    let open = "<key>".as_bytes();
    let key_close_start = end_slice.len() - "</key>".len();
    let prefix = &end_slice[..key_close_start];
    let Some(pos) = rfind_seq(prefix, open) else {
        return false;
    };
    let key_value_start = pos + open.len();
    let key_value = &prefix[key_value_start..];
    let key_str = std::str::from_utf8(key_value).unwrap_or("").trim();
    key_str == REQUIRED_API_TYPES_KEY
}

/// Locate the byte index (relative to `bytes`) of the matching
/// `</name>` close that balances the open count for `name`. Returns
/// `None` on malformed input. Used for the `<array>` non-empty check.
fn find_balanced_close(bytes: &[u8], name: &str) -> Option<usize> {
    let mut depth: usize = 1;
    let mut i = 0usize;
    let open_seq = format!("<{name}");
    let close_seq = format!("</{name}>");
    while i < bytes.len() {
        let rel = find_byte(&bytes[i..], b'<')?;
        i += rel;
        // Self-closing `<name ... />` does NOT increase depth.
        if starts_with(&bytes[i..], close_seq.as_bytes()) {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
            i += close_seq.len();
            continue;
        }
        if starts_with(&bytes[i..], open_seq.as_bytes()) {
            // Make sure the next byte after `<name` is a tag terminator
            // (`>`, `/`, or whitespace) — avoids matching `<arrayfoo`.
            let after = bytes.get(i + open_seq.len()).copied();
            let is_tag = match after {
                Some(b'>') | Some(b'/') => true,
                Some(b) if b.is_ascii_whitespace() => true,
                _ => false,
            };
            if is_tag {
                // Scan ahead to find this open tag's `>`.
                let rel_close = find_byte(&bytes[i..], b'>')?;
                let raw = &bytes[i + 1..i + rel_close];
                let raw_str = std::str::from_utf8(raw).ok()?;
                let self_closing = raw_str.trim_end().ends_with('/');
                if !self_closing {
                    depth += 1;
                }
                i += rel_close + 1;
                continue;
            }
        }
        i += 1;
    }
    None
}

/// True iff `body` contains at least one open tag (`<x...>` or
/// `<x.../>`). Comments, CDATA, doctype-style `<!...>`, and
/// processing instructions (`<?...?>`) are deliberately ignored —
/// they do not count as plist child elements.
fn has_child_element(body: &[u8]) -> bool {
    let mut i = 0;
    while let Some(rel) = find_byte(&body[i..], b'<') {
        i += rel + 1;
        if i >= body.len() {
            return false;
        }
        let b = body[i];
        if b == b'!' || b == b'?' || b == b'/' {
            // Comment/doctype/CDATA, processing instruction, or end
            // tag — none are child elements.
            continue;
        }
        return true;
    }
    false
}

fn find_byte(haystack: &[u8], needle: u8) -> Option<usize> {
    haystack.iter().position(|b| *b == needle)
}

fn find_seq(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|w| w == needle)
}

fn rfind_seq(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(haystack.len());
    }
    haystack
        .windows(needle.len())
        .rposition(|w| w == needle)
}

fn starts_with(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.len() >= needle.len() && &haystack[..needle.len()] == needle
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

    fn safe_manifest() -> &'static str {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>NSPrivacyAccessedAPITypes</key>
  <array>
    <dict>
      <key>NSPrivacyAccessedAPIType</key>
      <string>NSPrivacyAccessedAPICategoryUserDefaults</string>
      <key>NSPrivacyAccessedAPITypeReasons</key>
      <array>
        <string>CA92.1</string>
      </array>
    </dict>
  </array>
</dict>
</plist>
"#
    }

    fn empty_api_types_manifest() -> &'static str {
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>NSPrivacyAccessedAPITypes</key>
  <array/>
</dict>
</plist>
"#
    }

    #[test]
    fn parses_well_formed_manifest_with_non_empty_required_api_types() {
        let parsed = parse_plist_xml(safe_manifest()).expect("should parse");
        assert!(parsed.required_api_types_non_empty);
    }

    #[test]
    fn parses_well_formed_manifest_with_empty_array() {
        let parsed = parse_plist_xml(empty_api_types_manifest()).expect("should parse");
        assert!(!parsed.required_api_types_non_empty);
    }

    #[test]
    fn rejects_unbalanced_xml() {
        let bad = "<?xml version=\"1.0\"?><plist><dict><key>a</key></dict>";
        let err = parse_plist_xml(bad).expect_err("should reject");
        assert!(matches!(err, PlistParseError::Malformed));
    }

    #[test]
    fn rejects_missing_plist_root() {
        let bad = "<?xml version=\"1.0\"?><dict/>";
        let err = parse_plist_xml(bad).expect_err("should reject");
        assert!(matches!(err, PlistParseError::NoPlistRoot));
    }

    // Per-detector summary per sec 10 sub-commit invariant: a single
    // smoke that enumerates the catalog and asserts the documented
    // shape so future sub-commits adding HLT-050-iOS entries fail
    // loudly if the catalog drift checks lag.
    #[test]
    fn catalog_entries_match_documented_shape() {
        let entries = catalog();
        assert_eq!(
            entries.len(),
            2,
            "v1 ships HLT-045 (iOS half) + HLT-046 from mobile_ios.rs"
        );
        let hlt045 = entries
            .iter()
            .find(|e| e.hlt_rule_id == HLT_045_RULE_ID)
            .expect("HLT-045 entry present");
        assert_eq!(hlt045.category, "security");
        assert_eq!(hlt045.confidence, ConfidencePolicy::High);
        let hlt046 = entries
            .iter()
            .find(|e| e.hlt_rule_id == HLT_046_RULE_ID)
            .expect("HLT-046 entry present");
        assert_eq!(hlt046.category, "mobile-platform");
        assert_eq!(hlt046.confidence, ConfidencePolicy::Medium);
        assert_eq!(hlt046.lane, "mobile-fast");
    }
}
