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

use jankurai::audit::{
    self,
    language_rules::{mobile_android, mobile_common, mobile_expo, mobile_ios},
};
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
    &["HLT-044-MOBILE-SECRETS", "HLT-045-MOBILE-PERMISSIONS"];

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
    // the union of `hlt_rule_id` across every mobile_* catalog must equal
    // `REGISTERED_MOBILE_IDS` exactly. At bead jk-369.7 (4.3a) HLT-044 ships
    // in `mobile_common::catalog()` and HLT-045 ships across three module
    // halves (`mobile_ios` / `mobile_android` / `mobile_expo`) all sharing
    // the canonical `HLT-045-MOBILE-PERMISSIONS` hlt_rule_id.
    use std::collections::BTreeSet;
    let mut union: BTreeSet<&'static str> = BTreeSet::new();
    for rule in mobile_common::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_ios::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_android::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_expo::catalog() {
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

// ---- HLT-045 missing-justification tests (sec 6.3 + bead jk-369.7) --------
//
// Bead jk-369.7 (4.3a) lands the **missing-justification mode only**. Modes
// overdue / unknown-owner / owner-map-absent advisory + HLT-003 composition
// are deferred to 4.3b (jk-blv) and tested there.
//
// All three module halves (iOS / Android / Expo `app.json`) emit findings
// under the canonical `HLT-045-MOBILE-PERMISSIONS` rule_id — NOT split IDs.

/// Write an Info.plist declaring a single permission key.
fn write_info_plist_with_permission(repo: &Path, rel_dir: &str, key: &str, value: &str) {
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>com.example.app</string>
  <key>{key}</key>
  <string>{value}</string>
</dict>
</plist>
"#,
    );
    write(&repo.join(rel_dir).join("Info.plist"), &plist);
}

/// Write an AndroidManifest.xml declaring a single `<uses-permission>`.
fn write_android_manifest_with_permission(repo: &Path, rel_dir: &str, permission: &str) {
    let xml = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="com.example.app">
    <uses-permission android:name="{permission}"/>
    <application/>
</manifest>
"#,
    );
    write(&repo.join(rel_dir).join("AndroidManifest.xml"), &xml);
}

/// iOS-only fixture: `ios/` plus an Info.plist declaring an iOS-canonical
/// `expo.ios.bundleIdentifier` so the Expo half stays silent. No `android/`
/// directory, no app.json — guarantees only the iOS surface predicate is
/// true.
fn ios_only_layout_with_permission(repo: &Path, ios_key: &str) {
    fs::create_dir_all(repo.join("ios")).unwrap();
    write_info_plist_with_permission(repo, "ios", ios_key, "fixture description");
    // Pure iOS — no package.json/react-native, no Expo app.json.
}

/// Android-only fixture: `android/` plus an AndroidManifest.xml declaring
/// a uses-permission. No `ios/`, no app.json.
fn android_only_layout_with_permission(repo: &Path, android_perm: &str) {
    fs::create_dir_all(repo.join("android")).unwrap();
    write_android_manifest_with_permission(repo, "android", android_perm);
}

/// Expo-managed fixture: app.json declares both `expo.ios.bundleIdentifier`
/// and `expo.android.package` (so both target predicates are satisfied via
/// the Expo bundle/package declarations alone — no native dirs needed).
fn expo_managed_layout_with_permission(repo: &Path, expo_android_perm: &str) {
    let app_json = format!(
        r#"{{
  "expo": {{
    "name": "fixture",
    "slug": "fixture",
    "ios": {{
      "bundleIdentifier": "com.example.fixture"
    }},
    "android": {{
      "package": "com.example.fixture",
      "permissions": ["{expo_android_perm}"]
    }}
  }}
}}
"#,
    );
    write(&repo.join("app.json"), &app_json);
}

/// Write a `[[permission]]` stanza for every (platform, key) pair in
/// `stanzas`. `expires` is set far in the future so the 4.3b overdue mode
/// (when it lands) cannot fire on these stanzas.
fn write_mobile_permissions(repo: &Path, stanzas: &[(&str, &str)]) {
    let mut text = String::from("schema_version = \"1.0.0\"\n");
    for (platform, key) in stanzas {
        text.push_str(&format!(
            "\n[[permission]]\nplatform = \"{platform}\"\nkey = \"{key}\"\nowner = \"team-mobile\"\nreason = \"fixture justification\"\nproof_path = \"docs/profiles/expo-ts.md\"\nexpires = \"2099-12-31\"\n",
        ));
    }
    write(&repo.join("agent/mobile-permissions.toml"), &text);
}

#[test]
fn hlt045_risky_fixtures_emit_missing_justification_findings_with_canonical_check_id() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for HLT-045.
    // Combined with `hlt045_uses_canonical_check_id_across_all_three_surfaces`:
    // each of the three surface halves (iOS Info.plist, Android
    // AndroidManifest.xml, Expo app.json) fires HLT-045 with
    // `rule_id == "HLT-045-MOBILE-PERMISSIONS"` — NOT a split ID like
    // `HLT-045-IOS`/`HLT-045-ANDROID`/`HLT-045-EXPO`. This is the no-split-IDs
    // contract guard per sec C catalog assertion.
    //
    // Fixture: monorepo-rn layout (so `MobileSurface::detect` sees both iOS
    // and Android targets via `apps/mobile/{ios,android}/`) PLUS an Expo
    // app.json at the repo root declaring an Expo permission. All three
    // halves should emit, all carrying the canonical rule_id.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    // No mobile-permissions.toml → every declared permission is missing
    // its justification stanza.
    write_info_plist_with_permission(
        repo.path(),
        "apps/mobile/ios",
        "NSCameraUsageDescription",
        "scan QR codes",
    );
    write_android_manifest_with_permission(
        repo.path(),
        "apps/mobile/android",
        "android.permission.ACCESS_FINE_LOCATION",
    );
    // Place an Expo app.json under the auto-detected mobile sub-root
    // (`apps/mobile/`) with a permission declared so the Expo half's
    // surface gate fires (`has_expo_bare == true` once an `app.json`
    // with an `expo` block sits next to the native dirs).
    write(
        &repo.path().join("apps/mobile/app.json"),
        r#"{
  "expo": {
    "name": "fixture",
    "slug": "fixture",
    "ios": { "bundleIdentifier": "com.example.fixture" },
    "android": {
      "package": "com.example.fixture",
      "permissions": ["android.permission.RECORD_AUDIO"]
    }
  }
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");
    assert!(
        findings.len() >= 3,
        "expected at least 3 HLT-045 findings (one per surface half), got {findings:?}"
    );
    // Canonical check_id contract: every finding's `rule_id` is the
    // canonical literal — split IDs would surface as
    // `HLT-045-IOS-*` / `HLT-045-ANDROID-*` etc.
    for finding in &findings {
        assert_eq!(
            finding.rule_id.as_deref(),
            Some("HLT-045-MOBILE-PERMISSIONS"),
            "all HLT-045 findings must carry the canonical rule_id (no split IDs), got {finding:?}"
        );
        assert_eq!(
            finding.check_id, "HLT-045-MOBILE-PERMISSIONS:security",
            "check_id should encode the canonical rule and category"
        );
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "mode: missing-justification"),
            "HLT-045 (4.3a) findings must carry mode: missing-justification evidence, got {:?}",
            finding.evidence
        );
        // Severity floor for missing-justification mode per sec 6.3.
        assert_eq!(finding.severity, "high");
        assert_eq!(finding.hardness, "hard");
    }
}

#[test]
fn hlt045_safe_near_miss_with_valid_justification_emits_zero_findings() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-045. Each declared permission has a matching unexpired
    // `[[permission]]` stanza in `agent/mobile-permissions.toml`. All three
    // surface halves must stay silent.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_info_plist_with_permission(
        repo.path(),
        "apps/mobile/ios",
        "NSCameraUsageDescription",
        "scan QR codes",
    );
    write_android_manifest_with_permission(
        repo.path(),
        "apps/mobile/android",
        "android.permission.ACCESS_FINE_LOCATION",
    );
    // app.json sits under `apps/mobile/` so detect_mobile_surface (which
    // auto-resolves the mobile sub-root to `apps/mobile/`) reads it for
    // the `has_expo_bare` predicate.
    write(
        &repo.path().join("apps/mobile/app.json"),
        r#"{
  "expo": {
    "name": "fixture",
    "slug": "fixture",
    "ios": { "bundleIdentifier": "com.example.fixture" },
    "android": {
      "package": "com.example.fixture",
      "permissions": ["android.permission.RECORD_AUDIO"]
    }
  }
}
"#,
    );
    // All three declared permissions get a matching stanza with a
    // far-future expiry. The missing-justification mode must stay
    // silent across every surface.
    write_mobile_permissions(
        repo.path(),
        &[
            ("ios", "NSCameraUsageDescription"),
            ("android", "android.permission.ACCESS_FINE_LOCATION"),
            ("expo", "android.permission.RECORD_AUDIO"),
        ],
    );
    // 4.3b governance modes require a valid owner-map containing the
    // stanzas' owner (`team-mobile` is the placeholder used by
    // `write_mobile_permissions`). Without this, the owner-map-absent
    // advisory or unknown-owner mode would fire — neither matches the
    // "fully-justified fixture" intent of this test.
    write_owner_map(repo.path(), &["team-mobile"]);

    let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");
    assert!(
        findings.is_empty(),
        "expected zero HLT-045 findings on fully-justified fixture, got {findings:?}"
    );
}

#[test]
fn hlt045_ios_subcase_fires_on_info_plist_only_fixture() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-045 iOS-manifest half ⇒ `mobile_platform: "ios"`. Fixture: an
    // iOS-only surface (no `android/`, no Expo `app.json`) so only the
    // iOS half fires — guarantees the assertion is unambiguous.
    let repo = tempdir().unwrap();
    ios_only_layout_with_permission(repo.path(), "NSLocationWhenInUseUsageDescription");

    let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");
    assert_eq!(
        findings.len(),
        1,
        "expected exactly one HLT-045 finding from the iOS-only fixture, got {findings:?}"
    );
    let only = &findings[0];
    assert_eq!(only.rule_id.as_deref(), Some("HLT-045-MOBILE-PERMISSIONS"));
    assert_eq!(only.path, "ios/Info.plist");
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "mobile_platform: ios"),
        "iOS half must carry mobile_platform: ios evidence label, got {:?}",
        only.evidence
    );
    // Evidence pointer uses the PlistKeyPath grammar per §7.1.
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "manifest-key: NSLocationWhenInUseUsageDescription"),
        "iOS half evidence must carry the PlistKeyPath manifest-key pointer, got {:?}",
        only.evidence
    );
}

#[test]
fn hlt045_android_subcase_fires_on_androidmanifest_only_fixture() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-045 Android-manifest half ⇒ `mobile_platform: "android"`.
    // Fixture: an Android-only surface (no `ios/`, no Expo `app.json`).
    //
    // This test is also the **first XPath consumer of
    // `RedactedEvidence::ManifestKey`** — the evidence pointer is an
    // XPath validated through `crate::audit::xpath::compile_check`.
    let repo = tempdir().unwrap();
    android_only_layout_with_permission(repo.path(), "android.permission.CAMERA");

    let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");
    assert_eq!(
        findings.len(),
        1,
        "expected exactly one HLT-045 finding from the Android-only fixture, got {findings:?}"
    );
    let only = &findings[0];
    assert_eq!(only.rule_id.as_deref(), Some("HLT-045-MOBILE-PERMISSIONS"));
    assert_eq!(only.path, "android/AndroidManifest.xml");
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "mobile_platform: android"),
        "Android half must carry mobile_platform: android evidence label, got {:?}",
        only.evidence
    );
    // Evidence pointer is an XPath naming the uses-permission element.
    assert!(
        only.evidence.iter().any(|line| line
            == "manifest-key: /manifest/uses-permission[@android:name='android.permission.CAMERA']"),
        "Android half evidence must carry the XPath manifest-key pointer, got {:?}",
        only.evidence
    );
}

#[test]
fn hlt045_expo_subcase_fires_on_app_json_with_cross_platform() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-045 Expo `app.json` half ⇒ `mobile_platform: "cross"` (the
    // manifest declares both platforms in one file).
    //
    // Fixture: pure Expo-managed surface (no `ios/`, no `android/`); the
    // `expo.ios.bundleIdentifier` + `expo.android.package` declarations
    // alone satisfy the surface gates per sec 6.1.
    let repo = tempdir().unwrap();
    expo_managed_layout_with_permission(repo.path(), "android.permission.READ_CONTACTS");

    let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");
    assert_eq!(
        findings.len(),
        1,
        "expected exactly one HLT-045 finding from the Expo-managed fixture, got {findings:?}"
    );
    let only = &findings[0];
    assert_eq!(only.rule_id.as_deref(), Some("HLT-045-MOBILE-PERMISSIONS"));
    assert_eq!(only.path, "app.json");
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "mobile_platform: cross"),
        "Expo half must carry mobile_platform: cross evidence label, got {:?}",
        only.evidence
    );
    // Evidence pointer is an RFC 6901 JSON Pointer naming the array index.
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "manifest-key: /expo/android/permissions/0"),
        "Expo half evidence must carry the JSON-pointer manifest-key, got {:?}",
        only.evidence
    );
}

// ---- HLT-045 governance modes (bead jk-blv — 4.3b) ------------------------
//
// Per `docs/decisions/mobile_app_support_plan.md` sec 6.3, bead jk-blv
// extends HLT-045 with three governance modes that ride on the same
// canonical `HLT-045-MOBILE-PERMISSIONS` rule_id and carry mode-specific
// severity/hardness evidence labels:
//   - overdue-expires (low / soft)
//   - unknown-owner (medium / soft)
//   - owner-map-absent advisory (medium / soft) — fires at most once per
//     audit run; composes with HLT-003-OWNERLESS-PATH (both fire on the
//     absent-owner-map fixture per sec 6.3 composition note).

/// Compose today's UTC date minus one day in ISO-8601 `YYYY-MM-DD`
/// form. Used by `hlt045_three_modes_fire_with_documented_severities`
/// per `docs/decisions/mobile_app_support_plan.md` sec 6.6 §C: the
/// overdue stanza's `expires` must be runtime-computed, not a
/// hardcoded date, so the test stays valid through 2099.
fn yesterday_iso() -> String {
    use chrono::{Duration, Utc};
    (Utc::now().date_naive() - Duration::days(1))
        .format("%Y-%m-%d")
        .to_string()
}

#[test]
fn hlt045_three_modes_fire_with_documented_severities() {
    // §6.6 §C `hlt045_three_modes_fire_with_documented_severities`
    // single test exercising all three finding modes documented in §6.3:
    //   - missing-justification ⇒ severity: high, hardness: hard.
    //   - overdue-expires ⇒ severity: low, hardness: soft.
    //   - unknown-owner ⇒ severity: medium, hardness: soft.
    // All three findings carry rule_id == "HLT-045-MOBILE-PERMISSIONS".
    //
    // The overdue stanza's `expires` is runtime-computed as today() - 1
    // day so the test stays valid through 2099. The synthetic owner-map
    // is hermetic (does NOT depend on the real agent/owner-map.json).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    // Manifest declares one iOS permission with NO matching stanza →
    // missing-justification mode fires for the iOS half.
    write_info_plist_with_permission(
        repo.path(),
        "apps/mobile/ios",
        "NSCameraUsageDescription",
        "scan QR codes",
    );

    // Synthetic owner-map containing exactly `team-mobile` (placeholder
    // per §6.4 team-ID convention). The unknown-owner stanza below
    // uses a different team ID so the mode fires.
    write_owner_map(repo.path(), &["team-mobile"]);

    // Mobile-permissions.toml with two stanzas exercising governance
    // modes. Neither stanza matches the manifest-declared permission
    // (NSCameraUsageDescription on iOS), so the missing-justification
    // mode still fires for the manifest entry.
    let yesterday = yesterday_iso();
    let permissions = format!(
        r#"schema_version = "1.0.0"

# Overdue stanza (low/soft). `expires` is yesterday — guaranteed
# overdue regardless of when the test runs.
[[permission]]
platform   = "ios"
key        = "NSLocationWhenInUseUsageDescription"
owner      = "team-mobile"
reason     = "fixture overdue stanza"
proof_path = "docs/profiles/expo-ts.md"
expires    = "{yesterday}"

# Unknown-owner stanza (medium/soft). `owner` is not in the synthetic
# owner-map (which only contains `team-mobile`).
[[permission]]
platform   = "android"
key        = "android.permission.READ_CONTACTS"
owner      = "team-fictional"
reason     = "fixture unknown-owner stanza"
proof_path = "docs/profiles/expo-ts.md"
expires    = "2099-12-31"
"#,
    );
    write(
        &repo.path().join("agent/mobile-permissions.toml"),
        &permissions,
    );

    let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");

    // (1) missing-justification mode fires for the manifest-declared
    // permission with no matching stanza.
    let missing = findings_with_mode(&findings, "missing-justification");
    assert!(
        !missing.is_empty(),
        "expected >= 1 HLT-045 missing-justification finding, got {findings:?}"
    );
    let missing_first = missing[0];
    assert_eq!(
        missing_first.rule_id.as_deref(),
        Some("HLT-045-MOBILE-PERMISSIONS"),
        "missing-justification rule_id"
    );
    assert!(
        missing_first
            .evidence
            .iter()
            .any(|line| line == "severity: high"),
        "missing-justification must carry severity: high evidence label, got {:?}",
        missing_first.evidence
    );
    assert!(
        missing_first
            .evidence
            .iter()
            .any(|line| line == "hardness: hard"),
        "missing-justification must carry hardness: hard evidence label, got {:?}",
        missing_first.evidence
    );

    // (2) overdue-expires mode fires for the past-dated stanza.
    let overdue = findings_with_mode(&findings, "overdue-expires");
    assert_eq!(
        overdue.len(),
        1,
        "expected exactly one HLT-045 overdue-expires finding, got {overdue:?}"
    );
    assert_eq!(
        overdue[0].rule_id.as_deref(),
        Some("HLT-045-MOBILE-PERMISSIONS"),
        "overdue-expires rule_id"
    );
    assert!(
        overdue[0]
            .evidence
            .iter()
            .any(|line| line == "severity: low"),
        "overdue-expires must carry severity: low evidence label, got {:?}",
        overdue[0].evidence
    );
    assert!(
        overdue[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: soft"),
        "overdue-expires must carry hardness: soft evidence label, got {:?}",
        overdue[0].evidence
    );

    // (3) unknown-owner mode fires for the stanza naming a team ID
    // absent from the synthetic owner-map.
    let unknown = findings_with_mode(&findings, "unknown-owner");
    assert_eq!(
        unknown.len(),
        1,
        "expected exactly one HLT-045 unknown-owner finding, got {unknown:?}"
    );
    assert_eq!(
        unknown[0].rule_id.as_deref(),
        Some("HLT-045-MOBILE-PERMISSIONS"),
        "unknown-owner rule_id"
    );
    assert!(
        unknown[0]
            .evidence
            .iter()
            .any(|line| line == "severity: medium"),
        "unknown-owner must carry severity: medium evidence label, got {:?}",
        unknown[0].evidence
    );
    assert!(
        unknown[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: soft"),
        "unknown-owner must carry hardness: soft evidence label, got {:?}",
        unknown[0].evidence
    );

    // owner-map-absent advisory MUST NOT fire when the owner-map is
    // present. This pins the §6.3 contract that the advisory is
    // scoped specifically to the absent-file bootstrap case.
    let advisory = findings_with_mode(&findings, "owner-map-absent");
    assert!(
        advisory.is_empty(),
        "owner-map-absent advisory must NOT fire when agent/owner-map.json exists, got {advisory:?}"
    );
}

#[test]
fn hlt045_owner_map_absent_emits_one_advisory_and_skips_unknown_owner_mode() {
    // §6.6 §C `hlt045_owner_map_absent_emits_one_advisory_and_skips_unknown_owner_mode`
    // — the absent-owner-map bootstrap case per sec 6.3. Four assertions
    // across one audit run pin the entire bootstrap contract:
    //   (1) Exactly one HLT-045 finding with mode: owner-map-absent
    //       (severity: medium, hardness: soft).
    //   (2) The missing-justification mode still fires
    //       (severity: high, hardness: hard) — absent owner-map does
    //       not disable other modes.
    //   (3) Zero unknown-owner findings — the mode is silently
    //       disabled when the file is absent, not crash-on-missing.
    //   (4) HLT-003-OWNERLESS-PATH also fires (>= 1 finding) per
    //       sec 6.3 composition note.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    // Manifest declares one iOS permission with NO matching stanza →
    // missing-justification still fires.
    write_info_plist_with_permission(
        repo.path(),
        "apps/mobile/ios",
        "NSCameraUsageDescription",
        "scan QR codes",
    );
    // Deliberately do NOT write agent/owner-map.json.

    // Permissions stanza with an arbitrary `owner` value. Per the §6.3
    // contract, the unknown-owner mode must skip silently when the
    // owner-map is absent — even though `team-fictional` would be
    // unknown if the file existed.
    write(
        &repo.path().join("agent/mobile-permissions.toml"),
        r#"schema_version = "1.0.0"

[[permission]]
platform   = "ios"
key        = "NSLocationWhenInUseUsageDescription"
owner      = "team-fictional"
reason     = "fixture stanza for absent-owner-map test"
proof_path = "docs/profiles/expo-ts.md"
expires    = "2099-12-31"
"#,
    );

    let report = audit::run_audit(repo.path(), &[]).unwrap();
    let hlt045: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|f| f.rule_id.as_deref() == Some("HLT-045-MOBILE-PERMISSIONS"))
        .collect();

    // (1) Exactly one HLT-045 finding with mode: owner-map-absent.
    let advisory: Vec<&Finding> = hlt045
        .iter()
        .copied()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line == "mode: owner-map-absent")
        })
        .collect();
    assert_eq!(
        advisory.len(),
        1,
        "expected exactly one HLT-045 owner-map-absent advisory, got {advisory:?}"
    );
    assert!(
        advisory[0]
            .evidence
            .iter()
            .any(|line| line == "severity: medium"),
        "owner-map-absent advisory must carry severity: medium evidence label, got {:?}",
        advisory[0].evidence
    );
    assert!(
        advisory[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: soft"),
        "owner-map-absent advisory must carry hardness: soft evidence label, got {:?}",
        advisory[0].evidence
    );

    // (2) Missing-justification mode still fires.
    let missing: Vec<&Finding> = hlt045
        .iter()
        .copied()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line == "mode: missing-justification")
        })
        .collect();
    assert!(
        !missing.is_empty(),
        "expected >= 1 HLT-045 missing-justification finding when owner-map is absent, got {hlt045:?}"
    );
    assert!(
        missing[0]
            .evidence
            .iter()
            .any(|line| line == "severity: high"),
        "missing-justification must carry severity: high evidence label even when owner-map is absent, got {:?}",
        missing[0].evidence
    );
    assert!(
        missing[0]
            .evidence
            .iter()
            .any(|line| line == "hardness: hard"),
        "missing-justification must carry hardness: hard evidence label even when owner-map is absent, got {:?}",
        missing[0].evidence
    );

    // (3) Zero unknown-owner findings — silently disabled.
    let unknown: Vec<&Finding> = hlt045
        .iter()
        .copied()
        .filter(|f| f.evidence.iter().any(|line| line == "mode: unknown-owner"))
        .collect();
    assert!(
        unknown.is_empty(),
        "unknown-owner mode must skip silently when owner-map is absent, got {unknown:?}"
    );

    // (4) HLT-003-OWNERLESS-PATH also fires per sec 6.3 composition.
    let hlt003: Vec<&Finding> = report
        .findings
        .iter()
        .filter(|f| f.check_id == "HLT-003-OWNERLESS-PATH:context")
        .collect();
    assert!(
        !hlt003.is_empty(),
        "HLT-003-OWNERLESS-PATH must fire when owner-map is absent (sec 6.3 composition), got {:?}",
        report
            .findings
            .iter()
            .map(|f| &f.check_id)
            .collect::<Vec<_>>()
    );
}

#[test]
fn hlt045_mobile_permissions_fail_fixture_pins_all_five_tuples() {
    // §H per-tuple presence assertions on the
    // `conformance/fixtures/mobile-permissions-fail/` fixture per sec
    // 6.6 §H. Asserts the fixture seeds all three missing-justification
    // halves (ios / android / cross) plus one overdue and one
    // unknown-owner stanza, and that the audit emits at least one
    // finding for each (severity, hardness, mobile_platform / mode) tuple:
    //   - (high, hard, ios)
    //   - (high, hard, android)
    //   - (high, hard, cross)
    //   - (low, soft, overdue-expires)
    //   - (medium, soft, unknown-owner)
    //
    // Asserts by per-tuple presence, not by total finding count or
    // per-tuple exact count — a future change adding near-miss stanzas
    // should not break this test.
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let fixture = workspace_root.join("conformance/fixtures/mobile-permissions-fail");
    assert!(
        fixture.exists(),
        "mobile-permissions-fail fixture must exist at {}",
        fixture.display()
    );

    let findings = findings_for(&fixture, "HLT-045-MOBILE-PERMISSIONS");

    // Helper: does any finding have evidence containing all the given lines?
    let has_tuple = |labels: &[&str]| -> bool {
        findings.iter().any(|f| {
            labels
                .iter()
                .all(|want| f.evidence.iter().any(|line| line == want))
        })
    };

    // Three missing-justification halves.
    assert!(
        has_tuple(&[
            "mode: missing-justification",
            "mobile_platform: ios",
            "severity: high",
            "hardness: hard",
        ]),
        "expected >= 1 (high, hard, ios) missing-justification finding, got {findings:?}"
    );
    assert!(
        has_tuple(&[
            "mode: missing-justification",
            "mobile_platform: android",
            "severity: high",
            "hardness: hard",
        ]),
        "expected >= 1 (high, hard, android) missing-justification finding, got {findings:?}"
    );
    assert!(
        has_tuple(&[
            "mode: missing-justification",
            "mobile_platform: cross",
            "severity: high",
            "hardness: hard",
        ]),
        "expected >= 1 (high, hard, cross) missing-justification finding, got {findings:?}"
    );

    // One overdue-expires (low / soft).
    assert!(
        has_tuple(&[
            "mode: overdue-expires",
            "severity: low",
            "hardness: soft",
        ]),
        "expected >= 1 (low, soft) overdue-expires finding, got {findings:?}"
    );

    // One unknown-owner (medium / soft).
    assert!(
        has_tuple(&[
            "mode: unknown-owner",
            "severity: medium",
            "hardness: soft",
        ]),
        "expected >= 1 (medium, soft) unknown-owner finding, got {findings:?}"
    );
}
