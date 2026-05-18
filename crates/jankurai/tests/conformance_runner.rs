use std::path::{Path, PathBuf};

use jankurai::audit::{run_audit_with_options, AuditOptions};
use jankurai::commands::conformance::{build_report, render_tex_table, ConformanceRunArgs};
use jankurai::model::{Finding, Report};
use jankurai::validation::{self, ArtifactSchema};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

/// Run audit against a single conformance fixture by directory name.
///
/// Mirrors `conformance::run_fixture`'s call to `run_audit_with_options`
/// minus the witness layer, so per-fixture assertions in this file can
/// inspect raw `Finding`s (rule_id + evidence + `mobile_platform` /
/// `mode` markers) without having to extend the public
/// `FixtureResult` shape. Per `mobile_app_support_plan.md` sec 6.6 sec G.
fn audit_fixture(fixture_id: &str) -> Report {
    let root = workspace_root();
    let repo = root.join("conformance/fixtures").join(fixture_id);
    // Read the fixture manifest to pick up its `changed_paths`. The
    // conformance runner uses these to drive change-scoped detectors;
    // the same scoping must apply here so observed findings reflect
    // what the runner sees (e.g. HLT-049 only fires under
    // change-scoped bundle-size paths).
    let manifest_path = repo.join("jankurai-fixture.toml");
    let manifest_text = std::fs::read_to_string(&manifest_path)
        .unwrap_or_else(|err| panic!("read {}: {err}", manifest_path.display()));
    let manifest: toml::Value = toml::from_str(&manifest_text)
        .unwrap_or_else(|err| panic!("parse {}: {err}", manifest_path.display()));
    let changed: Vec<PathBuf> = manifest
        .get("changed_paths")
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(PathBuf::from))
                .collect()
        })
        .unwrap_or_default();
    let proof_receipts = manifest
        .get("proof_receipts")
        .and_then(|value| value.as_str())
        .map(|s| s.to_string());
    run_audit_with_options(
        &repo,
        &changed,
        AuditOptions {
            self_audit: false,
            proof_receipts,
            changed_fast: false,
            current_bundle_size: Default::default(),
            cli_mobile_root: None,
        },
    )
    .unwrap_or_else(|err| panic!("audit fixture {fixture_id}: {err}"))
}

fn findings_for_rule<'a>(report: &'a Report, rule_id: &str) -> Vec<&'a Finding> {
    report
        .findings
        .iter()
        .filter(|finding| finding.rule_id.as_deref() == Some(rule_id))
        .collect()
}

fn count_findings_for_rule(report: &Report, rule_id: &str) -> usize {
    findings_for_rule(report, rule_id).len()
}

fn fixture_result<'a>(
    report: &'a jankurai::commands::conformance::ConformanceRunReport,
    fixture_id: &str,
) -> &'a jankurai::commands::conformance::FixtureResult {
    report
        .results
        .iter()
        .find(|r| r.fixture_id == fixture_id)
        .unwrap_or_else(|| panic!("missing fixture result {fixture_id} in conformance report"))
}

fn observed_rule(
    report: &jankurai::commands::conformance::ConformanceRunReport,
    fixture_id: &str,
    rule_id: &str,
) -> bool {
    fixture_result(report, fixture_id)
        .observed_rules
        .iter()
        .any(|rule| rule == rule_id)
}

#[test]
fn conformance_runner_observes_expected_fixture_decisions() {
    let root = workspace_root();
    let args = ConformanceRunArgs {
        workspace: root.clone(),
        fixtures: PathBuf::from("conformance/fixtures"),
        expected: PathBuf::from("conformance/expected"),
        out: "target/jankurai/conformance-results.json".into(),
        md: "target/jankurai/conformance-results.md".into(),
        tex: "paper/tex/generated/conformance_results_table.tex".into(),
    };

    let report = build_report(&args).expect("build conformance report");
    validation::validate_serializable(&root, ArtifactSchema::ConformanceResults, &report)
        .expect("conformance report validates");
    // Floors, not exact counts — sibling assertion to
    // conformance_fixture_inventory.rs. Future fixtures must not
    // require touching these numbers.
    assert!(
        report.fixture_count >= 22,
        "fixture floor: expected >= 22, got {}",
        report.fixture_count
    );
    assert!(
        report.pass_count >= 22,
        "pass floor: expected all fixtures to pass (>= 22), got {}",
        report.pass_count
    );
    assert_eq!(report.fail_count, 0);
    assert!(report.results.iter().any(|result| {
        result.fixture_id == "hl3-pass-minimal"
            && result.observed_audit_decision == "pass"
            && result.observed_witness_decision == "pass"
    }));
    assert!(report.results.iter().any(|result| {
        result.fixture_id == "generated-zone-mutation-fail"
            && result
                .observed_rules
                .iter()
                .any(|rule| rule == "HLT-002-GENERATED-MUTATION")
    }));

    let tex = render_tex_table(&report, &args);
    assert!(tex.contains("\\label{tab:conformance-results}"));
    assert!(tex.contains("hl3-pass-minimal"));
}

// ---------------------------------------------------------------------
// jk-369.18 (4.11b) per-fixture mobile assertions per
// `mobile_app_support_plan.md` sec 6.6 sec G + sec H.
//
// Each test below pairs the conformance runner's high-level
// `observed_rules` view (proves the rule reaches the runner) with raw
// `Finding` inspection via `audit_fixture()` (proves per-tuple presence,
// non-doubling, and redacted-evidence shape). The two-layer check keeps
// the runner contract honest without expanding the public
// `FixtureResult` schema (sec 6.6 sec G rationale).
// ---------------------------------------------------------------------

#[test]
fn mobile_secrets_fail_emits_hlt044_without_doubling_hlt010() {
    // Non-doubling proof per sec 6.6 sec D: HLT-044 owns the mobile-path
    // secret match, HLT-010-SECRET-SPRAWL stays silent. The fixture
    // changed_paths is a single mobile source file with one fake AWS
    // key id, so HLT-044 must report exactly one finding.
    let report = audit_fixture("mobile-secrets-fail");
    let hlt044 = count_findings_for_rule(&report, "HLT-044-MOBILE-SECRETS");
    let hlt010 = count_findings_for_rule(&report, "HLT-010-SECRET-SPRAWL");
    assert_eq!(
        hlt044, 1,
        "mobile-secrets-fail must emit exactly 1 HLT-044 finding (non-doubling proof), got {hlt044}"
    );
    assert_eq!(
        hlt010, 0,
        "mobile-secrets-fail must emit 0 HLT-010 findings (non-doubling proof), got {hlt010}"
    );

    let args = ConformanceRunArgs {
        workspace: workspace_root(),
        fixtures: PathBuf::from("conformance/fixtures"),
        expected: PathBuf::from("conformance/expected"),
        out: "target/jankurai/conformance-results.json".into(),
        md: "target/jankurai/conformance-results.md".into(),
        tex: "paper/tex/generated/conformance_results_table.tex".into(),
    };
    let conformance = build_report(&args).expect("build conformance report");
    let result = fixture_result(&conformance, "mobile-secrets-fail");
    assert_eq!(result.observed_audit_decision, "block");
    assert!(observed_rule(
        &conformance,
        "mobile-secrets-fail",
        "HLT-044-MOBILE-SECRETS"
    ));
}

#[test]
fn mobile_permissions_fail_emits_all_five_governance_tuples() {
    // Per `mobile-permissions-fail.repo-score.json` the fixture must
    // emit 5 distinct HLT-045 tuples:
    //   - 3 `missing-justification` × {ios, android, cross}
    //   - 1 `overdue-expires` (ios)
    //   - 1 `unknown-owner` (android)
    // We assert per-tuple PRESENCE (not exact count) so harder modes
    // landing in later beads don't churn this assertion.
    let report = audit_fixture("mobile-permissions-fail");
    let hlt045: Vec<&Finding> = findings_for_rule(&report, "HLT-045-MOBILE-PERMISSIONS");
    assert!(
        !hlt045.is_empty(),
        "mobile-permissions-fail must emit HLT-045 findings, got 0"
    );

    let has_tuple = |mode: &str, platform: &str| -> bool {
        hlt045.iter().any(|finding| {
            let has_mode = finding
                .evidence
                .iter()
                .any(|line| line == &format!("mode: {mode}"));
            let has_platform = finding
                .evidence
                .iter()
                .any(|line| line == &format!("mobile_platform: {platform}"));
            has_mode && has_platform
        })
    };

    assert!(
        has_tuple("missing-justification", "ios"),
        "HLT-045 must include missing-justification × ios tuple"
    );
    assert!(
        has_tuple("missing-justification", "android"),
        "HLT-045 must include missing-justification × android tuple"
    );
    assert!(
        has_tuple("missing-justification", "cross"),
        "HLT-045 must include missing-justification × cross tuple"
    );
    assert!(
        has_tuple("overdue-expires", "ios"),
        "HLT-045 must include overdue-expires × ios tuple"
    );
    assert!(
        has_tuple("unknown-owner", "android"),
        "HLT-045 must include unknown-owner × android tuple"
    );
}

#[test]
fn mobile_storage_fail_emits_hlt047_with_redacted_evidence() {
    // HLT-047 storage-key evidence travels through
    // `FindingBuilder::evidence_redacted(RedactedEvidence::StorageKey)`
    // which writes `storage-key-pattern: <id>` lines. We assert the
    // redacted shape rather than the raw value to confirm no secret
    // material leaks into evidence.
    let report = audit_fixture("mobile-storage-fail");
    let hlt047 = findings_for_rule(&report, "HLT-047-MOBILE-STORAGE");
    assert!(
        !hlt047.is_empty(),
        "mobile-storage-fail must emit >=1 HLT-047 finding, got 0"
    );
    let has_redacted = hlt047.iter().any(|finding| {
        finding
            .evidence
            .iter()
            .any(|line| line.starts_with("storage-key-pattern:"))
    });
    assert!(
        has_redacted,
        "HLT-047 findings must carry redacted `storage-key-pattern:` evidence, got: {:?}",
        hlt047.iter().map(|f| &f.evidence).collect::<Vec<_>>()
    );
}

#[test]
fn mobile_native_arch_fail_emits_hlt048() {
    let report = audit_fixture("mobile-native-arch-fail");
    let count = count_findings_for_rule(&report, "HLT-048-MOBILE-NATIVE-ARCH");
    assert!(
        count >= 1,
        "mobile-native-arch-fail must emit >=1 HLT-048 finding, got {count}"
    );
}

#[test]
fn mobile_bundle_size_ios_and_android_each_emit_hlt049() {
    let ios = audit_fixture("mobile-bundle-size-ios-fail");
    let ios_count = count_findings_for_rule(&ios, "HLT-049-MOBILE-BUNDLE-SIZE");
    assert!(
        ios_count >= 1,
        "mobile-bundle-size-ios-fail must emit >=1 HLT-049 finding, got {ios_count}"
    );

    let android = audit_fixture("mobile-bundle-size-android-fail");
    let android_count = count_findings_for_rule(&android, "HLT-049-MOBILE-BUNDLE-SIZE");
    assert!(
        android_count >= 1,
        "mobile-bundle-size-android-fail must emit >=1 HLT-049 finding, got {android_count}"
    );
}

#[test]
fn mobile_deeplink_trust_fail_emits_ios_and_android_hlt050_tuples() {
    // Per `mobile-deeplink-trust-fail.repo-score.json` the fixture must
    // emit at least one iOS-platform finding and at least one
    // Android-platform finding (>=2 total across the two tuples).
    let report = audit_fixture("mobile-deeplink-trust-fail");
    let hlt050 = findings_for_rule(&report, "HLT-050-MOBILE-DEEPLINK-TRUST");
    assert!(
        hlt050.len() >= 2,
        "mobile-deeplink-trust-fail must emit >=2 HLT-050 findings (iOS + Android tuples), got {}",
        hlt050.len()
    );
    let has_platform = |platform: &str| -> bool {
        hlt050.iter().any(|finding| {
            finding
                .evidence
                .iter()
                .any(|line| line == &format!("mobile_platform: {platform}"))
        })
    };
    assert!(has_platform("ios"), "HLT-050 must include an iOS tuple");
    assert!(
        has_platform("android"),
        "HLT-050 must include an Android tuple"
    );
}

#[test]
fn mobile_privacy_manifest_fail_emits_hlt046() {
    let report = audit_fixture("mobile-privacy-manifest-fail");
    let count = count_findings_for_rule(&report, "HLT-046-MOBILE-PRIVACY-MANIFEST");
    assert!(
        count >= 1,
        "mobile-privacy-manifest-fail must emit >=1 HLT-046 finding, got {count}"
    );
}

#[test]
fn mobile_a11y_fail_emits_hlt051() {
    let report = audit_fixture("mobile-a11y-fail");
    let count = count_findings_for_rule(&report, "HLT-051-MOBILE-A11Y");
    assert!(
        count >= 1,
        "mobile-a11y-fail must emit >=1 HLT-051 finding, got {count}"
    );
}

#[test]
fn no_mobile_findings_fixtures_carry_zero_hlt044_through_hlt051() {
    // Per sec 6.6 sec G negative-control assertion: non-mobile fixtures
    // (web-react, rust-only) and mobile pass fixtures
    // (mobile-hl3-pass-minimal, mobile-monorepo-hl3-pass-minimal) must
    // emit ZERO HLT-044..HLT-051 findings. web-react additionally must
    // still surface a non-empty observed_rules slice via the witness
    // layer (proof that the runner is actually scoring the fixture).
    const MOBILE_RULE_IDS: &[&str] = &[
        "HLT-044-MOBILE-SECRETS",
        "HLT-045-MOBILE-PERMISSIONS",
        "HLT-046-MOBILE-PRIVACY-MANIFEST",
        "HLT-047-MOBILE-STORAGE",
        "HLT-048-MOBILE-NATIVE-ARCH",
        "HLT-049-MOBILE-BUNDLE-SIZE",
        "HLT-050-MOBILE-DEEPLINK-TRUST",
        "HLT-051-MOBILE-A11Y",
    ];

    let args = ConformanceRunArgs {
        workspace: workspace_root(),
        fixtures: PathBuf::from("conformance/fixtures"),
        expected: PathBuf::from("conformance/expected"),
        out: "target/jankurai/conformance-results.json".into(),
        md: "target/jankurai/conformance-results.md".into(),
        tex: "paper/tex/generated/conformance_results_table.tex".into(),
    };
    let conformance = build_report(&args).expect("build conformance report");

    for fixture_id in [
        "web-react-no-mobile-findings",
        "rust-only-no-mobile-findings",
        "mobile-hl3-pass-minimal",
        "mobile-monorepo-hl3-pass-minimal",
    ] {
        let result = fixture_result(&conformance, fixture_id);
        for rule in MOBILE_RULE_IDS {
            assert!(
                !result.observed_rules.iter().any(|r| r == rule),
                "{fixture_id} must not observe {rule}, observed_rules = {:?}",
                result.observed_rules
            );
        }
    }

    // web-react must still score something non-trivial — observed_rules
    // is empty in the conformance report because the fixture is `pass`,
    // but the raw audit Report should still contain non-finding scoring
    // signal. We assert that the audit ran (non-error path) and that
    // the witness/audit decision pair is the expected `pass`/`pass`.
    let web_react = fixture_result(&conformance, "web-react-no-mobile-findings");
    assert_eq!(web_react.observed_audit_decision, "pass");
    assert_eq!(web_react.observed_witness_decision, "pass");
    // Sanity: the underlying audit Report's findings list, if any, must
    // still carry non-mobile rule_ids only (defense in depth).
    let raw = audit_fixture("web-react-no-mobile-findings");
    assert!(
        !raw.findings.is_empty() || raw.dimensions.iter().any(|d| !d.evidence.is_empty()),
        "web-react fixture must produce non-empty scoring signal (findings or dimension evidence)"
    );
    for finding in &raw.findings {
        if let Some(rule_id) = &finding.rule_id {
            assert!(
                !MOBILE_RULE_IDS.contains(&rule_id.as_str()),
                "web-react raw findings must not include {rule_id}"
            );
        }
    }
}
