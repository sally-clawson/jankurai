//! CLI smoke tests for the `--mobile-root <PATH>` flag wired into the
//! `audit` subcommand per `docs/decisions/mobile_app_support_plan.md`
//! sec 6.1 step 1 (bead jk-5oc.1).
//!
//! The function `detect_mobile_surface()` has always accepted an
//! `Option<&Path>` for the CLI override, but until jk-5oc.1 the
//! call sites hard-wired `None`. These tests cover the four
//! contract surfaces the plan calls out:
//!
//! * **flag-honoured**: passing a known mobile sub-root propagates to
//!   `MobileSurface::mobile_root` and pins the surface predicates
//!   accordingly (no auto-detection).
//! * **missing-path**: an explicit `--mobile-root` pointing at a
//!   non-existent path is a hard error (non-zero exit), not a silent
//!   fall-back to auto-detection.
//! * **path-outside-repo**: an explicit `--mobile-root` whose
//!   canonical path escapes the audited repo root is rejected.
//! * **absence-of-flag**: omitting `--mobile-root` preserves the
//!   pre-existing auto-detect behaviour (regression guard).

use jankurai::audit::language_rules::mobile_common;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::tempdir;

use mobile_common::detect_mobile_surface;

fn binary_path() -> &'static str {
    env!("CARGO_BIN_EXE_jankurai")
}

/// Writes the canonical `apps/mobile/` monorepo layout used by every
/// row in this file: a top-level `Cargo.toml` so the auditor sees a
/// Rust workspace, plus the mobile sub-root under `apps/mobile/` with
/// `react-native` listed as a direct dependency and stub `ios/` /
/// `android/` directories that satisfy `MobileSurface::has_*_target`.
fn write_monorepo_layout(repo: &Path) {
    fs::write(
        repo.join("AGENTS.md"),
        "Read agent/JANKURAI_STANDARD.md first.\n",
    )
    .unwrap();
    fs::create_dir_all(repo.join("agent")).unwrap();
    fs::write(
        repo.join("agent/JANKURAI_STANDARD.md"),
        "Standard version: `0.9.0`\n",
    )
    .unwrap();
    fs::create_dir_all(repo.join("apps/mobile/ios")).unwrap();
    fs::create_dir_all(repo.join("apps/mobile/android")).unwrap();
    fs::write(
        repo.join("apps/mobile/package.json"),
        r#"{
  "name": "mobile",
  "private": true,
  "dependencies": {
    "react": "18.2.0",
    "react-native": "0.74.0"
  }
}
"#,
    )
    .unwrap();
    fs::write(
        repo.join("apps/mobile/ios/Info.plist"),
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict/></plist>\n",
    )
    .unwrap();
    fs::write(
        repo.join("apps/mobile/android/AndroidManifest.xml"),
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest/>\n",
    )
    .unwrap();
}

/// Runs `jankurai audit <repo> [...extra]` with the canonical artifact
/// targets pinned under `repo/target/jankurai/`. `--no-score-history`
/// keeps the test hermetic (no `score-history.jsonl` writes outside
/// the `repo` `TempDir`).
fn run_audit(repo: &Path, extra: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(binary_path());
    cmd.arg("audit")
        .arg(repo)
        .arg("--mode")
        .arg("advisory")
        .arg("--fail-under")
        .arg("0")
        .arg("--json")
        .arg(repo.join("target/jankurai/repo-score.json"))
        .arg("--md")
        .arg(repo.join("target/jankurai/repo-score.md"))
        .arg("--no-score-history");
    for arg in extra {
        cmd.arg(arg);
    }
    cmd.output().unwrap()
}

// ---------------------------------------------------------------------
// (a) flag-honoured — the library-level contract test
// ---------------------------------------------------------------------

/// Per plan sec 6.1 step 1, when an explicit `--mobile-root` is
/// supplied the detector uses it verbatim and skips auto-detection.
/// The library-level test confirms that `detect_mobile_surface` honours
/// a `Some(path)` argument across the same fixture where the
/// no-override variant would auto-detect `apps/mobile`. We exercise
/// `packages/mobile-rn-bridge/` so the assertion isn't tautological:
/// when the CLI override is supplied the surface must reflect the
/// override, not whichever candidate auto-detect would have picked.
#[test]
fn mobile_root_flag_honoured_overrides_auto_detect() {
    let repo = tempdir().unwrap();
    write_monorepo_layout(repo.path());
    // Add a second mobile candidate so auto-detect (without override)
    // would emit the multi-candidate stderr advisory and fall back to
    // the repo root. With the CLI override pointing at one specific
    // candidate, the detector must use that one verbatim.
    fs::create_dir_all(repo.path().join("packages/mobile-rn-bridge/ios")).unwrap();
    fs::write(
        repo.path().join("packages/mobile-rn-bridge/package.json"),
        r#"{
  "name": "mobile-rn-bridge",
  "private": true,
  "dependencies": {
    "react-native": "0.74.0"
  }
}
"#,
    )
    .unwrap();

    // With no override, auto-detect sees two candidates and falls back
    // to the repo root, populating `detected_candidates`.
    let auto = detect_mobile_surface(repo.path(), None);
    assert!(
        auto.mobile_root.is_none(),
        "auto-detect should fall back to repo root with two candidates, got {:?}",
        auto.mobile_root
    );
    assert!(
        !auto.detected_candidates.is_empty(),
        "multi-candidate fallback must populate detected_candidates"
    );

    // With the CLI override pointing at `packages/mobile-rn-bridge`,
    // the detector must use that path verbatim and **not** populate
    // detected_candidates (auto-detect didn't run).
    let override_path = PathBuf::from("packages/mobile-rn-bridge");
    let pinned = detect_mobile_surface(repo.path(), Some(&override_path));
    assert_eq!(
        pinned.mobile_root.as_deref(),
        Some(override_path.as_path()),
        "flag-honoured: mobile_root must reflect the CLI override verbatim",
    );
    assert!(
        pinned.detected_candidates.is_empty(),
        "flag-honoured: detected_candidates must stay empty when override skips auto-detect, got {:?}",
        pinned.detected_candidates,
    );
    // Sanity: the override path's predicates are populated against the
    // override, not the repo root.
    assert!(
        pinned.has_ios_target,
        "flag-honoured: `packages/mobile-rn-bridge/ios/` must register as has_ios_target",
    );
    assert!(
        pinned.has_rn,
        "flag-honoured: react-native dep at the override must register has_rn",
    );
}

// ---------------------------------------------------------------------
// (b) missing-path — CLI exit-code contract
// ---------------------------------------------------------------------

/// Per plan sec 6.1 step 1, an explicit `--mobile-root` that does not
/// resolve to an existing path is a configuration error, not a hint:
/// the audit must fail with a non-zero status and a clear stderr message
/// rather than silently falling back to auto-detection.
#[test]
fn mobile_root_flag_missing_path_fails_with_nonzero_status() {
    let repo = tempdir().unwrap();
    write_monorepo_layout(repo.path());

    let output = run_audit(
        repo.path(),
        &["--mobile-root", "apps/nonexistent-mobile-subroot"],
    );

    assert!(
        !output.status.success(),
        "missing --mobile-root path must fail with non-zero exit; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--mobile-root") && stderr.contains("does not exist"),
        "stderr must name the flag and the failure mode (`does not exist`); got: {stderr}",
    );
}

// ---------------------------------------------------------------------
// (c) path-outside-repo — CLI exit-code contract
// ---------------------------------------------------------------------

/// Per plan sec 6.1 step 1, the override must live under the audited
/// repo root once canonicalised. A path that points outside the repo
/// (here: a sibling `TempDir`) must fail with a non-zero status.
#[test]
fn mobile_root_flag_outside_repo_fails_with_nonzero_status() {
    let repo = tempdir().unwrap();
    write_monorepo_layout(repo.path());
    // A sibling TempDir guaranteed to be outside `repo`'s tree.
    let outside = tempdir().unwrap();
    fs::create_dir_all(outside.path().join("mobile/ios")).unwrap();

    let outside_path = outside.path().join("mobile");
    let output = run_audit(
        repo.path(),
        &[
            "--mobile-root",
            outside_path.to_str().expect("utf-8 tempdir path"),
        ],
    );

    assert!(
        !output.status.success(),
        "--mobile-root outside repo root must fail with non-zero exit; stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--mobile-root") && stderr.contains("does not live under"),
        "stderr must name the flag and the failure mode (`does not live under`); got: {stderr}",
    );
}

// ---------------------------------------------------------------------
// (d) absence-of-flag — regression guard
// ---------------------------------------------------------------------

/// Per plan sec 6.1, omitting `--mobile-root` must preserve the
/// pre-existing auto-detect behaviour. With the canonical single-
/// candidate `apps/mobile/` fixture, auto-detect must resolve
/// `mobile_root = Some("apps/mobile")` and leave `detected_candidates`
/// empty (no multi-candidate fallback).
#[test]
fn mobile_root_flag_absent_preserves_auto_detect() {
    let repo = tempdir().unwrap();
    write_monorepo_layout(repo.path());

    let surface = detect_mobile_surface(repo.path(), None);

    assert_eq!(
        surface
            .mobile_root
            .as_ref()
            .map(|p| p.to_string_lossy().replace('\\', "/")),
        Some("apps/mobile".to_string()),
        "absence-of-flag: auto-detect must resolve to `apps/mobile`",
    );
    assert!(
        surface.detected_candidates.is_empty(),
        "absence-of-flag: single-candidate auto-detect must leave detected_candidates empty, got {:?}",
        surface.detected_candidates,
    );
    assert!(
        surface.has_ios_target,
        "absence-of-flag: `apps/mobile/ios/` must register has_ios_target",
    );
    assert!(
        surface.has_android_target,
        "absence-of-flag: `apps/mobile/android/` must register has_android_target",
    );
    assert!(
        surface.has_rn,
        "absence-of-flag: react-native dep under `apps/mobile/` must register has_rn",
    );
}
