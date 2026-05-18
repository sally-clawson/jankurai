use std::fs;
use std::path::Path;

#[test]
fn conformance_fixture_inventory_matches_paper_seed_suite() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root");
    let fixtures = root.join("conformance/fixtures");
    let expected = root.join("conformance/expected");

    // Floors, not exact counts. Per mobile_app_support_plan.md sec 6.2 +
    // sec 6.6 sec G, the conformance inventory must keep accepting newly
    // landed fixtures without churning this assertion. The 10 paper-seed
    // classes plus the 12 mobile fixtures from jk-369.3 give a current
    // floor of 22; additional fixtures (e.g. mobile-monorepo-hl3-pass)
    // push the actual count higher.
    let fixture_count = fs::read_dir(&fixtures)
        .unwrap()
        .filter(|entry| entry.as_ref().unwrap().path().is_dir())
        .count();
    assert!(
        fixture_count >= 22,
        "fixture floor: expected >= 22 directories under conformance/fixtures/, got {fixture_count}"
    );

    for name in [
        "hl3-pass-minimal",
        "ownerless-path-fail",
        "unmapped-proof-fail",
        "generated-zone-mutation-fail",
        "secret-sprawl-fail",
        "destructive-migration-fail",
        "authz-isolation-fail",
        "input-boundary-xss-fail",
        "overbroad-agency-fail",
        "rendered-ux-gap-fail",
        "mobile-hl3-pass-minimal",
        "mobile-monorepo-hl3-pass-minimal",
        "mobile-native-arch-fail",
        "mobile-privacy-manifest-fail",
        "mobile-secrets-fail",
        "mobile-permissions-fail",
        "mobile-storage-fail",
        "mobile-deeplink-trust-fail",
        "mobile-bundle-size-ios-fail",
        "mobile-bundle-size-android-fail",
        "mobile-a11y-fail",
        "rust-only-no-mobile-findings",
        "web-react-no-mobile-findings",
    ] {
        assert!(fixtures.join(name).exists(), "missing fixture {name}");
        assert!(
            fixtures.join(name).join("jankurai-fixture.toml").exists(),
            "missing fixture manifest {name}"
        );
    }

    // Floor, not exact count — mirrors the fixture-directory floor above.
    // The paper-seed + mobile fixtures contribute a current floor of 24
    // expected/*.json artifacts (10 paper-seed `.repo-score.json` +
    // 12 mobile `.repo-score.json` + 2 merge-witness files).
    let expected_json_count = fs::read_dir(&expected)
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .path()
                .extension()
                .is_some_and(|ext| ext == "json")
        })
        .count();
    assert!(
        expected_json_count >= 24,
        "expected-artifact floor: expected >= 24 .json files under conformance/expected/, got {expected_json_count}"
    );
}
