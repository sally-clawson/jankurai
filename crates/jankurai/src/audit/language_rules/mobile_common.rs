//! Mobile surface detection shared by every `mobile_*.rs` rule module.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 6.1, every mobile
//! rule must gate execution through the canonical [`MobileSurface`] helper
//! exposed here — reading raw file paths or `package.json` directly for
//! gating outside this module is a review-blocking convention violation.
//!
//! This module is intentionally narrow: it answers the **single** question
//! "is this repository a mobile surface, and which top-level sub-root does
//! the mobile app live under?" once per audit run.
//!
//! Sub-commit 4a per plan sec 10. Bead jk-369.1 ships this scaffolding
//! plus the §B `surface_detection_table_driven` `#[cfg(test)]` matrix.
//! Detector modules (`mobile_rn.rs` / `mobile_ios.rs` / `mobile_android.rs`)
//! and their lane wiring land in subsequent beads.

use serde_json::Value as JsonValue;
use std::path::{Path, PathBuf};

use super::catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};
use crate::audit::finding_builder::{FindingBuilder, PointerFormat, RedactedEvidence};
use crate::audit::helpers::AuditContext;
use crate::audit::secret_patterns::{
    classify_prefix, SecretPatternId, ASSIGNMENT_KEYWORDS, HIGH_ENTROPY_PREFIXES,
};

/// Empirical, audit-time view of whether the repository (or its mobile
/// sub-root) ships a mobile surface.
///
/// Re-detected on every `jankurai audit` run; never read from the profile
/// (`agent/version.toml`). Per plan sec 6.1, the two systems may disagree
/// and `MobileSurface` always wins for audit-time gating.
///
/// Field doc-comments are normative — each predicate is pinned to a single
/// definition that the §B table tests treat as canonical. Re-interpreting
/// a field inside a downstream detector is a review-blocking violation;
/// add a new row to the table instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MobileSurface {
    /// Monorepo sub-root the surface predicates evaluate against, when
    /// resolved per the §6.1 three-step order. `None` means the predicates
    /// evaluated against the repo root.
    pub mobile_root: Option<PathBuf>,

    /// `ios/` directory exists OR Expo `app.json` declares
    /// `expo.ios.bundleIdentifier`. Capacitor, Cordova, and Expo-managed
    /// all qualify (sec 6.1).
    pub has_ios_target: bool,

    /// `android/` directory exists OR Expo `app.json` declares
    /// `expo.android.package` (sec 6.1).
    pub has_android_target: bool,

    /// `package.json` lists `react-native` as a direct dependency or
    /// devDependency. Plain `react` (web React) is **not** sufficient
    /// (sec 6.1) — avoids firing on web React projects.
    pub has_rn: bool,

    /// `app.json` with an `expo` block exists AND neither `ios/` nor
    /// `android/` is checked in (sec 6.1).
    pub has_expo_managed: bool,

    /// `app.json` with an `expo` block exists AND at least one of `ios/`
    /// or `android/` is checked in (sec 6.1).
    pub has_expo_bare: bool,

    /// Auto-detected multi-candidate set captured **only** when the §6.1
    /// auto-detect step (option 3) found two or more sub-root candidates
    /// and fell back to the repo root. Empty otherwise. Drives both the
    /// stderr advisory naming the candidates and the §B
    /// `monorepo_no_sub_root_configured_falls_back_to_root` row's
    /// assertion that the advisory fired.
    pub detected_candidates: Vec<PathBuf>,
}

/// Top-level directory names auto-detection ignores when scanning for
/// mobile sub-root candidates. Mirrors the §6.1 exclusion list
/// ("Common non-mobile top-level directories that must **never** match").
const NEVER_CANDIDATE_DIRS: &[&str] =
    &["node_modules", "target", "dist", "build", "docs", "scripts"];

/// Detect the mobile surface for `repo_root`, honouring an optional
/// CLI-supplied sub-root override (`--mobile-root`).
///
/// Three-step resolution per plan sec 6.1:
///
/// 1. **CLI flag** (`cli_mobile_root`): if `Some`, used verbatim, no
///    auto-detection. Wired through `AuditOptions::cli_mobile_root` from
///    the `--mobile-root <PATH>` clap flag on the `audit` subcommand
///    (jk-5oc.1); path validation (exists, is directory, lives under
///    `repo_root`) happens at CLI-parse time before construction.
/// 2. **Project config** (`jankurai-fixture.toml` `[mobile] root = ...`):
///    **omitted in v1** per epic-quality-pass pre-resolution — no config
///    consultation exists in `crates/jankurai/src/audit/mod.rs` to thread
///    a mobile root through. Documented in the commit message and the
///    bead notes.
/// 3. **Auto-detect**: scan top-level directories of `repo_root` (no
///    recursion). A directory `d` is a candidate iff any of:
///       - `<d>/package.json` exists and lists `react-native` in its
///         **top-level `dependencies`** map (devDependencies do **not**
///         qualify here — narrower than the `has_rn` predicate, per
///         sec 6.1 lines 717-721).
///       - `<d>/ios/` exists.
///       - `<d>/android/` exists.
///       - `<d>/app.json` exists and parses to JSON with a top-level
///         `expo` object.
///         Excluded: dot-prefixed directories and the `NEVER_CANDIDATE_DIRS`
///         list. Exactly-one candidate → use it; zero-or-multiple → fall
///         back to the repo root and emit a one-line stderr advisory.
pub fn detect_mobile_surface(repo_root: &Path, cli_mobile_root: Option<&Path>) -> MobileSurface {
    let mut surface = MobileSurface::default();

    // Step 1: explicit CLI override wins outright.
    let resolved_root: PathBuf = if let Some(p) = cli_mobile_root {
        let abs = if p.is_absolute() {
            p.to_path_buf()
        } else {
            repo_root.join(p)
        };
        surface.mobile_root = Some(p.to_path_buf());
        abs
    } else {
        // Step 2 (project config) is intentionally skipped per
        // epic-quality-pass pre-resolution — there is no project
        // config currently consulted by `audit/mod.rs`.
        //
        // Step 3: auto-detect candidates.
        let candidates = auto_detect_mobile_candidates(repo_root);
        match candidates.len() {
            1 => {
                let only = candidates.into_iter().next().expect("len == 1");
                let rel = only
                    .strip_prefix(repo_root)
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|_| only.clone());
                surface.mobile_root = Some(rel);
                only
            }
            0 => repo_root.to_path_buf(),
            _ => {
                // Multi-candidate fallback. Surface the rejected set on
                // `detected_candidates` and emit the one-line stderr
                // advisory per sec 6.1 lines 717-719.
                let rel_candidates: Vec<PathBuf> = candidates
                    .iter()
                    .map(|c| {
                        c.strip_prefix(repo_root)
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|_| c.clone())
                    })
                    .collect();
                eprintln!(
                    "warning: detected mobile candidates {:?} but no --mobile-root supplied; auditing repo root",
                    rel_candidates
                );
                surface.detected_candidates = rel_candidates;
                repo_root.to_path_buf()
            }
        }
    };

    populate_predicates(&mut surface, &resolved_root);
    surface
}

impl MobileSurface {
    /// True iff `path` is under one of the mobile-root prefixes
    /// (`ios/`, `android/`, plus, when `mobile_root` is configured,
    /// `<root>/ios/`, `<root>/android/`, `<root>/src/`, `<root>/app/`).
    ///
    /// Directory-prefix only — no import-graph traversal, no TS/JS
    /// parser. Per plan sec 6.1 lines 670-695, this is the **only**
    /// predicate that classifies paths for HLT-044/HLT-010
    /// non-doubling, and it is deliberately narrower than `has_rn` to
    /// keep the `mobile-fast` lane's static-scan property.
    ///
    /// When `mobile_root` is set, the **bare** sub-root prefix is
    /// deliberately excluded so files like `<root>/.env`,
    /// `<root>/babel.config.js`, `<root>/package.json` are still
    /// classified as repo-root paths and reachable by HLT-010
    /// secret-sprawl (sec 6.1 lines 745-755).
    pub fn is_mobile_path(&self, path: &Path) -> bool {
        let rel = normalize_path_str(path);
        if rel.is_empty() {
            return false;
        }

        // Base prefixes always count (repo-root layout).
        if has_dir_prefix(&rel, "ios") || has_dir_prefix(&rel, "android") {
            return true;
        }

        if let Some(root) = &self.mobile_root {
            let root_str = normalize_path_str(root);
            if root_str.is_empty() {
                return false;
            }
            // Only the named sub-directories — bare `<root>/...` (e.g.
            // `<root>/package.json`, `<root>/.env`) is intentionally
            // excluded.
            for sub in ["ios", "android", "src", "app"] {
                let needle = format!("{root_str}/{sub}");
                if has_dir_prefix(&rel, &needle) {
                    return true;
                }
            }
        }

        false
    }
}

/// Internal: populate `has_*` booleans from the resolved sub-root.
fn populate_predicates(surface: &mut MobileSurface, root: &Path) {
    let ios_dir = root.join("ios").is_dir();
    let android_dir = root.join("android").is_dir();
    let app_json_path = root.join("app.json");
    let app_json = read_json(&app_json_path);

    let (expo_obj, expo_ios_bundle, expo_android_pkg) = match app_json.as_ref() {
        Some(JsonValue::Object(map)) => {
            let expo = map.get("expo");
            let ios_bundle = expo
                .and_then(|e| e.get("ios"))
                .and_then(|i| i.get("bundleIdentifier"))
                .and_then(|v| v.as_str())
                .is_some();
            let android_pkg = expo
                .and_then(|e| e.get("android"))
                .and_then(|a| a.get("package"))
                .and_then(|v| v.as_str())
                .is_some();
            (expo.is_some(), ios_bundle, android_pkg)
        }
        _ => (false, false, false),
    };

    surface.has_ios_target = ios_dir || expo_ios_bundle;
    surface.has_android_target = android_dir || expo_android_pkg;
    surface.has_rn = package_json_has_react_native(&root.join("package.json"));
    surface.has_expo_managed = expo_obj && !ios_dir && !android_dir;
    surface.has_expo_bare = expo_obj && (ios_dir || android_dir);
}

/// Internal: scan `repo_root` for mobile sub-root candidates per the
/// §6.1 predicate. Scan depth is bounded to two levels: first every
/// non-excluded top-level directory `<repo>/<d>`, then — when `<d>` is
/// not itself a candidate — every non-excluded subdirectory
/// `<repo>/<d>/<e>` (the standard monorepo workspace shape, e.g.
/// `apps/mobile`, `packages/mobile-rn-bridge`). This matches the §B
/// fixtures, which expect `apps/mobile` and `packages/mobile-rn-bridge`
/// to be enumerated as candidates even though they live one level below
/// the repo root. Deeper recursion is intentionally skipped — the
/// `mobile-fast` lane's static-scan property forbids unbounded walks.
fn auto_detect_mobile_candidates(repo_root: &Path) -> Vec<PathBuf> {
    let top_level = list_candidate_dirs(repo_root);
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in top_level {
        if is_mobile_sub_root_candidate(&dir) {
            out.push(dir);
            continue;
        }
        // Workspace-parent shape (`apps/`, `packages/`, etc.): descend
        // one more level and apply the same candidate predicate.
        for child in list_candidate_dirs(&dir) {
            if is_mobile_sub_root_candidate(&child) {
                out.push(child);
            }
        }
    }
    out
}

/// Internal: deterministic list of `path`'s direct subdirectories,
/// stripped of dot-prefixed names and `NEVER_CANDIDATE_DIRS`. Sorted
/// alphabetically so the stderr advisory ordering and the §B fallback
/// row's `advisory_candidates` assertion are stable across platforms.
fn list_candidate_dirs(path: &Path) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(path) {
        Ok(it) => it,
        Err(_) => return Vec::new(),
    };
    let mut named: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = match p.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };
        if name.starts_with('.') {
            continue;
        }
        if NEVER_CANDIDATE_DIRS.iter().any(|excl| *excl == name) {
            continue;
        }
        named.push((name, p));
    }
    named.sort_by(|a, b| a.0.cmp(&b.0));
    named.into_iter().map(|(_, p)| p).collect()
}

/// Internal: returns `true` iff `dir` satisfies the §6.1 sub-root
/// candidate predicate. Note that `package.json` here checks
/// **top-level `dependencies`** only — devDependencies do not qualify,
/// narrower than `has_rn`.
fn is_mobile_sub_root_candidate(dir: &Path) -> bool {
    if dir.join("ios").is_dir() {
        return true;
    }
    if dir.join("android").is_dir() {
        return true;
    }
    if let Some(JsonValue::Object(map)) = read_json(&dir.join("app.json")) {
        if map.get("expo").is_some() {
            return true;
        }
    }
    let pkg = dir.join("package.json");
    if let Some(JsonValue::Object(map)) = read_json(&pkg) {
        if let Some(JsonValue::Object(deps)) = map.get("dependencies") {
            if deps.contains_key("react-native") {
                return true;
            }
        }
    }
    false
}

/// Internal: `package.json` lists `react-native` in `dependencies` or
/// `devDependencies` (`has_rn` predicate — sec 6.1 line 784).
fn package_json_has_react_native(path: &Path) -> bool {
    let Some(JsonValue::Object(map)) = read_json(path) else {
        return false;
    };
    for key in ["dependencies", "devDependencies"] {
        if let Some(JsonValue::Object(deps)) = map.get(key) {
            if deps.contains_key("react-native") {
                return true;
            }
        }
    }
    false
}

fn read_json(path: &Path) -> Option<JsonValue> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Internal: convert a `&Path` to a forward-slash relative string for
/// prefix checks. Both `\\` and `/` are normalised so `is_mobile_path`
/// behaves identically on Windows and POSIX.
fn normalize_path_str(path: &Path) -> String {
    let raw = path.to_string_lossy().to_string();
    let s = raw.replace('\\', "/");
    s.trim_start_matches("./")
        .trim_start_matches('/')
        .to_string()
}

/// Internal: `path_str` is `<needle>` itself or has `<needle>/` as a
/// directory-prefix. Avoids matching `iosx/...` against `ios/`.
fn has_dir_prefix(path_str: &str, needle: &str) -> bool {
    if path_str == needle {
        return true;
    }
    let with_sep = format!("{needle}/");
    path_str.starts_with(&with_sep)
}

// ---- HLT-044-MOBILE-SECRETS detector --------------------------------------
//
// Per `docs/decisions/mobile_app_support_plan.md` sec 10 sub-commit 4b +
// sec 6.1 lines 670-672. Reuses HLT-010 secret-pattern matchers from
// `crate::audit::secret_patterns`. Gates through `MobileSurface`
// (required-field: `has_rn OR has_ios_target OR has_android_target`).
//
// Path classification:
//
// - **Mobile path** (`MobileSurface::is_mobile_path(p) == true`): the
//   canonical "non-doubling" location. HLT-044 emits, HLT-010 is suppressed
//   in `crate::audit::mod` (only for the high-entropy-prefix branch — the
//   non-secret-pattern assignment/JWT branches still fire HLT-010 to anchor
//   sec 6.6 §C part 3).
//
// - **RN source non-prefix** (`has_rn == true` AND extension is `.ts/.tsx
//   /.js/.jsx` AND path is *not* under `is_mobile_path`): HLT-044 still
//   emits with the `evidence_kind: rn-source-non-prefix` label per sec 6.1
//   lines 670-692. HLT-010 also fires on the same line — the two rules
//   intentionally double here because they cite genuinely different
//   concerns (RN-side secret leak vs. cross-cutting secret-sprawl).
//
// Path-exclusion rules (mirrors `scan::secret_hits`): skip generated files,
// `docs/`, `paper/`, `reference/`, `tips/`, `crates/jankurai/` (the auditor's
// own source).

const HLT_044_RULE_ID: &str = "HLT-044-MOBILE-SECRETS";
const HLT_045_RULE_ID: &str = "HLT-045-MOBILE-PERMISSIONS";
const HLT_049_RULE_ID: &str = "HLT-049-MOBILE-BUNDLE-SIZE";

const MOBILE_COMMON_RULES: &[LanguageRule] = &[
    LanguageRule {
        id: "mobile.secrets.bundle-credential",
        language: Language::Rust,
        hlt_rule_id: HLT_044_RULE_ID,
        severity: "critical",
        category: "security",
        lane: "fast",
        confidence: ConfidencePolicy::High,
        // Matcher is descriptive only — the detector body in `findings()` runs
        // a bespoke scan against the `secret_patterns` table, the Matcher enum
        // is too coarse to encode the full HLT-010 pattern family. Catalog
        // tests (`mobile_catalog_entries_reference_stable_hlt_rules`) only
        // require the entry to exist with the canonical `hlt_rule_id`.
        matcher: Matcher::NoActiveDetectors,
        proof_window: ProofWindow::None,
        problem: "mobile bundle or asset carries secret-like material",
        fix: "remove the credential, rotate the secret, and replace it with a config reference or test fixture that cannot be used as a live credential",
    },
    LanguageRule {
        id: "mobile.bundle-size.regression",
        language: Language::Rust,
        hlt_rule_id: HLT_049_RULE_ID,
        severity: "medium",
        category: "mobile-perf",
        lane: "mobile-bundle",
        confidence: ConfidencePolicy::High,
        // Matcher is descriptive — HLT-049 is a static-file comparison rule
        // (`agent/baselines/main.bundle-size.<platform>.json` vs the
        // current-measurement file). The Matcher enum cannot encode JSON
        // numeric inequality; the real scan lives in
        // `hlt049_bundle_size_findings()`.
        matcher: Matcher::NoActiveDetectors,
        proof_window: ProofWindow::None,
        problem: "mobile bundle size exceeds the recorded baseline",
        fix: "investigate the modules that grew (top_modules in the captured-bundle JSON), trim or split heavy dependencies, or — once reviewed — ratchet the baseline to the new size",
    },
];

/// `mobile_common.rs` catalog entries. Per sec 10.1 the union of
/// `hlt_rule_id` across every `mobile_*.rs::catalog()` slice equals
/// `REGISTERED_MOBILE_IDS` exactly; the integration test
/// `mobile_catalog_entries_reference_stable_hlt_rules` pins that contract.
pub fn catalog() -> &'static [LanguageRule] {
    MOBILE_COMMON_RULES
}

/// HLT-044-MOBILE-SECRETS detector entrypoint.
///
/// Per sec 6.1 lines 658-695, gates on `MobileSurface` and classifies each
/// secret-pattern hit by `is_mobile_path` / `rn-source-non-prefix`. Returns
/// one [`LanguageFinding`] per surviving hit with the `§7.1`-redacted
/// evidence shape produced by [`FindingBuilder::evidence_redacted`].
///
/// Per sec 6.8 + R7-2, after each candidate is produced the detector
/// consults `agent/mobile-allowlist.toml` and suppresses hits whose
/// `rule_id` and `path_glob` match an honored entry. Per-entry counters,
/// emitted-vs-suppressed accounting, and the four allowlist governance
/// modes (overdue / unknown-owner / malformed / overbroad) are evaluated
/// against the surviving population and emitted as additional
/// `LanguageFinding`s tagged with `mode: allowlist-*` evidence labels.
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    if !mobile_surface_satisfies_hlt044_gate(&surface) {
        return Vec::new();
    }
    let allowlist = load_mobile_allowlist(&ctx.root);
    let mut out = Vec::new();
    // Per-entry suppression counters, keyed by the entry's index in
    // `allowlist.entries`. Used by the overbroad-mode "per-entry count
    // >= 10" sub-condition.
    let mut entry_suppression_counts: Vec<usize> = vec![0; allowlist.entries.len()];
    let mut hlt044_emitted: usize = 0;
    let mut hlt044_suppressed: usize = 0;
    'outer: for file in &ctx.all_files {
        if !file_is_eligible_for_hlt044(&file.rel_path, file.is_generated) {
            continue;
        }
        let path = Path::new(&file.rel_path);
        let is_mobile = surface.is_mobile_path(path);
        let rn_source = surface.has_rn && is_rn_source_extension(&file.rel_path);
        if !is_mobile && !rn_source {
            continue;
        }
        for (idx, line) in file.text.lines().enumerate() {
            if super::common::nearby_allow(&file.text, idx + 1, HLT_044_RULE_ID)
                || super::common::nearby_allow(&file.text, idx + 1, "HLT-010-SECRET-SPRAWL")
            {
                continue;
            }
            // Mobile-paths fire on any HLT-010 secret-pattern (incl.
            // assignment-keyword branch). RN-source-non-prefix only fires on
            // strong-token / JWT — the assignment-keyword branch would
            // double-fire with HLT-010 on every plain `password = "…"` in a
            // generic RN screen, drowning the signal.
            let classification = classify_secret_pattern_hit(line, is_mobile);
            let Some((pattern_id, byte_range)) = classification else {
                continue;
            };

            // Per sec 6.8 + R7-2: consult agent/mobile-allowlist.toml. A
            // candidate is suppressed iff there is an honored entry
            // whose rule_id is HLT-044-MOBILE-SECRETS and whose path_glob
            // matches the candidate's path. Malformed entries are not
            // honored (their `honored == false` flag is set during
            // load_mobile_allowlist).
            if let Some(matched_idx) =
                first_matching_allowlist_entry(&allowlist, HLT_044_RULE_ID, &file.rel_path)
            {
                entry_suppression_counts[matched_idx] =
                    entry_suppression_counts[matched_idx].saturating_add(1);
                hlt044_suppressed = hlt044_suppressed.saturating_add(1);
                continue;
            }

            let evidence_label = if is_mobile {
                None
            } else {
                Some("rn-source-non-prefix")
            };
            let mut evidence = FindingBuilder::evidence_redacted(RedactedEvidence::Secret {
                path,
                byte_range,
                pattern_id: pattern_id.as_str(),
            })
            .expect("Secret evidence shape always validates");
            if let Some(label) = evidence_label {
                evidence.push(format!("evidence_kind: {label}"));
            }
            // The line text is intentionally **not** copied into the
            // finding's `text` / `problem` fields — those would leak the
            // matched secret into the audit artifact. Sec 7.1 redaction
            // contract: keep the pattern-id and byte range, drop the
            // substring. `LanguageFinding::text` becomes a constant
            // descriptor, mirroring HLT-044's BAD_MOBILE.md remediation
            // line so the value carries reviewer signal without copying
            // the credential.
            let redacted_text = format!(
                "secret-like material redacted from line {} (see evidence pattern id)",
                idx + 1
            );
            out.push(LanguageFinding::new(
                HLT_044_RULE_ID,
                "secret-like material",
                file.rel_path.clone(),
                Some(idx + 1),
                redacted_text.clone(),
                redacted_text,
                "client-side secret exposure ships the credential to every install — rotate the secret and remove the literal before audit",
                "remove the credential, rotate the secret, and replace it with a config reference or test fixture that cannot be used as a live credential",
                evidence,
            ));
            hlt044_emitted = hlt044_emitted.saturating_add(1);
            if out.len() >= 20 {
                break 'outer;
            }
        }
    }

    // Emit governance-mode findings per sec 6.8 + R7-2. These ride on
    // the HLT-044 rule_id (the catalog entry already exists) and carry
    // `mode: allowlist-*` evidence labels plus a documented
    // `severity: ...` / `hardness: ...` label so adopters can route
    // each mode according to the §6.8 severity table even though the
    // underlying rules.rs RuleSpec pins severity at `critical`.
    out.extend(allowlist_governance_findings(
        &allowlist,
        &surface,
        &entry_suppression_counts,
        hlt044_emitted,
        hlt044_suppressed,
    ));
    // HLT-049-MOBILE-BUNDLE-SIZE per sec 6.5. Independent gate from the
    // HLT-044 detector body above; HLT-049 uses its own required-field
    // (`has_rn` AND matching baseline's `not_applicable == false`) and
    // skip-silent behavior, so it does not piggy-back on the HLT-044
    // surface-gate short-circuit at the top of this function.
    //
    // `--current-bundle-size <PATH>` overrides per sec 6.5 are threaded
    // through `AuditContext::current_bundle_size`; an empty map keeps
    // the default-path fallback semantics intact.
    out.extend(hlt049_bundle_size_findings(
        &ctx.root,
        &surface,
        &ctx.current_bundle_size,
    ));
    out
}

/// Per sec 6.8 "Three finding modes" + "Overbroad entry / aggregate
/// over-use" sub-section. Emits one `LanguageFinding` per applicable
/// mode. Severity / hardness for each mode are documented in evidence
/// labels (the underlying `RuleSpec` pins `severity: "critical"` for
/// HLT-044 because the rule itself is a security hard-block; the
/// per-mode severity table is recorded in evidence labels so adopters
/// can dashboard-route each mode without the rules.rs catalog growing
/// per-mode entries).
fn allowlist_governance_findings(
    allowlist: &MobileAllowlist,
    surface: &MobileSurface,
    entry_suppression_counts: &[usize],
    hlt044_emitted: usize,
    hlt044_suppressed: usize,
) -> Vec<LanguageFinding> {
    let mut out = Vec::new();
    let allowlist_path_str = MOBILE_ALLOWLIST_PATH.to_string();

    // Mode: allowlist-malformed (sec 6.8: severity high, hardness hard,
    // malformed entries are NOT honored).
    //
    // Per R7-2 per-rule aggregation, malformed findings are emitted under
    // the rule_id of the offending entry when known. An HLT-047 entry
    // whose path_glob contains `**` (R6-8 tight-glob constraint) emits
    // its malformed finding under HLT-047 so the rule-scoped invariant
    // ("HLT-047 emits its own allowlist findings") is preserved. Entries
    // with no rule_id (unparseable table) and top-level TOML parse
    // errors fall back to HLT-044 per sec 6.8 line 2342 ("whichever
    // rule was first attempting consultation").
    for malformed in &allowlist.malformed {
        let entry_label = malformed
            .entry_index
            .map(|i| format!("entry index {i}"))
            .unwrap_or_else(|| "entry".into());
        let owning_rule_id: &'static str = malformed
            .entry_index
            .and_then(|idx| allowlist.entries.get(idx))
            .map(|e| e.rule_id.as_str())
            .and_then(|rid| match rid {
                "HLT-044-MOBILE-SECRETS" => Some(HLT_044_RULE_ID),
                "HLT-047-MOBILE-STORAGE" => Some(HLT_047_RULE_ID),
                _ => None,
            })
            .unwrap_or(HLT_044_RULE_ID);
        let evidence = vec![
            "mode: allowlist-malformed".to_string(),
            "severity: high".to_string(),
            "hardness: hard".to_string(),
            format!("reason: {}", malformed.reason),
            format!("location: {entry_label}"),
            format!("rule_id: {owning_rule_id}"),
        ];
        out.push(LanguageFinding::new(
            owning_rule_id,
            "allowlist-malformed",
            allowlist_path_str.clone(),
            None,
            format!("mobile-allowlist {entry_label}: {}", malformed.reason),
            format!(
                "mobile-allowlist entry is malformed and is not honored ({})",
                malformed.reason
            ),
            "malformed allowlist entries do not suppress findings — fix the stanza per schemas/mobile-allowlist.schema.json",
            "fix the stanza per schemas/mobile-allowlist.schema.json (add the missing required field or correct the rule_id enum value)",
            evidence,
        ));
    }

    // Modes per honored entry: allowlist-overdue, allowlist-unknown-owner.
    let owner_map_owners = load_owner_map_owner_set(&allowlist.root);
    let today = current_iso_date();
    for (idx, entry) in allowlist.entries.iter().enumerate() {
        if !entry.honored {
            continue;
        }
        // Overdue: expires in the past (lexicographic comparison works
        // for `YYYY-MM-DD`).
        if let Some(expires) = &entry.expires {
            if expires.as_str() < today.as_str() {
                let evidence = vec![
                    "mode: allowlist-overdue".to_string(),
                    "severity: low".to_string(),
                    "hardness: soft".to_string(),
                    format!("entry_index: {idx}"),
                    format!("rule_id: {}", entry.rule_id),
                    format!("expires: {expires}"),
                ];
                out.push(LanguageFinding::new(
                    HLT_044_RULE_ID,
                    "allowlist-overdue",
                    allowlist_path_str.clone(),
                    None,
                    format!(
                        "mobile-allowlist entry index {idx} expires={expires} is in the past"
                    ),
                    format!(
                        "mobile-allowlist entry index {idx} expires={expires} is overdue"
                    ),
                    "overdue allowlist entries are a maintenance prompt — update `expires` to a near-future date and reconfirm the justification, or remove the entry",
                    "update `expires` to a near-future date (typically +6 to +12 months) or remove the entry",
                    evidence,
                ));
            }
        }
        // Unknown-owner: owner not present in agent/owner-map.json's
        // distinct value set.
        if let Some(owner_set) = &owner_map_owners {
            if !owner_set.contains(&entry.owner) {
                let evidence = vec![
                    "mode: allowlist-unknown-owner".to_string(),
                    "severity: medium".to_string(),
                    "hardness: soft".to_string(),
                    format!("entry_index: {idx}"),
                    format!("owner: {}", entry.owner),
                ];
                out.push(LanguageFinding::new(
                    HLT_044_RULE_ID,
                    "allowlist-unknown-owner",
                    allowlist_path_str.clone(),
                    None,
                    format!(
                        "mobile-allowlist entry index {idx} owner={} is not in owner-map",
                        entry.owner
                    ),
                    format!(
                        "mobile-allowlist entry index {idx} owner is not in agent/owner-map.json"
                    ),
                    "unknown owners close the bypass where an invented owner string self-approves an allowlist entry — add the team to owner-map.json or use an existing owner ID",
                    "add the owner to agent/owner-map.json or change the entry's owner field to an existing owner",
                    evidence,
                ));
            }
        }
    }

    // Mode: allowlist-overbroad (per-rule R7-2). Evaluated per rule_id.
    // For v1 we evaluate against HLT-044 only — HLT-047 is not yet
    // wired through this detector (HLT-047 lands in a later sub-commit
    // and its no-`**` schema constraint already prevents the glob-depth
    // condition).
    out.extend(emit_overbroad_for_rule(
        allowlist,
        surface,
        entry_suppression_counts,
        HLT_044_RULE_ID,
        hlt044_emitted,
        hlt044_suppressed,
    ));

    out
}

/// Emit zero or more `allowlist-overbroad` findings for a single rule.
/// The three sub-conditions evaluate independently; each is emitted as
/// a distinct finding so adopters can see which sub-condition tripped
/// (per the sec 6.8 evidence `trigger:...` requirement).
fn emit_overbroad_for_rule(
    allowlist: &MobileAllowlist,
    surface: &MobileSurface,
    entry_suppression_counts: &[usize],
    rule_id: &'static str,
    emitted: usize,
    suppressed: usize,
) -> Vec<LanguageFinding> {
    let mut out = Vec::new();
    let allowlist_path_str = MOBILE_ALLOWLIST_PATH.to_string();
    let mobile_root_str = surface
        .mobile_root
        .as_ref()
        .map(|p| normalize_path_str(p))
        .unwrap_or_default();

    // Sub-condition (1): per-entry suppression count >= 10.
    // Sub-condition (2): glob-depth ** at depth <= 2 below mobile root.
    //
    // Per R7-2 (sec 6.8 lines 2317-2328), HLT-047 cannot fire the
    // glob-depth sub-condition because the R6-8 tight-glob constraint
    // already rejects `**` for HLT-047 entries at load time. We still
    // pass HLT-047 through this routine for the per-entry-count and
    // cumulative-ratio sub-conditions; the glob-depth branch is
    // short-circuited below.
    let glob_depth_applicable = rule_id != HLT_047_RULE_ID;
    for (idx, entry) in allowlist.entries.iter().enumerate() {
        if !entry.honored || entry.rule_id != rule_id {
            continue;
        }
        let count = *entry_suppression_counts.get(idx).unwrap_or(&0);
        if count >= 10 {
            let evidence = vec![
                "mode: allowlist-overbroad".to_string(),
                "trigger: per-entry-count".to_string(),
                "severity: medium".to_string(),
                "hardness: soft".to_string(),
                format!("entry_index: {idx}"),
                format!("rule_id: {rule_id}"),
                format!("count: {count}"),
            ];
            out.push(LanguageFinding::new(
                rule_id,
                "allowlist-overbroad",
                allowlist_path_str.clone(),
                None,
                format!(
                    "mobile-allowlist entry index {idx} suppressed {count} {rule_id} candidates (per-entry count >= 10)"
                ),
                format!(
                    "mobile-allowlist entry index {idx} suppressed {count} candidates — per-entry threshold is 10"
                ),
                "narrow the path_glob, split into per-directory entries, or migrate the underlying fixtures to a less secret-shaped form",
                "narrow the path_glob or split into per-directory entries",
                evidence,
            ));
        }
        if glob_depth_applicable && entry_glob_depth_overbroad(&entry.path_glob, &mobile_root_str) {
            let evidence = vec![
                "mode: allowlist-overbroad".to_string(),
                "trigger: glob-depth".to_string(),
                "severity: medium".to_string(),
                "hardness: soft".to_string(),
                format!("entry_index: {idx}"),
                format!("rule_id: {rule_id}"),
                format!("path_glob: {}", entry.path_glob),
            ];
            out.push(LanguageFinding::new(
                rule_id,
                "allowlist-overbroad",
                allowlist_path_str.clone(),
                None,
                format!(
                    "mobile-allowlist entry index {idx} path_glob `{}` contains `**` at depth <= 2 below mobile root",
                    entry.path_glob
                ),
                format!(
                    "mobile-allowlist entry index {idx} path_glob is too broad (** at depth <= 2 below mobile root)"
                ),
                "narrow the glob (e.g. apps/mobile/src/legacy/** instead of apps/mobile/**) or split into per-directory entries",
                "narrow the glob below depth 2 of the mobile root or split into per-directory entries",
                evidence,
            ));
        }
    }

    // Sub-condition (3): cumulative suppression ratio > 0.5 with
    // zero-candidate divide-by-zero guard. `suppressed + emitted == 0`
    // → does NOT fire (sec 6.8 lines 2395-2399). Strict inequality at
    // 0.5: the boundary case ratio == 0.5 does NOT fire.
    let total_candidates = suppressed + emitted;
    if total_candidates > 0 {
        let ratio = (suppressed as f64) / (total_candidates as f64);
        // Strict inequality per sec 6.8 lines 2389-2392.
        if ratio > 0.5 {
            // Only emit a cumulative-ratio finding if at least one
            // honored entry exists for this rule — without an entry,
            // there is nothing for the operator to narrow.
            let has_honored_entry_for_rule = allowlist
                .entries
                .iter()
                .any(|e| e.honored && e.rule_id == rule_id);
            if has_honored_entry_for_rule {
                let pct = (ratio * 100.0).round() as i64;
                let evidence = vec![
                    "mode: allowlist-overbroad".to_string(),
                    "trigger: cumulative-ratio".to_string(),
                    "severity: medium".to_string(),
                    "hardness: soft".to_string(),
                    format!("rule_id: {rule_id}"),
                    format!("ratio: {pct}%"),
                    format!("suppressed: {suppressed}"),
                    format!("emitted: {emitted}"),
                ];
                out.push(LanguageFinding::new(
                    rule_id,
                    "allowlist-overbroad",
                    allowlist_path_str.clone(),
                    None,
                    format!(
                        "mobile-allowlist cumulative suppression ratio {pct}% exceeds the 50% threshold for {rule_id}"
                    ),
                    format!(
                        "mobile-allowlist cumulative suppression ratio {pct}% > 50% for {rule_id}"
                    ),
                    "narrow the allowlist or migrate the underlying fixtures so the ratio of suppressed-to-emitted falls below 50%",
                    "narrow the allowlist (or split into per-directory entries) so cumulative suppression ratio is at most 50%",
                    evidence,
                ));
            }
        }
    }
    out
}

/// Per sec 6.8 lines 2381-2388: `path_glob` contains `**` at depth
/// `<= 2` below the mobile root.
///
/// "Depth" is the count of `/`-separated segments preceding the first
/// `**` segment IN THE FULL GLOB (the `mobile_root` parameter is
/// accepted for forward-compatibility with future per-rule depth
/// adjustments, but the §6.8 examples pin the contract as the
/// absolute count in the glob string). Examples:
/// - `**` → preceding 0 segments → fires.
/// - `apps/**` → preceding 1 segment → fires.
/// - `apps/mobile/**` → preceding 2 segments → fires.
/// - `apps/mobile/__tests__/**` → preceding 3 segments → does NOT fire.
/// - `apps/mobile/src/legacy/**` → preceding 4 segments → does NOT fire.
fn entry_glob_depth_overbroad(path_glob: &str, _mobile_root: &str) -> bool {
    let glob = path_glob.trim_start_matches('/');
    // Find the first `**` segment and count preceding `/`-separated
    // segments.
    let mut depth = 0usize;
    for segment in glob.split('/') {
        if segment == "**" {
            return depth <= 2;
        }
        if segment.contains("**") {
            // A `**` appearing inside a longer segment (e.g.
            // `a**b`) is treated as a `**` for the depth check —
            // conservative and matches the gitignore-glob reading.
            return depth <= 2;
        }
        depth = depth.saturating_add(1);
    }
    false
}

// ---- mobile-permissions.toml parsing (HLT-045) ----------------------------
//
// Per `docs/decisions/mobile_app_support_plan.md` sec 6.3, every manifest-
// declared mobile permission must be paired with a `[[permission]]` stanza
// in `agent/mobile-permissions.toml`. Bead jk-369.7 (4.3a) landed the
// **missing-justification mode only**. Bead jk-blv (4.3b) extends this
// loader with `expires` and `owner` parsing per stanza and adds the
// three governance modes (overdue / unknown-owner / owner-map-absent).
//
// Modes overdue + unknown-owner ride on the same `HLT-045-MOBILE-PERMISSIONS`
// rule_id and carry mode-specific `severity`/`hardness` evidence labels.
// The owner-map-absent advisory is a single deduplicated finding emitted
// at most once per audit run when `agent/owner-map.json` is missing.

const MOBILE_PERMISSIONS_PATH: &str = "agent/mobile-permissions.toml";

/// A single `[[permission]]` stanza row loaded from
/// `agent/mobile-permissions.toml`. Used by the 4.3b governance modes
/// (overdue / unknown-owner) — the existing 4.3a `has_*_stanza`
/// predicates index into a flattened key list and don't need the row.
#[derive(Debug, Clone)]
pub(crate) struct PermissionStanza {
    pub(crate) platform: String,
    pub(crate) key: String,
    pub(crate) owner: String,
    pub(crate) expires: Option<String>,
    /// Zero-based stanza index for citation in evidence (`stanza_index`).
    pub(crate) index: usize,
}

/// Loaded view of `agent/mobile-permissions.toml`. Bead jk-369.7 (4.3a)
/// shipped the per-platform `has_*_stanza` lookups for the
/// missing-justification mode. Bead jk-blv (4.3b) added the full stanza
/// view (`stanzas`) used by the overdue and unknown-owner governance
/// modes.
#[derive(Debug, Clone, Default)]
pub struct MobilePermissions {
    ios_keys: Vec<String>,
    android_keys: Vec<String>,
    expo_keys: Vec<String>,
    stanzas: Vec<PermissionStanza>,
}

impl MobilePermissions {
    /// Load `agent/mobile-permissions.toml` from `root`. Absent file or
    /// parse errors yield an empty struct — every declared permission
    /// will then count as missing-justification, which mirrors the §6.3
    /// fail-closed semantics.
    pub fn load(root: &Path) -> Self {
        let path = root.join(MOBILE_PERMISSIONS_PATH);
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(_) => return Self::default(),
        };
        let value: toml::Value = match toml::from_str(&text) {
            Ok(v) => v,
            Err(_) => return Self::default(),
        };
        let mut ios_keys = Vec::new();
        let mut android_keys = Vec::new();
        let mut expo_keys = Vec::new();
        let mut stanzas = Vec::new();
        let entries = value
            .as_table()
            .and_then(|t| t.get("permission"))
            .and_then(|p| p.as_array());
        if let Some(arr) = entries {
            for (idx, entry) in arr.iter().enumerate() {
                let Some(table) = entry.as_table() else {
                    continue;
                };
                let platform = table
                    .get("platform")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let key = match table.get("key").and_then(|v| v.as_str()) {
                    Some(k) => k.to_string(),
                    None => continue,
                };
                match platform.as_str() {
                    "ios" => ios_keys.push(key.clone()),
                    "android" => android_keys.push(key.clone()),
                    "expo" => expo_keys.push(key.clone()),
                    _ => {}
                }
                let owner = table
                    .get("owner")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let expires = table
                    .get("expires")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                stanzas.push(PermissionStanza {
                    platform,
                    key,
                    owner,
                    expires,
                    index: idx,
                });
            }
        }
        Self {
            ios_keys,
            android_keys,
            expo_keys,
            stanzas,
        }
    }

    /// True iff a `[[permission]]` stanza exists with `platform = "ios"`
    /// and `key == <key>`.
    pub fn has_ios_stanza(&self, key: &str) -> bool {
        self.ios_keys.iter().any(|k| k == key)
    }

    /// True iff a `[[permission]]` stanza exists with `platform =
    /// "android"` and `key == <key>`.
    pub fn has_android_stanza(&self, key: &str) -> bool {
        self.android_keys.iter().any(|k| k == key)
    }

    /// True iff a `[[permission]]` stanza exists with `platform = "expo"`
    /// and `key == <key>`.
    pub fn has_expo_stanza(&self, key: &str) -> bool {
        self.expo_keys.iter().any(|k| k == key)
    }

    /// Iterate honored `[[permission]]` stanzas (in file order). Used by
    /// the 4.3b governance modes; the 4.3a missing-justification mode
    /// uses the flattened `has_*_stanza` predicates instead.
    pub(crate) fn stanzas(&self) -> &[PermissionStanza] {
        &self.stanzas
    }
}

/// Map a `[[permission]]` stanza's `platform` enum value to the
/// `mobile_platform` evidence label that the §6.6 §C mapping pins for
/// HLT-045 findings:
///
/// - `platform = "ios"` ⇒ `mobile_platform: ios`
/// - `platform = "android"` ⇒ `mobile_platform: android`
/// - `platform = "expo"` ⇒ `mobile_platform: cross`
///
/// Unknown platforms fall back to `"unknown"` rather than panicking so
/// a malformed stanza doesn't crash the audit run.
fn mobile_platform_for_stanza_platform(platform: &str) -> &'static str {
    match platform {
        "ios" => "ios",
        "android" => "android",
        "expo" => "cross",
        _ => "unknown",
    }
}

/// Emit HLT-045 governance findings per `mobile_app_support_plan.md`
/// sec 6.3 (bead jk-blv — 4.3b). Three modes ride on the canonical
/// `HLT-045-MOBILE-PERMISSIONS` rule_id and gate independently on the
/// mobile surface predicate (`has_ios_target || has_android_target ||
/// has_expo_managed || has_expo_bare`):
///
/// 1. **overdue-expires** (`severity: low`, `hardness: soft`) — fires
///    per stanza when `expires` is in the past (lexicographic
///    `YYYY-MM-DD` comparison vs today's UTC date).
/// 2. **unknown-owner** (`severity: medium`, `hardness: soft`) — fires
///    per stanza when `owner` is not present in
///    `agent/owner-map.json`'s `owners` value set. Skipped silently
///    when the owner-map file is absent.
/// 3. **owner-map-absent** (`severity: medium`, `hardness: soft`) —
///    fires **at most once per audit run** when
///    `agent/owner-map.json` does not exist. Cites the missing file
///    path. Does NOT replace HLT-003-OWNERLESS-PATH — both fire on
///    the absent-owner-map fixture per §6.3 composition note.
///
/// Per-mode severity/hardness is recorded in evidence labels
/// (`severity: <doc>` / `hardness: <doc>`) since the underlying
/// rules.rs `RuleSpec` pins severity at `high` for the
/// missing-justification floor.
pub fn permission_governance_findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    let mobile_present = surface.has_ios_target
        || surface.has_android_target
        || surface.has_expo_managed
        || surface.has_expo_bare;
    if !mobile_present {
        return Vec::new();
    }
    let permissions_path = ctx.root.join(MOBILE_PERMISSIONS_PATH);
    let permissions_file_present = permissions_path.exists();
    let permissions = MobilePermissions::load(&ctx.root);
    let owner_map = load_owner_map_owner_set(&ctx.root);
    let today = current_iso_date();
    let permissions_path_str = MOBILE_PERMISSIONS_PATH.to_string();
    let mut out = Vec::new();

    // Mode 3: owner-map-absent advisory. Fires at most once per audit
    // run when agent/owner-map.json is missing AND there is a
    // mobile-permissions.toml file present (the advisory targets the
    // unknown-owner bypass-mitigation, which only matters when the
    // operator is actually using the permission stanza workflow — a
    // fresh adopter with neither file gets the missing-justification
    // signal and HLT-003 as the primary setup-gap signal). Emitted up
    // front so the unknown-owner mode below can short-circuit cleanly
    // when the file is absent (the advisory is the canonical signal in
    // that case).
    if owner_map.is_none() && permissions_file_present {
        let evidence = vec![
            "mode: owner-map-absent".to_string(),
            "severity: medium".to_string(),
            "hardness: soft".to_string(),
            "file: agent/owner-map.json".to_string(),
        ];
        out.push(LanguageFinding::new(
            HLT_045_RULE_ID,
            "permission-owner-map-absent",
            "agent/owner-map.json".to_string(),
            None,
            "agent/owner-map.json is missing — HLT-045 unknown-owner bypass mitigation is disabled".to_string(),
            "agent/owner-map.json is missing — HLT-045 unknown-owner bypass mitigation is disabled".to_string(),
            "the v1 unknown-owner bypass mitigation requires agent/owner-map.json to enumerate the legitimate team set; without it any `owner` value in mobile-permissions.toml self-approves the stanza",
            "create agent/owner-map.json and populate the `owners` object with the routing teams per the §6.4 convention",
            evidence,
        ));
    }

    for stanza in permissions.stanzas() {
        let mobile_platform = mobile_platform_for_stanza_platform(&stanza.platform);

        // Mode 1: overdue-expires.
        if let Some(expires) = &stanza.expires {
            if expires.as_str() < today.as_str() {
                let evidence = vec![
                    "mode: overdue-expires".to_string(),
                    format!("mobile_platform: {mobile_platform}"),
                    "severity: low".to_string(),
                    "hardness: soft".to_string(),
                    format!("stanza_index: {}", stanza.index),
                    format!("platform: {}", stanza.platform),
                    format!("key: {}", stanza.key),
                    format!("expires: {expires}"),
                ];
                out.push(LanguageFinding::new(
                    HLT_045_RULE_ID,
                    "permission-overdue-expires",
                    permissions_path_str.clone(),
                    None,
                    format!(
                        "mobile-permissions stanza index {} ({} {}) expires={expires} is in the past",
                        stanza.index, stanza.platform, stanza.key
                    ),
                    format!(
                        "mobile-permissions stanza index {} expires={expires} is overdue",
                        stanza.index
                    ),
                    "overdue justifications are an upkeep prompt — update `expires` to a near-future date and reconfirm the justification, or remove the stanza if the permission was dropped",
                    "update `expires` to a near-future date (typically +6 to +12 months) and reconfirm the `reason` / `proof_path`",
                    evidence,
                ));
            }
        }

        // Mode 2: unknown-owner. Skipped silently when owner-map is
        // absent (the owner-map-absent advisory above is the canonical
        // signal in that case).
        if let Some(owner_set) = &owner_map {
            if !owner_set.contains(&stanza.owner) {
                let evidence = vec![
                    "mode: unknown-owner".to_string(),
                    format!("mobile_platform: {mobile_platform}"),
                    "severity: medium".to_string(),
                    "hardness: soft".to_string(),
                    format!("stanza_index: {}", stanza.index),
                    format!("platform: {}", stanza.platform),
                    format!("key: {}", stanza.key),
                    format!("owner: {}", stanza.owner),
                ];
                out.push(LanguageFinding::new(
                    HLT_045_RULE_ID,
                    "permission-unknown-owner",
                    permissions_path_str.clone(),
                    None,
                    format!(
                        "mobile-permissions stanza index {} owner={} is not in agent/owner-map.json",
                        stanza.index, stanza.owner
                    ),
                    format!(
                        "mobile-permissions stanza index {} owner is not in agent/owner-map.json",
                        stanza.index
                    ),
                    "unknown owners close the bypass where a fabricated team ID self-approves a permission stanza — add the team to owner-map.json or change the stanza's owner to an existing team",
                    "add the team to agent/owner-map.json's `owners` value set or change the stanza's `owner` field to an existing team",
                    evidence,
                ));
            }
        }
    }

    out
}

// ---- HLT-045 Expo `app.json` half -----------------------------------------
//
// Per `docs/decisions/mobile_app_support_plan.md` sec 6.1 lines 608-613,
// `mobile_common.rs` owns the **cross-platform half of HLT-045 for Expo
// `app.json`**. Earlier drafts placed the Expo half in its own
// `mobile_expo.rs` module; the v1 plan collapsed that module because the
// only rule that would have justified the separate file (the OTA-safety
// detector) was deferred per `docs/decisions/mobile_followups.md` §2.
//
// The detector scans every `app.json` file under a mobile sub-root and
// emits one finding per declared permission whose justification stanza
// is missing — covering three permission sources:
//   - `expo.ios.infoPlist.<KEY>` for every `*UsageDescription` key.
//   - `expo.android.permissions[]` entries.
//   - `expo.plugins[]` entries naming a known permission-implying plugin
//     (currently `expo-camera`, `expo-location`, `expo-image-picker`,
//     `expo-media-library`, `expo-notifications`, `expo-contacts`,
//     `expo-calendar`, `expo-tracking-transparency`).
//
// All three module halves (`mobile_ios::findings`, `mobile_android::findings`,
// and this function) return the **canonical** `HLT-045-MOBILE-PERMISSIONS`
// rule_id (NOT split IDs `HLT-045-IOS`/`HLT-045-ANDROID`/etc.) per the §C
// catalog assertion. The Expo half uses [`PointerFormat::JsonPointer`]
// evidence pointers per RFC 6901.
//
// Scope: **missing-justification mode only** (`severity: high`,
// `hardness: hard`). Modes `overdue`/`unknown-owner`/`owner-map-absent` +
// HLT-003 composition land in [`permission_governance_findings`] above,
// which reads `agent/mobile-permissions.toml` directly and emits per-stanza
// findings under the canonical rule_id alongside this manifest-side
// detector.

const MOBILE_EXPO_PERMISSIONS_RULES: &[LanguageRule] = &[LanguageRule {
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

/// HLT-045-MOBILE-PERMISSIONS Expo half catalog entry. Single-element slice
/// — additional Expo per-rule catalog entries would land alongside this
/// constant if/when the deferred OTA-safety follow-up (mobile_followups.md
/// §2) revives them. The Expo half ships here in `mobile_common.rs` per
/// plan §6.1 line 608-609 ("cross-platform half of HLT-045 for Expo
/// app.json").
pub fn expo_permissions_catalog() -> &'static [LanguageRule] {
    MOBILE_EXPO_PERMISSIONS_RULES
}

/// HLT-045-MOBILE-PERMISSIONS Expo half detector entrypoint.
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
pub fn expo_permission_findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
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
        let parsed: JsonValue = match serde_json::from_str(&file.text) {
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
                out.push(build_expo_permission_finding(
                    path,
                    &file.rel_path,
                    key,
                    &pointer,
                ));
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
                out.push(build_expo_permission_finding(
                    path,
                    &file.rel_path,
                    name,
                    &pointer,
                ));
            }
        }

        // expo.plugins[<idx>] (string form OR ["plugin-name", {...}] form)
        if let Some(plugins) = expo.pointer("/plugins").and_then(|v| v.as_array()) {
            for (idx, plugin) in plugins.iter().enumerate() {
                let Some(name) = expo_plugin_name(plugin) else {
                    continue;
                };
                if !is_permission_implying_plugin(name) {
                    continue;
                }
                if permissions.has_expo_stanza(name) {
                    continue;
                }
                let pointer = format!("/expo/plugins/{idx}");
                out.push(build_expo_permission_finding(
                    path,
                    &file.rel_path,
                    name,
                    &pointer,
                ));
            }
        }
    }
    out
}

fn build_expo_permission_finding(
    path: &Path,
    rel_path: &str,
    key: &str,
    pointer: &str,
) -> LanguageFinding {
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
fn expo_plugin_name(value: &JsonValue) -> Option<&str> {
    match value {
        JsonValue::String(s) => Some(s.as_str()),
        JsonValue::Array(arr) => arr.first().and_then(|v| v.as_str()),
        _ => None,
    }
}

/// RFC 6901 reference-token escape: `~` → `~0`, `/` → `~1`.
fn json_pointer_escape(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}

// ---- mobile-allowlist.toml parsing ----------------------------------------

const MOBILE_ALLOWLIST_PATH: &str = "agent/mobile-allowlist.toml";
const ALLOWLIST_ALLOWED_RULE_IDS: &[&str] = &["HLT-044-MOBILE-SECRETS", "HLT-047-MOBILE-STORAGE"];

/// Internal: a single parsed `[[entry]]` row from
/// `agent/mobile-allowlist.toml`. `honored` is `false` when the row
/// fails validation (missing required field, rule_id outside the v1
/// enum) — sec 6.8 contract: malformed entries are not honored
/// (suppression does not apply), but the entry-level mode fires.
#[derive(Debug, Clone)]
struct AllowlistEntry {
    rule_id: String,
    path_glob: String,
    owner: String,
    #[allow(dead_code)]
    reason: String,
    #[allow(dead_code)]
    proof_path: String,
    /// ISO-8601 `YYYY-MM-DD`. `None` only when the field was missing
    /// (in which case the entry is recorded as malformed and not
    /// honored).
    expires: Option<String>,
    /// `false` if the entry is malformed (missing required field or
    /// rule_id outside the enum) — malformed entries do not suppress.
    honored: bool,
}

/// Internal: malformed-entry record. Either an `[[entry]]` row whose
/// validation failed, or a top-level file parse error
/// (`entry_index: None`).
#[derive(Debug, Clone)]
struct AllowlistMalformed {
    entry_index: Option<usize>,
    reason: String,
}

#[derive(Debug, Clone)]
struct MobileAllowlist {
    /// Repo root for `agent/owner-map.json` consultation downstream.
    root: PathBuf,
    /// All entries, honored and malformed. Index here equals the index
    /// passed to `entry_suppression_counts`.
    entries: Vec<AllowlistEntry>,
    /// Malformed-entry records, each carrying a `entry_index` pointing
    /// into `entries` (or `None` for top-level parse errors).
    malformed: Vec<AllowlistMalformed>,
}

fn load_mobile_allowlist(root: &Path) -> MobileAllowlist {
    let path = root.join(MOBILE_ALLOWLIST_PATH);
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(_) => {
            // Absent file → no findings (sec 6.8 line 2337). Empty
            // entries and zero malformed-records.
            return MobileAllowlist {
                root: root.to_path_buf(),
                entries: Vec::new(),
                malformed: Vec::new(),
            };
        }
    };
    let value: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(err) => {
            // Top-level TOML parse error → emit file-malformed
            // governance mode and skip all suppression for the run
            // (sec 6.8 lines 2338-2344). Modeled as a single malformed
            // record with `entry_index: None`.
            return MobileAllowlist {
                root: root.to_path_buf(),
                entries: Vec::new(),
                malformed: vec![AllowlistMalformed {
                    entry_index: None,
                    reason: format!("top-level TOML parse error: {err}"),
                }],
            };
        }
    };
    let entries_value = value
        .as_table()
        .and_then(|t| t.get("entry"))
        .and_then(|e| e.as_array());
    let raw_entries = match entries_value {
        Some(arr) => arr.clone(),
        None => Vec::new(),
    };

    let mut entries = Vec::with_capacity(raw_entries.len());
    let mut malformed = Vec::new();
    for (idx, raw) in raw_entries.iter().enumerate() {
        let Some(table) = raw.as_table() else {
            malformed.push(AllowlistMalformed {
                entry_index: Some(idx),
                reason: "entry must be a TOML table".into(),
            });
            entries.push(AllowlistEntry {
                rule_id: String::new(),
                path_glob: String::new(),
                owner: String::new(),
                reason: String::new(),
                proof_path: String::new(),
                expires: None,
                honored: false,
            });
            continue;
        };
        let rule_id = table
            .get("rule_id")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let path_glob = table
            .get("path_glob")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let owner = table
            .get("owner")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let reason = table
            .get("reason")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let proof_path = table
            .get("proof_path")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let expires = table
            .get("expires")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let mut honored = true;
        let mut malformed_reasons: Vec<String> = Vec::new();
        for (field, present) in [
            ("rule_id", rule_id.is_some()),
            ("path_glob", path_glob.is_some()),
            ("owner", owner.is_some()),
            ("reason", reason.is_some()),
            ("proof_path", proof_path.is_some()),
            ("expires", expires.is_some()),
        ] {
            if !present {
                honored = false;
                malformed_reasons.push(format!("missing required field `{field}`"));
            }
        }
        if let Some(rid) = rule_id.as_deref() {
            if !ALLOWLIST_ALLOWED_RULE_IDS.contains(&rid) {
                honored = false;
                malformed_reasons.push(format!(
                    "rule_id `{rid}` is not in the v1 enum (HLT-044-MOBILE-SECRETS, HLT-047-MOBILE-STORAGE)"
                ));
            }
            // R6-8 tight-glob constraint: HLT-047 entries' path_glob must
            // NOT contain `**`. The JSON schema enforces this at
            // schema-validation time (schemas/mobile-allowlist.schema.json
            // conditional `not.pattern`), and the Rust loader mirrors the
            // check so a TOML edited without the validator round-trip
            // still degrades to `mode: allowlist-malformed` at runtime
            // rather than silently honoring an overbroad HLT-047 glob.
            // Per the R6-8 rationale: HLT-047 FP clusters are individual
            // keys, not path trees; `**` would defeat the rule.
            if rid == HLT_047_RULE_ID {
                if let Some(glob) = path_glob.as_deref() {
                    if glob.contains("**") {
                        honored = false;
                        malformed_reasons.push(format!(
                            "path_glob `{glob}` for {HLT_047_RULE_ID} must not contain `**` (R6-8 tight-glob constraint)"
                        ));
                    }
                }
            }
        }
        if !honored {
            malformed.push(AllowlistMalformed {
                entry_index: Some(idx),
                reason: malformed_reasons.join("; "),
            });
        }

        entries.push(AllowlistEntry {
            rule_id: rule_id.unwrap_or_default(),
            path_glob: path_glob.unwrap_or_default(),
            owner: owner.unwrap_or_default(),
            reason: reason.unwrap_or_default(),
            proof_path: proof_path.unwrap_or_default(),
            expires,
            honored,
        });
    }

    MobileAllowlist {
        root: root.to_path_buf(),
        entries,
        malformed,
    }
}

/// Return the index of the first honored allowlist entry whose
/// `rule_id` matches and whose `path_glob` matches `rel_path`. The
/// glob uses `globset::Glob` (gitignore-style syntax — same as the
/// owner-map). Returns `None` if no entry matches (the candidate
/// finding is emitted normally) or if the file is absent.
fn first_matching_allowlist_entry(
    allowlist: &MobileAllowlist,
    rule_id: &str,
    rel_path: &str,
) -> Option<usize> {
    for (idx, entry) in allowlist.entries.iter().enumerate() {
        if !entry.honored {
            continue;
        }
        if entry.rule_id != rule_id {
            continue;
        }
        if path_matches_glob(rel_path, &entry.path_glob) {
            return Some(idx);
        }
    }
    None
}

/// Internal: match `rel_path` against `path_glob` using gitignore-style
/// semantics via `globset::Glob`. Falls back to `false` on invalid
/// glob — that case is also flagged as malformed at load time.
fn path_matches_glob(rel_path: &str, path_glob: &str) -> bool {
    let pat = path_glob.trim();
    if pat.is_empty() {
        return false;
    }
    match globset::Glob::new(pat) {
        Ok(glob) => glob.compile_matcher().is_match(rel_path),
        Err(_) => false,
    }
}

/// Load the distinct owner identifiers from `agent/owner-map.json`.
/// Returns `None` when the file is missing or unparseable — in that
/// case unknown-owner mode is silent (we can't meaningfully validate
/// against an absent owner map; the §6.8 contract describes
/// `unknown-owner` only when the team ID is "not in" the team list,
/// which is undefined for an absent file).
fn load_owner_map_owner_set(root: &Path) -> Option<std::collections::BTreeSet<String>> {
    let text = std::fs::read_to_string(root.join("agent/owner-map.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let owners = value.get("owners").and_then(|v| v.as_object())?;
    let mut set = std::collections::BTreeSet::new();
    for v in owners.values() {
        if let Some(s) = v.as_str() {
            set.insert(s.to_string());
        }
    }
    Some(set)
}

/// Today's date as ISO-8601 `YYYY-MM-DD` UTC. Used for the
/// `allowlist-overdue` lexicographic comparison.
fn current_iso_date() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

/// True iff `MobileSurface` satisfies the HLT-044 gate per sec 6.1
/// (`has_rn OR has_ios_target OR has_android_target`).
pub(crate) fn mobile_surface_satisfies_hlt044_gate(surface: &MobileSurface) -> bool {
    surface.has_rn || surface.has_ios_target || surface.has_android_target
}

// ---- HLT-049-MOBILE-BUNDLE-SIZE detector ----------------------------------
//
// Per `docs/decisions/mobile_app_support_plan.md` sec 6.5. Per-platform
// bundle-size regression detector. Static-file comparison: load the stored
// baseline at `agent/baselines/main.bundle-size.<platform>.json` and the
// current-measurement file at the default location
// `agent/baselines/current.bundle-size.<platform>.json` (the
// `--current-bundle-size` CLI flag override lands in sub-commit 4.7b).
//
// **Skip-silent semantics** per sec 6.5 lines 1195-1198 and 1251-1265:
//   - If either file is absent → skip silently for that platform.
//   - If either file has `not_applicable: true` → skip silently for that
//     platform.
//   - Otherwise emit one `LanguageFinding` per platform where
//     `current.total_bytes > baseline.total_bytes` (strict inequality —
//     the boundary case `current == baseline` does **not** fire, per
//     sec 6.6 lines 1478-1485).
//
// **Required-field gate** per sec 6.1 (the §6.1 surface table line 801):
// `has_rn` AND the matching baseline's `not_applicable` is `false`. The
// `has_rn` check is applied at the detector entrypoint; the
// `not_applicable` check is applied per platform after loading the
// baseline.

/// Per-platform bundle-size baseline / current-measurement file shape.
/// Mirrors `schemas/bundle-size-baseline.schema.json`; the full schema
/// is validated separately by `schema_contracts.rs`. This struct only
/// pulls the fields HLT-049 needs.
#[derive(Debug, Clone, serde::Deserialize)]
struct BundleSizeArtifact {
    /// `platform` is required by the schema (sec 6.5 line 1243); the
    /// detector dispatches by file path (`current.bundle-size.<P>.json`)
    /// rather than by this field, but presence-and-type validation via
    /// deserialization gives an early skip-silent return on a malformed
    /// file.
    #[allow(dead_code)]
    platform: String,
    captured_at: String,
    total_bytes: u64,
    #[serde(default)]
    not_applicable: bool,
}

/// HLT-049 platform set. Per sec 6.5 line 1243, the schema enum is
/// `"ios" | "android"`. Both platforms are evaluated independently; the
/// aggregate finding for a repo with both regressing is two separate
/// findings, not one `"cross"` finding (sec 6.6 lines 1632-1636).
const HLT_049_PLATFORMS: &[&str] = &["android", "ios"];

/// HLT-049 detector body. Runs once per audit. Per-platform skip-silent
/// semantics are isolated inside this function so a missing iOS baseline
/// does not interfere with an Android regression emission (or vice
/// versa).
///
/// `current_bundle_size_overrides` is the parsed `--current-bundle-size
/// <PATH>` map, keyed by platform (`"ios"` / `"android"`). When a
/// platform has an override entry, the detector reads that path; when
/// it does not, the detector falls back to
/// `agent/baselines/current.bundle-size.<platform>.json` at the audit
/// root. Per sec 6.5 lines 1163-1169, an absent-at-resolved-path
/// (whether from override or fallback) is a silent skip, identical to
/// the absent-baseline rule.
fn hlt049_bundle_size_findings(
    root: &Path,
    surface: &MobileSurface,
    current_bundle_size_overrides: &std::collections::BTreeMap<String, std::path::PathBuf>,
) -> Vec<LanguageFinding> {
    // Required-field gate per sec 6.1 + sec 6.5: `has_rn` is the surface
    // half. The `not_applicable: false` check happens per platform below.
    if !surface.has_rn {
        return Vec::new();
    }
    let mut out = Vec::new();
    for platform in HLT_049_PLATFORMS {
        let baseline_rel = format!("agent/baselines/main.bundle-size.{platform}.json");
        let default_current_rel = format!("agent/baselines/current.bundle-size.{platform}.json");
        let baseline_path = root.join(&baseline_rel);

        // Per sec 6.5 lines 1156-1169: override path wins; otherwise
        // fall back to the canonical default path under the audit root.
        // The detector dispatches by file-content `platform` field
        // (already used to key `current_bundle_size_overrides` at CLI
        // parse time), so the override map's key is the authoritative
        // platform routing.
        let (current_path, current_rel_for_evidence) =
            match current_bundle_size_overrides.get(*platform) {
                Some(override_path) => {
                    let abs = if override_path.is_absolute() {
                        override_path.clone()
                    } else {
                        root.join(override_path)
                    };
                    let rel_label = override_path.to_string_lossy().into_owned();
                    (abs, rel_label)
                }
                None => (root.join(&default_current_rel), default_current_rel.clone()),
            };

        // Sec 6.5 absent-baseline → skip silently for the platform.
        let Some(baseline) = read_bundle_size_artifact(&baseline_path) else {
            continue;
        };
        // Sec 6.1 required-field: baseline's `not_applicable` must be
        // false. Sec 6.5 line 1248: `not_applicable == true` skips
        // comparison and emits no finding regardless of measured size.
        if baseline.not_applicable {
            continue;
        }
        // Sec 6.5 absent-current → skip silently for the platform.
        // Applies identically whether the path came from the
        // `--current-bundle-size` override or the canonical default.
        let Some(current) = read_bundle_size_artifact(&current_path) else {
            continue;
        };
        // Sec 6.5: a current-measurement file with `not_applicable: true`
        // also skips silently (symmetric to the baseline rule). The §6.6
        // delta-test row 2 pins this branch indirectly: the
        // `not_applicable` flag short-circuits regardless of which side
        // carries it.
        if current.not_applicable {
            continue;
        }
        // Strict-inequality regression check per sec 6.5 line 1198 and
        // sec 6.6 lines 1478-1485 (the safe boundary case
        // `current == baseline` does NOT fire).
        if current.total_bytes <= baseline.total_bytes {
            continue;
        }

        let delta = current.total_bytes.saturating_sub(baseline.total_bytes);
        let evidence = vec![
            format!("platform: {platform}"),
            format!("baseline_total_bytes: {}", baseline.total_bytes),
            format!("current_total_bytes: {}", current.total_bytes),
            format!("delta_bytes: {delta}"),
            format!("baseline_captured_at: {}", baseline.captured_at),
            format!("current_captured_at: {}", current.captured_at),
            format!("baseline_path: {baseline_rel}"),
            format!("current_path: {current_rel_for_evidence}"),
            format!("mobile_platform: {platform}"),
        ];
        let problem = format!(
            "mobile bundle size for {platform} exceeds the recorded baseline ({} > {} bytes)",
            current.total_bytes, baseline.total_bytes
        );
        let reason = format!(
            "current bundle size for {platform} is {} bytes ({} bytes over the baseline of {} bytes); review the contributing modules and either trim or ratchet the baseline",
            current.total_bytes, delta, baseline.total_bytes
        );
        out.push(LanguageFinding::new(
            HLT_049_RULE_ID,
            "bundle-size",
            current_rel_for_evidence.clone(),
            None,
            problem.clone(),
            problem,
            reason,
            "investigate the modules that grew (top_modules in the captured-bundle JSON), trim or split heavy dependencies, or — once reviewed — ratchet the baseline to the new size",
            evidence,
        ));
    }
    out
}

/// Load a bundle-size artifact (baseline or current-measurement) from
/// disk. Returns `None` when the file is absent OR cannot be parsed (the
/// `additionalProperties: false` schema constraint is enforced at audit
/// time by `validation::validate_value`; this loader is intentionally
/// lenient so a malformed file degrades to skip-silent rather than
/// panicking the audit run).
fn read_bundle_size_artifact(path: &Path) -> Option<BundleSizeArtifact> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    // Strict-ish shape check: require `platform`, `total_bytes`,
    // `captured_at`, and `not_applicable` to be present and of the right
    // primitive kind. Missing fields → None (skip-silent), matching the
    // §6.5 absent-file contract.
    let artifact: BundleSizeArtifact = serde_json::from_value(value).ok()?;
    Some(artifact)
}

/// Path-eligibility filter shared between HLT-044 (this module) and the
/// `mod.rs` HLT-010 suppression layer. Mirrors `scan::secret_hits`'
/// `is_generated || starts_with("docs/" | "paper/" | ...)` exclusion list.
pub(crate) fn file_is_eligible_for_hlt044(rel_path: &str, is_generated: bool) -> bool {
    if is_generated {
        return false;
    }
    if rel_path.starts_with("crates/jankurai/")
        || rel_path.starts_with("docs/")
        || rel_path.starts_with("paper/")
        || rel_path.starts_with("reference/")
        || rel_path.starts_with("tips/")
    {
        return false;
    }
    true
}

fn is_rn_source_extension(rel_path: &str) -> bool {
    let lower = rel_path.to_ascii_lowercase();
    lower.ends_with(".ts")
        || lower.ends_with(".tsx")
        || lower.ends_with(".js")
        || lower.ends_with(".jsx")
}

/// Classify a single source line.
///
/// Returns `Some((pattern_id, byte_range))` when the line trips one of the
/// HLT-010 secret-pattern matchers from `secret_patterns.rs`. `mobile_path`
/// controls which matcher branches participate: mobile-path hits fire on
/// the full pattern family (high-entropy prefixes, assignment-keyword,
/// JWT); RN-source-non-prefix hits fire on prefixes and JWT only to avoid
/// drowning the signal in generic assignment churn.
pub(crate) fn classify_secret_pattern_hit(
    line: &str,
    mobile_path: bool,
) -> Option<(SecretPatternId, (usize, usize))> {
    // 1. High-entropy prefixes (AKIA, ghp_, sk-, …). Ambiguous short
    //    prefixes need a non-word-boundary check upstream (matches
    //    `scan::secret_hits` exactly).
    for (prefix, _id) in HIGH_ENTROPY_PREFIXES {
        if let Some(byte_range) = match_high_entropy_prefix(line, prefix) {
            let pattern_id = classify_prefix(prefix).expect("HIGH_ENTROPY_PREFIXES round-trips");
            return Some((pattern_id, byte_range));
        }
    }
    // 2. JWT-shape — `eyJ` + `token` on the same line (case-insensitive).
    let lower = line.to_ascii_lowercase();
    if lower.contains("eyj") && lower.contains("token") {
        let start = lower.find("eyj").unwrap_or(0);
        // Conservative byte range: anchor on the `eyJ` marker and span to
        // the line end. The §7.1 redaction contract cares about *not*
        // serialising the matched substring; the byte_range is a reviewer-
        // breadcrumb, not a copy of the secret.
        return Some((SecretPatternId::JwtLike, (start, line.len())));
    }
    // 3. Assignment-keyword (`api_key = "…"`, `password: "…"`, …). Mirrors
    //    `scan::SECRET_ASSIGNMENT`'s lower-cased keyword list; uses a manual
    //    scan rather than re-importing the regex to keep this module free
    //    of the `regex` crate dep on the hot path.
    if mobile_path {
        if let Some(byte_range) = match_assignment_keyword(line) {
            return Some((SecretPatternId::GenericCredentialAssignment, byte_range));
        }
    }
    None
}

/// Locate `prefix` in `line` with the same ambiguous-prefix word-boundary
/// rule `scan::secret_hits` applies (`sk-`, `xoxb-`, `xoxa-`, `xoxp-`
/// require a non-alphanumeric byte to their left, otherwise `risk-repo`
/// would false-fire).
fn match_high_entropy_prefix(line: &str, prefix: &str) -> Option<(usize, usize)> {
    let ambiguous = matches!(prefix, "sk-" | "xoxb-" | "xoxa-" | "xoxp-");
    for (i, _) in line.match_indices(prefix) {
        if ambiguous && i > 0 {
            let prev = line.as_bytes()[i - 1];
            if prev.is_ascii_alphanumeric() {
                continue;
            }
        }
        return Some((i, i + prefix.len()));
    }
    None
}

/// Lower-case keyword scan emulating the HLT-010 `SECRET_ASSIGNMENT` regex.
/// Looks for `<keyword>` followed by optional whitespace and `:` or `=`
/// followed by a value that satisfies the same "looks like a literal
/// credential" predicate as `scan::secret_assignment_value_is_secret_like`.
fn match_assignment_keyword(line: &str) -> Option<(usize, usize)> {
    let lower = line.to_ascii_lowercase();
    for keyword in ASSIGNMENT_KEYWORDS {
        let mut search_from = 0;
        while let Some(found) = lower[search_from..].find(keyword) {
            let start = search_from + found;
            let end = start + keyword.len();
            // Word-boundary on both sides (so `password` does not match
            // `mypassword_input`).
            let left_ok = start == 0 || !is_word_byte(lower.as_bytes()[start - 1]);
            let right_ok = end == lower.len() || !is_word_byte(lower.as_bytes()[end]);
            if !left_ok || !right_ok {
                search_from = end;
                continue;
            }
            // Consume optional whitespace then expect `:` or `=`.
            let mut cursor = end;
            while cursor < lower.len() && lower.as_bytes()[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor >= lower.len() {
                search_from = end;
                continue;
            }
            let sep = lower.as_bytes()[cursor];
            if sep != b':' && sep != b'=' {
                search_from = end;
                continue;
            }
            cursor += 1;
            // Skip whitespace before the value, then evaluate "looks like
            // a literal credential" — quoted string with ≥8 content chars,
            // OR a HIGH_ENTROPY_PREFIXES match.
            while cursor < line.len() && line.as_bytes()[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if cursor >= line.len() {
                search_from = end;
                continue;
            }
            let value = &line[cursor..];
            if value_is_secret_like(value) {
                return Some((start, line.len()));
            }
            search_from = end;
        }
    }
    None
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn value_is_secret_like(value: &str) -> bool {
    let trimmed = value.trim_start();
    if trimmed.is_empty() {
        return false;
    }
    let first = trimmed.as_bytes()[0];
    if first == b'"' || first == b'\'' || first == b'`' {
        let body = &trimmed[1..];
        let end = body
            .as_bytes()
            .iter()
            .position(|&b| b == first)
            .unwrap_or(body.len());
        return body[..end].chars().count() >= 8;
    }
    HIGH_ENTROPY_PREFIXES
        .iter()
        .any(|(prefix, _)| trimmed.starts_with(prefix))
}

/// True iff `line` matches one of the **high-entropy-prefix** HLT-010
/// branches (per `secret_patterns::HIGH_ENTROPY_PREFIXES`). This is the
/// branch the §6.1 non-doubling contract suppresses HLT-010 on when the
/// hit is in a mobile path; the assignment-keyword and JWT branches still
/// fire HLT-010 on mobile paths (sec 6.6 §C part 3).
pub fn line_has_high_entropy_secret_prefix(line: &str) -> bool {
    HIGH_ENTROPY_PREFIXES
        .iter()
        .any(|(prefix, _)| match_high_entropy_prefix(line, prefix).is_some())
}

// ---- HLT-047-MOBILE-STORAGE detector --------------------------------------
//
// Per `docs/decisions/mobile_app_support_plan.md` sec 10 sub-commit 4a +
// sec 7.1 storage-key pattern enumeration. The detector inspects mobile
// source files for string literals that classify as credential / token /
// session / PII storage keys (e.g. `AsyncStorage.setItem("password", v)`,
// `UserDefaults.standard.set(v, forKey: "user_ssn")`,
// `SharedPreferences.edit().putString("auth_token", v)`).
//
// Gated through `MobileSurface` (required-field: `has_rn OR has_ios_target
// OR has_android_target`) per sec 6.1. Reuses `is_mobile_path` /
// `is_rn_source_extension` for path eligibility so the static-scan property
// of the `mobile-fast` lane is preserved.
//
// Classification uses [`crate::audit::storage_patterns::classify_storage_key`]
// — first-match-wins dispatch order (credential -> token -> session -> pii)
// is load-bearing per §7.1's normative pin.

const HLT_047_RULE_ID: &str = "HLT-047-MOBILE-STORAGE";

const MOBILE_STORAGE_RULES: &[LanguageRule] = &[LanguageRule {
    id: "mobile.storage.sensitive-key",
    language: Language::Rust,
    hlt_rule_id: HLT_047_RULE_ID,
    severity: "high",
    category: "security",
    lane: "fast",
    confidence: ConfidencePolicy::High,
    // Matcher is descriptive only — the detector body in
    // `storage_findings()` runs a bespoke scan against the
    // `storage_patterns` regex enum, the `Matcher` enum is too coarse
    // to encode the four-pattern first-match-wins dispatch.
    matcher: Matcher::NoActiveDetectors,
    proof_window: ProofWindow::None,
    problem:
        "mobile storage key looks like credential, token, session, or PII material",
    fix: "move the value to a secure store (Keychain on iOS, Keystore + EncryptedSharedPreferences on Android, expo-secure-store on RN) or rename the key to a non-sensitive identifier",
}];

/// HLT-047-MOBILE-STORAGE catalog entry. Single-element slice — the
/// `LanguageRule` matcher field is descriptive (`NoActiveDetectors`); the
/// real scan lives in [`storage_findings`] because the storage-key
/// pattern family is richer than the `Matcher` enum encodes.
pub fn storage_catalog() -> &'static [LanguageRule] {
    MOBILE_STORAGE_RULES
}

/// HLT-047-MOBILE-STORAGE detector entrypoint.
///
/// Per sec 7.1, gates on `MobileSurface` (`has_rn OR has_ios_target OR
/// has_android_target`) and scans each mobile-eligible source line for
/// quoted string literals that classify as storage-key-pattern matches
/// (credential / token / session / PII). Returns one [`LanguageFinding`]
/// per surviving hit with the `§7.1`-redacted evidence shape produced by
/// [`FindingBuilder::evidence_redacted`] (variant
/// [`RedactedEvidence::StorageKey`]).
///
/// First-match-wins dispatch order is delegated to
/// [`storage_patterns::classify_storage_key`]; this function only routes
/// hits + redacts evidence.
///
/// Per sec 6.8 + R7-2 + R7-3 (jk-369.10): after each candidate is
/// produced the detector consults `agent/mobile-allowlist.toml` with
/// **rule-scoped suppression** — only entries whose `rule_id ==
/// HLT-047-MOBILE-STORAGE` suppress HLT-047 candidates. Per-rule
/// `allowlist-overbroad` aggregation is emitted at the end of the scan
/// (per-entry count >=10 and cumulative ratio >0.5 sub-conditions; the
/// glob-depth sub-condition cannot fire because the R6-8 tight-glob
/// constraint already rejects `**` for HLT-047 entries at load time —
/// see [`load_mobile_allowlist`]).
pub fn storage_findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let surface = detect_mobile_surface(&ctx.root, ctx.cli_mobile_root.as_deref());
    if !mobile_surface_satisfies_hlt047_gate(&surface) {
        return Vec::new();
    }
    let allowlist = load_mobile_allowlist(&ctx.root);
    let mut out = Vec::new();
    // Per-entry suppression counters, keyed by the entry's index in
    // `allowlist.entries`. Per R7-2 these counters are HLT-047-scoped:
    // only suppressions of HLT-047 candidates by HLT-047-rule_id entries
    // increment these counts. The HLT-044 detector keeps its own
    // counters so a HLT-047 suppression does not bleed into HLT-044
    // overbroad mode, and vice versa.
    let mut entry_suppression_counts: Vec<usize> = vec![0; allowlist.entries.len()];
    let mut hlt047_emitted: usize = 0;
    let mut hlt047_suppressed: usize = 0;
    'outer: for file in &ctx.all_files {
        if !file_is_eligible_for_hlt047(&file.rel_path, file.is_generated) {
            continue;
        }
        if !file_path_is_in_mobile_scope(&surface, &file.rel_path) {
            continue;
        }
        let path = Path::new(&file.rel_path);
        for (idx, line) in file.text.lines().enumerate() {
            if super::common::nearby_allow(&file.text, idx + 1, HLT_047_RULE_ID) {
                continue;
            }
            let Some((pattern_id, byte_range, key_text)) = first_storage_key_hit_on_line(line)
            else {
                continue;
            };

            // Per sec 6.8 + R7-2: consult agent/mobile-allowlist.toml
            // with rule-scoped suppression. Only honored entries whose
            // `rule_id == HLT-047-MOBILE-STORAGE` AND whose `path_glob`
            // matches the candidate's path suppress the emission. An
            // HLT-044 entry on the same path does NOT suppress an
            // HLT-047 candidate (and vice versa); the plan's
            // "two-stanza" example pins this contract.
            if let Some(matched_idx) =
                first_matching_allowlist_entry(&allowlist, HLT_047_RULE_ID, &file.rel_path)
            {
                entry_suppression_counts[matched_idx] =
                    entry_suppression_counts[matched_idx].saturating_add(1);
                hlt047_suppressed = hlt047_suppressed.saturating_add(1);
                continue;
            }

            let evidence = FindingBuilder::evidence_redacted(RedactedEvidence::StorageKey {
                path,
                byte_range,
                pattern_id: pattern_id.as_str(),
            })
            .expect("StorageKey evidence shape always validates");
            // Per §7.1 redaction contract: the matched key name is
            // **not** copied into the finding's `text` / `problem`
            // fields. The pattern-id + byte range carry the reviewer
            // signal; the key name itself stays in source (a reviewer
            // with repo access reads it directly).
            let _ = key_text; // intentionally unused — see §7.1.
            let redacted_text = format!(
                "storage key classified as {} redacted from line {} (see evidence pattern id)",
                pattern_id.as_str(),
                idx + 1
            );
            out.push(LanguageFinding::new(
                HLT_047_RULE_ID,
                "storage-key-sensitive",
                file.rel_path.clone(),
                Some(idx + 1),
                redacted_text.clone(),
                redacted_text,
                "client-side storage keys named after credentials, tokens, sessions, or PII are an exfiltration prompt — rename or migrate the value to a secure store",
                "move the value to a secure store (Keychain on iOS, Keystore + EncryptedSharedPreferences on Android, expo-secure-store on RN) or rename the key to a non-sensitive identifier",
                evidence,
            ));
            hlt047_emitted = hlt047_emitted.saturating_add(1);
            if out.len() >= 20 {
                break 'outer;
            }
        }
    }

    // Per R7-2: emit per-rule overbroad findings for HLT-047. The
    // glob-depth sub-condition is short-circuited inside
    // `emit_overbroad_for_rule` for HLT-047 (R6-8 tight-glob already
    // rejected `**` entries at load time). Per-entry-count and
    // cumulative-ratio sub-conditions apply normally. The other
    // governance modes (allowlist-malformed / overdue / unknown-owner)
    // are emitted by the HLT-044 detector's
    // [`allowlist_governance_findings`] under each entry's owning
    // rule_id, so an HLT-047 entry that is malformed (e.g. missing
    // `reason` or carrying a forbidden `**` glob) shows up there with
    // `rule_id: HLT-047-MOBILE-STORAGE` — no duplicate emission from
    // this entrypoint.
    out.extend(emit_overbroad_for_rule(
        &allowlist,
        &surface,
        &entry_suppression_counts,
        HLT_047_RULE_ID,
        hlt047_emitted,
        hlt047_suppressed,
    ));
    out
}

/// True iff `MobileSurface` satisfies the HLT-047 gate per sec 6.1
/// (`has_rn OR has_ios_target OR has_android_target`). The gate
/// predicate is the same as HLT-044's — both rules surface only when at
/// least one mobile surface predicate fires.
pub(crate) fn mobile_surface_satisfies_hlt047_gate(surface: &MobileSurface) -> bool {
    surface.has_rn || surface.has_ios_target || surface.has_android_target
}

/// Path-eligibility filter shared between HLT-047 and the `mod.rs`
/// suppression layer. Mirrors `file_is_eligible_for_hlt044` (skip
/// generated files and the auditor's own source subtrees so the
/// detector does not fire on its own pattern tables).
pub(crate) fn file_is_eligible_for_hlt047(rel_path: &str, is_generated: bool) -> bool {
    if is_generated {
        return false;
    }
    if rel_path.starts_with("crates/jankurai/")
        || rel_path.starts_with("docs/")
        || rel_path.starts_with("paper/")
        || rel_path.starts_with("reference/")
        || rel_path.starts_with("tips/")
    {
        return false;
    }
    true
}

/// True iff `rel_path` is inside the mobile scope for HLT-047. The mobile
/// scope is the union of:
///
/// - `MobileSurface::is_mobile_path` paths (ios/, android/, plus the
///   configured mobile sub-root's ios/, android/, src/, app/), AND
/// - RN-source extensions (`.ts`/`.tsx`/`.js`/`.jsx`) when `has_rn`
///   is true and the file lives below the resolved mobile root (when
///   one is configured) or anywhere under the repo (bare layout).
///
/// Native source extensions (`.swift`/`.m`/`.mm`/`.kt`/`.java`) are
/// also accepted when the iOS/Android surface is live and the file
/// lives under `ios/` or `android/` (already covered by
/// `is_mobile_path`).
fn file_path_is_in_mobile_scope(surface: &MobileSurface, rel_path: &str) -> bool {
    let path = Path::new(rel_path);
    if surface.is_mobile_path(path) {
        return true;
    }
    if !surface.has_rn {
        return false;
    }
    if !is_rn_source_extension(rel_path) {
        return false;
    }
    // When a mobile sub-root is configured, restrict RN-source HLT-047
    // emissions to files under that sub-root (mirrors HLT-044's
    // `rn-source-non-prefix` path partitioning — see sec 6.1 lines
    // 670-695).
    if let Some(root) = &surface.mobile_root {
        let root_str = normalize_path_str(root);
        if root_str.is_empty() {
            return true;
        }
        return has_dir_prefix(&normalize_path_str(path), &root_str);
    }
    true
}

/// Scan `line` for the **first** quoted string literal whose contents
/// classify under one of the four §7.1 storage-key patterns.
///
/// Returns `Some((pattern_id, (start, end), key_text))` where
/// `(start, end)` is the byte range of the **literal contents** in
/// `line` (excluding the surrounding quotes). `key_text` is returned
/// for caller telemetry only — per §7.1 the redaction contract requires
/// it not be serialized into the finding's evidence array.
fn first_storage_key_hit_on_line(
    line: &str,
) -> Option<(
    crate::audit::storage_patterns::StorageKeyPatternId,
    (usize, usize),
    String,
)> {
    use crate::audit::storage_patterns::classify_storage_key;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' || b == b'\'' || b == b'`' {
            let quote = b;
            let content_start = i + 1;
            // Scan to matching close-quote. Honour `\<quote>` escapes
            // so e.g. `"foo\"bar"` is one literal, not two.
            let mut j = content_start;
            while j < bytes.len() {
                let bj = bytes[j];
                if bj == b'\\' && j + 1 < bytes.len() {
                    j += 2;
                    continue;
                }
                if bj == quote {
                    break;
                }
                j += 1;
            }
            if j >= bytes.len() {
                // Unterminated literal — skip the rest of the line.
                return None;
            }
            let content_end = j;
            if content_end > content_start {
                let key_text = &line[content_start..content_end];
                if let Some(pattern_id) = classify_storage_key(key_text) {
                    return Some((
                        pattern_id,
                        (content_start, content_end),
                        key_text.to_string(),
                    ));
                }
            }
            i = j + 1;
            continue;
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    //! § B `MobileSurface` unit tests — canonical specification of the
    //! §6.1 surface-detection contract. Per plan sec B (lines 1334-1413)
    //! these are the **only** place the predicates are pinned in tests;
    //! new surface invariants are added as new rows, not new tests.

    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Convenience: write `contents` to `<root>/<rel>`, creating parents.
    fn write_file(root: &Path, rel: &str, contents: &str) {
        let p = root.join(rel);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::write(&p, contents).expect("write file");
    }

    /// Convenience: create the directory `<root>/<rel>`.
    fn mkdirs(root: &Path, rel: &str) {
        fs::create_dir_all(root.join(rel)).expect("create dir");
    }

    /// One row of the §B table. `name` matches the §6.1 / §B fixture-row
    /// label; `setup` writes the synthetic repo shape into a `TempDir`;
    /// `expected` is the **full** `MobileSurface` predicate set the row
    /// pins (sec B requirement that every row assert the **full** field
    /// set, not just the field under test).
    struct Row {
        name: &'static str,
        setup: fn(&Path),
        cli_mobile_root: Option<&'static str>,
        // Expected predicates; `mobile_root` and `detected_candidates`
        // are checked separately via assert_mobile_root / assert_advisory.
        has_ios_target: bool,
        has_android_target: bool,
        has_rn: bool,
        has_expo_managed: bool,
        has_expo_bare: bool,
        mobile_root: Option<&'static str>,
        advisory_candidates: Vec<&'static str>,
    }

    fn run_row(row: &Row) -> MobileSurface {
        let tmp = TempDir::new().expect("tempdir");
        let root = tmp.path();
        (row.setup)(root);
        let cli = row.cli_mobile_root.map(Path::new);
        let surface = detect_mobile_surface(root, cli);

        assert_eq!(
            surface.has_ios_target, row.has_ios_target,
            "{}: has_ios_target",
            row.name
        );
        assert_eq!(
            surface.has_android_target, row.has_android_target,
            "{}: has_android_target",
            row.name
        );
        assert_eq!(surface.has_rn, row.has_rn, "{}: has_rn", row.name);
        assert_eq!(
            surface.has_expo_managed, row.has_expo_managed,
            "{}: has_expo_managed",
            row.name
        );
        assert_eq!(
            surface.has_expo_bare, row.has_expo_bare,
            "{}: has_expo_bare",
            row.name
        );

        match row.mobile_root {
            Some(expected) => {
                let actual = surface
                    .mobile_root
                    .as_ref()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_default();
                assert_eq!(actual, expected, "{}: mobile_root", row.name);
            }
            None => assert!(
                surface.mobile_root.is_none(),
                "{}: expected mobile_root None, got {:?}",
                row.name,
                surface.mobile_root
            ),
        }

        let actual_candidates: Vec<String> = surface
            .detected_candidates
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect();
        let expected_candidates: Vec<String> = row
            .advisory_candidates
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        assert_eq!(
            actual_candidates, expected_candidates,
            "{}: advisory candidates",
            row.name
        );

        surface
    }

    fn rows() -> Vec<Row> {
        vec![
            // Row 1: bare Cargo-only repo — Rust crate, nothing mobile.
            Row {
                name: "bare_cargo_no_mobile_surface",
                setup: |root| {
                    write_file(
                        root,
                        "Cargo.toml",
                        "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
                    );
                    write_file(root, "src/lib.rs", "pub fn hello() {}\n");
                },
                cli_mobile_root: None,
                has_ios_target: false,
                has_android_target: false,
                has_rn: false,
                has_expo_managed: false,
                has_expo_bare: false,
                mobile_root: None,
                advisory_candidates: vec![],
            },
            // Row 2: web React — react but NOT react-native. has_rn must
            // stay false (sec 6.1 line 786).
            Row {
                name: "web_react_is_not_react_native",
                setup: |root| {
                    write_file(
                        root,
                        "package.json",
                        r#"{
                          "name": "web",
                          "dependencies": {
                            "react": "18.2.0",
                            "react-dom": "18.2.0"
                          }
                        }"#,
                    );
                },
                cli_mobile_root: None,
                has_ios_target: false,
                has_android_target: false,
                has_rn: false,
                has_expo_managed: false,
                has_expo_bare: false,
                mobile_root: None,
                advisory_candidates: vec![],
            },
            // Row 3: RN-bare — react-native dep + ios/ + android/.
            Row {
                name: "rn_bare_with_native_dirs",
                setup: |root| {
                    write_file(
                        root,
                        "package.json",
                        r#"{
                          "name": "rnbare",
                          "dependencies": {
                            "react": "18.2.0",
                            "react-native": "0.74.0"
                          }
                        }"#,
                    );
                    mkdirs(root, "ios");
                    mkdirs(root, "android");
                },
                cli_mobile_root: None,
                has_ios_target: true,
                has_android_target: true,
                has_rn: true,
                has_expo_managed: false,
                // No `app.json` in this fixture, so neither expo
                // flavour fires per the sec 6.1 definitions (both
                // require an `expo` block in `app.json`).
                has_expo_bare: false,
                mobile_root: None,
                advisory_candidates: vec![],
            },
            // Row 4: Expo-managed both-platforms — R2 hardening row.
            // app.json declares both expo.ios.bundleIdentifier and
            // expo.android.package; NO ios/ or android/ dirs. Exercises
            // the OR clause that catches the §B-pinned regression where
            // has_android_target silently devolves to "android/ exists".
            Row {
                name: "expo_managed_both_platforms_via_app_json",
                setup: |root| {
                    write_file(
                        root,
                        "package.json",
                        r#"{
                          "name": "expoapp",
                          "dependencies": {
                            "react": "18.2.0",
                            "react-native": "0.74.0",
                            "expo": "51.0.0"
                          }
                        }"#,
                    );
                    write_file(
                        root,
                        "app.json",
                        r#"{
                          "expo": {
                            "name": "expoapp",
                            "ios": { "bundleIdentifier": "com.example.app" },
                            "android": { "package": "com.example.app" }
                          }
                        }"#,
                    );
                },
                cli_mobile_root: None,
                has_ios_target: true,
                has_android_target: true,
                has_rn: true,
                has_expo_managed: true,
                has_expo_bare: false,
                mobile_root: None,
                advisory_candidates: vec![],
            },
            // Row 5: Expo-bare — app.json with expo block AND ios/
            // checked in.
            Row {
                name: "expo_bare_with_checked_in_ios",
                setup: |root| {
                    write_file(
                        root,
                        "package.json",
                        r#"{
                          "name": "expobare",
                          "dependencies": {
                            "react": "18.2.0",
                            "react-native": "0.74.0",
                            "expo": "51.0.0"
                          }
                        }"#,
                    );
                    write_file(root, "app.json", r#"{ "expo": { "name": "expobare" } }"#);
                    mkdirs(root, "ios");
                },
                cli_mobile_root: None,
                has_ios_target: true,
                has_android_target: false,
                has_rn: true,
                has_expo_managed: false,
                has_expo_bare: true,
                mobile_root: None,
                advisory_candidates: vec![],
            },
            // Row 6: Capacitor / Cordova hybrid — native targets but no
            // react-native dep. Rules requiring has_rn (HLT-048,
            // HLT-051) must be silent. Sec B explicitly: "No
            // conformance fixture for this case is added in this PR".
            Row {
                name: "capacitor_cordova_no_react_native",
                setup: |root| {
                    write_file(
                        root,
                        "package.json",
                        r#"{
                          "name": "capapp",
                          "dependencies": {
                            "@capacitor/core": "5.0.0",
                            "@capacitor/ios": "5.0.0",
                            "@capacitor/android": "5.0.0"
                          }
                        }"#,
                    );
                    mkdirs(root, "ios");
                    mkdirs(root, "android");
                },
                cli_mobile_root: None,
                has_ios_target: true,
                has_android_target: true,
                has_rn: false,
                has_expo_managed: false,
                has_expo_bare: false,
                mobile_root: None,
                advisory_candidates: vec![],
            },
            // Row 7: Monorepo apps/mobile auto-detect — exactly one
            // candidate per sec 6.1 + §B
            // monorepo_with_apps_mobile_sub_root_auto_detected.
            // apps/web has no mobile shape; apps/mobile has package.json
            // listing react-native AND ios/ + android/ dirs. Asserts
            // is_mobile_path classification flips on the sub-root.
            Row {
                name: "monorepo_apps_mobile_auto_detected",
                setup: |root| {
                    // Non-mobile sibling.
                    write_file(
                        root,
                        "apps/web/package.json",
                        r#"{ "name": "web", "dependencies": { "react": "18.2.0" } }"#,
                    );
                    // Mobile sub-root.
                    write_file(
                        root,
                        "apps/mobile/package.json",
                        r#"{
                          "name": "mobile",
                          "dependencies": {
                            "react": "18.2.0",
                            "react-native": "0.74.0"
                          }
                        }"#,
                    );
                    mkdirs(root, "apps/mobile/ios");
                    mkdirs(root, "apps/mobile/android");
                    // Exclusion-list noise that must not become a candidate.
                    mkdirs(root, "node_modules");
                    mkdirs(root, "target");
                    mkdirs(root, ".git");
                },
                cli_mobile_root: None,
                has_ios_target: true,
                has_android_target: true,
                has_rn: true,
                has_expo_managed: false,
                // No `app.json` in the sub-root — Expo predicates stay
                // false; the bare RN dir layout is the load-bearing
                // signal here.
                has_expo_bare: false,
                mobile_root: Some("apps/mobile"),
                advisory_candidates: vec![],
            },
            // Row 8: Monorepo two-candidate fallback — apps/mobile AND
            // packages/mobile-rn-bridge both qualify by the candidate
            // predicate (each lists react-native in dependencies). Auto-
            // detect finds two candidates → falls back to repo root,
            // emits advisory naming both. Asserts mobile_root == None,
            // has_ios_target/has_rn false at repo root, and advisory
            // captured both candidates (sec B
            // monorepo_no_sub_root_configured_falls_back_to_root).
            Row {
                name: "monorepo_two_candidates_fallback_emits_advisory",
                setup: |root| {
                    write_file(
                        root,
                        "apps/mobile/package.json",
                        r#"{
                          "name": "mobile",
                          "dependencies": {
                            "react-native": "0.74.0"
                          }
                        }"#,
                    );
                    write_file(
                        root,
                        "packages/mobile-rn-bridge/package.json",
                        r#"{
                          "name": "mobile-rn-bridge",
                          "dependencies": {
                            "react-native": "0.74.0"
                          }
                        }"#,
                    );
                },
                cli_mobile_root: None,
                has_ios_target: false,
                has_android_target: false,
                has_rn: false,
                has_expo_managed: false,
                has_expo_bare: false,
                mobile_root: None,
                advisory_candidates: vec!["apps/mobile", "packages/mobile-rn-bridge"],
            },
        ]
    }

    #[test]
    fn surface_detection_table_driven() {
        // Sec B: this is the **only** place the surface predicates are
        // pinned in tests. Adding a new surface invariant means adding a
        // row above, not adding a new `#[test]` function.
        let rows = rows();
        assert!(
            rows.len() >= 8,
            "sec B requires >= 8 rows; got {}",
            rows.len()
        );
        for row in &rows {
            run_row(row);
        }
    }

    #[test]
    fn monorepo_auto_detect_sub_root_classifies_is_mobile_path() {
        // Concrete pin for §B
        // monorepo_with_apps_mobile_sub_root_auto_detected: when the
        // auto-detect step lands `mobile_root = Some("apps/mobile")`,
        // `is_mobile_path("apps/mobile/src/x.ts")` is true and
        // `is_mobile_path("apps/web/src/y.ts")` is false. Lives
        // outside the `surface_detection_table_driven` row body because
        // the table asserts the field set, not `is_mobile_path`
        // behaviour (which is a method on the resolved surface).
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write_file(
            root,
            "apps/web/package.json",
            r#"{ "name": "web", "dependencies": { "react": "18.2.0" } }"#,
        );
        write_file(
            root,
            "apps/mobile/package.json",
            r#"{ "name": "mobile", "dependencies": { "react-native": "0.74.0" } }"#,
        );
        mkdirs(root, "apps/mobile/ios");
        mkdirs(root, "apps/mobile/android");

        let surface = detect_mobile_surface(root, None);
        assert_eq!(
            surface
                .mobile_root
                .as_ref()
                .map(|p| p.to_string_lossy().replace('\\', "/")),
            Some("apps/mobile".to_string()),
            "auto-detect should resolve to apps/mobile"
        );
        assert!(surface.is_mobile_path(Path::new("apps/mobile/src/x.ts")));
        assert!(surface.is_mobile_path(Path::new("apps/mobile/ios/Podfile")));
        assert!(!surface.is_mobile_path(Path::new("apps/web/src/y.ts")));
        // Bare sub-root file: package.json at <root>/apps/mobile/package.json
        // must NOT classify as a mobile path (sec 6.1 lines 745-755).
        assert!(!surface.is_mobile_path(Path::new("apps/mobile/package.json")));
        assert!(!surface.is_mobile_path(Path::new("apps/mobile/.env")));
    }

    #[test]
    fn cli_mobile_root_bypasses_auto_detect() {
        // Sec 6.1 resolution step 1: explicit CLI flag wins outright,
        // even when auto-detect would have picked nothing (or something
        // else).
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        write_file(
            root,
            "custom/path/package.json",
            r#"{ "dependencies": { "react-native": "0.74.0" } }"#,
        );
        mkdirs(root, "custom/path/ios");

        let surface = detect_mobile_surface(root, Some(Path::new("custom/path")));
        assert_eq!(
            surface
                .mobile_root
                .as_ref()
                .map(|p| p.to_string_lossy().replace('\\', "/")),
            Some("custom/path".to_string())
        );
        assert!(surface.has_ios_target);
        assert!(surface.has_rn);
        assert!(surface.detected_candidates.is_empty());
    }

    #[test]
    fn is_mobile_path_repo_root_layout_classifies_ios_and_android() {
        // Sec 6.1 lines 660-664: the base mobile-root prefixes (`ios/`
        // and `android/`) always classify, even with `mobile_root ==
        // None`.
        let surface = MobileSurface::default();
        assert!(surface.is_mobile_path(Path::new("ios/Podfile")));
        assert!(surface.is_mobile_path(Path::new("android/build.gradle")));
        assert!(!surface.is_mobile_path(Path::new("src/lib.rs")));
        // Guard against `iosx/` matching `ios/` — the prefix check must
        // be directory-aware.
        assert!(!surface.is_mobile_path(Path::new("iosx/foo.ts")));
        assert!(!surface.is_mobile_path(Path::new("androidthings/foo.kt")));
    }

    // ---- HLT-045 Expo `app.json` half unit tests --------------------------
    //
    // Migrated from the removed `mobile_expo.rs` module per plan §6.1
    // (single-module ownership). The Expo half lives in `mobile_common`
    // alongside the rest of HLT-045 governance.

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
    fn expo_plugin_name_extracts_string_and_array_forms() {
        let bare = serde_json::json!("expo-camera");
        assert_eq!(expo_plugin_name(&bare), Some("expo-camera"));
        let with_options = serde_json::json!([
            "expo-location",
            {"locationAlwaysAndWhenInUsePermission": "ok"}
        ]);
        assert_eq!(expo_plugin_name(&with_options), Some("expo-location"));
        let object = serde_json::json!({"name": "expo-camera"});
        assert_eq!(expo_plugin_name(&object), None);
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
