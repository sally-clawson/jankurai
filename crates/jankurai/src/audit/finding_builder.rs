use super::helpers::*;
use super::rule_analyzer::FindingDraft;
use super::rules;
use super::xpath::{self, XPathError};
use crate::model::*;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Pointer-grammar discriminator for [`RedactedEvidence::ManifestKey`].
///
/// Each variant selects the validator [`FindingBuilder::evidence_redacted`]
/// applies to the caller-supplied `pointer` string before serializing it
/// into evidence. Per `mobile_app_support_plan.md` §7.1 lines 2787-2842 a
/// malformed pointer must fail fast at the detector site rather than
/// producing malformed audit-artifact evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerFormat {
    /// RFC 6901 JSON Pointer with leading slash, e.g.
    /// `/applinks/details/0/appIDs`. Empty path component (`""`) is the
    /// document root and is permitted.
    JsonPointer,
    /// Slash-joined plist key path matching `defaults read`-style output,
    /// e.g. `NSAppTransportSecurity/NSAllowsArbitraryLoads`. Bracket array
    /// indices permitted for the rare `<array>` case.
    PlistKeyPath,
    /// XPath 1.0 expression with the `android` namespace pre-bound. Validated
    /// via [`super::xpath::compile_check`].
    Xpath,
}

/// Typed evidence payload accepted by [`FindingBuilder::evidence_redacted`].
///
/// Per `mobile_app_support_plan.md` §7.1 (normative redaction contract):
/// mobile-rule evidence carries **stable identifiers** (pattern IDs, manifest
/// pointers) but never the matched substring or identifier value. The three
/// variants cover the three classes of mobile finding:
///
/// - [`RedactedEvidence::Secret`] — HLT-044 secret-pattern match.
/// - [`RedactedEvidence::StorageKey`] — HLT-047 storage-key-pattern match.
/// - [`RedactedEvidence::ManifestKey`] — HLT-045 / HLT-046 / HLT-050 manifest
///   identifier finding.
///
/// `byte_range` is an inclusive 0-indexed `(start, end)` byte offset pair
/// into the cited file. A reviewer with repo access can read the substring
/// directly from the source; the audit artifact carries no copy of it.
#[derive(Debug, Clone)]
pub enum RedactedEvidence<'a> {
    /// HLT-044 secret-pattern match. `pattern_id` is the stable identifier
    /// from [`super::secret_patterns::SecretPatternId::as_str`].
    Secret {
        path: &'a Path,
        byte_range: (usize, usize),
        pattern_id: &'static str,
    },
    /// HLT-047 storage-key-pattern match. `pattern_id` is one of
    /// `looks_like_credential` / `looks_like_token` / `looks_like_session`
    /// / `looks_like_pii` per §7.1 lines 2687-2701.
    StorageKey {
        path: &'a Path,
        byte_range: (usize, usize),
        pattern_id: &'static str,
    },
    /// HLT-045 / 046 / 050 manifest-key finding. `pointer` is validated
    /// against `format`'s grammar before serialization.
    ManifestKey {
        path: &'a Path,
        format: PointerFormat,
        pointer: &'a str,
    },
}

/// Errors returned by [`FindingBuilder::evidence_redacted`] when the caller-
/// supplied `pointer` does not match its declared `PointerFormat` grammar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceError {
    /// JSON Pointer must start with `/` (RFC 6901) and use unescaped `/`
    /// segment separators; `~` is only legal as `~0` or `~1`.
    JsonPointerInvalid(String),
    /// Plist key paths are slash-joined NCName-like keys with optional
    /// bracketed array indices.
    PlistKeyPathInvalid(String),
    /// XPath 1.0 compile-check failure. Carries the underlying [`XPathError`].
    XpathInvalid(XPathError),
}

impl std::fmt::Display for EvidenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EvidenceError::JsonPointerInvalid(p) => {
                write!(f, "JSON Pointer {p:?} does not conform to RFC 6901")
            }
            EvidenceError::PlistKeyPathInvalid(p) => {
                write!(f, "plist key path {p:?} is malformed")
            }
            EvidenceError::XpathInvalid(e) => write!(f, "xpath pointer invalid: {e}"),
        }
    }
}

impl std::error::Error for EvidenceError {}

impl From<XPathError> for EvidenceError {
    fn from(value: XPathError) -> Self {
        EvidenceError::XpathInvalid(value)
    }
}

/// Validate an RFC 6901 JSON Pointer string.
///
/// Acceptance rules:
/// - Empty string is the document root (per RFC 6901 §3).
/// - Otherwise, the pointer **must** begin with `/`.
/// - Each `~` inside a segment **must** be followed by `0` or `1`
///   (the only legal RFC 6901 escapes).
/// - Bracket-style array indices (`/foo[0]`) are **rejected** — RFC 6901
///   uses numeric segments (`/foo/0`).
fn validate_json_pointer(p: &str) -> Result<(), EvidenceError> {
    if p.is_empty() {
        return Ok(());
    }
    if !p.starts_with('/') {
        return Err(EvidenceError::JsonPointerInvalid(p.into()));
    }
    let bytes = p.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'[' || b == b']' {
            return Err(EvidenceError::JsonPointerInvalid(p.into()));
        }
        if b == b'~' {
            let next = bytes.get(i + 1).copied();
            if next != Some(b'0') && next != Some(b'1') {
                return Err(EvidenceError::JsonPointerInvalid(p.into()));
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    Ok(())
}

/// Validate a plist key path (slash-joined `defaults read` style).
///
/// Acceptance rules per §7.1 lines 2794-2799:
/// - Non-empty.
/// - One or more segments separated by `/`.
/// - Each segment is either an NCName-like identifier (letters/digits/`_`
///   /`-`/`.`) or a bracketed numeric index (`[0]`, `[42]`).
/// - Empty segments (leading `/`, trailing `/`, or `//` in the middle) are
///   rejected — plist keys cannot be empty.
fn validate_plist_key_path(p: &str) -> Result<(), EvidenceError> {
    if p.is_empty() {
        return Err(EvidenceError::PlistKeyPathInvalid(p.into()));
    }
    for segment in p.split('/') {
        if segment.is_empty() {
            return Err(EvidenceError::PlistKeyPathInvalid(p.into()));
        }
        if !plist_segment_valid(segment) {
            return Err(EvidenceError::PlistKeyPathInvalid(p.into()));
        }
    }
    Ok(())
}

fn plist_segment_valid(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    // Bracketed array index? `[<digits>]` exactly.
    if bytes.first() == Some(&b'[') {
        if bytes.last() != Some(&b']') {
            return false;
        }
        let inner = &segment[1..segment.len() - 1];
        return !inner.is_empty() && inner.bytes().all(|c| c.is_ascii_digit());
    }
    // Identifier-shape segment: NCName-style (allow `.` for plist subkey names
    // like `NSAppTransportSecurity`).
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-' || *b == b'.')
}

pub struct FindingBuilder<'a> {
    ctx: &'a AuditContext,
    findings: Vec<Finding>,
    has_any_finding: bool,
    has_context_finding: bool,
}

impl<'a> FindingBuilder<'a> {
    pub fn new(ctx: &'a AuditContext) -> Self {
        Self {
            ctx,
            findings: Vec::new(),
            has_any_finding: false,
            has_context_finding: false,
        }
    }

    // Finding construction mirrors the report schema fields to keep call sites auditable.
    #[allow(clippy::too_many_arguments)]
    pub fn add(
        &mut self,
        severity: &str,
        category: &str,
        path: &str,
        problem: &str,
        fix: &str,
        evidence: Vec<String>,
        rule_id: Option<&str>,
        line: Option<usize>,
    ) {
        if category == "context" {
            self.has_context_finding = true;
        }
        self.has_any_finding = true;
        let rule = rule_id.unwrap_or("HLT-000-SCORE-DIMENSION");
        let rule_meta = rule_id.and_then(rules::lookup);
        let lane = rule_meta
            .map(|rule| rule.lane)
            .or_else(|| lane_for(category))
            .map(|s| s.into());
        let owner = owner_for_path(self.ctx, path).or_else(|| {
            rule_meta
                .filter(|rule| !rule.owner_hint.is_empty())
                .map(|rule| rule.owner_hint.to_string())
        });
        let evidence_kind = rule_meta
            .map(|rule| rule.evidence_kind)
            .unwrap_or_else(|| evidence_kind_for_path(path));
        let fingerprint = finding_fingerprint(rule, category, path, problem, &evidence);
        self.findings.push(Finding {
            severity: severity.into(),
            category: category.into(),
            path: path.into(),
            problem: problem.into(),
            agent_fix: fix.into(),
            evidence,
            check_id: format!("{rule}:{category}"),
            hardness: hardness_for_severity(severity).into(),
            confidence: confidence_for_severity(severity).into(),
            evidence_kind: evidence_kind.into(),
            rerun_command: rerun_command_for_lane(lane.as_deref()).into(),
            fingerprint,
            rule_id: rule_id.map(|s| s.into()),
            tlr: rule_meta
                .map(|rule| rule.tlr)
                .or_else(|| tlr_for(category))
                .map(|s| s.into()),
            lane,
            docs_url: rule_id.and_then(rules::docs_for_rule_id).map(|s| s.into()),
            owner,
            line,
            matched_term: None,
            reason: None,
        })
    }

    // Rule-backed findings carry explicit evidence, location, and semantic match data.
    #[allow(clippy::too_many_arguments)]
    pub fn add_with_rule(
        &mut self,
        rule_id: &str,
        path: &str,
        problem: &str,
        fix: &str,
        evidence: Vec<String>,
        line: Option<usize>,
        matched_term: Option<String>,
        reason: Option<String>,
    ) {
        self.add_with_rule_and_rerun(
            rule_id,
            path,
            problem,
            fix,
            evidence,
            line,
            matched_term,
            reason,
            None,
        );
    }

    // Same as `add_with_rule`, with an override for generated repair receipts.
    #[allow(clippy::too_many_arguments)]
    pub fn add_with_rule_and_rerun(
        &mut self,
        rule_id: &str,
        path: &str,
        problem: &str,
        fix: &str,
        evidence: Vec<String>,
        line: Option<usize>,
        matched_term: Option<String>,
        reason: Option<String>,
        rerun_command: Option<&str>,
    ) {
        let rule = rules::lookup(rule_id).expect("rule_id must exist in registry");
        if rule.category == "context" {
            self.has_context_finding = true;
        }
        self.has_any_finding = true;

        let owner = owner_for_path(self.ctx, path).or_else(|| {
            if !rule.owner_hint.is_empty() {
                Some(rule.owner_hint.to_string())
            } else {
                None
            }
        });

        let fingerprint = finding_fingerprint(rule.id, rule.category, path, problem, &evidence);

        let confidence = match rule.confidence_policy {
            rules::ConfidencePolicy::High => "high",
            rules::ConfidencePolicy::Medium => "medium",
            rules::ConfidencePolicy::Low => "low",
        };

        self.findings.push(Finding {
            severity: rule.severity.into(),
            category: rule.category.into(),
            path: path.into(),
            problem: problem.into(),
            agent_fix: fix.into(),
            evidence,
            check_id: format!("{}:{}", rule.id, rule.category),
            hardness: hardness_for_severity(rule.severity).into(),
            confidence: confidence.into(),
            evidence_kind: rule.evidence_kind.into(),
            rerun_command: rerun_command
                .unwrap_or_else(|| rerun_command_for_lane(Some(rule.lane)))
                .into(),
            fingerprint,
            rule_id: Some(rule.id.into()),
            tlr: Some(rule.tlr.into()),
            lane: Some(rule.lane.into()),
            docs_url: Some(rule.docs_url.into()),
            owner,
            line,
            matched_term,
            reason,
        })
    }

    pub fn add_draft(&mut self, draft: FindingDraft) {
        self.add_with_rule(
            draft.rule_id,
            &draft.path,
            &draft.problem,
            &draft.fix,
            draft.evidence,
            draft.line,
            draft.matched_term,
            draft.reason,
        );
    }

    pub fn has_any_finding(&self) -> bool {
        self.has_any_finding
    }

    pub fn has_context_finding(&self) -> bool {
        self.has_context_finding
    }

    pub fn into_findings(self) -> Vec<Finding> {
        self.findings
    }

    /// Construct the redacted-evidence string lines for a mobile-rule finding
    /// per `mobile_app_support_plan.md` §7.1.
    ///
    /// This is a **constructor** (associated function — does not consult or
    /// mutate the builder state). Returns the validated `Vec<String>` that
    /// callers feed into [`FindingBuilder::add_with_rule`]'s `evidence`
    /// parameter. The split lets the existing `add_*` API stay untouched
    /// while still routing mobile-rule emissions through the §7.1 redaction
    /// contract.
    ///
    /// Output shape (per §7.1 lines 2648-2679):
    ///
    /// - `Secret { path, byte_range, pattern_id }`
    ///   → `["file: <rel-path>", "bytes: <s>-<e>", "pattern: <pattern_id>"]`
    /// - `StorageKey { path, byte_range, pattern_id }`
    ///   → `["file: <rel-path>", "bytes: <s>-<e>", "storage-key-pattern: <pattern_id>"]`
    /// - `ManifestKey { path, format, pointer }`
    ///   → `["file: <rel-path>", "manifest-key: <pointer>"]`
    ///
    /// The `pointer` argument is validated against the chosen
    /// [`PointerFormat`] before serialization: RFC 6901 for
    /// [`PointerFormat::JsonPointer`], slash-split for
    /// [`PointerFormat::PlistKeyPath`], and [`super::xpath::compile_check`]
    /// for [`PointerFormat::Xpath`]. Malformed pointers return
    /// [`EvidenceError`] so the detector fails fast at the call site rather
    /// than emitting a malformed evidence entry.
    pub fn evidence_redacted(ev: RedactedEvidence<'_>) -> Result<Vec<String>, EvidenceError> {
        match ev {
            RedactedEvidence::Secret {
                path,
                byte_range,
                pattern_id,
            } => Ok(vec![
                format!("file: {}", path.display()),
                format!("bytes: {}-{}", byte_range.0, byte_range.1),
                format!("pattern: {}", pattern_id),
            ]),
            RedactedEvidence::StorageKey {
                path,
                byte_range,
                pattern_id,
            } => Ok(vec![
                format!("file: {}", path.display()),
                format!("bytes: {}-{}", byte_range.0, byte_range.1),
                format!("storage-key-pattern: {}", pattern_id),
            ]),
            RedactedEvidence::ManifestKey {
                path,
                format,
                pointer,
            } => {
                match format {
                    PointerFormat::JsonPointer => validate_json_pointer(pointer)?,
                    PointerFormat::PlistKeyPath => validate_plist_key_path(pointer)?,
                    PointerFormat::Xpath => xpath::compile_check(pointer)?,
                }
                Ok(vec![
                    format!("file: {}", path.display()),
                    format!("manifest-key: {}", pointer),
                ])
            }
        }
    }
}

pub fn hardness_for_severity(severity: &str) -> &'static str {
    match severity {
        "critical" | "high" => "hard",
        _ => "soft",
    }
}

pub fn confidence_for_severity(severity: &str) -> &'static str {
    match severity {
        "critical" | "high" => "high",
        "medium" => "medium",
        _ => "low",
    }
}

// Coverage findings have their own schema (coverage-audit.schema.json) that keeps
// confidence as a numeric 0..1 value. This helper preserves the legacy float
// mapping for that schema and must not be used for repo-score `Finding` records.
pub fn coverage_confidence_for_severity(severity: &str) -> f64 {
    match severity {
        "critical" => 0.95,
        "high" => 0.88,
        "medium" => 0.76,
        _ => 0.62,
    }
}

// Bucket a coverage finding's numeric confidence into the `Finding` schema's
// string enum {"high","medium","low"} when surfacing it as a repo-score finding.
pub fn confidence_label_for_value(value: f64) -> &'static str {
    if value >= 0.85 {
        "high"
    } else if value >= 0.7 {
        "medium"
    } else {
        "low"
    }
}

pub fn evidence_kind_for_path(path: &str) -> &'static str {
    if path.starts_with(".github/workflows") {
        "workflow-command"
    } else if path.starts_with("agent/") {
        "policy-manifest"
    } else if path.starts_with("docs/") {
        "documentation"
    } else {
        "repository-scan"
    }
}

pub fn rerun_command_for_lane(lane: Option<&str>) -> &'static str {
    match lane.unwrap_or("audit") {
        "security" => "just security",
        "contract" => "just fast",
        "db" => "just fast",
        "db-migration-analyze" => {
            "cargo run -p jankurai -- migrate . --analyze --json target/jankurai/migration-report.json"
        }
        "copy-code" => {
            "cargo run -p jankurai -- copy-code . --json target/jankurai/copy-code.json --md target/jankurai/copy-code.md"
        }
        "web" | "e2e" => "just ux-qa",
        "fast" => "just fast",
        "release" => "just check",
        _ => "just score",
    }
}

pub fn finding_fingerprint(
    rule_id: &str,
    category: &str,
    path: &str,
    problem: &str,
    evidence: &[String],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(rule_id.as_bytes());
    hasher.update(b"\0");
    hasher.update(category.as_bytes());
    hasher.update(b"\0");
    hasher.update(path.as_bytes());
    hasher.update(b"\0");
    hasher.update(problem.as_bytes());
    for item in evidence {
        hasher.update(b"\0");
        hasher.update(item.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

pub fn tlr_for(category: &str) -> Option<&'static str> {
    Some(match category {
        "security" => "Security",
        "python" => "Business truth",
        "data" => "Contracts/data",
        "test" => "Verification",
        "audit" => "Context/setup",
        "generated" => "Contracts/data",
        "boundary" => "Contracts/data",
        "context" => "Context/setup",
        "vibe" => "Entropy",
        "shape" => "Entropy",
        "observability" => "Repair",
        "docs" => "Context/setup",
        "proof" => "Verification",
        "stack" => "Context/setup",
        "ux-qa" => "Verification and rendered UX",
        "exceptions" => "Repair",
        _ => return None,
    })
}

pub fn lane_for(category: &str) -> Option<&'static str> {
    Some(match category {
        "security" => "security",
        "python" => "contract",
        "data" => "db",
        "test" => "fast",
        "audit" => "audit",
        "generated" => "contract",
        "boundary" => "contract",
        "context" => "fast",
        "vibe" => "fast",
        "shape" => "fast",
        "observability" => "observability",
        "docs" => "audit",
        "proof" => "fast",
        "stack" => "audit",
        "ux-qa" => "web",
        "exceptions" => "observability",
        _ => return None,
    })
}

fn owner_for_path(ctx: &AuditContext, rel_path: &str) -> Option<String> {
    use serde::Deserialize;
    use std::collections::HashMap;

    #[derive(Deserialize)]
    struct OwnerMapFile {
        owners: HashMap<String, String>,
    }

    if let Ok(text) = std::fs::read_to_string(ctx.root.join("agent/owner-map.json")) {
        if let Ok(parsed) = serde_json::from_str::<OwnerMapFile>(&text) {
            let mut entries: Vec<_> = parsed.owners.iter().collect();
            entries.sort_by(|a, b| {
                b.0.len()
                    .cmp(&a.0.len())
                    .then_with(|| a.0.cmp(b.0))
                    .then_with(|| a.1.cmp(b.1))
            });
            for (prefix, owner) in entries {
                if rel_path == prefix || rel_path.starts_with(prefix) {
                    return Some((*owner).clone());
                }
            }
        }
    }
    for (prefix, owner) in OWNER_MAP_PREFIXES {
        if rel_path == *prefix || rel_path.starts_with(prefix) {
            return Some((*owner).to_string());
        }
    }
    None
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;
    use crate::model::FileInfo;
    use tempfile::tempdir;

    fn ctx_with_owner_map(json: &str) -> AuditContext {
        let dir = tempdir().unwrap();
        let agent_dir = dir.path().join("agent");
        std::fs::create_dir_all(&agent_dir).unwrap();
        std::fs::write(agent_dir.join("owner-map.json"), json).unwrap();
        let root = dir.keep();
        AuditContext {
            root,
            all_files: vec![FileInfo {
                rel_path: "README.md".into(),
                name: "README.md".into(),
                suffix: ".md".into(),
                size: 0,
                line_count: 1,
                text: String::new(),
                is_generated: false,
                is_code: false,
            }],
            scope_files: vec![],
            scope_paths: vec![],
            self_audit: false,
            boundary_reclassifications: vec![],
            copy_code: None,
            current_bundle_size: Default::default(),
            cli_mobile_root: None,
        }
    }

    #[test]
    fn fingerprint_is_stable_for_identical_inputs() {
        let a = finding_fingerprint(
            "HLT-001-DEAD-MARKER",
            "vibe",
            "README.md",
            "problem",
            &["evidence-one".into(), "evidence-two".into()],
        );
        let b = finding_fingerprint(
            "HLT-001-DEAD-MARKER",
            "vibe",
            "README.md",
            "problem",
            &["evidence-one".into(), "evidence-two".into()],
        );
        let c = finding_fingerprint(
            "HLT-001-DEAD-MARKER",
            "vibe",
            "README.md",
            "problem changed",
            &["evidence-one".into(), "evidence-two".into()],
        );

        assert_eq!(a, b);
        assert!(a.starts_with("sha256:"));
        assert_ne!(a, c);
    }

    #[test]
    fn owner_routing_prefers_more_specific_prefixes() {
        let ctx = ctx_with_owner_map(
            r#"{"owners":{"crates/":"workspace","crates/domain/":"domain","README.md":"workspace"}}"#,
        );
        let mut builder = FindingBuilder::new(&ctx);
        builder.add_with_rule(
            "HLT-006-DIRECT-DB-WRONG-LAYER",
            "crates/domain/src/lib.rs",
            "problem",
            "fix",
            vec!["evidence".into()],
            Some(12),
            Some("sqlx::".into()),
            Some("domain layer must not own DB access".into()),
        );
        let finding = builder.into_findings().pop().expect("one finding");
        assert_eq!(finding.owner.as_deref(), Some("domain"));
        assert_eq!(finding.matched_term.as_deref(), Some("sqlx::"));
        assert!(finding.reason.as_deref().unwrap().contains("domain layer"));
    }

    // ---- jk-369.4: §7.1 evidence-redaction tests --------------------

    #[test]
    fn pointer_format_json_pointer_grammar_accepts_and_rejects() {
        // RFC 6901: empty string is root; otherwise leading slash and only
        // `~0`/`~1` escapes are permitted.
        let path = std::path::Path::new("android/assetlinks.json");

        // ACCEPT: empty (document root).
        assert!(
            FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
                path,
                format: PointerFormat::JsonPointer,
                pointer: "",
            })
            .is_ok()
        );

        // ACCEPT: deep pointer from the §7.1 worked example.
        let ok = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::JsonPointer,
            pointer: "/0/target/package_name",
        });
        assert!(ok.is_ok(), "rejected valid pointer: {ok:?}");
        let lines = ok.unwrap();
        assert!(lines
            .iter()
            .any(|l| l.starts_with("manifest-key: /0/target")));

        // ACCEPT: `~0` (literal `~`) and `~1` (literal `/`) escapes.
        assert!(
            FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
                path,
                format: PointerFormat::JsonPointer,
                pointer: "/a~1b/c~0d",
            })
            .is_ok()
        );

        // REJECT: missing leading slash.
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::JsonPointer,
            pointer: "applinks/details/0/appIDs",
        });
        assert!(matches!(bad, Err(EvidenceError::JsonPointerInvalid(_))));

        // REJECT: bracketed array index (`[0]` is plist/XPath syntax, not RFC 6901).
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::JsonPointer,
            pointer: "/applinks/details[0]/appIDs",
        });
        assert!(matches!(bad, Err(EvidenceError::JsonPointerInvalid(_))));

        // REJECT: dangling `~` not followed by `0` or `1`.
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::JsonPointer,
            pointer: "/foo~2bar",
        });
        assert!(matches!(bad, Err(EvidenceError::JsonPointerInvalid(_))));
    }

    #[test]
    fn pointer_format_plist_key_path_grammar() {
        let path = std::path::Path::new("ios/MyApp/Info.plist");

        // ACCEPT: single key.
        assert!(
            FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
                path,
                format: PointerFormat::PlistKeyPath,
                pointer: "NSCameraUsageDescription",
            })
            .is_ok()
        );

        // ACCEPT: slash-joined nested keys (the §7.1 worked example).
        let ok = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::PlistKeyPath,
            pointer: "NSAppTransportSecurity/NSAllowsArbitraryLoads",
        });
        assert!(ok.is_ok(), "rejected valid plist key path: {ok:?}");

        // ACCEPT: bracketed array index for the rare `<array>` case (§7.1
        // line 2799 — `NSPrivacyAccessedAPITypes[0]/NSPrivacyAccessedAPIType`).
        assert!(
            FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
                path,
                format: PointerFormat::PlistKeyPath,
                pointer: "NSPrivacyAccessedAPITypes/[0]/NSPrivacyAccessedAPIType",
            })
            .is_ok()
        );

        // REJECT: empty string.
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::PlistKeyPath,
            pointer: "",
        });
        assert!(matches!(bad, Err(EvidenceError::PlistKeyPathInvalid(_))));

        // REJECT: leading slash (no document-root concept for plist).
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::PlistKeyPath,
            pointer: "/NSCameraUsageDescription",
        });
        assert!(matches!(bad, Err(EvidenceError::PlistKeyPathInvalid(_))));

        // REJECT: empty segment in the middle (`//`).
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::PlistKeyPath,
            pointer: "NSAppTransportSecurity//NSAllowsArbitraryLoads",
        });
        assert!(matches!(bad, Err(EvidenceError::PlistKeyPathInvalid(_))));

        // REJECT: segment beginning with a digit (looks like array index
        // but missing the brackets).
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::PlistKeyPath,
            pointer: "NSAppTransportSecurity/0",
        });
        assert!(matches!(bad, Err(EvidenceError::PlistKeyPathInvalid(_))));
    }

    #[test]
    fn pointer_format_xpath_grammar_with_android_namespace() {
        let path = std::path::Path::new("android/app/src/main/AndroidManifest.xml");

        // ACCEPT: the §7.1 worked example — namespaced attribute predicate.
        let ok = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::Xpath,
            pointer: "/manifest/uses-permission[@android:name='android.permission.CAMERA']",
        });
        assert!(ok.is_ok(), "rejected valid xpath: {ok:?}");
        let lines = ok.unwrap();
        assert!(lines
            .iter()
            .any(|l| l.starts_with("manifest-key: /manifest")));

        // ACCEPT: local-name fallback form (§7.1 line 2813).
        assert!(FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::Xpath,
            pointer: "/manifest/uses-permission[@*[local-name()='name']='android.permission.CAMERA']",
        })
        .is_ok());

        // REJECT: unbound namespace prefix.
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::Xpath,
            pointer: "/manifest/uses-permission[@notbound:name='x']",
        });
        assert!(matches!(
            bad,
            Err(EvidenceError::XpathInvalid(
                crate::audit::xpath::XPathError::UnboundNamespacePrefix(_)
            ))
        ));

        // REJECT: unterminated literal.
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::Xpath,
            pointer: "/manifest/uses-permission[@android:name='unterminated",
        });
        assert!(matches!(bad, Err(EvidenceError::XpathInvalid(_))));

        // REJECT: empty expression.
        let bad = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::Xpath,
            pointer: "",
        });
        assert!(matches!(
            bad,
            Err(EvidenceError::XpathInvalid(
                crate::audit::xpath::XPathError::Empty
            ))
        ));
    }

    #[test]
    fn xpath_concat_workaround_handles_mixed_quote_attribute_value() {
        use crate::audit::xpath::escape_string_literal;

        // Exact worked example from jk-369.4 bead notes and §7.1 lines
        // 2962-2978. A manifest attribute value containing **both** single
        // and double quotes cannot be a single XPath 1.0 literal — the
        // detector must emit the `concat()` form.
        let input = "key with 'mixed' and \"quotes\"";
        let escaped = escape_string_literal(input);

        // The escaped form is the canonical concat() expression.
        let expected = r#"concat('key with ', "'", 'mixed', "'", ' and "quotes"')"#;
        assert_eq!(escaped, expected);

        // Spliced into an attribute-predicate XPath, the whole expression
        // must round-trip the `evidence_redacted` compile-check.
        let pointer = format!("/resources/string[@name={}]", escaped);
        let path = std::path::Path::new("android/app/src/main/res/values/strings.xml");
        let ok = FindingBuilder::evidence_redacted(RedactedEvidence::ManifestKey {
            path,
            format: PointerFormat::Xpath,
            pointer: &pointer,
        });
        assert!(
            ok.is_ok(),
            "xpath compile-check rejected concat() workaround: {ok:?}"
        );

        // Single-quote-only and double-quote-only values fall back to plain
        // alternate quoting per §7.1 lines 2822-2825 — pin those too so a
        // regression that broke the dispatcher would be caught here.
        assert_eq!(escape_string_literal("O'Brien"), "\"O'Brien\"");
        assert_eq!(escape_string_literal("plain"), "'plain'");
    }

    #[test]
    fn add_draft_preserves_semantic_evidence() {
        let ctx = ctx_with_owner_map(r#"{"owners":{"README.md":"workspace"}}"#);
        let mut builder = FindingBuilder::new(&ctx);
        builder.add_draft(FindingDraft {
            rule_id: "HLT-007-HANDWRITTEN-CONTRACT",
            path: "README.md".into(),
            problem: "handwritten mirror detected".into(),
            fix: "regenerate the contract".into(),
            evidence: vec!["import edge".into(), "generated contract absent".into()],
            line: Some(4),
            matched_term: Some("contracts/generated".into()),
            reason: Some("manual mirror is drifting from generated source".into()),
        });
        let finding = builder.into_findings().pop().expect("one finding");
        assert_eq!(
            finding.rule_id.as_deref(),
            Some("HLT-007-HANDWRITTEN-CONTRACT")
        );
        assert_eq!(finding.matched_term.as_deref(), Some("contracts/generated"));
        assert_eq!(
            finding.reason.as_deref(),
            Some("manual mirror is drifting from generated source")
        );
        assert_eq!(finding.owner.as_deref(), Some("workspace"));
    }
}

pub fn dimension_soft_route(
    name: &str,
) -> (&'static str, &'static str, &'static str, &'static str) {
    match name {
        "Ownership and navigation surface" => (
            "context",
            "agent/owner-map.json",
            "HLT-003-OWNERLESS-PATH",
            "tighten owner/test maps and root routing until agents can localize ownership without inference",
        ),
        "Contract and boundary integrity" => (
            "boundary",
            "agent/boundaries.toml",
            "HLT-007-HANDWRITTEN-CONTRACT",
            "add generated contracts and boundary checks for public APIs, data access, and cross-runtime seams",
        ),
        "Proof lanes and test routing" => (
            "proof",
            "agent/test-map.json",
            "HLT-004-UNMAPPED-PROOF",
            "route each owned path to a deterministic proof command and make the lane executable in CI",
        ),
        "Security and supply-chain posture" => (
            "security",
            ".github/workflows/jankurai.yml",
            "HLT-016-SUPPLY-CHAIN-DRIFT",
            "wire secret, dependency, provenance, and workflow scans into an operational CI lane",
        ),
        "Code shape and semantic surface" => (
            "shape",
            ".",
            "HLT-001-DEAD-MARKER",
            "split large or ambiguous authored code into smaller semantic modules with focused tests",
        ),
        "Data truth and workflow safety" => (
            "data",
            "db/",
            "HLT-006-DIRECT-DB-WRONG-LAYER",
            "move durable truth into migrations, constraints, adapters, and application-owned transactions",
        ),
        "Observability and repair evidence" => (
            "observability",
            "docs/testing.md",
            "HLT-017-OPAQUE-OBSERVABILITY",
            "add structured errors, telemetry, and repair receipts that tell the next agent where to rerun proof",
        ),
        "Context economy and agent instructions" => (
            "context",
            "AGENTS.md",
            "HLT-015-CONTEXT-SETUP-GAP",
            "keep root guidance short and route durable detail through agent-readable manifests and docs",
        ),
        "Python containment and polyglot hygiene" => (
            "python",
            "python/ai-service",
            "HLT-005-PYTHON-PRODUCT-TRUTH",
            "remove Python unless it is a dated advanced-ML/data exception and move product truth into Rust, SQL, and generated contracts",
        ),
        "Build speed signals" => (
            "proof",
            "Justfile",
            "HLT-018-PERF-CONCURRENCY-DRIFT",
            "add fast deterministic build/test targets, caches, and narrow proof lanes for agent iteration",
        ),
        "Jankurai tool adoption and CI replacement" => (
            "audit",
            "agent/tool-adoption.toml",
            "HLT-020-CI-HARDENING-GAP",
            "add the next highest-value Jankurai-backed CI lane and upload the expected artifact evidence",
        ),
        _ => (
            "audit",
            "agent/audit-policy.toml",
            "HLT-017-OPAQUE-OBSERVABILITY",
            "add a rule-specific repair route for this below-floor dimension",
        ),
    }
}
