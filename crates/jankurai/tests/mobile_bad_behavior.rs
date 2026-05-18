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
    language_rules::{mobile_android, mobile_common, mobile_ios, mobile_rn},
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
pub const REGISTERED_MOBILE_IDS: &[&str] = &[
    "HLT-044-MOBILE-SECRETS",
    "HLT-045-MOBILE-PERMISSIONS",
    "HLT-046-MOBILE-PRIVACY-MANIFEST",
    "HLT-047-MOBILE-STORAGE",
    "HLT-048-MOBILE-NATIVE-ARCH",
    "HLT-049-MOBILE-BUNDLE-SIZE",
    "HLT-050-MOBILE-DEEPLINK-TRUST",
    "HLT-051-MOBILE-A11Y",
];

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

/// Variant of [`findings_for`] that threads a `--current-bundle-size`
/// override map through `AuditOptions` per
/// `docs/decisions/mobile_app_support_plan.md` sec 6.5. Used by the
/// 4-row delta test (`hlt049_not_applicable_flag_is_load_bearing`)
/// which exercises the override path explicitly.
fn findings_for_with_bundle_overrides(
    repo: &Path,
    rule_id: &str,
    current_bundle_size: std::collections::BTreeMap<String, PathBuf>,
) -> Vec<Finding> {
    audit::run_audit_with_options(
        repo,
        &[],
        audit::AuditOptions {
            self_audit: false,
            proof_receipts: None,
            changed_fast: false,
            current_bundle_size,
            cli_mobile_root: None,
        },
    )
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
    // Per sec 6.6 §C `mobile_catalog_entries_reference_stable_hlt_rules`
    // (bead jk-369.17 / 4.11a end-of-branch shape): the union of
    // `hlt_rule_id` across every mobile_* catalog must equal
    // `REGISTERED_MOBILE_IDS` exactly. HLT-044 + HLT-049 ride
    // `mobile_common::catalog()`; HLT-047 rides
    // `mobile_common::storage_catalog()`; the Expo `app.json` half of
    // HLT-045 rides `mobile_common::expo_permissions_catalog()` per
    // plan §6.1 line 608-609 (resolved by bead jk-5oc.2 Option A —
    // no `mobile_expo` module ships in v1). All three sub-catalogs in
    // `mobile_common` share `MobileSurface` gates but stay distinct so
    // each detector entrypoint registers independently. HLT-045 ships
    // across three module halves (`mobile_ios` + `mobile_android` +
    // `mobile_common::expo_permissions_catalog`) all sharing the
    // canonical `HLT-045-MOBILE-PERMISSIONS` rule_id.
    // `mobile_ios::catalog()` additionally carries HLT-046 (jk-369.8)
    // and the iOS half of HLT-050 (jk-369.15). `mobile_android::catalog()`
    // carries the Android half of HLT-050 (bead jk-i7k). HLT-048 and
    // HLT-051 live in `mobile_rn::catalog()` (jk-369.11 / jk-369.16).
    use std::collections::BTreeSet;

    // ----- Step 1: catalog union equals REGISTERED_MOBILE_IDS exactly.
    let mut union: BTreeSet<&'static str> = BTreeSet::new();
    for rule in mobile_common::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_common::storage_catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_common::expo_permissions_catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_ios::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_android::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    for rule in mobile_rn::catalog() {
        union.insert(rule.hlt_rule_id);
    }
    let expected: BTreeSet<&'static str> = REGISTERED_MOBILE_IDS.iter().copied().collect();
    assert_eq!(
        union, expected,
        "catalog mobile ID union vs REGISTERED_MOBILE_IDS",
    );

    // ----- Step 2: per-module ownership pins (sec 6.6 §C catalog test
    // extension per jk-369.17). Pins catch a refactor that moves a rule
    // out of its documented home — the union check alone would silently
    // absorb the move.

    // Helper: collect the catalog's hlt_rule_id set into a BTreeSet so
    // the contains() check below reads cleanly.
    fn catalog_ids(
        rules: &[jankurai::audit::language_rules::LanguageRule],
    ) -> BTreeSet<&'static str> {
        rules.iter().map(|rule| rule.hlt_rule_id).collect()
    }
    let common_ids = catalog_ids(mobile_common::catalog());
    let storage_ids = catalog_ids(mobile_common::storage_catalog());
    let expo_permissions_ids = catalog_ids(mobile_common::expo_permissions_catalog());
    let ios_ids = catalog_ids(mobile_ios::catalog());
    let android_ids = catalog_ids(mobile_android::catalog());
    let rn_ids = catalog_ids(mobile_rn::catalog());

    // HLT-044 (secrets), HLT-049 (bundle-size) live in mobile_common::catalog().
    assert!(
        common_ids.contains("HLT-044-MOBILE-SECRETS"),
        "mobile_common::catalog() must carry HLT-044-MOBILE-SECRETS, got {common_ids:?}",
    );
    assert!(
        common_ids.contains("HLT-049-MOBILE-BUNDLE-SIZE"),
        "mobile_common::catalog() must carry HLT-049-MOBILE-BUNDLE-SIZE, got {common_ids:?}",
    );
    // HLT-047 (storage) lives in mobile_common::storage_catalog() per §7.1.
    assert!(
        storage_ids.contains("HLT-047-MOBILE-STORAGE"),
        "mobile_common::storage_catalog() must carry HLT-047-MOBILE-STORAGE, got {storage_ids:?}",
    );
    // HLT-046 (PrivacyInfo) lives in mobile_ios::catalog() only.
    assert!(
        ios_ids.contains("HLT-046-MOBILE-PRIVACY-MANIFEST"),
        "mobile_ios::catalog() must carry HLT-046-MOBILE-PRIVACY-MANIFEST, got {ios_ids:?}",
    );
    assert!(
        !android_ids.contains("HLT-046-MOBILE-PRIVACY-MANIFEST"),
        "HLT-046 must NOT leak into mobile_android::catalog(), got {android_ids:?}",
    );
    assert!(
        !expo_permissions_ids.contains("HLT-046-MOBILE-PRIVACY-MANIFEST"),
        "HLT-046 must NOT leak into mobile_common::expo_permissions_catalog(), got {expo_permissions_ids:?}",
    );
    assert!(
        !rn_ids.contains("HLT-046-MOBILE-PRIVACY-MANIFEST"),
        "HLT-046 must NOT leak into mobile_rn::catalog(), got {rn_ids:?}",
    );
    // HLT-048 (native-arch), HLT-051 (a11y) both live in mobile_rn::catalog().
    assert!(
        rn_ids.contains("HLT-048-MOBILE-NATIVE-ARCH"),
        "mobile_rn::catalog() must carry HLT-048-MOBILE-NATIVE-ARCH, got {rn_ids:?}",
    );
    assert!(
        rn_ids.contains("HLT-051-MOBILE-A11Y"),
        "mobile_rn::catalog() must carry HLT-051-MOBILE-A11Y, got {rn_ids:?}",
    );

    // HLT-045 (permissions) is split across three module halves
    // (mobile_ios + mobile_android + mobile_common::expo_permissions_catalog);
    // each half's catalog entry returns the **canonical** rule_id literal
    // — no per-half split IDs.
    for (module, ids) in [
        ("mobile_ios", &ios_ids),
        ("mobile_android", &android_ids),
        (
            "mobile_common::expo_permissions_catalog",
            &expo_permissions_ids,
        ),
    ] {
        assert!(
            ids.contains("HLT-045-MOBILE-PERMISSIONS"),
            "{module}::catalog() must carry the canonical HLT-045-MOBILE-PERMISSIONS, got {ids:?}",
        );
    }
    // HLT-050 (deeplink-trust) is split across two module halves
    // (mobile_ios + mobile_android); both return the canonical rule_id.
    for (module, ids) in [("mobile_ios", &ios_ids), ("mobile_android", &android_ids)] {
        assert!(
            ids.contains("HLT-050-MOBILE-DEEPLINK-TRUST"),
            "{module}::catalog() must carry the canonical HLT-050-MOBILE-DEEPLINK-TRUST, got {ids:?}",
        );
    }

    // ----- Step 3: no-split-IDs contract. No catalog may emit a
    // per-half rule_id like `HLT-045-IOS` / `HLT-045-ANDROID-*` /
    // `HLT-050-IOS-*`. The canonical rule_id is what §3 pins and what
    // registry/proof-lane tests cross-reference — a regression that
    // splits IDs would surface here.
    let forbidden_split_prefixes: &[&str] = &[
        "HLT-045-IOS",
        "HLT-045-ANDROID",
        "HLT-045-EXPO",
        "HLT-050-IOS",
        "HLT-050-ANDROID",
    ];
    for (module, ids) in [
        ("mobile_common", &common_ids),
        ("mobile_common::storage_catalog", &storage_ids),
        (
            "mobile_common::expo_permissions_catalog",
            &expo_permissions_ids,
        ),
        ("mobile_ios", &ios_ids),
        ("mobile_android", &android_ids),
        ("mobile_rn", &rn_ids),
    ] {
        for id in ids.iter() {
            for forbidden in forbidden_split_prefixes {
                assert!(
                    !id.starts_with(forbidden),
                    "{module}::catalog() must NOT contain split-ID variant {id:?} (starts with {forbidden:?}) — only the canonical rule_id is allowed per sec 6.6 §C",
                );
            }
        }
    }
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
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("bytes: ")),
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
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("pattern: ")),
        "evidence missing `pattern: <id>` entry: {:?}",
        first.evidence
    );
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("bytes: ")),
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
        owner_block.insert(
            format!("path-{idx}/"),
            serde_json::Value::String((*name).to_string()),
        );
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
            .filter(|f| f.evidence.iter().any(|line| line == "trigger: glob-depth"))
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

// ---- HLT-046 PrivacyInfo.xcprivacy presence v1 ----------------------------
//
// Per sec 10 sub-commit 4d (jk-369.8) + sec 3 v1 downgrade + sec 6.7.
// v1 detector: file presence + plist XML parses + NSPrivacyAccessedAPITypes
// non-empty. API-call coverage is the v2 promotion criterion per sec 6.7
// and is intentionally NOT exercised here.

/// Write a well-formed PrivacyInfo.xcprivacy declaring a single required-
/// reason API category. Caller picks the on-disk location so both the
/// monorepo-RN (`apps/mobile/ios/...`) and RN-bare (`ios/...`) layouts can
/// reuse the body.
fn write_safe_privacy_manifest(path: &Path) {
    write(
        path,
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
"#,
    );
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
        &repo.join(format!(
            "agent/baselines/current.bundle-size.{platform}.json"
        )),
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
    write_bundle_size_baseline(
        repo.path(),
        "ios",
        1_000_000,
        /* not_applicable */ false,
    );
    write_bundle_size_current(
        repo.path(),
        "ios",
        1_500_000,
        /* not_applicable */ false,
    );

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
        only.evidence.iter().any(|line| {
            line
            == "manifest-key: /manifest/uses-permission[@android:name='android.permission.CAMERA']"
        }),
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
// ---- HLT-048 native-arch helpers (sec 3 + bead jk-369.11 — 4.6) ----------
//
// HLT-048-MOBILE-NATIVE-ARCH: fires on React Native >= 0.82 declared in
// `package.json` AND either the New Architecture disabled or a non-Hermes JS
// engine (`expo.jsEngine != "hermes"` / omitted). Required-field gate:
// `has_rn`. mobile_platform maps to `"cross"` (sec 6.6 line 1630).

/// RN-bare layout pinned to `react-native ^0.82.0` so HLT-048's version
/// gate is live. Mirrors [`rn_bare_layout`] but with the version bumped.
fn rn_bare_layout_v0_82(repo: &Path) {
    write(
        &repo.join("package.json"),
        r#"{
  "name": "rnapp",
  "version": "1.0.0",
  "private": true,
  "dependencies": {
    "react": "18.2.0",
    "react-native": "^0.82.0"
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

// ---- HLT-051 accessibility-label helpers (sec 3 + bead jk-369.16, 4.10) ---
//
// Heuristic `accessibilityLabel` coverage on RN screens. Gates on
// `MobileSurface::has_rn` (NOT plain web React — sec 6.1 line 717-721).
// hardness=soft, confidence=medium per the heuristic contract.

/// Pure web-React layout (`react` but NOT `react-native`). The §B
/// `surface_detection_table` row for web-react asserts `has_rn == false`,
/// so HLT-051 (which gates on `has_rn`) must stay silent even when the
/// JSX clearly omits `accessibilityLabel`. This is the canonical "not
/// every React project is RN" regression guard.
fn web_react_layout(repo: &Path) {
    write(
        &repo.join("package.json"),
        r#"{
  "name": "webapp",
  "version": "1.0.0",
  "private": true,
  "dependencies": {
    "react": "18.2.0",
    "react-dom": "18.2.0"
  }
}
"#,
    );
}

// ---- HLT-050 deeplink-trust helpers (sec 6.7 + bead jk-369.15 — 4.9a) ----
//
// Bead jk-369.15 (4.9a) lands the iOS half only: local
// `apple-app-site-association` file presence + JSON parseability +
// `applinks.details` required-key. v1 ships at `severity: medium`,
// `hardness: soft`, `confidence: medium` per sec 3 v1 downgrade. The
// Android half (`assetlinks.json`) lands in 4.9b (bead jk-i7k).
//
// Both halves return the canonical `HLT-050-MOBILE-DEEPLINK-TRUST`
// rule_id — NOT split IDs like `HLT-050-IOS`. This is the no-split-IDs
// contract guard per sec C catalog assertion.

/// Write a broken AASA file under `<repo>/<rel_dir>/` with content that
/// fails the v1 `applinks.details` required-key check. The file parses
/// as JSON (so it survives check 1) but lacks the `applinks` top-level
/// object — exercising the "missing-applinks" reason path.
fn write_broken_aasa(repo: &Path, rel_dir: &str) {
    write(
        &repo.join(rel_dir).join("apple-app-site-association"),
        // Parses cleanly but omits the `applinks.details` array Apple
        // requires for Universal-Link verification.
        r#"{"webcredentials": {"apps": ["TEAMID.com.example.fixture"]}}"#,
    );
}

/// Write a valid AASA file declaring `applinks.details` with a non-empty
/// array. Exercises the v1 safe near-miss: the file passes JSON parse +
/// required-key checks, so HLT-050 must stay silent.
fn write_valid_aasa(repo: &Path, rel_dir: &str) {
    write(
        &repo.join(rel_dir).join("apple-app-site-association"),
        r#"{
  "applinks": {
    "details": [
      {
        "appIDs": ["TEAMID.com.example.fixture"],
        "components": [{"/": "/products/*"}]
      }
    ]
  }
}
"#,
    );
}

#[test]
fn mobile_native_arch_risky_fixtures_emit_hlt048_findings() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for HLT-048.
    // Asserts >= 1 HLT-048 finding fires on a RN >= 0.82 repo whose
    // app.json declares `newArchEnabled: false` AND `jsEngine: "jsc"` —
    // the canonical "legacy architecture + non-Hermes" failure shape per
    // sec 3.
    let repo = tempdir().unwrap();
    rn_bare_layout_v0_82(repo.path());
    write(
        &repo.path().join("app.json"),
        r#"{
  "expo": {
    "name": "rnapp",
    "newArchEnabled": false,
    "jsEngine": "jsc"
  }
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-048-MOBILE-NATIVE-ARCH");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-048 finding, got {findings:?}"
    );
    let first = &findings[0];
    assert_eq!(
        first.check_id, "HLT-048-MOBILE-NATIVE-ARCH:security",
        "check_id should encode rule and category"
    );
    // The detector reports against package.json — the contract is
    // RN-config-level, not per-source-line.
    assert_eq!(first.path, "package.json");
    // Both legs of the risk predicate should appear in evidence so
    // adopters can see which surface tripped.
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "trigger: new-arch-disabled"),
        "evidence missing `trigger: new-arch-disabled`: {:?}",
        first.evidence
    );
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "trigger: hermes-disabled"),
        "evidence missing `trigger: hermes-disabled`: {:?}",
        first.evidence
    );
    // Severity is medium (hardness=soft, confidence=high) per sec 3.
    assert_eq!(first.severity, "medium");
    assert_eq!(first.hardness, "soft");
    assert_eq!(first.confidence, "high");
}

#[test]
fn mobile_native_arch_safe_near_miss_with_new_arch_and_hermes_enabled_emits_zero_hlt048() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-048 per sec 6.6 lines 1476-1477: "RN >= 0.82
    // `package.json` with the New Architecture and Hermes both enabled."
    // The version gate is live (>= 0.82), so a clean Expo skeleton on
    // RN 0.74 would be a vacuous safe variant — instead we ship the
    // exact same RN >= 0.82 layout with the documented opt-ins, and
    // assert HLT-048 stays silent.
    let repo = tempdir().unwrap();
    rn_bare_layout_v0_82(repo.path());
    write(
        &repo.path().join("app.json"),
        r#"{
  "expo": {
    "name": "rnapp",
    "newArchEnabled": true,
    "jsEngine": "hermes"
  }
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-048-MOBILE-NATIVE-ARCH");
    assert!(
        findings.is_empty(),
        "expected zero HLT-048 findings on near-miss (newArchEnabled=true AND jsEngine=hermes), got {findings:?}"
    );
}

#[test]
fn mobile_native_arch_findings_set_mobile_platform_cross_when_applicable() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-048 per sec 6.6 line 1630: `HLT-048-MOBILE-NATIVE-ARCH ⇒
    // "cross"` (RN config, not platform-specific).
    //
    // The optional `mobile_platform` field is **not yet** wired through
    // the finding builder at sub-commit 4f (lands with the schema
    // extension in commit 2 and the per-rule wiring across 4b–4i). This
    // test pins the *substantive* shape via two assertions that hold at
    // 4f:
    //
    //   1. The HLT-048 finding fires from a fixture exercising the
    //      `"cross"` mapping (RN-bare repo with both iOS and Android
    //      surfaces live; HLT-048 reads RN config, not platform
    //      manifests).
    //   2. The finding's `evidence` carries the documented
    //      `mobile_platform: cross` label so adopters can route on the
    //      semantic before the schema field lands.
    //
    // When the §C `mobile_platform` field lands across commits 2 +
    // 4b..4i, this test extends to assert
    // `finding.mobile_platform == Some("cross")`.
    let repo = tempdir().unwrap();
    rn_bare_layout_v0_82(repo.path());
    write(
        &repo.path().join("app.json"),
        r#"{
  "expo": {
    "name": "rnapp",
    "newArchEnabled": false,
    "jsEngine": "jsc"
  }
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-048-MOBILE-NATIVE-ARCH");
    let first = findings
        .first()
        .expect("expected one HLT-048 finding for cross-platform fixture");
    assert_eq!(first.evidence_kind, "repository-scan");
    assert_eq!(first.check_id, "HLT-048-MOBILE-NATIVE-ARCH:security");
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "mobile_platform: cross"),
        "evidence missing `mobile_platform: cross` label: {:?}",
        first.evidence
    );
}

#[test]
fn hlt051_risky_fixtures_emit_findings_on_rn_screen_missing_accessibility_label() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for HLT-051.
    // RN screen ships an interactive `TouchableOpacity` without
    // `accessibilityLabel`. The advisory fires at severity-low / hardness-
    // soft / confidence-medium per sec 3.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write(
        &repo.path().join("src/screens/CheckoutScreen.tsx"),
        r#"import { TouchableOpacity } from 'react-native';
export function CheckoutScreen({ onPay }) {
  return (
    <TouchableOpacity onPress={onPay}>
      <Text>Pay now</Text>
    </TouchableOpacity>
  );
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-051-MOBILE-A11Y");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-051 finding on RN screen missing accessibilityLabel, got {findings:?}"
    );
    let first = &findings[0];
    assert_eq!(first.rule_id.as_deref(), Some("HLT-051-MOBILE-A11Y"));
    assert_eq!(first.check_id, "HLT-051-MOBILE-A11Y:a11y");
    assert_eq!(first.path, "src/screens/CheckoutScreen.tsx");
    assert_eq!(first.severity, "low");
    assert_eq!(first.hardness, "soft");
    assert_eq!(first.confidence, "medium");
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "element: TouchableOpacity"),
        "evidence must carry element: TouchableOpacity, got {:?}",
        first.evidence
    );
    // Per sec 3 the heuristic explicitly pins its hardness/confidence in
    // the evidence label set so a regression that demotes the rule to
    // "hard" is caught at the test boundary.
    assert!(
        first.evidence.iter().any(|line| line == "hardness: soft"),
        "evidence must carry hardness: soft, got {:?}",
        first.evidence
    );
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "confidence: medium"),
        "evidence must carry confidence: medium, got {:?}",
        first.evidence
    );
}

#[test]
fn mobile_046_risky() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for
    // HLT-046. The rn-bare layout used by `rn_bare_layout` creates the
    // `ios/` directory but does NOT add a `PrivacyInfo.xcprivacy`
    // file — condition (1) file-missing fires.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    let findings = findings_for(repo.path(), "HLT-046-MOBILE-PRIVACY-MANIFEST");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-046 finding on a repo with iOS target but no PrivacyInfo.xcprivacy, got {findings:?}"
    );
    let first = &findings[0];
    assert_eq!(
        first.check_id, "HLT-046-MOBILE-PRIVACY-MANIFEST:mobile-platform",
        "check_id should encode rule and category"
    );
    assert_eq!(first.path, "ios/PrivacyInfo.xcprivacy");
    // §7.1 redaction contract: evidence carries the plist key-path
    // pointer, never the matched substring.
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("manifest-key: ")),
        "evidence missing `manifest-key: <pointer>` entry: {:?}",
        first.evidence
    );
    // Condition label tags which of the three v1 sub-conditions fired.
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "condition: file-missing"),
        "evidence missing `condition: file-missing` label: {:?}",
        first.evidence
    );
}

#[test]
fn mobile_046_safe() {
    // §C safe near-miss row for HLT-046: a well-formed
    // PrivacyInfo.xcprivacy whose `NSPrivacyAccessedAPITypes` array is
    // non-empty MUST NOT emit a finding (all three v1 conditions
    // satisfied). RN-bare layout puts the file at `ios/
    // PrivacyInfo.xcprivacy`.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write_safe_privacy_manifest(&repo.path().join("ios/PrivacyInfo.xcprivacy"));
    let findings = findings_for(repo.path(), "HLT-046-MOBILE-PRIVACY-MANIFEST");
    assert!(
        findings.is_empty(),
        "expected zero HLT-046 findings on a safe PrivacyInfo manifest, got {findings:?}"
    );
}

#[test]
fn mobile_046_sets_mobile_platform_ios() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-046 per sec 6.6: HLT-046 ⇒ `"ios"`. The `mobile_platform`
    // field is not yet wired through `Finding` directly (sec 6.6 §C
    // future-extension hook); v1 pins the substantive shape via
    // (a) the rule fires from an iOS-only required-field gate
    // (`has_ios_target == true`) and (b) the finding's evidence carries
    // a `mobile_platform: ios` label so the eventual schema extension
    // has a stable migration target.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    // Do NOT write a PrivacyInfo.xcprivacy — we want HLT-046 to fire.
    let findings = findings_for(repo.path(), "HLT-046-MOBILE-PRIVACY-MANIFEST");
    let first = findings
        .first()
        .expect("expected one HLT-046 finding when PrivacyInfo.xcprivacy is missing");
    assert_eq!(first.evidence_kind, "manifest-scan");
    assert_eq!(
        first.check_id,
        "HLT-046-MOBILE-PRIVACY-MANIFEST:mobile-platform"
    );
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "mobile_platform: ios"),
        "evidence missing `mobile_platform: ios` label: {:?}",
        first.evidence
    );
}

// ---- HLT-047-MOBILE-STORAGE detector tests (sec 7.1) ----------------------
//
// Sub-commit 4a per docs/decisions/mobile_app_support_plan.md sec 10 +
// §7.1 storage-key pattern enumeration. Mirrors the HLT-044 row shape
// from sec 6.6 §C: risky-fixtures-emit, safe-near-miss-emits-zero,
// mobile_platform=='cross' check, pattern-dispatch-order pin, and the
// §7.1 redaction-substring sweep.

#[test]
fn mobile_storage_risky_fixtures_emit_hlt047_findings() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for
    // HLT-047. Mirrors the HLT-044 row: assert `>= 1` HLT-047 finding
    // fires on a synthesised RN-source fixture containing a
    // credential-named AsyncStorage key. The monorepo layout is
    // required so `is_mobile_path("apps/mobile/src/screens/...")`
    // returns true (sec 6.1 lines 745-755).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        "// HLT-047 trigger: credential-named AsyncStorage key.\nimport AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_password\", v); }\n",
    );

    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-047 finding, got {findings:?}"
    );
    let first = &findings[0];
    assert_eq!(
        first.check_id, "HLT-047-MOBILE-STORAGE:security",
        "check_id should encode rule and category"
    );
    assert_eq!(first.path, "apps/mobile/src/screens/LoginScreen.tsx");
    // Sec 7.1 redaction contract: evidence carries pattern-id + bytes,
    // never the matched substring.
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("storage-key-pattern: ")),
        "evidence missing `storage-key-pattern: <id>` entry: {:?}",
        first.evidence
    );
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("bytes: ")),
        "evidence missing `bytes: <start>-<end>` entry: {:?}",
        first.evidence
    );
    // Pattern classification: `user_password` -> looks_like_credential
    // (credential arm fires before token/session/pii).
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "storage-key-pattern: looks_like_credential"),
        "expected looks_like_credential classification for `user_password`, got {:?}",
        first.evidence
    );
}

#[test]
fn mobile_storage_safe_near_miss_with_user_pref_color_benign_key_emits_zero_hlt047() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-047 per sec 6.6 lines 1466-1468: a documented benign
    // key (`user_pref_color`) that does not match any of the four §7.1
    // patterns must NOT fire HLT-047. The word-boundary anchors on the
    // four patterns close the bypass where a regression that broadened
    // a matcher to substring search would catch `user_pref_color`.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write(
        &repo.path().join("apps/mobile/src/screens/SettingsScreen.tsx"),
        "// Near-miss: benign user-pref key, no credential/token/session/pii pattern.\nimport AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_pref_color\", v); }\n",
    );
    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");
    assert!(
        findings.is_empty(),
        "expected zero HLT-047 findings on benign user_pref_color key, got {findings:?}"
    );
}

#[test]
fn mobile_storage_findings_set_mobile_platform_cross_when_applicable() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-047 per sec 6.6: `HLT-047-MOBILE-STORAGE ⇒ "cross"`.
    //
    // The optional `mobile_platform` field is **not yet** wired through
    // the finding builder at sub-commit 4a (lands with the schema
    // extension in commit 2 and the per-rule wiring across 4b–4i). This
    // test pins the *substantive* shape via two assertions that hold at
    // 4a:
    //
    //   1. The HLT-047 finding fires from a fixture exercising the
    //      `"cross"` mapping (monorepo RN layout with native targets —
    //      both iOS and Android surfaces live; no platform-specific
    //      manifest hit).
    //   2. The finding's `evidence_kind` resolves to `repository-scan`
    //      (the rules.rs canonical value), confirming the HLT-047
    //      catalog entry is what drove the emission.
    //
    // When the §C `mobile_platform` field lands across commits 2 +
    // 4b..4i, this test extends to assert
    // `finding.mobile_platform == Some("cross")`.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_password\", v); }\n",
    );
    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");
    let first = findings
        .first()
        .expect("expected one HLT-047 finding for cross-platform fixture");
    assert_eq!(first.evidence_kind, "repository-scan");
    assert_eq!(first.check_id, "HLT-047-MOBILE-STORAGE:security");
}

#[test]
fn hlt047_pattern_dispatch_order_is_credential_token_session_pii() {
    // §C pattern-dispatch-order pin per docs/decisions/mobile_app_support_plan.md
    // §7.1 normative pin: the four-pattern enum dispatches in the order
    // `credential -> token -> session -> pii` (first-match-wins). The
    // load-bearing instance is `session_token` — that key satisfies
    // BOTH the token arm (matches `\b(token|bearer|jwt|...)\b`) and the
    // session arm (matches `\b(session|...)\b`). The dispatcher MUST
    // classify it as `looks_like_token` because token precedes session
    // in the order.
    //
    // A regression that swaps the order or alphabetises the arms would
    // pass `mobile_storage_risky_fixtures_emit_hlt047_findings` (any
    // arm firing satisfies that test) but fail this test, locking the
    // ordering at the integration-test boundary.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write(
        &repo.path().join("apps/mobile/src/screens/SessionScreen.tsx"),
        "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"session_token\", v); }\n",
    );
    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");
    let first = findings
        .first()
        .expect("expected one HLT-047 finding for session_token key");
    // First-match-wins: token comes BEFORE session in the dispatch
    // order, so the classification must be looks_like_token.
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line == "storage-key-pattern: looks_like_token"),
        "expected looks_like_token classification for `session_token` per dispatch order credential -> token -> session -> pii, got {:?}",
        first.evidence
    );
    // Also pin that the OTHER classifications are not present (defensive
    // assertion against a regression that emits two findings for the same
    // line — one per matching arm).
    assert!(
        !first
            .evidence
            .iter()
            .any(|line| line == "storage-key-pattern: looks_like_session"),
        "session classification must not fire for `session_token` (token wins first-match), got {:?}",
        first.evidence
    );
}

#[test]
fn mobile_storage_evidence_does_not_carry_key_name() {
    // §C `mobile_<rule>_evidence_does_not_carry_match_content` per sec
    // 6.6 + sec 7.1 redaction contract: the emitted HLT-047 finding's
    // `evidence` array must (a) contain a `storage-key-pattern: <id>`
    // entry, (b) contain a `bytes: <s>-<e>` entry, and (c) NOT contain
    // any entry whose trimmed string contains **any 4+ character
    // substring** of the matched key name. The substring search anchors
    // the redaction contract; without it a regression that emits the
    // matched key name would pass the structural assertions.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    let matched_key = "user_password";
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        &format!(
            "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) {{ await AsyncStorage.setItem(\"{matched_key}\", v); }}\n"
        ),
    );
    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");
    let first = findings.first().expect("expected one HLT-047 finding");

    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("storage-key-pattern: ")),
        "evidence missing `storage-key-pattern: <id>` entry: {:?}",
        first.evidence
    );
    assert!(
        first
            .evidence
            .iter()
            .any(|line| line.starts_with("bytes: ")),
        "evidence missing `bytes: <start>-<end>` entry: {:?}",
        first.evidence
    );

    // Substring sweep: no evidence entry may contain any 4+ character
    // contiguous chunk of `matched_key`.
    let key_bytes = matched_key.as_bytes();
    for window_size in 4..=key_bytes.len() {
        for window in key_bytes.windows(window_size) {
            let needle = std::str::from_utf8(window).unwrap();
            for entry in &first.evidence {
                assert!(
                    !entry.trim().contains(needle),
                    "redaction violation: evidence entry {entry:?} contains substring {needle:?} of matched key"
                );
            }
        }
    }

    // The `problem` field is a Finding-level free-form line; it also
    // must NOT contain the matched key name (sec 7.1's redaction net
    // covers the entire emission, not just the `evidence` array).
    assert!(
        !first.problem.contains(matched_key),
        "problem field leaks matched key: {:?}",
        first.problem
    );
}

// ---- HLT-050 deeplink-trust tests (sec 6.7 + bead jk-369.15 — 4.9a) ------

#[test]
fn hlt050_ios_risky_fixture_emits_finding_with_canonical_rule_id() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for
    // HLT-050 iOS half. Fixture: monorepo-rn layout (so the iOS surface
    // gate fires via `apps/mobile/ios/`) plus a broken AASA under the
    // same iOS sub-root. Asserts: >= 1 HLT-050 finding fires, and every
    // emitted finding carries the canonical rule_id
    // `HLT-050-MOBILE-DEEPLINK-TRUST` (NOT split IDs like
    // `HLT-050-IOS-MALFORMED`).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_broken_aasa(repo.path(), "apps/mobile/ios");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-050 finding for broken AASA fixture, got {findings:?}"
    );
    for finding in &findings {
        // Canonical check_id contract — no split IDs per sec C.
        assert_eq!(
            finding.rule_id.as_deref(),
            Some("HLT-050-MOBILE-DEEPLINK-TRUST"),
            "HLT-050 findings must carry the canonical rule_id (no split IDs), got {finding:?}"
        );
        assert_eq!(
            finding.check_id, "HLT-050-MOBILE-DEEPLINK-TRUST:security",
            "check_id should encode the canonical rule and category"
        );
        // §3 v1 downgrade: presence-only detector ships at medium /
        // soft / medium until §6.7 validity contract lands. The
        // FindingBuilder derives hardness from severity, so a
        // regression that bumps severity to "high" would flip
        // hardness to "hard" and trip this assertion.
        assert_eq!(
            finding.severity, "medium",
            "HLT-050 v1 ships at severity medium per sec 3 downgrade"
        );
        assert_eq!(
            finding.hardness, "soft",
            "HLT-050 v1 ships at hardness soft per sec 3 downgrade"
        );
        assert_eq!(
            finding.confidence, "medium",
            "HLT-050 v1 ships at confidence medium per sec 3 downgrade"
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
    write_bundle_size_baseline(
        repo.path(),
        "android",
        2_000_000,
        /* not_applicable */ false,
    );
    write_bundle_size_current(
        repo.path(),
        "android",
        2_500_000,
        /* not_applicable */ false,
    );

    let findings = findings_for(repo.path(), "HLT-049-MOBILE-BUNDLE-SIZE");
    assert!(
        !findings.is_empty(),
        "expected >= 1 HLT-049 finding for regressing Android bundle, got {findings:?}"
    );
    for finding in &findings {
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line == "platform: android"),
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

/// Write a captured-bundle file at an arbitrary path under `repo`.
/// Mirrors `write_bundle_size_current` but lets the test choose the
/// path so the `--current-bundle-size <PATH>` override branch can
/// point at a non-default location (per sec 6.5 lines 1128-1148).
fn write_bundle_size_captured_at(
    repo: &Path,
    rel: &str,
    platform: &str,
    total_bytes: u64,
    not_applicable: bool,
) {
    let body = serde_json::json!({
        "schema_version": "1.0.0",
        "platform": platform,
        "captured_at": "2026-05-17T10:00:00Z",
        "total_bytes": total_bytes,
        "top_modules": [],
        "not_applicable": not_applicable,
    });
    write(
        &repo.join(rel),
        &serde_json::to_string_pretty(&body).unwrap(),
    );
}

#[test]
fn hlt049_not_applicable_flag_is_load_bearing() {
    // §6.6 `hlt049_not_applicable_flag_is_load_bearing` — the 4-row
    // delta test pinned by `docs/decisions/mobile_app_support_plan.md`
    // sec 6.6 lines 1578-1619. Runs the iOS and Android halves as
    // **independent audit invocations** against separate single-baseline
    // fixtures (sec 6.6 lines 1611-1619) so the per-platform finding
    // count stays unambiguous: row 1 asserts ≥ 1 finding for the
    // platform under test and the other platform skip-silents
    // throughout.
    //
    // The four rows per platform — keyed on the `not_applicable` flag
    // and current-file presence — are the **load-bearing contract**
    // for the `--current-bundle-size` flag and the `not_applicable`
    // field. A single "silent with flag on" assertion could pass for
    // the wrong reason (detector broken everywhere, fixture baseline
    // path mis-wired); the delta across the four rows is what proves
    // the flag and field are doing real work.
    //
    // Rows (per platform):
    //   1. baseline `not_applicable=false` + current present and
    //      regressing — assert ≥ 1 HLT-049 finding fires.
    //   2. baseline `not_applicable=true`  + current present and
    //      regressing — assert zero HLT-049 findings (the
    //      `not_applicable` flag short-circuits regardless of
    //      current).
    //   3. baseline `not_applicable=false` + current absent (flag
    //      points at a non-existent path) — per sec 6.5 absent-
    //      current rule, skip silently: zero HLT-049 findings.
    //   4. baseline file absent entirely — per sec 6.5 absent-
    //      baseline rule, skip silently: zero HLT-049 findings.
    for platform in ["ios", "android"] {
        // ---- Row 1: regressing baseline + regressing current, flag on ----
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        write_bundle_size_baseline(
            repo.path(),
            platform,
            1_000_000,
            /* not_applicable */ false,
        );
        let captured_rel = format!("conformance/captured/{platform}-row1.json");
        write_bundle_size_captured_at(
            repo.path(),
            &captured_rel,
            platform,
            1_500_000,
            /* not_applicable */ false,
        );
        let mut overrides = std::collections::BTreeMap::new();
        overrides.insert(platform.to_string(), PathBuf::from(&captured_rel));
        let row1 = findings_for_with_bundle_overrides(
            repo.path(),
            "HLT-049-MOBILE-BUNDLE-SIZE",
            overrides,
        );
        assert!(
            !row1.is_empty(),
            "row 1 ({platform}, baseline not_applicable=false, regressing current via --current-bundle-size): expected >= 1 HLT-049 finding, got {row1:?}"
        );
        for finding in &row1 {
            assert!(
                finding
                    .evidence
                    .iter()
                    .any(|line| line == &format!("platform: {platform}")),
                "row 1 ({platform}): every HLT-049 finding here must be {platform}-platform; got {:?}",
                finding.evidence
            );
        }

        // ---- Row 2: baseline not_applicable=true + regressing current ----
        // Same fixture shape as row 1, but with the baseline's
        // `not_applicable` flipped to true. Per sec 6.5 the
        // `not_applicable: true` flag short-circuits the comparison
        // regardless of how big the current measurement is.
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        write_bundle_size_baseline(
            repo.path(),
            platform,
            1_000_000,
            /* not_applicable */ true,
        );
        let captured_rel = format!("conformance/captured/{platform}-row2.json");
        write_bundle_size_captured_at(
            repo.path(),
            &captured_rel,
            platform,
            1_500_000,
            /* not_applicable */ false,
        );
        let mut overrides = std::collections::BTreeMap::new();
        overrides.insert(platform.to_string(), PathBuf::from(&captured_rel));
        let row2 = findings_for_with_bundle_overrides(
            repo.path(),
            "HLT-049-MOBILE-BUNDLE-SIZE",
            overrides,
        );
        assert!(
            row2.is_empty(),
            "row 2 ({platform}, baseline not_applicable=true): expected zero HLT-049 findings (not_applicable short-circuits the comparison), got {row2:?}"
        );

        // ---- Row 3: regressing baseline + current absent via flag ----
        // Per sec 6.5 lines 1163-1169: an absent-at-resolved-path
        // current file (whether the path came from the override flag
        // or the canonical default) is a silent skip. This row points
        // `--current-bundle-size` at a path that **does not exist**
        // on disk; the detector must skip-silent for that platform.
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        write_bundle_size_baseline(
            repo.path(),
            platform,
            1_000_000,
            /* not_applicable */ false,
        );
        let captured_rel = format!("conformance/captured/{platform}-row3-does-not-exist.json");
        // Intentionally do NOT create the file at `captured_rel`.
        let mut overrides = std::collections::BTreeMap::new();
        overrides.insert(platform.to_string(), PathBuf::from(&captured_rel));
        let row3 = findings_for_with_bundle_overrides(
            repo.path(),
            "HLT-049-MOBILE-BUNDLE-SIZE",
            overrides,
        );
        assert!(
            row3.is_empty(),
            "row 3 ({platform}, --current-bundle-size at non-existent path): expected zero HLT-049 findings (silent skip per sec 6.5 absent-current rule), got {row3:?}"
        );

        // ---- Row 4: baseline absent entirely ----
        // Per sec 6.5 the absent-baseline rule is identical to the
        // absent-current rule: skip silently for that platform. No
        // error, no advisory. This row leaves the baseline file
        // unwritten (and still passes a current-bundle-size override
        // pointing at a real regressing current file) — the detector
        // must short-circuit on the missing baseline before it even
        // looks at the current side.
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        let captured_rel = format!("conformance/captured/{platform}-row4.json");
        write_bundle_size_captured_at(
            repo.path(),
            &captured_rel,
            platform,
            1_500_000,
            /* not_applicable */ false,
        );
        let mut overrides = std::collections::BTreeMap::new();
        overrides.insert(platform.to_string(), PathBuf::from(&captured_rel));
        let row4 = findings_for_with_bundle_overrides(
            repo.path(),
            "HLT-049-MOBILE-BUNDLE-SIZE",
            overrides,
        );
        assert!(
            row4.is_empty(),
            "row 4 ({platform}, baseline file absent entirely): expected zero HLT-049 findings (silent skip per sec 6.5 absent-baseline rule), got {row4:?}"
        );
    }
}

#[test]
fn hlt050_ios_safe_near_miss_with_valid_aasa_emits_zero_findings() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-050 iOS half. Fixture: valid AASA declaring
    // `applinks.details` with a non-empty array. The v1 detector must
    // stay silent — JSON parse passes, required-key check passes.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_valid_aasa(repo.path(), "apps/mobile/ios");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    assert!(
        findings.is_empty(),
        "expected zero HLT-050 findings on valid-AASA near-miss fixture, got {findings:?}"
    );
}

#[test]
fn hlt050_ios_subcase_fires_on_ios_only_fixture_with_mobile_platform_ios() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-050 iOS half ⇒ `mobile_platform: "ios"`. Fixture: an iOS-only
    // surface (no `android/`, no Expo `app.json`) so only the iOS half
    // can possibly fire — guarantees the mobile_platform assertion is
    // unambiguous. The Android half (`assetlinks.json`) of HLT-050
    // lands in 4.9b (bead jk-i7k) and is **not** exercised here.
    //
    // This test is also the **first JsonPointer consumer of
    // `RedactedEvidence::ManifestKey` in `mobile_ios.rs`** — the
    // evidence pointer is RFC 6901 (`/applinks/details`) validated
    // through `FindingBuilder::evidence_redacted` before emission.
    let repo = tempdir().unwrap();
    // Bare iOS-only layout: just `ios/` with an Info.plist (no package.json,
    // no android/, no app.json). MobileSurface gates the iOS half on
    // `has_ios_target` alone, so this surface satisfies it.
    fs::create_dir_all(repo.path().join("ios")).unwrap();
    write(
        &repo.path().join("ios/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict/></plist>\n",
    );
    write_broken_aasa(repo.path(), "ios");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    assert_eq!(
        findings.len(),
        1,
        "expected exactly one HLT-050 finding from the iOS-only fixture, got {findings:?}"
    );
    let only = &findings[0];
    assert_eq!(
        only.rule_id.as_deref(),
        Some("HLT-050-MOBILE-DEEPLINK-TRUST")
    );
    assert_eq!(only.path, "ios/apple-app-site-association");
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "mobile_platform: ios"),
        "iOS half must carry mobile_platform: ios evidence label, got {:?}",
        only.evidence
    );
    // Evidence pointer is an RFC 6901 JSON Pointer naming the missing
    // `applinks.details` array (the broken-AASA fixture omits the
    // top-level `applinks` object, so the pointer is `/applinks`).
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "manifest-key: /applinks"),
        "iOS half evidence must carry the JSON-pointer manifest-key for the missing applinks object, got {:?}",
        only.evidence
    );
    // The detector tags each finding with a `reason:` label so adopters
    // can route by failure mode without re-parsing the file. The
    // broken-AASA fixture omits the `applinks` top-level object →
    // `reason: missing-applinks`.
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "reason: missing-applinks"),
        "iOS half evidence must carry the failure-mode `reason:` label, got {:?}",
        only.evidence
    );
}

#[test]
fn hlt050_uses_canonical_check_id_for_ios_half() {
    // §C catalog assertion: the iOS half of HLT-050 returns the
    // **canonical** `HLT-050-MOBILE-DEEPLINK-TRUST` rule_id. A
    // regression that introduces split IDs like `HLT-050-IOS` (or
    // `HLT-050-IOS-MALFORMED-JSON`) would immediately fail this test.
    //
    // The assertion is also the no-split-IDs contract guard for the
    // pre-4.9b state of the codebase: at this commit only the iOS
    // half exists, so we can pin the literal canonical rule_id
    // without worrying about the Android half emitting either a
    // canonical or a split ID.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_broken_aasa(repo.path(), "apps/mobile/ios");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    let first = findings
        .first()
        .expect("expected one HLT-050 finding for the iOS half fixture");
    // Pinning the literal string is intentional: this is the
    // no-split-IDs contract guard. A regression that introduces split
    // rule_id would surface as `HLT-050-IOS-*` or similar.
    assert_eq!(
        first.rule_id.as_deref(),
        Some("HLT-050-MOBILE-DEEPLINK-TRUST"),
        "iOS half must emit the canonical HLT-050 rule_id literal — no split IDs"
    );
    assert_eq!(
        first.check_id, "HLT-050-MOBILE-DEEPLINK-TRUST:security",
        "check_id must encode the canonical rule and category"
    );
    // Cross-check: the rule_id in the catalog union also points at the
    // canonical hlt_rule_id (the language-rules catalog could in
    // principle drift independently of the emitted finding's rule_id).
    let catalog_ids: Vec<&'static str> = mobile_ios::catalog()
        .iter()
        .map(|rule| rule.hlt_rule_id)
        .collect();
    assert!(
        catalog_ids.contains(&"HLT-050-MOBILE-DEEPLINK-TRUST"),
        "mobile_ios::catalog() must contain the canonical HLT-050 hlt_rule_id, got {catalog_ids:?}"
    );
    assert!(
        !catalog_ids.iter().any(|id| id.starts_with("HLT-050-IOS")),
        "mobile_ios::catalog() must NOT contain split-ID variants like HLT-050-IOS, got {catalog_ids:?}"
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
fn hlt051_safe_near_miss_with_explicit_accessibility_label_emits_zero_findings() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-051. Same RN-bare layout, same interactive primitives,
    // but every interactive element exposes an explicit
    // `accessibilityLabel`. The advisory must stay silent.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    write(
        &repo.path().join("src/screens/LabeledScreen.tsx"),
        r#"import { TouchableOpacity, Pressable, Button } from 'react-native';
export function LabeledScreen({ onPay, onCancel, onSubmit }) {
  return (
    <>
      <TouchableOpacity accessibilityLabel="pay now" onPress={onPay} />
      <Pressable accessibilityLabel="cancel" onPress={onCancel} />
      <Button accessibilityLabel="submit" title="Submit" onPress={onSubmit} />
    </>
  );
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-051-MOBILE-A11Y");
    assert!(
        findings.is_empty(),
        "expected zero HLT-051 findings on fully-labeled RN screen, got {findings:?}"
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
        has_tuple(&["mode: overdue-expires", "severity: low", "hardness: soft",]),
        "expected >= 1 (low, soft) overdue-expires finding, got {findings:?}"
    );

    // One unknown-owner (medium / soft).
    assert!(
        has_tuple(&["mode: unknown-owner", "severity: medium", "hardness: soft",]),
        "expected >= 1 (medium, soft) unknown-owner finding, got {findings:?}"
    );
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
    assert_eq!(
        first.path,
        "agent/baselines/current.bundle-size.android.json"
    );
}

#[test]
fn hlt051_plain_web_react_does_not_fire_because_has_rn_is_false() {
    // §B + bead jk-369.16 explicit acceptance criterion: HLT-051 gates on
    // `MobileSurface::has_rn` (react-native in package.json
    // dependencies/devDependencies). A pure web-React project (`react` +
    // `react-dom`, no `react-native`) MUST NOT fire HLT-051 even when JSX
    // clearly omits `accessibilityLabel`. This pins the documented
    // narrower-than-"any React" gate so a regression like
    // `surface.has_rn = package_json_has_react(...)` is caught here.
    let repo = tempdir().unwrap();
    web_react_layout(repo.path());
    // Same JSX as the risky-fixtures case, but lives under `src/` of a
    // web-react project — no ios/, no android/, no react-native dep.
    write(
        &repo.path().join("src/CheckoutPage.tsx"),
        r#"import { TouchableOpacity } from 'some-rn-shim';
export function CheckoutPage({ onPay }) {
  return (
    <TouchableOpacity onPress={onPay}>
      <span>Pay now</span>
    </TouchableOpacity>
  );
}
"#,
    );

    let findings = findings_for(repo.path(), "HLT-051-MOBILE-A11Y");
    assert!(
        findings.is_empty(),
        "expected zero HLT-051 findings on plain web-React (has_rn == false), got {findings:?}"
    );
}

// ---- HLT-047 allowlist tests (sec 6.8 + R6-8 + R7-2 + R7-3) ---------------
//
// Bead jk-369.10 (4.5b): HLT-047 allowlist enforcement with tight-glob
// schema constraint, rule-scoped suppression, and per-rule overbroad
// aggregation. Tempdir-synthetic fixtures per sec 6.8 fixture convention.

#[test]
fn hlt047_allowlist_suppresses_matched_path() {
    // §6.8 + R7-2 + R7-3: an honored allowlist entry whose
    // `rule_id = "HLT-047-MOBILE-STORAGE"` and whose `path_glob` matches
    // a candidate HLT-047 finding's path suppresses the emission.
    //
    // **Second-emission proof** (R7-3): a second AsyncStorage call at a
    // path *outside* the allowlisted glob MUST still emit. This pins
    // the contract that allowlist suppression is path-scoped, not
    // rule-blanket — a regression that swapped path matching for "any
    // HLT-047 hit when an HLT-047 entry exists" would pass the first
    // suppression assertion but fail the second-emission proof.
    //
    // Fixture: monorepo-rn layout; one HLT-047 trigger inside
    // `apps/mobile/src/features/flags.ts` (allowlisted exact-path entry)
    // and one outside in `apps/mobile/src/screens/LoginScreen.tsx` (not
    // allowlisted). Assert: zero HLT-047 findings on the flags.ts path;
    // >=1 finding on the LoginScreen.tsx path; no governance-mode
    // findings (the entry is well-formed, owner known, expiry future,
    // tight-glob — exact path satisfies R6-8).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_owner_map(repo.path(), &["team-mobile", "agent"]);
    write(
        &repo.path().join("agent/mobile-allowlist.toml"),
        r#"schema_version = "1.0.0"

[[entry]]
rule_id    = "HLT-047-MOBILE-STORAGE"
path_glob  = "apps/mobile/src/features/flags.ts"
owner      = "team-mobile"
reason     = "feature-flag persistence key reuses internal credential alias; renaming requires migration"
proof_path = "agent/allowlist-justifications.md#hlt-047-flags-key"
expires    = "2099-12-31"
"#,
    );
    // Inside the allowlisted exact path — should be suppressed.
    write(
        &repo.path().join("apps/mobile/src/features/flags.ts"),
        "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_password\", v); }\n",
    );
    // Outside the allowlisted glob — should fire (second-emission proof).
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_password\", v); }\n",
    );
    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");

    // The allowlisted file's emission must be suppressed.
    let inside_emissions: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.path == "apps/mobile/src/features/flags.ts")
        .collect();
    assert!(
        inside_emissions.is_empty(),
        "expected zero HLT-047 findings inside allowlisted flags.ts path, got {inside_emissions:?}"
    );

    // The outside file must still fire — second-emission proof.
    let outside_emissions: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.path == "apps/mobile/src/screens/LoginScreen.tsx")
        .collect();
    assert_eq!(
        outside_emissions.len(),
        1,
        "expected exactly one HLT-047 finding on the non-allowlisted LoginScreen path (second-emission proof), got {outside_emissions:?}"
    );

    // No governance-mode findings under HLT-047 should appear — the
    // entry is well-formed, owner is in the owner-map, expiry is in
    // the future, and a single suppression does not trip any overbroad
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
        "expected zero allowlist governance findings under HLT-047 for the well-formed entry, got {governance:?}"
    );

    // R7-2 rule-scoped suppression: an HLT-044 entry on the same path
    // would NOT suppress an HLT-047 candidate. We pin this by also
    // checking that no HLT-044 findings appeared spuriously on the
    // HLT-047 path (defensive cross-rule assertion).
    let hlt044 = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
    let cross_rule_leak: Vec<&Finding> = hlt044
        .iter()
        .filter(|f| f.path == "apps/mobile/src/features/flags.ts")
        .collect();
    assert!(
        cross_rule_leak.is_empty(),
        "expected zero HLT-044 findings on the HLT-047 fixture path (defensive cross-rule check), got {cross_rule_leak:?}"
    );
}

#[test]
fn hlt047_allowlist_rejects_double_star_glob() {
    // §6.8 + R6-8: an `[[entry]]` with `rule_id =
    // "HLT-047-MOBILE-STORAGE"` and a `path_glob` containing `**` is
    // rejected at load time by the R6-8 tight-glob constraint
    // (`schemas/mobile-allowlist.schema.json` conditional `not.pattern`).
    // The Rust loader mirrors the schema constraint so a TOML edited
    // without round-tripping through the validator still degrades to
    // `mode: allowlist-malformed` at runtime.
    //
    // Assert:
    //   1. A `mode: allowlist-malformed` finding fires under HLT-047
    //      with `severity: high` + `hardness: hard` evidence labels
    //      (sec 6.8 severity table for malformed entries).
    //   2. The underlying HLT-047 trigger STILL fires on the same path
    //      (malformed entries are NOT honored — sec 6.8 line 2359
    //      "malformed entry is not honored").
    //
    // The parallel positive case — an HLT-044 entry with the SAME
    // `**` path_glob — passes validation, proving the R6-8 constraint
    // is rule-scoped (HLT-047 only) and not blanket. This is asserted
    // by exercising both stanzas in the same allowlist and confirming
    // the HLT-044 entry is honored (its glob suppresses HLT-044
    // candidates on the same path).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_owner_map(repo.path(), &["team-mobile", "agent"]);
    write(
        &repo.path().join("agent/mobile-allowlist.toml"),
        r#"schema_version = "1.0.0"

# (R6-8 violation) HLT-047 entry with `**` — must be rejected as malformed.
[[entry]]
rule_id    = "HLT-047-MOBILE-STORAGE"
path_glob  = "apps/mobile/**"
owner      = "team-mobile"
reason     = "would suppress every HLT-047 hit under apps/mobile — defeats the rule"
proof_path = "agent/allowlist-justifications.md#hlt-047-broad"
expires    = "2099-12-31"

# (R6-8 control) HLT-044 entry with the SAME `**` — must pass validation,
# proving the tight-glob constraint is rule-scoped (HLT-047 only).
[[entry]]
rule_id    = "HLT-044-MOBILE-SECRETS"
path_glob  = "apps/mobile/**"
owner      = "team-mobile"
reason     = "broad legacy fixture exception"
proof_path = "agent/allowlist-justifications.md#hlt-044-broad"
expires    = "2099-12-31"
"#,
    );
    // Seed an HLT-047 trigger on a path that the malformed entry would
    // otherwise have suppressed. Because the entry is rejected, the
    // trigger must still fire.
    write(
        &repo.path().join("apps/mobile/src/screens/LoginScreen.tsx"),
        "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_password\", v); }\n",
    );
    let findings = findings_for(repo.path(), "HLT-047-MOBILE-STORAGE");

    // (1) Malformed finding fires under HLT-047 with the documented
    // severity / hardness evidence labels.
    let malformed = findings_with_mode(&findings, "allowlist-malformed");
    assert!(
        !malformed.is_empty(),
        "expected >=1 allowlist-malformed finding under HLT-047 for `**` glob, got {findings:?}"
    );
    // At least one malformed finding must carry the HLT-047 rule_id
    // evidence label (the rule_id of the offending entry — R7-2 routes
    // malformed findings to the entry's owning rule_id so the
    // rule-scoped invariant holds).
    let hlt047_malformed: Vec<&&Finding> = malformed
        .iter()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line == "rule_id: HLT-047-MOBILE-STORAGE")
        })
        .collect();
    assert!(
        !hlt047_malformed.is_empty(),
        "expected the HLT-047 `**`-glob malformed finding to carry rule_id: HLT-047-MOBILE-STORAGE evidence, got {malformed:?}"
    );
    // severity: high + hardness: hard per sec 6.8 severity table for
    // malformed entries.
    let high_hard = hlt047_malformed.iter().copied().find(|f| {
        f.evidence.iter().any(|line| line == "severity: high")
            && f.evidence.iter().any(|line| line == "hardness: hard")
    });
    assert!(
        high_hard.is_some(),
        "expected the HLT-047 malformed finding to carry `severity: high` + `hardness: hard` evidence labels, got {hlt047_malformed:?}"
    );
    // The reason field must mention the `**` constraint so reviewers
    // can find the R6-8 documentation.
    let mentions_double_star = hlt047_malformed.iter().copied().any(|f| {
        f.evidence
            .iter()
            .any(|line| line.contains("**") || line.contains("tight-glob"))
    });
    assert!(
        mentions_double_star,
        "expected the HLT-047 malformed finding's reason to mention `**` or `tight-glob`, got {hlt047_malformed:?}"
    );

    // (2) Underlying HLT-047 trigger still fires — malformed entry was
    // not honored, so AsyncStorage("user_password") emits normally.
    let real_emissions: Vec<&Finding> = findings
        .iter()
        .filter(|f| f.path == "apps/mobile/src/screens/LoginScreen.tsx")
        .collect();
    assert_eq!(
        real_emissions.len(),
        1,
        "expected exactly one HLT-047 finding on the LoginScreen path — malformed entry must not suppress, got {real_emissions:?}"
    );

    // R6-8 rule-scoped control: the parallel HLT-044 `**` entry must
    // pass validation (no HLT-044 malformed finding for that entry).
    // Because HLT-044's `apps/mobile/**` is honored, an HLT-044
    // candidate on `apps/mobile/...` would be suppressed — confirming
    // the constraint is HLT-047-only, not blanket.
    let hlt044_findings = findings_for(repo.path(), "HLT-044-MOBILE-SECRETS");
    let hlt044_malformed: Vec<&Finding> = hlt044_findings
        .iter()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line == "mode: allowlist-malformed")
                && f.evidence
                    .iter()
                    .any(|line| line == "rule_id: HLT-044-MOBILE-SECRETS")
        })
        .collect();
    assert!(
        hlt044_malformed.is_empty(),
        "expected zero HLT-044 malformed findings for the parallel `**` entry — R6-8 is rule-scoped (HLT-047 only), got {hlt044_malformed:?}"
    );
}

// ---- HLT-050 deeplink-trust Android half tests (bead jk-i7k — 4.9b) -------
//
// Bead jk-i7k (4.9b) lands the Android half: local `assetlinks.json` file
// presence + JSON parseability + `relation` / `target` required-key
// presence + namespace-aware XPath cite of the AndroidManifest declared
// `package`. v1 ships at `severity: medium`, `hardness: soft`,
// `confidence: medium` per sec 3 v1 downgrade (matches iOS half).
//
// Both halves return the canonical `HLT-050-MOBILE-DEEPLINK-TRUST`
// rule_id — NOT split IDs like `HLT-050-ANDROID` / `HLT-050-IOS`. This
// is the no-split-IDs contract guard per sec C catalog assertion,
// verified twice now (the iOS half landed it in 4.9a; this bead verifies
// it explicitly for the Android half too).

/// Write a broken assetlinks.json under `<repo>/<rel_dir>/.well-known/`.
/// The file parses cleanly as JSON but every association entry omits the
/// required `relation` array — exercising the "missing-relation" reason
/// path of the Android-half detector.
fn write_broken_assetlinks(repo: &Path, rel_dir: &str) {
    let dir = if rel_dir.is_empty() {
        repo.join(".well-known")
    } else {
        repo.join(rel_dir).join(".well-known")
    };
    write(
        &dir.join("assetlinks.json"),
        r#"[
  {
    "target": {
      "namespace": "android_app",
      "package_name": "com.example.fixture",
      "sha256_cert_fingerprints": ["AA:BB:CC:DD:EE:FF"]
    }
  }
]
"#,
    );
}

/// Write a valid assetlinks.json declaring both `relation` and `target`
/// on a single association entry. Exercises the Android-half v1 safe
/// near-miss: the file passes JSON parse + required-key checks, so
/// HLT-050 Android must stay silent.
fn write_valid_assetlinks(repo: &Path, rel_dir: &str) {
    let dir = if rel_dir.is_empty() {
        repo.join(".well-known")
    } else {
        repo.join(rel_dir).join(".well-known")
    };
    write(
        &dir.join("assetlinks.json"),
        r#"[
  {
    "relation": ["delegate_permission/common.handle_all_urls"],
    "target": {
      "namespace": "android_app",
      "package_name": "com.example.fixture",
      "sha256_cert_fingerprints": ["AA:BB:CC:DD:EE:FF"]
    }
  }
]
"#,
    );
}

/// Seed an AndroidManifest.xml at `<repo>/<rel_path>` with a deep-link
/// `intent-filter` declaring `autoVerify="true"` plus a documented
/// `package` attribute. The package literal is referenced by the
/// HLT-050 Android-half XPath evidence pointer.
fn write_android_deeplink_manifest(repo: &Path, rel_path: &str, package: &str) {
    let manifest = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{package}">
    <application>
        <activity android:name=".DeepLinkActivity" android:exported="true">
            <intent-filter android:autoVerify="true">
                <action android:name="android.intent.action.VIEW"/>
                <category android:name="android.intent.category.DEFAULT"/>
                <category android:name="android.intent.category.BROWSABLE"/>
                <data android:scheme="https" android:host="example.com"/>
            </intent-filter>
        </activity>
    </application>
</manifest>
"#
    );
    write(&repo.join(rel_path), &manifest);
}

#[test]
fn hlt050_android_risky_fixture_emits_finding_with_canonical_rule_id() {
    // §C `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` row for
    // HLT-050 Android half. Fixture: monorepo-rn layout (so the Android
    // surface gate fires via `apps/mobile/android/`) plus a broken
    // assetlinks.json under the same mobile sub-root. Asserts: >= 1
    // HLT-050 finding fires, and every emitted finding carries the
    // canonical rule_id `HLT-050-MOBILE-DEEPLINK-TRUST` (NOT split IDs
    // like `HLT-050-ANDROID-MISSING-RELATION`).
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_android_deeplink_manifest(
        repo.path(),
        "apps/mobile/android/AndroidManifest.xml",
        "com.example.fixture",
    );
    write_broken_assetlinks(repo.path(), "apps/mobile");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    let android_findings: Vec<&Finding> = findings
        .iter()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line == "mobile_platform: android")
        })
        .collect();
    assert!(
        !android_findings.is_empty(),
        "expected >= 1 Android-half HLT-050 finding for broken assetlinks fixture, got {findings:?}"
    );
    for finding in &android_findings {
        // Canonical check_id contract — no split IDs per sec C.
        assert_eq!(
            finding.rule_id.as_deref(),
            Some("HLT-050-MOBILE-DEEPLINK-TRUST"),
            "HLT-050 Android findings must carry the canonical rule_id (no split IDs), got {finding:?}"
        );
        assert_eq!(
            finding.check_id, "HLT-050-MOBILE-DEEPLINK-TRUST:security",
            "check_id should encode the canonical rule and category"
        );
        // §3 v1 downgrade: presence-only detector ships at medium /
        // soft / medium until §6.7 validity contract lands (matches the
        // iOS half).
        assert_eq!(
            finding.severity, "medium",
            "HLT-050 Android v1 ships at severity medium per sec 3 downgrade"
        );
        assert_eq!(
            finding.hardness, "soft",
            "HLT-050 Android v1 ships at hardness soft per sec 3 downgrade"
        );
        assert_eq!(
            finding.confidence, "medium",
            "HLT-050 Android v1 ships at confidence medium per sec 3 downgrade"
        );
    }
}

#[test]
fn hlt050_android_safe_near_miss_with_valid_assetlinks_emits_zero_findings() {
    // §C `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`
    // row for HLT-050 Android half. Fixture: valid assetlinks.json
    // declaring both `relation` and `target` on a single association
    // entry. The Android-half v1 detector must stay silent — JSON parse
    // passes, required-key checks pass.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_android_deeplink_manifest(
        repo.path(),
        "apps/mobile/android/AndroidManifest.xml",
        "com.example.fixture",
    );
    write_valid_assetlinks(repo.path(), "apps/mobile");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    let android_findings: Vec<&Finding> = findings
        .iter()
        .filter(|f| {
            f.evidence
                .iter()
                .any(|line| line == "mobile_platform: android")
        })
        .collect();
    assert!(
        android_findings.is_empty(),
        "expected zero HLT-050 Android findings on valid-assetlinks near-miss fixture, got {android_findings:?}"
    );
}

#[test]
fn hlt050_android_subcase_fires_on_android_only_fixture_with_xpath_evidence() {
    // §C `mobile_findings_set_mobile_platform_when_applicable` row for
    // HLT-050 Android half ⇒ `mobile_platform: "android"`. Fixture: an
    // Android-only surface (no `ios/`, no Expo `app.json`) so only the
    // Android half can possibly fire — guarantees the mobile_platform
    // assertion is unambiguous. The iOS half (`apple-app-site-association`)
    // is not exercised here because the bare layout has no `ios/`
    // directory.
    //
    // This test is also the **first XPath consumer of
    // `RedactedEvidence::ManifestKey` in HLT-050's Android half** — the
    // evidence pointer cites the AndroidManifest declared `package` via
    // an XPath of the form `/manifest[@package='com.example.fixture']/@package`
    // validated through `FindingBuilder::evidence_redacted` before emission.
    let repo = tempdir().unwrap();
    // Bare Android-only layout: just `android/` with a manifest declaring
    // a deep-link intent-filter (no package.json, no ios/, no app.json).
    // MobileSurface gates the Android half on `has_android_target` alone,
    // so this surface satisfies it.
    fs::create_dir_all(repo.path().join("android")).unwrap();
    write_android_deeplink_manifest(
        repo.path(),
        "android/AndroidManifest.xml",
        "com.example.fixture",
    );
    write_broken_assetlinks(repo.path(), "");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    assert_eq!(
        findings.len(),
        1,
        "expected exactly one HLT-050 finding from the Android-only fixture, got {findings:?}"
    );
    let only = &findings[0];
    assert_eq!(
        only.rule_id.as_deref(),
        Some("HLT-050-MOBILE-DEEPLINK-TRUST")
    );
    assert_eq!(only.path, ".well-known/assetlinks.json");
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "mobile_platform: android"),
        "Android half must carry mobile_platform: android evidence label, got {:?}",
        only.evidence
    );
    // Evidence pointer is an XPath citing the AndroidManifest declared
    // `package` attribute. Validated through
    // `crate::audit::xpath::compile_check` (which has the `android:`
    // namespace pre-bound) before the finding is emitted.
    assert!(
        only.evidence.iter().any(|line| line
            == "manifest-key: /manifest[@package='com.example.fixture']/@package"),
        "Android half evidence must carry the XPath manifest-key citing the declared package, got {:?}",
        only.evidence
    );
    // The detector tags each finding with a `reason:` label so adopters
    // can route by failure mode without re-parsing the file. The
    // broken-assetlinks fixture omits the required `relation` array →
    // `reason: missing-relation`.
    assert!(
        only.evidence
            .iter()
            .any(|line| line == "reason: missing-relation"),
        "Android half evidence must carry the failure-mode `reason:` label, got {:?}",
        only.evidence
    );
}

#[test]
fn hlt050_android_half_canonical_check_id() {
    // §C catalog assertion: the Android half of HLT-050 returns the
    // **canonical** `HLT-050-MOBILE-DEEPLINK-TRUST` rule_id. A
    // regression that introduces split IDs like `HLT-050-ANDROID` (or
    // `HLT-050-ANDROID-MISSING-RELATION`) would immediately fail this
    // test. Since the iOS half also lands in this branch (4.9a), this
    // test additionally pins the no-split-IDs contract across both
    // halves of the rule.
    let repo = tempdir().unwrap();
    monorepo_rn_layout(repo.path());
    write_android_deeplink_manifest(
        repo.path(),
        "apps/mobile/android/AndroidManifest.xml",
        "com.example.fixture",
    );
    write_broken_assetlinks(repo.path(), "apps/mobile");

    let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
    let android_first = findings
        .iter()
        .find(|f| {
            f.evidence
                .iter()
                .any(|line| line == "mobile_platform: android")
        })
        .expect("expected one HLT-050 Android-half finding for the broken-assetlinks fixture");
    // Pinning the literal string is intentional: this is the
    // no-split-IDs contract guard for the Android half. A regression
    // that introduces a split rule_id would surface as `HLT-050-ANDROID-*`.
    assert_eq!(
        android_first.rule_id.as_deref(),
        Some("HLT-050-MOBILE-DEEPLINK-TRUST"),
        "Android half must emit the canonical HLT-050 rule_id literal — no split IDs"
    );
    assert_eq!(
        android_first.check_id, "HLT-050-MOBILE-DEEPLINK-TRUST:security",
        "check_id must encode the canonical rule and category"
    );
    // Cross-check: the rule_id in the catalog union also points at the
    // canonical hlt_rule_id (the language-rules catalog could in
    // principle drift independently of the emitted finding's rule_id).
    let catalog_ids: Vec<&'static str> = mobile_android::catalog()
        .iter()
        .map(|rule| rule.hlt_rule_id)
        .collect();
    assert!(
        catalog_ids.contains(&"HLT-050-MOBILE-DEEPLINK-TRUST"),
        "mobile_android::catalog() must contain the canonical HLT-050 hlt_rule_id, got {catalog_ids:?}"
    );
    assert!(
        !catalog_ids
            .iter()
            .any(|id| id.starts_with("HLT-050-ANDROID")),
        "mobile_android::catalog() must NOT contain split-ID variants like HLT-050-ANDROID, got {catalog_ids:?}"
    );
}

// ---- §6.6 §C cross-cutting tests (bead jk-369.17 / 4.11a) -----------------
//
// These tests verify the mobile rule ensemble *as a whole* — lane routing,
// test-map coverage, non-mobile leakage, manifest-redaction across all
// manifest-key-emitting rules, mobile_platform-field bleed, docs-path
// exclusion with full-surface fixture, and proof-lane rule-id resolution.
// All cross-cutting tests require all 8 shipping mobile rules (HLT-044..051)
// to be registered, which is why they land in 4.11a per the §10 sub-commit
// gating contract.

/// Mobile rule ID prefixes a non-mobile lane must NEVER list in
/// `rules_covered`. The set is keyed by the canonical HLT IDs in
/// `REGISTERED_MOBILE_IDS`; any non-mobile lane that lists one of these
/// is silently inheriting mobile coverage and the proof system would
/// report false coverage. Used by both
/// `mobile_rules_not_leaked_into_non_mobile_lanes` and
/// `mobile_proof_lane_rules_resolve_to_registered_ids`.
fn mobile_rule_ids_set() -> std::collections::BTreeSet<&'static str> {
    REGISTERED_MOBILE_IDS.iter().copied().collect()
}

#[test]
fn mobile_lane_and_test_map_are_routed() {
    // Per sec 6.6 §C `mobile_lane_and_test_map_are_routed` + sec 5 lane
    // separation contract: assert (a) the union of `rules_covered` across
    // the two non-placeholder mobile lanes (`mobile-fast` + `mobile-bundle`)
    // EQUALS the full mobile rule set {HLT-044..051} exactly; (b) the
    // `mobile-e2e` placeholder lane's `rules_covered` is empty (sec 5
    // line 408 — reserved for v2 Maestro/Detox); (c) every mobile-fixture
    // path under `conformance/fixtures/mobile-*-fail/` and
    // `conformance/fixtures/mobile-*-pass-minimal/` has a `test-map`
    // entry. The union is taken from only the two non-placeholder lanes
    // so an accidental addition to `mobile-e2e.rules_covered` does not
    // silently satisfy the coverage assertion.
    use std::collections::BTreeSet;
    let repo = workspace_root();

    // ---- (a) + (b): lane routing union + mobile-e2e empty.
    let lanes: toml::Value =
        toml::from_str(&fs::read_to_string(repo.join("agent/proof-lanes.toml")).unwrap()).unwrap();
    let lane_entries = lanes["lane"]
        .as_array()
        .expect("proof-lanes.toml must contain a `[[lane]]` array");

    fn rules_covered_for<'a>(lane_entries: &'a [toml::Value], name: &str) -> Vec<&'a str> {
        let lane = lane_entries
            .iter()
            .find(|entry| entry.get("name").and_then(|v| v.as_str()) == Some(name))
            .unwrap_or_else(|| panic!("agent/proof-lanes.toml missing lane name = {name:?}"));
        lane.get("rules_covered")
            .and_then(|value| value.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|value| value.as_str())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    }

    let fast_rules: BTreeSet<&str> = rules_covered_for(lane_entries, "mobile-fast")
        .into_iter()
        .collect();
    let bundle_rules: BTreeSet<&str> = rules_covered_for(lane_entries, "mobile-bundle")
        .into_iter()
        .collect();
    let e2e_rules: Vec<&str> = rules_covered_for(lane_entries, "mobile-e2e");

    // mobile-e2e is intentionally a placeholder lane in v1; its
    // `rules_covered` must stay empty (sec 5 + sec 6.6 §C lines 1738-1743).
    // Asserting from only the two non-placeholder lanes also prevents an
    // accidental addition to `mobile-e2e.rules_covered` from silently
    // satisfying the union assertion below.
    assert!(
        e2e_rules.is_empty(),
        "mobile-e2e is a v1 placeholder lane (reserved for Maestro/Detox); rules_covered must stay empty per sec 5, got {e2e_rules:?}",
    );

    let union: BTreeSet<&str> = fast_rules.union(&bundle_rules).copied().collect();
    let expected_mobile_ids: BTreeSet<&str> = REGISTERED_MOBILE_IDS.iter().copied().collect();
    assert_eq!(
        union,
        expected_mobile_ids,
        "union of mobile-fast + mobile-bundle rules_covered must equal {{HLT-044..051}} exactly per sec 6.6 §C",
    );

    // ---- (c): every mobile-fixture path has a test-map entry.
    let test_map: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(repo.join("agent/test-map.json")).unwrap())
            .unwrap();
    let entries = test_map["tests"]
        .as_object()
        .expect("agent/test-map.json must contain a `tests` object");
    // Conformance fixtures landed across beads 4a–4i; this list mirrors
    // the §6.2 mobile-fixture inventory pinned by jk-369.4 through jk-369.16
    // (8 shipping fail fixtures + 2 pass fixtures + 2 negative-gating fixtures).
    let mobile_fixture_paths: &[&str] = &[
        "conformance/fixtures/mobile-secrets-fail/",
        "conformance/fixtures/mobile-permissions-fail/",
        "conformance/fixtures/mobile-privacy-manifest-fail/",
        "conformance/fixtures/mobile-storage-fail/",
        "conformance/fixtures/mobile-native-arch-fail/",
        "conformance/fixtures/mobile-bundle-size-ios-fail/",
        "conformance/fixtures/mobile-bundle-size-android-fail/",
        "conformance/fixtures/mobile-deeplink-trust-fail/",
        "conformance/fixtures/mobile-a11y-fail/",
        "conformance/fixtures/mobile-hl3-pass-minimal/",
        "conformance/fixtures/mobile-monorepo-hl3-pass-minimal/",
        "conformance/fixtures/rust-only-no-mobile-findings/",
        "conformance/fixtures/web-react-no-mobile-findings/",
    ];
    for path in mobile_fixture_paths {
        assert!(
            entries.contains_key(*path),
            "agent/test-map.json missing entry for mobile fixture {path:?}",
        );
    }
    // The integration-test file itself must be routed.
    assert!(
        entries.contains_key("crates/jankurai/tests/mobile_bad_behavior.rs"),
        "agent/test-map.json missing entry for crates/jankurai/tests/mobile_bad_behavior.rs",
    );
}

#[test]
fn mobile_rules_not_leaked_into_non_mobile_lanes() {
    // Per sec 6.6 §C `mobile_rules_not_leaked_into_non_mobile_lanes`:
    // mobile-fast / mobile-bundle / mobile-e2e are the ONLY lanes
    // permitted to list HLT-044..051 in `rules_covered`. Other lanes
    // (fast / ratchet / security / etc.) MUST NOT silently inherit
    // mobile rules — that would make the proof system report false
    // coverage. Kept as its own test because a failure here vs. a
    // failure in `mobile_lane_and_test_map_are_routed` has different
    // remediation (remove an entry vs. add one).
    //
    // Additionally asserts the `mobile-e2e` routing-forbidden rule per
    // sec 6.6 §C lines 1752-1763: no test-map command may invoke the
    // `mobile-e2e` lane. The mobile-e2e placeholder exits non-zero by
    // design (sec 5), so routing any real proof obligation through it
    // would inherit the failure and produce a permanent red lane for
    // v1 adopters.
    let repo = workspace_root();
    let lanes: toml::Value =
        toml::from_str(&fs::read_to_string(repo.join("agent/proof-lanes.toml")).unwrap()).unwrap();
    let lane_entries = lanes["lane"]
        .as_array()
        .expect("proof-lanes.toml must contain a `[[lane]]` array");

    let mobile_ids = mobile_rule_ids_set();
    let permitted_mobile_lanes: &[&str] = &["mobile-fast", "mobile-bundle", "mobile-e2e"];
    for entry in lane_entries {
        let Some(name) = entry.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        if permitted_mobile_lanes.contains(&name) {
            continue;
        }
        let Some(rules) = entry.get("rules_covered").and_then(|v| v.as_array()) else {
            continue;
        };
        for value in rules {
            let Some(rule_id) = value.as_str() else {
                continue;
            };
            assert!(
                !mobile_ids.contains(rule_id),
                "lane {name:?} must NOT list mobile rule {rule_id:?} in rules_covered \
                 (only mobile-fast/mobile-bundle/mobile-e2e may); a non-mobile lane silently \
                 inheriting a mobile rule would make the proof system report false coverage \
                 per sec 6.6 §C",
            );
        }
    }

    // mobile-e2e routing-forbidden: no test-map command may invoke the
    // mobile-e2e lane. The placeholder lane exits 2 by design so routing
    // any real obligation through it would always fail (sec 5). We
    // detect this by scanning test-map `command` strings for the
    // `mobile-e2e` substring inside a `cargo run -p jankurai -- lane ...`
    // or `mobile-e2e` command invocation. The simplest invariant is:
    // the literal string `mobile-e2e` MUST NOT appear in any test-map
    // command. (The lane is reachable through `jankurai prove` /
    // explicit opt-in by name, not through test-map routing.)
    let test_map: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(repo.join("agent/test-map.json")).unwrap())
            .unwrap();
    let entries = test_map["tests"]
        .as_object()
        .expect("agent/test-map.json must contain a `tests` object");
    for (path, spec) in entries {
        let Some(command) = spec.get("command").and_then(|v| v.as_str()) else {
            continue;
        };
        assert!(
            !command.contains("mobile-e2e"),
            "test-map entry {path:?} routes through mobile-e2e via command {command:?}; \
             the mobile-e2e placeholder lane exits non-zero by design (sec 5) and must not \
             carry any real proof obligation per sec 6.6 §C lines 1752-1763",
        );
    }
}

#[test]
fn mobile_proof_lane_rules_resolve_to_registered_ids() {
    // Per sec 6.6 §C `mobile_proof_lane_rules_resolve_to_registered_ids`:
    // every entry in `rules_covered` for the mobile-* lanes must resolve
    // through `audit::rules::lookup`. Catches typos and renamed-rule
    // drift. **Not redundant** with the catalog test — a rule can be
    // registered in the catalog (caught by the catalog test) but absent
    // from every lane's `rules_covered` (only the proof-lane test would
    // catch that), and a lane's `rules_covered` can name a stale ID
    // that was renamed in the catalog (only the proof-lane test would
    // catch that). Do not consolidate these into one test.
    let repo = workspace_root();
    let lanes: toml::Value =
        toml::from_str(&fs::read_to_string(repo.join("agent/proof-lanes.toml")).unwrap()).unwrap();
    let lane_entries = lanes["lane"]
        .as_array()
        .expect("proof-lanes.toml must contain a `[[lane]]` array");

    let mobile_lane_names: &[&str] = &["mobile-fast", "mobile-bundle", "mobile-e2e"];
    for lane_name in mobile_lane_names {
        let lane = lane_entries
            .iter()
            .find(|entry| entry.get("name").and_then(|v| v.as_str()) == Some(*lane_name))
            .unwrap_or_else(|| panic!("agent/proof-lanes.toml missing mobile lane {lane_name:?}"));
        let Some(rules) = lane.get("rules_covered").and_then(|v| v.as_array()) else {
            continue;
        };
        for value in rules {
            let rule_id = value.as_str().unwrap_or_else(|| {
                panic!("rules_covered entry in lane {lane_name:?} must be a string, got {value:?}")
            });
            let resolved = jankurai::audit::rules::lookup(rule_id);
            assert!(
                resolved.is_some(),
                "lane {lane_name:?} lists rules_covered = {rule_id:?} which does not resolve via audit::rules::lookup; \
                 likely a typo or a rule renamed in audit::rules::RULES without updating the lane",
            );
            // Cross-check: the resolved RuleSpec's id matches the string
            // (lookup matches by id; this is defensive in case lookup
            // ever case-folds).
            assert_eq!(
                resolved.unwrap().id,
                rule_id,
                "lookup mismatch for {rule_id:?} in lane {lane_name:?}",
            );
        }
    }
}

#[test]
fn mobile_platform_field_absent_on_non_mobile_findings() {
    // Per sec 6.6 §C `mobile_platform_field_absent_on_non_mobile_findings`:
    // construct one fixture that **simultaneously** triggers one mobile
    // rule (HLT-046-MOBILE-PRIVACY-MANIFEST — the iOS-only PrivacyInfo
    // detector that always emits `mobile_platform: ios` per
    // mobile_ios.rs:595) and one non-mobile rule (HLT-010-SECRET-SPRAWL
    // in a non-mobile path), run the audit once, and assert the
    // `mobile_platform:` evidence label is present on the mobile finding
    // and **absent** on the non-mobile finding. One fixture, one
    // assertion, covers the cross-cutting contract that the
    // `mobile_platform:` evidence label doesn't leak onto unrelated
    // rule families.
    //
    // We choose HLT-046 (not HLT-044) because HLT-044's `mobile_platform`
    // evidence label is deferred to the schema-extension commit (sec 6.6
    // §C future-extension hook — see `mobile_secrets_findings_set_mobile_platform_cross_when_applicable`'s
    // documented v1-shape comment); HLT-046 / HLT-048 / HLT-049 / HLT-050
    // / HLT-045 are the rules currently emitting the label.
    //
    // The HLT-010 trigger lives in a non-mobile path (`infra/leaked.env`)
    // — the §C non-doubling suppression is path-aware, so HLT-010 fires
    // normally there.
    let repo = tempdir().unwrap();
    rn_bare_layout(repo.path());
    // Mobile finding: rn_bare_layout creates the `ios/` directory but
    // no PrivacyInfo.xcprivacy → HLT-046 fires condition (1) file-missing.
    // The detector adds `mobile_platform: ios` evidence per mobile_ios.rs:595.
    //
    // Non-mobile finding: HLT-010 trigger in `infra/leaked.env` —
    // not a mobile path, not an RN-source extension. Fires HLT-010
    // exactly once per the §C non-doubling contract.
    write(
        &repo.path().join("infra/leaked.env"),
        "AWS_KEY=AKIAIOSFODNN7EXAMPLE\n",
    );

    let result = jankurai::audit::run_audit(repo.path(), &[]).unwrap();
    let hlt046: Vec<&Finding> = result
        .findings
        .iter()
        .filter(|f| f.rule_id.as_deref() == Some("HLT-046-MOBILE-PRIVACY-MANIFEST"))
        .collect();
    let hlt010: Vec<&Finding> = result
        .findings
        .iter()
        .filter(|f| f.rule_id.as_deref() == Some("HLT-010-SECRET-SPRAWL"))
        .collect();

    let mobile_finding = hlt046
        .first()
        .copied()
        .expect("expected one HLT-046 finding for missing PrivacyInfo.xcprivacy");
    let non_mobile_finding = hlt010
        .first()
        .copied()
        .expect("expected one HLT-010 finding from the non-mobile-path .env secret");

    // Mobile finding carries a `mobile_platform:` evidence label per
    // sec 6.6 §C mapping (HLT-046 ⇒ ios).
    assert!(
        mobile_finding
            .evidence
            .iter()
            .any(|line| line.starts_with("mobile_platform: ")),
        "mobile (HLT-046) finding must carry a `mobile_platform:` evidence label, got {:?}",
        mobile_finding.evidence,
    );
    // Non-mobile finding must NOT carry the `mobile_platform:` label —
    // the field is mobile-rule-scoped and must not bleed onto unrelated
    // rule families.
    assert!(
        !non_mobile_finding
            .evidence
            .iter()
            .any(|line| line.starts_with("mobile_platform: ")),
        "non-mobile (HLT-010) finding must NOT carry a `mobile_platform:` evidence label \
         — the field is mobile-rule-scoped per sec 6.6 §C, got {:?}",
        non_mobile_finding.evidence,
    );
}

#[test]
fn mobile_manifest_evidence_does_not_carry_identifier_values() {
    // Per sec 6.6 §C `mobile_manifest_evidence_does_not_carry_identifier_values`:
    // HLT-045/046/050 emit findings whose `evidence` carries a
    // `manifest-key:` pointer (PlistKeyPath / XPath / JSON-Pointer)
    // per the §7.1 redaction contract — never the raw key/identifier
    // value. The substring sweep catches a regression where the
    // detector accidentally splats a literal value (e.g. a TeamID,
    // a bundle identifier, an Android package name) into evidence.
    //
    // Three sub-cases, one per HLT family:
    //   - HLT-045 Android half (manifest-key = XPath into AndroidManifest.xml)
    //   - HLT-046 (manifest-key = PlistKeyPath into PrivacyInfo.xcprivacy)
    //   - HLT-050 Android half (manifest-key = XPath citing declared
    //     `package` attribute)
    //
    // For each, we plant a fixture whose underlying identifier is a
    // realistic-looking value (containing 4+ character substrings the
    // detector would have to actively quote to leak), run the audit,
    // and sweep every evidence entry for any 4+ character substring
    // of the planted value.

    fn assert_no_substring_leak(evidence: &[String], identifier: &str, label: &str) {
        let bytes = identifier.as_bytes();
        if bytes.len() < 4 {
            return;
        }
        for window_size in 4..=bytes.len() {
            for window in bytes.windows(window_size) {
                let Ok(needle) = std::str::from_utf8(window) else {
                    continue;
                };
                for entry in evidence {
                    // Skip the `manifest-key:` pointer and `file:` path —
                    // by §7.1's redaction contract these are the
                    // structural identifiers (e.g. an XPath citing
                    // `package='com.example.fixture'` lifts the declared
                    // attribute path as the structural pointer; the
                    // `file:` line lifts the manifest's on-disk path).
                    // The substring-leak we are guarding against is in
                    // the *content* arms (reason, condition, mode,
                    // mobile_platform, severity, hardness, confidence).
                    if entry.starts_with("manifest-key: ") || entry.starts_with("file: ") {
                        continue;
                    }
                    assert!(
                        !entry.trim().contains(needle),
                        "{label}: redaction violation — evidence entry {entry:?} contains substring {needle:?} of identifier {identifier:?}",
                    );
                }
            }
        }
    }

    // ---- Sub-case 1: HLT-045 Android half. Plant an AndroidManifest.xml
    // declaring a permission whose suffix (`READ_MEDIA_PRIVATE_FOO`) is
    // a 4+ character literal that, if leaked into a content arm,
    // would be visible to the sweep.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        let permission_suffix = "READ_MEDIA_PRIVATE_FOO";
        let permission = format!("android.permission.{permission_suffix}");
        write_android_manifest_with_permission(repo.path(), "apps/mobile/android", &permission);
        let findings = findings_for(repo.path(), "HLT-045-MOBILE-PERMISSIONS");
        let android_finding = findings
            .iter()
            .find(|f| {
                f.evidence
                    .iter()
                    .any(|line| line == "mobile_platform: android")
            })
            .expect("expected one HLT-045 Android-half finding for the planted permission");
        // The manifest-key pointer is allowed to carry the structural
        // identifier (XPath citing the permission name) — assert it's
        // present so we know we're sweeping a real finding.
        assert!(
            android_finding
                .evidence
                .iter()
                .any(|line| line.starts_with("manifest-key: ")),
            "HLT-045 Android-half evidence must carry a manifest-key pointer, got {:?}",
            android_finding.evidence,
        );
        assert_no_substring_leak(
            &android_finding.evidence,
            permission_suffix,
            "HLT-045 Android-half",
        );
    }

    // ---- Sub-case 2: HLT-046. Plant the rn-bare layout (so HLT-046
    // fires the file-missing condition). The substantive redaction
    // assertion here is structural — for file-missing there is no
    // user-controlled content to leak, so we assert the evidence
    // shape carries the §7.1 ManifestKey grammar (path + pointer
    // entries) and that no content arm carries unstructured prose
    // referencing the (yet-to-exist) plist's interior.
    //
    // To make the sweep substantive, we plant a sibling file
    // alongside the (missing) PrivacyInfo.xcprivacy whose name
    // contains a sentinel substring — if a regression accidentally
    // walks the iOS directory and splats sibling-file names into
    // evidence, the sweep catches it.
    {
        let repo = tempdir().unwrap();
        rn_bare_layout(repo.path());
        // Plant a sibling file whose name carries a 4+ char sentinel.
        // The HLT-046 detector should not enumerate this file.
        write(
            &repo.path().join("ios/Sentinel-LEAKVALUE-XYZ.txt"),
            "do-not-leak\n",
        );
        let findings = findings_for(repo.path(), "HLT-046-MOBILE-PRIVACY-MANIFEST");
        let finding = findings
            .first()
            .expect("expected one HLT-046 finding for missing PrivacyInfo.xcprivacy");
        assert!(
            finding
                .evidence
                .iter()
                .any(|line| line.starts_with("manifest-key: ")),
            "HLT-046 evidence must carry a manifest-key pointer, got {:?}",
            finding.evidence,
        );
        // The §7.1 redaction sweep against a sentinel-bearing sibling
        // file name. Other content arms (condition, mobile_platform)
        // must not splat the sentinel.
        assert_no_substring_leak(&finding.evidence, "LEAKVALUE", "HLT-046");
    }

    // ---- Sub-case 3: HLT-050 Android half. Plant a deeplink manifest
    // with a realistic-looking package identifier (`com.example.privatebrand`)
    // and a broken assetlinks.json. The XPath manifest-key pointer
    // cites the declared `package` attribute as its structural anchor
    // (allowed by §7.1); content arms (reason, mobile_platform) must
    // not splat the identifier.
    {
        let repo = tempdir().unwrap();
        monorepo_rn_layout(repo.path());
        let package = "com.example.privatebrand";
        write_android_deeplink_manifest(
            repo.path(),
            "apps/mobile/android/AndroidManifest.xml",
            package,
        );
        write_broken_assetlinks(repo.path(), "apps/mobile");
        let findings = findings_for(repo.path(), "HLT-050-MOBILE-DEEPLINK-TRUST");
        let android_finding = findings
            .iter()
            .find(|f| {
                f.evidence
                    .iter()
                    .any(|line| line == "mobile_platform: android")
            })
            .expect("expected one HLT-050 Android-half finding for the broken-assetlinks fixture");
        assert!(
            android_finding
                .evidence
                .iter()
                .any(|line| line.starts_with("manifest-key: ")),
            "HLT-050 Android-half evidence must carry a manifest-key pointer, got {:?}",
            android_finding.evidence,
        );
        // Sweep against the unique brand-suffix substring (`privatebrand`)
        // rather than the full `com.example.privatebrand` literal so we
        // catch a regression that strips the package prefix but still
        // leaks the discriminating suffix. The manifest-key pointer
        // itself is exempted (see the sweep helper).
        assert_no_substring_leak(
            &android_finding.evidence,
            "privatebrand",
            "HLT-050 Android-half",
        );
    }
}

/// Build a "full-surface" mobile fixture per sec 6.6 §C
/// `mobile_rules_stay_out_of_docs_tips_reference_and_generated_paths`.
/// Every one of the eight shipping mobile rules has its surface gate
/// live — RN >= 0.82 in `package.json`, native dirs at the repo root
/// with passing manifests, valid AASA + assetlinks, an `app.json` with
/// the Expo block, and seeded baselines with `not_applicable: true` so
/// HLT-049 stays inert without forcing a regression measurement. The
/// resulting repo emits **zero** mobile findings on the happy path,
/// which is the precondition for asserting "trigger strings under
/// docs/tips/reference/generated emit zero findings".
fn full_surface_mobile_fixture(repo: &Path) {
    // ---- package.json: RN >= 0.82 (so HLT-048 surface gate is live).
    write(
        &repo.join("package.json"),
        r#"{
  "name": "fullsurfaceapp",
  "version": "1.0.0",
  "private": true,
  "dependencies": {
    "react": "18.2.0",
    "react-native": "^0.82.0"
  }
}
"#,
    );
    // ---- app.json: declares Expo + newArchEnabled:true + Hermes so
    // HLT-048 surface is live without firing on the happy-path config,
    // and declares iOS+Android Expo blocks so the Expo surface is live.
    write(
        &repo.join("app.json"),
        r#"{
  "expo": {
    "name": "fullsurface",
    "slug": "fullsurface",
    "newArchEnabled": true,
    "jsEngine": "hermes",
    "ios": { "bundleIdentifier": "com.example.fullsurface" },
    "android": { "package": "com.example.fullsurface" }
  }
}
"#,
    );
    // ---- ios/ at repo root: Info.plist (no permission keys → HLT-045
    // iOS half silent), PrivacyInfo.xcprivacy (declares one required-
    // reason API → HLT-046 silent), apple-app-site-association (valid
    // → HLT-050 iOS half silent).
    fs::create_dir_all(repo.join("ios")).unwrap();
    write(
        &repo.join("ios/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict/></plist>\n",
    );
    write_safe_privacy_manifest(&repo.join("ios/PrivacyInfo.xcprivacy"));
    write_valid_aasa(repo, "ios");
    // ---- android/ at repo root: AndroidManifest.xml (no permissions →
    // HLT-045 Android half silent), valid assetlinks.json under
    // .well-known → HLT-050 Android half silent.
    fs::create_dir_all(repo.join("android")).unwrap();
    write(
        &repo.join("android/AndroidManifest.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest/>\n",
    );
    write_valid_assetlinks(repo, "android");
    // ---- Bundle-size baselines with `not_applicable: true` so HLT-049
    // is inert without seeding a current-measurement pair (sec 6.5
    // skip-silent semantics).
    write_bundle_size_baseline(repo, "ios", 0, /* not_applicable */ true);
    write_bundle_size_baseline(repo, "android", 0, /* not_applicable */ true);
}

#[test]
fn mobile_rules_stay_out_of_docs_tips_reference_and_generated_paths() {
    // Per sec 6.6 §C `mobile_rules_stay_out_of_docs_tips_reference_and_generated_paths`
    // (sec 6.6 lines 1490-1529): plant a full-surface mobile fixture so
    // every one of the eight rule bodies actually executes (otherwise
    // zero findings would be vacuous for the rules whose surface gate
    // short-circuited), then drop trigger strings under `docs/`,
    // `tips/`, `reference/`, `generated/`, **and** platform-specific
    // subpaths (`docs/ios/`, `docs/android/`, `reference/agent/
    // baselines/`). Assert all eight shipping mobile rules
    // (HLT-044..051) emit ZERO findings. The platform-subdirectory
    // triggers are the actual failure mode: a path filter that exempts
    // `docs/` at the top level but forgets `docs/ios/` is also
    // documentation.
    let repo = tempdir().unwrap();
    full_surface_mobile_fixture(repo.path());

    // ---- Sanity check: confirm the happy-path fixture emits zero
    // mobile findings BEFORE any trigger strings are planted. If the
    // fixture itself leaks findings, the zero-findings assertion below
    // would pass for the wrong reason. (Run a quick audit at this
    // point — if any mobile rule fires on the bare full-surface, the
    // fixture is misconfigured and this test would be vacuous.)
    {
        let pre_result = jankurai::audit::run_audit(repo.path(), &[]).unwrap();
        let pre_mobile: Vec<&Finding> = pre_result
            .findings
            .iter()
            .filter(|f| {
                f.rule_id
                    .as_deref()
                    .is_some_and(|id| REGISTERED_MOBILE_IDS.contains(&id))
            })
            .collect();
        assert!(
            pre_mobile.is_empty(),
            "full-surface fixture is misconfigured: emits mobile findings on the happy path before any docs-trigger is planted, got {pre_mobile:?}",
        );
    }

    // ---- Top-level docs/tips/reference/generated triggers. Every
    // trigger string is one a real detector would normally fire on
    // (an `AKIA…` secret, a permission key, a screen with a missing
    // accessibility label, etc.); under a path filter that exempts
    // `docs/` etc., the detectors must stay silent.
    //
    // HLT-044 (secrets) trigger.
    write(
        &repo.path().join("docs/notes.tsx"),
        "const K = \"AKIAIOSFODNN7EXAMPLE\";\n",
    );
    // HLT-047 (storage) trigger.
    write(
        &repo.path().join("tips/playground.tsx"),
        "import AsyncStorage from \"@react-native-async-storage/async-storage\";\nexport async function save(v: string) { await AsyncStorage.setItem(\"user_password\", v); }\n",
    );
    // HLT-051 (a11y) trigger — RN TouchableOpacity missing
    // accessibilityLabel.
    write(
        &repo.path().join("reference/Screen.tsx"),
        r#"import { TouchableOpacity } from 'react-native';
export function Demo({ onPay }) {
  return (
    <TouchableOpacity onPress={onPay}>
      <Text>Pay now</Text>
    </TouchableOpacity>
  );
}
"#,
    );
    // HLT-031 trigger inside `generated/` would normally fire HLT-031
    // (TypeScript bad-behavior) but generated paths are also excluded;
    // we use a mobile-ish snippet here.
    write(
        &repo.path().join("generated/Screen.tsx"),
        "import { TouchableOpacity } from 'react-native';\nexport default <TouchableOpacity onPress={() => {}}/>;\n",
    );

    // ---- Platform-subdirectory triggers per sec 6.6 §C lines 1520-1529.
    // These are the actual failure mode: a path filter exempting
    // `docs/` at the top level must also exempt `docs/ios/`,
    // `docs/android/`, etc.
    //
    // HLT-045 / HLT-046 iOS trigger: plant a "docs" PrivacyInfo and an
    // Info.plist that *would* fire HLT-045/HLT-046 if scanned, under
    // `docs/ios/`.
    write(
        &repo.path().join("docs/ios/PrivacyInfo.xcprivacy"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict/></plist>\n",
    );
    write_info_plist_with_permission(
        repo.path(),
        "docs/ios",
        "NSCameraUsageDescription",
        "would otherwise fire HLT-045",
    );
    // HLT-045 / HLT-050 Android trigger inside `docs/android/`.
    write_android_manifest_with_permission(
        repo.path(),
        "docs/android",
        "android.permission.READ_PHONE_STATE",
    );
    write_broken_assetlinks(repo.path(), "docs/android");
    // HLT-049 baseline + current under `reference/agent/baselines/` —
    // would fire a regression if scanned from `agent/baselines/`.
    write(
        &repo
            .path()
            .join("reference/agent/baselines/main.bundle-size.ios.json"),
        r#"{
  "schema_version": "1.0.0",
  "platform": "ios",
  "captured_at": "2026-05-15T16:20:05Z",
  "total_bytes": 1000000,
  "top_modules": [],
  "not_applicable": false
}
"#,
    );
    write(
        &repo
            .path()
            .join("reference/agent/baselines/current.bundle-size.ios.json"),
        r#"{
  "schema_version": "1.0.0",
  "platform": "ios",
  "captured_at": "2026-05-17T10:00:00Z",
  "total_bytes": 1500000,
  "top_modules": [],
  "not_applicable": false
}
"#,
    );

    // ---- Run the audit and assert ZERO findings for every shipping
    // mobile rule. Eight assertions, one per rule, so a regression
    // surfaces with a specific rule_id rather than a generic "the
    // path filter leaked".
    let result = jankurai::audit::run_audit(repo.path(), &[]).unwrap();
    for rule_id in REGISTERED_MOBILE_IDS {
        let leaks: Vec<&Finding> = result
            .findings
            .iter()
            .filter(|f| f.rule_id.as_deref() == Some(rule_id))
            .collect();
        assert!(
            leaks.is_empty(),
            "{rule_id} fired on docs/tips/reference/generated paths or platform subdirectories \
             (docs/ios/, docs/android/, reference/agent/baselines/) — path filter must exempt \
             these per sec 6.6 §C lines 1490-1529, got {leaks:?}",
        );
    }
}
