use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use jankurai::audit::{rule_registry, rules};

#[test]
fn rule_registry_ids_are_unique() {
    let mut seen = HashSet::new();
    for rule in rule_registry() {
        assert!(
            seen.insert(rule.id),
            "duplicate rule id in registry: {}",
            rule.id
        );
    }
}

#[test]
fn hlt014_a11y_gap_is_registered() {
    let rule = rules::lookup("HLT-014-A11Y-GAP").expect("HLT-014-A11Y-GAP must exist in registry");
    assert_eq!(rule.id, "HLT-014-A11Y-GAP");
    assert_eq!(rule.category, "ux-qa");
    assert_eq!(rule.lane, "web");
}

#[test]
fn hlt021_destructive_migration_is_registered() {
    let rule = rules::lookup("HLT-021-DESTRUCTIVE-MIGRATION")
        .expect("HLT-021-DESTRUCTIVE-MIGRATION must exist in registry");
    assert_eq!(rule.id, "HLT-021-DESTRUCTIVE-MIGRATION");
    assert_eq!(rule.category, "data");
    assert_eq!(rule.lane, "db-migration-analyze");
}

#[test]
fn vibe_coverage_rules_are_registered() {
    for (rule_id, lane) in [
        ("HLT-022-AUTHZ-ISOLATION-GAP", "db"),
        ("HLT-023-INPUT-BOUNDARY-GAP", "security"),
        ("HLT-024-AGENT-TOOL-SUPPLY-GAP", "security"),
        ("HLT-025-RELEASE-READINESS-GAP", "release"),
        ("HLT-026-COST-BUDGET-GAP", "release"),
        ("HLT-027-HUMAN-REVIEW-EVIDENCE-GAP", "audit"),
    ] {
        let rule = rules::lookup(rule_id).unwrap_or_else(|| panic!("{rule_id} must exist"));
        assert_eq!(rule.id, rule_id);
        assert_eq!(rule.lane, lane);
        assert_eq!(rule.status, rules::RuleStatus::Stable);
        assert!(!rule.tlr.trim().is_empty());
        assert!(!rule.docs_url.trim().is_empty());
    }
}

#[test]
fn boundary_evidence_gap_rule_is_registered() {
    let rule = rules::lookup("HLT-028-BOUNDARY-EVIDENCE-GAP")
        .expect("HLT-028-BOUNDARY-EVIDENCE-GAP must exist in registry");
    assert_eq!(rule.category, "boundary");
    assert_eq!(rule.cap_key, Some("boundary-reclassification-evidence-gap"));
    assert_eq!(rule.status, rules::RuleStatus::Stable);
}

#[test]
fn reference_profile_structure_rule_is_registered() {
    let rule = rules::lookup("HLT-038-REFERENCE-PROFILE-STRUCTURE-GAP")
        .expect("HLT-038-REFERENCE-PROFILE-STRUCTURE-GAP must exist in registry");
    assert_eq!(rule.category, "context");
    assert_eq!(rule.lane, "fast");
    assert_eq!(rule.cap_key, None);
    assert_eq!(rule.status, rules::RuleStatus::Stable);
}

#[test]
fn web_security_and_repo_rot_rules_are_registered() {
    let web = rules::lookup("HLT-039-WEB-SECURITY-BAD-BEHAVIOR")
        .expect("HLT-039-WEB-SECURITY-BAD-BEHAVIOR must exist in registry");
    assert_eq!(web.category, "security");
    assert_eq!(web.lane, "security");
    assert_eq!(web.cap_key, Some("web-security-bad-behavior"));
    assert_eq!(web.status, rules::RuleStatus::Stable);

    let rot = rules::lookup("HLT-040-REPO-ROT-BAD-BEHAVIOR")
        .expect("HLT-040-REPO-ROT-BAD-BEHAVIOR must exist in registry");
    assert_eq!(rot.category, "context");
    assert_eq!(rot.lane, "audit");
    assert_eq!(rot.cap_key, Some("repo-rot-bad-behavior"));
    assert_eq!(rot.status, rules::RuleStatus::Stable);
}

#[test]
fn copy_code_rule_is_registered() {
    let rule = rules::lookup("HLT-043-COPY-PASTE-BAD-BEHAVIOR")
        .expect("HLT-043-COPY-PASTE-BAD-BEHAVIOR must exist in registry");
    assert_eq!(rule.category, "copy-code");
    assert_eq!(rule.lane, "copy-code");
    assert_eq!(rule.cap_key, Some("severe-duplication-in-product-code"));
    assert_eq!(rule.docs_url, "docs/BAD_COPY.md");
    assert_eq!(rule.status, rules::RuleStatus::Stable);
}

#[test]
fn language_bad_behavior_rules_are_registered() {
    for (rule_id, category, lane, cap_key) in [
        (
            "HLT-029-RUST-BAD-BEHAVIOR",
            "security",
            "fast",
            Some("rust-bad-behavior"),
        ),
        (
            "HLT-030-SQL-BAD-BEHAVIOR",
            "data",
            "db",
            Some("sql-bad-behavior"),
        ),
        (
            "HLT-031-TYPESCRIPT-BAD-BEHAVIOR",
            "boundary",
            "fast",
            Some("typescript-bad-behavior"),
        ),
        (
            "HLT-032-DOCKER-BAD-BEHAVIOR",
            "security",
            "security",
            Some("docker-bad-behavior"),
        ),
        (
            "HLT-033-PYTHON-BAD-BEHAVIOR",
            "python",
            "contract",
            Some("python-bad-behavior"),
        ),
        (
            "HLT-034-CI-BAD-BEHAVIOR",
            "security",
            "security",
            Some("ci-bad-behavior"),
        ),
        (
            "HLT-035-GIT-BAD-BEHAVIOR",
            "agent",
            "audit",
            Some("git-bad-behavior"),
        ),
        (
            "HLT-036-GITTOOLS-BAD-BEHAVIOR",
            "agent",
            "audit",
            Some("gittools-bad-behavior"),
        ),
        (
            "HLT-037-RELEASE-BAD-BEHAVIOR",
            "release",
            "release",
            Some("release-bad-behavior"),
        ),
    ] {
        let rule = rules::lookup(rule_id).unwrap_or_else(|| panic!("{rule_id} must exist"));
        assert_eq!(rule.category, category);
        assert_eq!(rule.lane, lane);
        assert_eq!(rule.cap_key, cap_key);
        assert_eq!(rule.status, rules::RuleStatus::Stable);
        assert!(!rule.docs_url.trim().is_empty());
    }
}

#[test]
fn mobile_rules_are_registered() {
    // Per `docs/decisions/mobile_app_support_plan.md` sec 6.6 §F + R6-3.
    // Table-driven assertion over the 8 mobile-family rules. Values pulled
    // from `crates/jankurai/src/audit/rules.rs` (the rule registry is the
    // canonical source per `docs/BAD_MOBILE.md` "Rules emitting from this doc"
    // note). The catalog rule IDs use the canonical suffixed names
    // (`-MOBILE-SECRETS`, `-MOBILE-PERMISSIONS`, etc) — sec 6.6 §C catalog
    // assertion forbids split IDs.
    //
    // Each row asserts:
    //   - rule registered (lookup returns Some)
    //   - category matches the registry value verbatim
    //   - lane matches the registry value verbatim
    //   - cap_key matches (None or Some(...) — distinguishes the
    //     dimension-driven rules from the cap-bearing ones)
    //   - status == Stable (v1 ships all 8 mobile rules at Stable)
    //   - docs_url is the documented `docs/BAD_*.md` path (non-empty +
    //     points at a real catalog file — sec 6.6 §F)
    //
    // Test fails closed: any missing / mismatched entry diagnoses the rule
    // by ID so the operator sees which rule drifted.
    //
    // Tuple layout: (rule_id, category, lane, cap_key, status, docs_url).
    // Aliased to keep clippy::type_complexity quiet while preserving the
    // table-driven shape of the assertion below.
    type ExpectedRule<'a> = (
        &'a str,
        &'a str,
        &'a str,
        Option<&'a str>,
        rules::RuleStatus,
        &'a str,
    );
    let expected: &[ExpectedRule<'_>] = &[
        (
            "HLT-044-MOBILE-SECRETS",
            "security",
            "security",
            Some("secret-like-content-detected"),
            rules::RuleStatus::Stable,
            "docs/BAD_MOBILE.md",
        ),
        (
            "HLT-045-MOBILE-PERMISSIONS",
            "security",
            "security",
            None,
            rules::RuleStatus::Stable,
            "docs/BAD_MOBILE.md",
        ),
        (
            "HLT-046-MOBILE-PRIVACY-MANIFEST",
            "mobile-platform",
            "mobile-fast",
            None,
            rules::RuleStatus::Stable,
            "docs/BAD_IOS.md",
        ),
        (
            "HLT-047-MOBILE-STORAGE",
            "security",
            "security",
            Some("mobile-storage-key-sensitive"),
            rules::RuleStatus::Stable,
            "docs/BAD_MOBILE.md",
        ),
        (
            "HLT-048-MOBILE-NATIVE-ARCH",
            "security",
            "fast",
            None,
            rules::RuleStatus::Stable,
            "docs/BAD_RN.md",
        ),
        (
            "HLT-049-MOBILE-BUNDLE-SIZE",
            "mobile-perf",
            "mobile-bundle",
            None,
            rules::RuleStatus::Stable,
            "docs/BAD_MOBILE.md",
        ),
        (
            "HLT-050-MOBILE-DEEPLINK-TRUST",
            "security",
            "security",
            None,
            rules::RuleStatus::Stable,
            "docs/BAD_IOS.md",
        ),
        (
            "HLT-051-MOBILE-A11Y",
            "a11y",
            "fast",
            None,
            rules::RuleStatus::Stable,
            "docs/BAD_RN.md",
        ),
    ];
    for (rule_id, category, lane, cap_key, status, docs_url) in expected.iter().copied() {
        let rule = rules::lookup(rule_id)
            .unwrap_or_else(|| panic!("mobile rule {rule_id} missing from registry (sec 6.6 §F)"));
        assert_eq!(
            rule.category, category,
            "{rule_id} category mismatch: registry says {} expected {category}",
            rule.category
        );
        assert_eq!(
            rule.lane, lane,
            "{rule_id} lane mismatch: registry says {} expected {lane}",
            rule.lane
        );
        assert_eq!(
            rule.cap_key, cap_key,
            "{rule_id} cap_key mismatch: registry says {:?} expected {cap_key:?}",
            rule.cap_key
        );
        assert_eq!(
            rule.status, status,
            "{rule_id} status mismatch (v1 ships at Stable per sec 6.6 §F)"
        );
        assert_eq!(
            rule.docs_url, docs_url,
            "{rule_id} docs_url mismatch: registry says {} expected {docs_url}",
            rule.docs_url
        );
        assert!(
            !rule.docs_url.trim().is_empty(),
            "{rule_id} docs_url is empty"
        );
        let docs_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join(rule.docs_url);
        assert!(
            docs_path.is_file(),
            "{rule_id} docs_url points at missing file: {}",
            docs_path.display()
        );
    }
}

#[test]
fn bad_mobile_md_carries_remediation_subsections() {
    // Per `docs/decisions/mobile_app_support_plan.md` sec 6.6 §F + R6-3 + R7-1.
    // `docs/BAD_MOBILE.md` is the adopter-facing remediation catalog for the
    // mobile rule family. This test asserts the catalog content stays
    // structurally complete:
    //
    //   1. Per-pattern-class subsection appears within 30 lines of each
    //      `## HLT-04X` header (HLT-044 + HLT-047 per the §F dispatch tables).
    //   2. Each subsection carries at least one bullet matching the
    //      secure-storage remediation taxonomy
    //      (Keychain | EncryptedSharedPreferences | SecureStore | env var) —
    //      this is the load-bearing R7-1 remediation signal.
    //   3. Each subsection includes at least one fenced code block (the
    //      remediation diff that shows the secure-storage migration).
    //   4. Under `## HLT-044`, the allowlist signal-taxonomy table carries at
    //      least 6 data rows matching the 6 signal labels documented in
    //      sec 6.8 (R7-1 signal-taxonomy assertion).
    //
    // Fails closed: each assertion names the missing element verbatim so an
    // operator can diff the catalog against the assertion list.
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let doc_path = repo.join("docs/BAD_MOBILE.md");
    let doc = fs::read_to_string(&doc_path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", doc_path.display()));
    let lines: Vec<&str> = doc.lines().collect();

    // Locate the `## HLT-04X` headers — HLT-044 and HLT-047 ship with full
    // per-pattern-class subsections in v1; the other mobile rules point at
    // BAD_MOBILE.md but reuse a shared "Known Best Practices" section, not
    // their own pattern-class subsections.
    fn find_h2(lines: &[&str], hlt_id: &str) -> usize {
        lines
            .iter()
            .position(|line| {
                let trimmed = line.trim_start();
                trimmed.starts_with("## ") && trimmed.contains(hlt_id)
            })
            .unwrap_or_else(|| {
                panic!(
                    "BAD_MOBILE.md missing `## {hlt_id} …` header — \
                     per sec 6.6 §F the mobile catalog must carry an H2 \
                     section per hard-class rule"
                )
            })
    }

    let hlt044_idx = find_h2(&lines, "HLT-044");
    let hlt047_idx = find_h2(&lines, "HLT-047");

    // Find the next `## ` header after `start` so each per-rule check stays
    // scoped within the rule's own section. Returns `lines.len()` if no later
    // H2 exists (the rule's section runs to EOF).
    fn next_h2(lines: &[&str], start: usize) -> usize {
        lines
            .iter()
            .enumerate()
            .skip(start + 1)
            .find_map(|(idx, line)| {
                let trimmed = line.trim_start();
                if trimmed.starts_with("## ") && !trimmed.starts_with("### ") {
                    Some(idx)
                } else {
                    None
                }
            })
            .unwrap_or(lines.len())
    }

    let hlt044_end = next_h2(&lines, hlt044_idx);
    let hlt047_end = next_h2(&lines, hlt047_idx);

    // Per-pattern-class subsection assertions. Each subsection is an
    // `#### <pattern-id>` H4 in BAD_MOBILE.md. Per sec 6.6 §F the subsection
    // must (a) exist within the parent `## HLT-04X` section, and (b) carry
    // its required remediation content (secure-storage bullet + fenced code
    // block) within 30 lines of the subsection's own header — the
    // "structurally coherent subsection" locality check.
    let hlt044_pattern_classes = [
        "aws_access_key_id",
        "stripe_live_secret",
        "generic_high_entropy",
    ];
    let hlt047_pattern_classes = [
        "looks_like_credential",
        "looks_like_token",
        "looks_like_session",
        "looks_like_pii",
    ];

    fn assert_subsection_present(
        lines: &[&str],
        h2_idx: usize,
        section_end: usize,
        pattern_id: &str,
        rule_id: &str,
    ) -> (usize, usize) {
        // The subsection header is `#### <pattern_id>` (markdown H4). The
        // subsection body runs to the next H4 or H3 within the rule's
        // section (whichever comes first).
        let header_idx = lines
            .iter()
            .enumerate()
            .skip(h2_idx)
            .take(section_end - h2_idx)
            .find_map(|(idx, line)| {
                let trimmed = line.trim_start();
                if (trimmed.starts_with("#### ") || trimmed.starts_with("### "))
                    && trimmed.contains(pattern_id)
                {
                    Some(idx)
                } else {
                    None
                }
            })
            .unwrap_or_else(|| {
                panic!(
                    "BAD_MOBILE.md `## {rule_id}` section missing per-pattern-class \
                     subsection for `{pattern_id}` — sec 6.6 §F requires one H4 \
                     subsection per pattern class"
                )
            });
        // Find the end of this subsection: the next `####`/`###`/`##` header
        // within the rule's section.
        let sub_end = lines
            .iter()
            .enumerate()
            .skip(header_idx + 1)
            .take(section_end - header_idx - 1)
            .find_map(|(idx, line)| {
                let trimmed = line.trim_start();
                if trimmed.starts_with("#### ")
                    || trimmed.starts_with("### ")
                    || (trimmed.starts_with("## ") && !trimmed.starts_with("### "))
                {
                    Some(idx)
                } else {
                    None
                }
            })
            .unwrap_or(section_end);
        (header_idx, sub_end)
    }

    fn assert_subsection_remediation_within_30_lines(
        lines: &[&str],
        sub_start: usize,
        sub_end: usize,
        pattern_id: &str,
        rule_id: &str,
    ) {
        // Sec 6.6 §F requires the structurally-significant content
        // (secure-storage bullet + fenced code block) sit within 30 lines of
        // the subsection's own H4 header. A subsection that runs past 30
        // lines without showing remediation content is treated as drifted.
        let window_end = std::cmp::min(sub_start + 30, sub_end);
        let window = &lines[sub_start..window_end];
        let body: String = window
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let has_signal = line_carries_secure_storage_signal(&body);
        let fence_count = window
            .iter()
            .filter(|line| line.trim_start().starts_with("```"))
            .count();
        assert!(
            has_signal && fence_count >= 1,
            "BAD_MOBILE.md `{pattern_id}` subsection under `## {rule_id}` does not \
             carry both a secure-storage bullet and a fenced code block within 30 \
             lines of its `#### {pattern_id}` header (signal_present={has_signal}, \
             fence_lines_in_window={fence_count}) — sec 6.6 §F requires per-pattern-\
             class subsections to be structurally coherent within a 30-line window"
        );
    }

    // Secure-storage remediation bullet matcher. Accepts any of:
    //   - "Keychain"
    //   - "EncryptedSharedPreferences"
    //   - "SecureStore" (the API class, not "secure storage" prose)
    //   - "env var" / "env vars" / "environment variable"
    // Case-insensitive per the spec.
    fn line_carries_secure_storage_signal(line: &str) -> bool {
        let lower = line.to_lowercase();
        lower.contains("keychain")
            || lower.contains("encryptedsharedpreferences")
            || lower.contains("securestore")
            || lower.contains("env var")
            || lower.contains("env-var")
            || lower.contains("environment variable")
    }

    fn assert_subsection_carries_secure_storage_bullet(
        lines: &[&str],
        sub_start: usize,
        sub_end: usize,
        pattern_id: &str,
        rule_id: &str,
    ) {
        // Bullets in BAD_MOBILE.md may wrap across multiple lines (e.g. the
        // HLT-044 `aws_access_key_id` "use an env var ..." bullet spans 4
        // wrapped lines). Join the subsection content into a single haystack
        // and collapse whitespace so a wrapped bullet still counts.
        let body: String = lines[sub_start..sub_end]
            .join(" ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let has_signal = line_carries_secure_storage_signal(&body);
        assert!(
            has_signal,
            "BAD_MOBILE.md `{pattern_id}` subsection under `## {rule_id}` carries no \
             bullet matching /Keychain|EncryptedSharedPreferences|SecureStore|env var/i \
             — sec 6.6 §F requires the secure-storage remediation signal in every \
             pattern-class subsection"
        );
    }

    fn assert_subsection_has_fenced_block(
        lines: &[&str],
        sub_start: usize,
        sub_end: usize,
        pattern_id: &str,
        rule_id: &str,
    ) {
        let fence_count = lines[sub_start..sub_end]
            .iter()
            .filter(|line| line.trim_start().starts_with("```"))
            .count();
        assert!(
            fence_count >= 2 && fence_count % 2 == 0,
            "BAD_MOBILE.md `{pattern_id}` subsection under `## {rule_id}` carries no \
             closed fenced code block (found {fence_count} fence lines) — sec 6.6 §F \
             requires a remediation diff per pattern class"
        );
    }

    for pattern_id in hlt044_pattern_classes.iter().copied() {
        let (sub_start, sub_end) =
            assert_subsection_present(&lines, hlt044_idx, hlt044_end, pattern_id, "HLT-044");
        assert_subsection_carries_secure_storage_bullet(
            &lines, sub_start, sub_end, pattern_id, "HLT-044",
        );
        assert_subsection_has_fenced_block(&lines, sub_start, sub_end, pattern_id, "HLT-044");
        assert_subsection_remediation_within_30_lines(
            &lines, sub_start, sub_end, pattern_id, "HLT-044",
        );
    }
    for pattern_id in hlt047_pattern_classes.iter().copied() {
        let (sub_start, sub_end) =
            assert_subsection_present(&lines, hlt047_idx, hlt047_end, pattern_id, "HLT-047");
        assert_subsection_carries_secure_storage_bullet(
            &lines, sub_start, sub_end, pattern_id, "HLT-047",
        );
        assert_subsection_has_fenced_block(&lines, sub_start, sub_end, pattern_id, "HLT-047");
        assert_subsection_remediation_within_30_lines(
            &lines, sub_start, sub_end, pattern_id, "HLT-047",
        );
    }

    // R7-1 signal-taxonomy assertion. Under `## HLT-044`, at least 6 data
    // rows match the 6 signal labels per sec 6.8:
    //   1. Suppressed-count summary
    //   2. Overdue entry
    //   3. Unknown owner
    //   4. Malformed entry
    //   5. Overbroad entry  (table may use "Overbroad entry / aggregate
    //      over-use" — match by `overbroad`)
    //   6. File-level malformed
    let hlt044_section = &lines[hlt044_idx..hlt044_end];
    let signal_labels = [
        ("Suppressed-count summary", "suppressed-count summary"),
        ("Overdue entry", "overdue entry"),
        ("Unknown owner", "unknown owner"),
        ("Malformed entry", "malformed entry"),
        ("Overbroad entry", "overbroad entry"),
        ("File-level malformed", "file-level malformed"),
    ];
    for (label, needle) in signal_labels.iter().copied() {
        let in_table_row = hlt044_section.iter().any(|line| {
            let lower = line.to_lowercase();
            line.trim_start().starts_with('|') && lower.contains(needle)
        });
        assert!(
            in_table_row,
            "BAD_MOBILE.md `## HLT-044` allowlist signal-taxonomy table missing data \
             row for signal label `{label}` — R7-1 requires all 6 signal labels from \
             sec 6.8 in the HLT-044 table"
        );
    }
    // Sanity: at least 6 data rows. A "data row" is a `|...|...|` line that
    // is not the header separator (no `---`) inside the HLT-044 section.
    // The §6.8 taxonomy table has 1 header row + 6 data rows = 7 `|`-rows
    // minimum; require >= 7 to guard against future header-table additions
    // while still confirming all 6 signal-label data rows are present.
    let data_row_count = hlt044_section
        .iter()
        .filter(|line| {
            let trimmed = line.trim_start();
            trimmed.starts_with('|') && !trimmed.contains("---")
        })
        .count();
    assert!(
        data_row_count >= 7,
        "BAD_MOBILE.md `## HLT-044` section carries fewer than 6 data rows in its \
         tables (found {data_row_count} `|` lines total, expected >= 7 = 1 header + \
         6 data rows) — R7-1 requires the 6-row signal taxonomy under HLT-044"
    );
}

#[test]
fn every_rule_has_repair_policy_metadata() {
    for rule in rules::all() {
        assert!(
            !rule.repair_reason.trim().is_empty(),
            "{} has empty repair reason",
            rule.id
        );
        assert!(
            matches!(
                rule.repair_eligibility.as_str(),
                "auto-safe" | "agent-assisted" | "human-required" | "never-auto"
            ),
            "{} has invalid repair eligibility",
            rule.id
        );
        assert!(
            matches!(
                rule.repair_risk.as_str(),
                "low" | "medium" | "high" | "critical"
            ),
            "{} has invalid repair risk",
            rule.id
        );
    }
}

#[test]
fn every_rule_id_is_documented_in_the_standard() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let standard = fs::read_to_string(repo.join("docs/agent-native-standard.md")).unwrap();
    let brief = fs::read_to_string(repo.join("agent/JANKURAI_STANDARD.md")).unwrap();
    for rule in rules::all() {
        assert!(
            standard.contains(rule.id),
            "{} missing from docs/agent-native-standard.md",
            rule.id
        );
        assert!(
            brief.contains(rule.id),
            "{} missing from agent/JANKURAI_STANDARD.md",
            rule.id
        );
    }
}

#[test]
fn rules_export_and_verify_emit_schema_valid_artifacts() {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let out_dir = tempfile::tempdir().unwrap();
    let registry = out_dir.path().join("rule-registry.json");
    let verify = out_dir.path().join("rules-verify.json");
    assert!(Command::new(env!("CARGO_BIN_EXE_jankurai"))
        .arg("rules")
        .arg("export")
        .arg(&repo)
        .arg("--out")
        .arg(&registry)
        .status()
        .unwrap()
        .success());
    assert!(Command::new(env!("CARGO_BIN_EXE_jankurai"))
        .arg("rules")
        .arg("verify")
        .arg(&repo)
        .arg("--out")
        .arg(&verify)
        .status()
        .unwrap()
        .success());
    let registry_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(registry).unwrap()).unwrap();
    let verify_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(verify).unwrap()).unwrap();
    jankurai::validation::validate_value(
        &repo,
        jankurai::validation::ArtifactSchema::RuleRegistry,
        &registry_value,
    )
    .unwrap();
    jankurai::validation::validate_value(
        &repo,
        jankurai::validation::ArtifactSchema::RuleVerify,
        &verify_value,
    )
    .unwrap();
    assert_eq!(verify_value["status"], "pass");
}
