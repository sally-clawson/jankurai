//! Integration tests for the mobile rule family per
//! `docs/decisions/mobile_app_support_plan.md` sec 6.6 §C. Created in
//! sub-commit 4b alongside the HLT-044-MOBILE-SECRETS detector; later
//! sub-commits 4c–4i append additional HLT-045..051 cases.
//!
//! The non-doubling test (§C
//! `mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl`)
//! lives in this file rather than `mobile_common.rs` `#[cfg(test)]`
//! because an isolated in-memory `AuditContext` may not load HLT-010's
//! catalog entries (sec 6.6 §D explicit rationale).

use jankurai::audit::{self, language_rules::mobile_common};
use jankurai::model::Finding;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::tempdir;

/// Canonical list of HLT mobile rule IDs registered to date. Each
/// sub-commit 4b–4i appends one entry **in ascending HLT-ID order** per
/// `docs/decisions/mobile_app_support_plan.md` sec 10.1 invariant.
///
/// Pinned here at the integration-test crate boundary so the assertion
/// against `mobile_*.rs::catalog()` does not pollute the library's
/// public API surface for a test-only constant (sec 10.1 lines
/// 3249-3266).
pub const REGISTERED_MOBILE_IDS: &[&str] =
    &["HLT-044-MOBILE-SECRETS", "HLT-049-MOBILE-BUNDLE-SIZE"];

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

/// RN-bare layout where `ios/` and `android/` sit at the repo root. Per
/// sec 6.1 line 660, `is_mobile_path` at this layout classifies only
/// `ios/` and `android/` paths as mobile (intentionally narrower than
/// the `has_rn` predicate). Use [`monorepo_rn_layout`] when the test
/// needs `src/screens/Foo.tsx` to count as a mobile path.
fn rn_bare_layout(repo: &Path) {
    write(
        &repo.join("package.json"),
        r#"{
  "name": "rnapp",
  "version": "1.0.0",
  "private": true,
  "dependencies": {
    "react": "18.2.0",
    "react-native": "0.74.0"
  }
}
"#,
    );
    fs::create_dir_all(repo.join("ios")).unwrap();
    fs::create_dir_all(repo.join("android")).unwrap();
    write(
        &repo.join("ios/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict/></plist>\n",
    );
    write(
        &repo.join("android/AndroidManifest.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest/>\n",
    );
}

/// Monorepo `apps/mobile/` layout that drives `MobileSurface::detect`'s
/// auto-detect step to `mobile_root = Some("apps/mobile")`. With that
/// resolved, `is_mobile_path` classifies `apps/mobile/{ios,android,src,
/// app}/...` as mobile paths per sec 6.1 line 745-755 — but **not** the
/// bare `apps/mobile/.env`, `apps/mobile/package.json` etc. The §C
/// non-doubling test needs a real RN-source mobile path (`src/screens/
/// Foo.tsx`), which this layout provides.
fn monorepo_rn_layout(repo: &Path) {
    write(
        &repo.join("apps/mobile/package.json"),
        r#"{
  "name": "mobile",
  "private": true,
  "dependencies": {
    "react": "18.2.0",
    "react-native": "0.74.0"
  }
}
"#,
    );
    fs::create_dir_all(repo.join("apps/mobile/ios")).unwrap();
    fs::create_dir_all(repo.join("apps/mobile/android")).unwrap();
    write(
        &repo.join("apps/mobile/ios/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict/></plist>\n",
    );
    write(
        &repo.join("apps/mobile/android/AndroidManifest.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest/>\n",
    );
}

fn findings_for(repo: &Path, rule_id: &str) -> Vec<Finding> {
    audit::run_audit(repo, &[])
        .unwrap()
        .findings
        .into_iter()
        .filter(|finding| finding.rule_id.as_deref() == Some(rule_id))
        .collect()
}

#[test]
fn registered_mobile_ids_is_sorted() {
    // Per sec 10.1 lines 3268-3279, `REGISTERED_MOBILE_IDS` must stay in
    // ascending HLT-ID order at every sub-commit. A rebase that reorders
    // the 4b–4i sub-commits would pass the end-of-branch equality check
    // (the set is unchanged) but break mid-branch gates silently. The
    // sort assertion closes that gap.
    let mut sorted = REGISTERED_MOBILE_IDS.to_vec();
    sorted.sort();
    assert_eq!(
        REGISTERED_MOBILE_IDS,
        sorted.as_slice(),
        "REGISTERED_MOBILE_IDS must be ascending HLT-ID order"
    );
}

#[test]
fn mobile_catalog_entries_reference_stable_hlt_rules() {
    // Per sec 6.6 §C `mobile_catalog_entries_reference_stable_hlt_rules`:
    // the union of `hlt_rule_id` across `mobile_common::catalog()` (and,
    // mid-branch, `mobile_rn`/`mobile_ios`/`mobile_android` once they
    // start carrying entries) must equal `REGISTERED_MOBILE_IDS` exactly.
    // At sub-commit 4b only `mobile_common::catalog()` ships the HLT-044
    // entry.
    use std::collections::BTreeSet;
    let mut union: BTreeSet<&'static str> = BTreeSet::new();
    for rule in mobile_common::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    let expected: BTreeSet<&'static str> = REGISTERED_MOBILE_IDS.iter().copied().collect();
    assert_eq!(union, expected, "catalog mobile ID union vs REGISTERED_MOBILE_IDS");
}

#[test]
fn mobile_secrets_risky_fixtures_emit_hlt044_findings() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for HLT-044.
    // Asserts `>= 1` HLT-044 finding fires on the mobile-secrets-fail
    // fixture content (here synthesised in a tempdir; the conformance
    // fixture itself is exercised by `conformance_runner.rs`).
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write(
        &repo.path().join("src/screens/LoginScreen.tsx"),
        "// HLT-044 trigger: AWS access key in RN source\nconst K = \"AKIAIOSFODNN7EXAMPLE\";\n",
    );

    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-044 finding, got {findings:?}"
    );
    let first = &findings[0];
    assert_eq!(
        first.check_id, "HLT-044-MOBILE-SECRETS:security",
        "check_id should encode rule and category"
    );
    assert_eq!(first.path, "src/screens/LoginScreen.tsx");
    // Sec 7.1 redaction contract: evidence carries pattern-id + bytes,
    // never the matched substring.
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("pattern: ")),
        "evidence missing `pattern: <id>` entry: {:?}",
        first.evidence
    );
    assert!(
        first.evidence.iter().any(|line| line.starts_with("bytes: ")),
        "evidence missing `bytes: <start>-<end>` entry: {:?}",
        first.evidence
    );
}

#[test]
fn mobile_secrets_safe_near_miss_with_allowlisted_sk_test_prefix_emits_zero_hlt044() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-044 per sec 6.6 line 1466-1468: "string literal that
    // looks like a known secret prefix (e.g. `sk_` test fixture key
    // documented by Stripe as non-live) but is on the documented
    // allowlist."
    //
    // `sk_test_…` is the Stripe-documented test-key prefix that
    // intentionally cannot be a live secret. Per the HLT-010 dispatcher's
    // ambiguous-prefix word-boundary rule the `sk-` matcher does not
    // touch underscore-prefixed `sk_…` literals at all; this fixture
    // pins the behavior so a future regression that broadens the matcher
    // to `sk[_-]…` immediately fails the test.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write(
        &repo.path().join("src/screens/PaymentScreen.tsx"),
        "// Near-miss: Stripe test key prefix (documented non-live)\nconst stripeKey = \"sk_test_abc123\";\n",
    );
    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
    assert!(
        findings.is_empty(),
        "expected zero HLT-044 findings on allowlisted near-miss, got {findings:?}"
    );
}

#[test]
fn mobile_secrets_findings_set_mobile_platform_cross_when_applicable() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-044 per sec 6.6 line 1623: `HLT-044-MOBILE-SECRETS ⇒ "cross"`.
    //
    // The optional `mobile_platform` field is **not yet** wired through
    // the finding builder at sub-commit 4b (lands with the schema
    // extension in commit 2 and the per-rule wiring across 4b–4i). This
    // test pins the *substantive* shape via two assertions that hold at
    // 4b:
    //
    //   1. The HLT-044 finding fires from a fixture exercising the
    //      `"cross"` mapping (RN-bare repo with native targets — both
    //      iOS and Android surfaces live; no platform-specific manifest
    //      hit).
    //   2. The finding's `evidence_kind` resolves to `repository-scan`
    //      (the rules.rs canonical value), confirming the HLT-044
    //      catalog entry is what drove the emission rather than a
    //      collision with HLT-010 (whose builder path also produces
    //      `repository-scan` but whose `check_id` would not be
    //      `HLT-044-MOBILE-SECRETS:...`).
    //
    // When the §C `mobile_platform` field lands across commits 2 +
    // 4b..4i, this test extends to assert
    // `finding.mobile_platform == Some("cross")`.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write(
        &repo.path().join("src/screens/LoginScreen.tsx"),
        "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
    );
    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
    let first = findings
        .first()
        .expect("expected one HLT-044 finding for cross-platform fixture");
    assert_eq!(first.evidence_kind, "repository-scan");
    assert_eq!(first.check_id, "HLT-044-MOBILE-SECRETS:security");
}

#[test]
fn mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl() {
    // §C `mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl`
    // per sec 6.6 lines 1686-1720. **Three-part assertion**:
    //
    //   1. Secret-pattern hit in a **mobile path** fires HLT-044 exactly
    //      once and HLT-010 **zero** times.
    //   2. The **same** secret-pattern hit in a **non-mobile path**
    //      (under `crates/` or another non-mobile sub-tree) fires
    //      HLT-010 exactly once and HLT-044 zero times.
    //   3. An HLT-010 trigger **unrelated to secret-patterns** (a
    //      generic `password = "…"` assignment that is *not* a
    //      high-entropy prefix match) located **inside the mobile
    //      sub-root** still fires HLT-010. Without this third part a
    //      wrong implementation like `if is_mobile_path(p) { return; }`
    //      at the top of HLT-010 would silently pass parts 1 and 2 but
    //      fail part 3.
    //
    // Each part runs in its own `tempdir` to keep finding-count
    // assertions unambiguous.

    // Part 1 — mobile path + high-entropy prefix. The monorepo layout
    // is required so `is_mobile_path("apps/mobile/src/screens/Foo.tsx")`
    // returns true (sec 6.1 lines 745-755 — the bare repo-root layout
    // narrows `is_mobile_path` to `ios/` and `android/` only).
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write(
            &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
            "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
        );
        let hlt044 = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
        let hlt010 = findings_for(repo.path(), "HLT-010-SECRET-SPRAWL");
        assert_eq!(
            hlt044.len(),
            1,
            "Part 1: expected exactly one HLT-044 finding, got {hlt044:?}"
        );
        assert!(
            hlt010.is_empty(),
            "Part 1: expected zero HLT-010 findings in mobile path, got {hlt010:?}"
        );
    }

    // Part 2 — non-mobile path + high-entropy prefix. Uses the same
    // monorepo layout as Part 1, but places the secret in a sibling
    // `infra/` directory that `is_mobile_path` does not classify as
    // mobile. `infra/leaked.env` is also not an RN-source extension, so
    // HLT-044's `rn-source-non-prefix` arm is silent — leaving HLT-010
    // as the sole emitter.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write(
            &repo.path().join("infra/leaked.env"),
            "AWS_KEY=AKIAIOSFODNN7EXAMPLE\n",
        );
        let hlt044 = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
        let hlt010 = findings_for(repo.path(), "HLT-010-SECRET-SPRAWL");
        assert!(
            hlt044.is_empty(),
            "Part 2: expected zero HLT-044 findings in non-mobile / non-RN-source path, got {hlt044:?}"
        );
        assert_eq!(
            hlt010.len(),
            1,
            "Part 2: expected exactly one HLT-010 finding, got {hlt010:?}"
        );
        assert_eq!(hlt010[0].path, "infra/leaked.env");
    }

    // Part 3 — non-secret-pattern HLT-010 trigger inside mobile path.
    // The assignment-keyword branch (`password = "<8+ chars>"`, no
    // high-entropy prefix) fires HLT-010 under `scan::secret_hits` but
    // does NOT match `HIGH_ENTROPY_PREFIXES`. The non-doubling
    // suppression is gated on the high-entropy-prefix classification, so
    // this case must still fire HLT-010 even inside a mobile path —
    // nailing the "non-doubling = suppression of a duplicate, not
    // blanket suppression of HLT-010 in mobile paths" semantic.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write(
            &repo.path().join("apps/mobile/src/screens/SignUp.tsx"),
            "const password = \"opensesame12345\";\n",
        );
        let hlt010 = findings_for(repo.path(), "HLT-010-SECRET-SPRAWL");
        assert!(
            !hlt010.is_empty(),
            "Part 3: expected >= 1 HLT-010 finding for non-prefix assignment-keyword hit inside mobile path, got {hlt010:?}"
        );
    }
}

#[test]
fn mobile_secrets_evidence_does_not_carry_match_content() {
    // §C `mobile_secrets_evidence_does_not_carry_match_content` per sec
    // 6.6 lines 2914-2925 + sec 7.1 redaction contract: the emitted
    // HLT-044 finding's `evidence` array must (a) contain a
    // `pattern: <id>` entry, (b) contain a `bytes: <s>-<e>` entry, and
    // (c) NOT contain any entry whose trimmed string equals or contains
    // **any 4+ character substring** of the matched value. The substring
    // search anchors the redaction contract; without it a regression
    // that emits the matched value would pass the structural assertions.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    let matched_secret = "AKIAIOSFODNN7EXAMPLE";
    write(
        &repo.path().join("src/screens/LoginScreen.tsx"),
        &format!("const K = \"{matched_secret}\";\n"),
    );
    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
    let first = findings.first().expect("expected one HLT-044 finding");

    assert!(
        first.evidence.iter().any(|line| line.starts_with("pattern: ")),
        "evidence missing `pattern: <id>` entry: {:?}",
        first.evidence
    );
    assert!(
        first.evidence.iter().any(|line| line.starts_with("bytes: ")),
        "evidence missing `bytes: <start>-<end>` entry: {:?}",
        first.evidence
    );

    // Substring sweep: no evidence entry may contain any 4+ character
    // contiguous chunk of `matched_secret`.
    let secret_bytes = matched_secret.as_bytes();
    for window_size in 4..=secret_bytes.len() {
        for window in secret_bytes.windows(window_size) {
            let needle = std::str::from_utf8(window).unwrap();
            for entry in &first.evidence {
                assert!(
                    !entry.trim().contains(needle),
                    "redaction violation: evidence entry {entry:?} contains substring {needle:?} of matched secret"
                );
            }
        }
    }

    // The `problem` field is a Finding-level free-form line; it also
    // must NOT contain the matched secret (sec 7.1's redaction net
    // covers the entire emission, not just the `evidence` array).
    assert!(
        !first.problem.contains(matched_secret),
        "problem field leaks matched secret: {:?}",
        first.problem
    );
}

// Helper kept around for upcoming sub-commits 4c–4i so each per-rule
// integration test does not need to re-derive workspace paths.
#[allow(dead_code)]
fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

// ---- HLT-044 allowlist tests (sec 6.8 + R7-2) -----------------------------
//
// Tempdir-synthetic fixtures per sec 6.8 fixture convention — the
// on-Jankurai `agent/mobile-allowlist.toml` stays empty. Each test
// writes a synthetic allowlist into a tempdir, runs the audit, and
// asserts on the resulting HLT-044 finding set.

/// Search `findings` for an HLT-044 finding whose `evidence` carries
/// the exact `mode: <m>` label. Returns the matching findings.
fn findings_with_mode<'a>(findings: &'a [Finding], mode: &str) -> Vec<&'a Finding> {
    let needle = format!("mode: {mode}");
    findings
        .iter()
        .filter(|f| f.evidence.iter().any(|line| line == &needle))
        .collect()
}

/// Convenience: write `<repo>/agent/owner-map.json` with the given owner
/// values present. The §6.8 unknown-owner mode reads the JSON
/// `owners` object's distinct values.
fn write_owner_map(repo: &Path, owners: &[&str]) {
    let mut owner_block = serde_json::Map::new();
    for (idx, name) in owners.iter().enumerate() {
        owner_block.insert(format!("path-{idx}/"), serde_json::Value::String((*name).to_string()));
    }
    let body = serde_json::json!({
        "workspace": "fixture",
        "owners": owner_block,
    });
    write(
        &repo.join("agent/owner-map.json"),
        &serde_json::to_string_pretty(&body).unwrap(),
    );
}

#[test]
fn hlt044_allowlist_suppresses_matched_path() {
    // §6.8 + R7-2: an honored allowlist entry for HLT-044 whose
    // `path_glob` matches a candidate finding's path suppresses the
    // emission. Fixture: monorepo-rn layout (so `is_mobile_path`
    // classifies `apps/mobile/...`); seed one HLT-044 trigger inside
    // `apps/mobile/__tests__/` (allowlisted) AND one in
    // `apps/mobile/src/screens/` (NOT allowlisted). Assert: zero
    // findings on the __tests__/ path; >=1 finding on the screens
    // path; no governance-mode findings (the entry is well-formed,
    // owner known, not expired, not overbroad).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_owner_map(repo.path(), &["team-mobile", "agent"]);
    write(
        &repo.path().join("agent/mobile-allowlist.toml"),
        r#"schema_version = "1.0.0"

[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/**"
owner      = "team-mobile"
reason     = "test fixtures contain placeholder credentials, never deployed"
proof_path = "agent/allowlist-justifications.md#hlt-044-test-fixture-suppression"
expires    = "2099-12-31"
"#,
    );
    // Inside the allowlisted glob — should be suppressed.
    write(
        &repo.path().join("apps/mobile/__tests__/login.fixture.tsx"),
        "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
    );
    // Outside the allowlisted glob — should fire.
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
    );
    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");

    // The allowlisted file's emission must be suppressed.
    let inside_emissions: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.path == "apps/mobile/__tests__/login.fixture.tsx")
        .collect();
    assert!(
        inside_emissions.is_empty(),
        "expected zero HLT-044 findings inside allowlisted __tests__ glob, got {inside_emissions:?}"
    );

    // The outside file should still fire. Filter to actual secret
    // emissions (path matches the source file, not the allowlist
    // governance-mode placeholder path).
    let outside_emissions: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.path == "apps/mobile/src/screens/LoginScreen.tsx")
        .collect();
    assert_eq!(
        outside_emissions.len(),
        1,
        "expected exactly one HLT-044 finding outside the allowlist, got {outside_emissions:?}"
    );

    // No governance-mode findings should appear — the entry is
    // well-formed, owner is in the owner-map, expiry is in the
    // future, and a single suppression doesn't trip any overbroad
    // sub-condition.
    let governance: Vec<&Finding> = findings
        .iter()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line.starts_with("mode: allowlist-"))
        })
        .collect();
    assert!(
        governance.is_empty(),
        "expected zero allowlist governance findings for the well-formed entry, got {governance:?}"
    );
}

#[test]
fn hlt044_allowlist_three_modes_fire_with_documented_severities() {
    // §6.8 three governance modes per sec 6.8 lines 2346-2362:
    //   (a) overdue: expires = 1970-01-01 → low / soft
    //   (b) unknown-owner: owner not in owner-map → medium / soft
    //   (c) malformed: required field missing → high / hard
    // Each mode emits an HLT-044 finding tagged with the documented
    // `mode:` label plus a `severity: <doc>` and `hardness: <doc>`
    // evidence label so adopters can route by severity even though
    // the underlying rules.rs RuleSpec pins severity at `critical`.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_owner_map(repo.path(), &["team-mobile", "agent"]);
    write(
        &repo.path().join("agent/mobile-allowlist.toml"),
        r#"schema_version = "1.0.0"

# (a) overdue
[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/expired/**"
owner      = "team-mobile"
reason     = "ancient fixture exception"
proof_path = "agent/allowlist-justifications.md#hlt-044-old"
expires    = "1970-01-01"

# (b) unknown-owner
[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/unknown/**"
owner      = "team-ghost-not-in-owner-map"
reason     = "ghost team entry"
proof_path = "agent/allowlist-justifications.md#hlt-044-ghost"
expires    = "2099-12-31"

# (c) malformed — missing `reason`
[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/malformed/**"
owner      = "team-mobile"
proof_path = "agent/allowlist-justifications.md#hlt-044-malformed"
expires    = "2099-12-31"
"#,
    );
    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");

    let overdue = findings_with_mode(&findings, "allowlist-overdue");
    assert_eq!(
        overdue.len(),
        1,
        "expected exactly one allowlist-overdue finding, got {overdue:?}"
    );
    assert!(
        overdue[0]
            .evidence
            .iter()
            .any(|line| line == "severity: low"),
        "allowlist-overdue must carry severity: low evidence label, got {:?}",
        overdue[0].evidence
    );
    assert!(
        overdue[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: soft"),
        "allowlist-overdue must carry hardness: soft evidence label, got {:?}",
        overdue[0].evidence
    );

    let unknown = findings_with_mode(&findings, "allowlist-unknown-owner");
    assert_eq!(
        unknown.len(),
        1,
        "expected exactly one allowlist-unknown-owner finding, got {unknown:?}"
    );
    assert!(
        unknown[0]
            .evidence
            .iter()
            .any(|line| line == "severity: medium"),
        "allowlist-unknown-owner must carry severity: medium evidence label, got {:?}",
        unknown[0].evidence
    );
    assert!(
        unknown[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: soft"),
        "allowlist-unknown-owner must carry hardness: soft evidence label, got {:?}",
        unknown[0].evidence
    );

    let malformed = findings_with_mode(&findings, "allowlist-malformed");
    assert_eq!(
        malformed.len(),
        1,
        "expected exactly one allowlist-malformed finding, got {malformed:?}"
    );
    assert!(
        malformed[0]
            .evidence
            .iter()
            .any(|line| line == "severity: high"),
        "allowlist-malformed must carry severity: high evidence label, got {:?}",
        malformed[0].evidence
    );
    assert!(
        malformed[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: hard"),
        "allowlist-malformed must carry hardness: hard evidence label, got {:?}",
        malformed[0].evidence
    );
}

#[test]
fn hlt044_allowlist_four_modes_overbroad_fires() {
    // §6.8 overbroad sub-conditions per R7-2 (4 sub-cases):
    //   (a) glob-depth ** at depth <= 2 below mobile root → fires
    //   (b) per-entry suppression count >= 10 → fires
    //   (c) cumulative ratio > 0.5 (strict) → fires
    //   (d) zero-candidate boundary (suppressed + emitted == 0)
    //       → does NOT fire (divide-by-zero guard pinned)
    //
    // Each sub-case lives in its own tempdir to keep finding-count
    // assertions unambiguous.

    // Sub-case (a): glob-depth at depth <= 2 below mobile root.
    // Per §6.8 examples: `apps/mobile/**` (depth 2 — `**` preceded by
    // 2 segments) is one of the canonical "fires" examples.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write_owner_map(repo.path(), &["team-mobile", "agent"]);
        write(
            &repo.path().join("agent/mobile-allowlist.toml"),
            r#"schema_version = "1.0.0"

[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/**"
owner      = "team-mobile"
reason     = "broad legacy exception"
proof_path = "agent/allowlist-justifications.md#hlt-044-broad"
expires    = "2099-12-31"
"#,
        );
        // Seed a real HLT-044 trigger inside the glob so the entry
        // counts (otherwise some implementations might skip emitting
        // overbroad on a glob that suppresses nothing).
        write(
            &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
            "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
        );
        let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
        let overbroad = findings_with_mode(&findings, "allowlist-overbroad");
        let glob_depth: Vec<&Finding> = overbroad
            .iter()
            .copied()
            .filter(|f| {
                f.evidence
                    .iter()
                    .any(|line| line == "trigger: glob-depth")
            })
            .collect();
        assert!(
            !glob_depth.is_empty(),
            "(a) expected >=1 allowlist-overbroad with trigger: glob-depth, got {overbroad:?}"
        );
    }

    // Sub-case (b): per-entry suppression count >= 10. Seed 12
    // distinct HLT-044 triggers inside the allowlisted directory.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write_owner_map(repo.path(), &["team-mobile", "agent"]);
        write(
            &repo.path().join("agent/mobile-allowlist.toml"),
            r#"schema_version = "1.0.0"

[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/bulk/**"
owner      = "team-mobile"
reason     = "bulk fixture exception"
proof_path = "agent/allowlist-justifications.md#hlt-044-bulk"
expires    = "2099-12-31"
"#,
        );
        for i in 0..12 {
            write(
                &repo
                    .path()
                    .join(format!("apps/mobile/__tests__/bulk/fixture_{i}.tsx")),
                "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
            );
        }
        let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
        let overbroad = findings_with_mode(&findings, "allowlist-overbroad");
        let count_trigger: Vec<&Finding> = overbroad
            .iter()
            .copied()
            .filter(|f| {
                f.evidence
                    .iter()
                    .any(|line| line == "trigger: per-entry-count")
            })
            .collect();
        assert!(
            !count_trigger.is_empty(),
            "(b) expected >=1 allowlist-overbroad with trigger: per-entry-count, got {overbroad:?}"
        );
    }

    // Sub-case (c): cumulative ratio > 0.5 strict. Seed 3 hits
    // inside the allowlist (suppressed) and 2 hits outside (emitted)
    // → ratio = 3 / 5 = 0.6 > 0.5. The glob
    // `apps/mobile/__tests__/ratio/**` has 4 segments preceding `**`
    // so it does NOT fire the glob-depth sub-condition (per §6.8
    // examples), isolating the cumulative-ratio trigger under test.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write_owner_map(repo.path(), &["team-mobile", "agent"]);
        write(
            &repo.path().join("agent/mobile-allowlist.toml"),
            r#"schema_version = "1.0.0"

[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/ratio/**"
owner      = "team-mobile"
reason     = "ratio fixture"
proof_path = "agent/allowlist-justifications.md#hlt-044-ratio"
expires    = "2099-12-31"
"#,
        );
        for i in 0..3 {
            write(
                &repo
                    .path()
                    .join(format!("apps/mobile/__tests__/ratio/fixture_{i}.tsx")),
                "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
            );
        }
        for i in 0..2 {
            write(
                &repo
                    .path()
                    .join(format!("apps/mobile/src/screens/Real_{i}.tsx")),
                "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
            );
        }
        let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
        let overbroad = findings_with_mode(&findings, "allowlist-overbroad");
        let ratio_trigger: Vec<&Finding> = overbroad
            .iter()
            .copied()
            .filter(|f| {
                f.evidence
                    .iter()
                    .any(|line| line == "trigger: cumulative-ratio")
            })
            .collect();
        assert_eq!(
            ratio_trigger.len(),
            1,
            "(c) expected exactly one allowlist-overbroad with trigger: cumulative-ratio, got {overbroad:?}"
        );
    }

    // Sub-case (d): zero-candidate boundary. No HLT-044 triggers in
    // the repo at all (clean repo, allowlist present but unused).
    // suppressed + emitted == 0 → cumulative-ratio MUST NOT fire.
    // This pins the divide-by-zero guard. The narrow glob avoids
    // tripping the glob-depth condition, and per-entry count is 0,
    // so there should be ZERO `allowlist-overbroad` findings.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        write_owner_map(repo.path(), &["team-mobile", "agent"]);
        write(
            &repo.path().join("agent/mobile-allowlist.toml"),
            r#"schema_version = "1.0.0"

[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/__tests__/specific/path/deep/nested/keys.ts"
owner      = "team-mobile"
reason     = "clean fixture entry"
proof_path = "agent/allowlist-justifications.md#hlt-044-clean"
expires    = "2099-12-31"
"#,
        );
        let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
        let overbroad = findings_with_mode(&findings, "allowlist-overbroad");
        let ratio_trigger: Vec<&Finding> = overbroad
            .iter()
            .copied()
            .filter(|f| {
                f.evidence
                    .iter()
                    .any(|line| line == "trigger: cumulative-ratio")
            })
            .collect();
        assert!(
            ratio_trigger.is_empty(),
            "(d) zero-candidate boundary: cumulative-ratio MUST NOT fire, got {ratio_trigger:?}"
        );
        // Also assert NO overbroad findings at all on a clean,
        // narrow-glob fixture (the divide-by-zero guard plus the
        // narrow exact-path glob give a clean baseline).
        assert!(
            overbroad.is_empty(),
            "(d) zero-candidate boundary: expected zero allowlist-overbroad findings, got {overbroad:?}"
        );
    }
}

#[test]
fn hlt044_allowlist_absent_file_emits_no_findings() {
    // §6.8 line 2337: "If the allowlist file is absent, no
    // suppressions occur (absent file != error)." This test asserts
    // the symmetric property: no allowlist-* governance findings are
    // emitted on a repo whose `agent/mobile-allowlist.toml` does not
    // exist, AND that a real HLT-044 trigger still fires on its own
    // merits (no implicit suppression).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    // Deliberately do NOT write agent/mobile-allowlist.toml.
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
    );
    let findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");

    // The real HLT-044 trigger fires.
    assert!(
        findings
            .iter()
            .any(|f| f.path == "apps/mobile/src/screens/LoginScreen.tsx"),
        "expected HLT-044 to fire on its own trigger when allowlist is absent, got {findings:?}"
    );

    // No allowlist governance-mode findings.
    let governance: Vec<&Finding> = findings
        .iter()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line.starts_with("mode: allowlist-"))
        })
        .collect();
    assert!(
        governance.is_empty(),
        "expected zero allowlist governance findings when file is absent, got {governance:?}"
    );
}

// ---- HLT-049-MOBILE-BUNDLE-SIZE tests (sec 6.5 + sec 6.6 §C) ---------------
//
// HLT-049 is a static-file regression detector that loads
// `agent/baselines/main.bundle-size.<platform>.json` and
// `agent/baselines/current.bundle-size.<platform>.json` and emits a finding
// when `current.total_bytes > baseline.total_bytes` (strict inequality, sec
// 6.5 line 1198). Skip-silent behavior per sec 6.5 lines 1195-1198 and
// 1251-1265: absent baseline, absent current, baseline `not_applicable:
// true`, or current `not_applicable: true` all skip the platform silently.
// Required-field per sec 6.1 line 801: `has_rn` AND matching baseline's
// `not_applicable` is `false`.
//
// The tests below isolate each platform's behavior by writing a single
// platform's baseline/current pair and leaving the other platform absent
// (which itself exercises the "absent baseline → silent skip" branch on
// the unused platform).

/// Write a baseline bundle-size JSON at the canonical path for a
/// platform. `total_bytes` and `not_applicable` are the two fields the
/// detector's regression-vs-skip behavior depends on.
fn write_bundle_size_baseline(repo: &Path, platform: &str, total_bytes: u64, not_applicable: bool) {
    let body = serde_json::json!({
        "schema_version": "1.0.0",
        "platform": platform,
        "captured_at": "2026-05-15T16:20:05Z",
        "total_bytes": total_bytes,
        "top_modules": [],
        "not_applicable": not_applicable,
    });
    write(
        &repo.join(format!("agent/baselines/main.bundle-size.{platform}.json")),
        &serde_json::to_string_pretty(&body).unwrap(),
    );
}

/// Write a current-measurement bundle-size JSON at the default detector
/// lookup path (sec 6.5 line 1123). The `--current-bundle-size` CLI flag
/// override is wired in jk-369.13 (sub-commit 4.7b); these tests pin the
/// default-path branch.
fn write_bundle_size_current(repo: &Path, platform: &str, total_bytes: u64, not_applicable: bool) {
    let body = serde_json::json!({
        "schema_version": "1.0.0",
        "platform": platform,
        "captured_at": "2026-05-17T10:00:00Z",
        "total_bytes": total_bytes,
        "top_modules": [],
        "not_applicable": not_applicable,
    });
    write(
        &repo.join(format!("agent/baselines/current.bundle-size.{platform}.json")),
        &serde_json::to_string_pretty(&body).unwrap(),
    );
}

#[test]
fn hlt049_mobile_bundle_size_risky_fixtures_emit_hlt049_findings_ios() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for HLT-049,
    // iOS half (sec 6.6 lines 1655-1657: "iOS baseline regressing, Android
    // baseline `not_applicable: true`, asserts `\"ios\"`"). The test plants
    // a single-platform fixture: only the iOS baseline+current pair carries
    // a real regression; the Android baseline is absent (skip-silent on
    // that side per sec 6.5 absent-baseline rule), so the audit emits
    // exactly one HLT-049 finding and the platform-routing is unambiguous.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write_bundle_size_baseline(repo.path(), "ios", 1_000_000, /* not_applicable */ false);
    write_bundle_size_current(repo.path(), "ios", 1_500_000, /* not_applicable */ false);

    let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-049 finding for regressing iOS bundle, got {findings:?}"
    );
    // Every HLT-049 finding in this fixture is the iOS one (the Android
    // baseline is absent → skip-silent on that platform).
    for finding in &findings {
        assert!(
            finding.evidence.iter().any(|line| line == "platform: ios"),
            "every HLT-049 finding here must be iOS-platform; got {:?}",
            finding.evidence
        );
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "baseline_total_bytes: 1000000"),
            "evidence must carry baseline_total_bytes for reviewer-readable diff: {:?}",
            finding.evidence
        );
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "current_total_bytes: 1500000"),
            "evidence must carry current_total_bytes for reviewer-readable diff: {:?}",
            finding.evidence
        );
    }
}

#[test]
fn hlt049_mobile_bundle_size_risky_fixtures_emit_hlt049_findings_android() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for HLT-049,
    // Android half (sec 6.6 lines 1655-1657 mirror case). Same shape as the
    // iOS sub-case, swapped platform — Android baseline+current pair
    // regresses, iOS baseline absent → skip-silent on iOS side.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write_bundle_size_baseline(repo.path(), "android", 2_000_000, /* not_applicable */ false);
    write_bundle_size_current(repo.path(), "android", 2_500_000, /* not_applicable */ false);

    let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-049 finding for regressing Android bundle, got {findings:?}"
    );
    for finding in &findings {
        assert!(
            finding.evidence.iter().any(|line| line == "platform: android"),
            "every HLT-049 finding here must be Android-platform; got {:?}",
            finding.evidence
        );
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "delta_bytes: 500000"),
            "evidence must carry the delta_bytes for reviewer-readable diff: {:?}",
            finding.evidence
        );
    }
}

#[test]
fn hlt049_mobile_bundle_size_safe_variant_with_near_miss_emits_no_hlt049_findings() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-049 per sec 6.6 lines 1478-1485. Pins **strict inequality**
    // (`>` not `>=`) via two boundary sub-cases run in one test:
    //
    //   (a) `current.total_bytes == baseline.total_bytes` — the exact-equal
    //       boundary. The §6.6 docstring calls this the load-bearing
    //       near-miss: a measurement well below baseline doesn't exercise
    //       the `>` vs `>=` distinction.
    //   (b) `current.total_bytes == baseline.total_bytes - 1` — one byte
    //       under. Anchors the strict-inequality direction (if a regression
    //       broadens the predicate to `>=`, sub-case (a) catches it; if it
    //       inverts to `<`, sub-case (b) catches it).
    //
    // Each sub-case runs in its own tempdir so finding-count assertions are
    // unambiguous (zero, on a single-platform fixture).

    // Sub-case (a): exact-equal boundary.
    {
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        write_bundle_size_baseline(repo.path(), "ios", 1_000_000, false);
        write_bundle_size_current(repo.path(), "ios", 1_000_000, false);
        let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
        assert!(
            findings.is_empty(),
            "(a) exact-equal boundary: expected zero HLT-049 findings (strict-inequality direction), got {findings:?}"
        );
    }

    // Sub-case (b): one byte under baseline.
    {
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        write_bundle_size_baseline(repo.path(), "ios", 1_000_000, false);
        write_bundle_size_current(repo.path(), "ios", 999_999, false);
        let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
        assert!(
            findings.is_empty(),
            "(b) one-byte-under baseline: expected zero HLT-049 findings, got {findings:?}"
        );
    }
}

#[test]
fn hlt049_mobile_bundle_size_findings_set_mobile_platform_ios_when_applicable() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-049, iOS sub-case per sec 6.6 lines 1632-1636: "iOS baseline
    // regression ⇒ `\"ios\"`". Single-platform fixture per sec 6.6 lines
    // 1646-1657 (independent-invocation design): only iOS baseline+current
    // present, so the regressing finding's platform-routing is unambiguous.
    //
    // The optional `mobile_platform` finding field is not yet wired through
    // the finding builder at sub-commit 4g (lands with the schema extension
    // in commit 2 and the per-rule wiring across 4b–4i; this sub-commit
    // ships the substantive shape via evidence labels). The substantive
    // assertion at 4g is the `mobile_platform: ios` evidence label.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write_bundle_size_baseline(repo.path(), "ios", 1_000_000, false);
    write_bundle_size_current(repo.path(), "ios", 1_500_000, false);

    let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
    let first = findings
        .first()
        .expect("expected one HLT-049 finding for iOS-only regressing fixture");
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "mobile_platform: ios"),
        "iOS sub-case must carry `mobile_platform: ios` evidence label, got {:?}",
        first.evidence
    );
    assert_eq!(
        first.check_id, "HLT-049-MOBILE-BUNDLE-SIZE:mobile-perf",
        "check_id should encode rule_id + category"
    );
    // The path on the finding points at the current-measurement file so
    // a reviewer's editor opens the actionable artifact directly.
    assert_eq!(first.path, "agent/baselines/current.bundle-size.ios.json");
}

#[test]
fn hlt049_mobile_bundle_size_findings_set_mobile_platform_android_when_applicable() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-049, Android sub-case per sec 6.6 lines 1632-1636: "Android
    // baseline regression ⇒ `\"android\"`". Mirror of the iOS sub-case.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write_bundle_size_baseline(repo.path(), "android", 2_000_000, false);
    write_bundle_size_current(repo.path(), "android", 2_500_000, false);

    let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
    let first = findings
        .first()
        .expect("expected one HLT-049 finding for Android-only regressing fixture");
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "mobile_platform: android"),
        "Android sub-case must carry `mobile_platform: android` evidence label, got {:?}",
        first.evidence
    );
    assert_eq!(
        first.check_id, "HLT-049-MOBILE-BUNDLE-SIZE:mobile-perf",
        "check_id should encode rule_id + category"
    );
    assert_eq!(first.path, "agent/baselines/current.bundle-size.android.json");
}
