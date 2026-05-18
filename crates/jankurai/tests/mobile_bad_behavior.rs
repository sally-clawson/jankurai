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
pub const REGISTERED_MOBILE_IDS: &[&str] = &["HLT-044-MOBILE-SECRETS"];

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
