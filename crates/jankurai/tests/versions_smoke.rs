use jankurai::model::SCHEMA_VERSION;
use jankurai::versions::check_versions;
use std::fs;
use tempfile::tempdir;

#[test]
fn versions_bindings_validate() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("VERSION"),
        format!("{}\n", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("crates/jankurai")).unwrap();
    fs::write(
        dir.path().join("crates/jankurai/Cargo.toml"),
        format!(
            "[package]\nname = \"jankurai\"\nversion = \"{}\"\n",
            env!("CARGO_PKG_VERSION")
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("agent")).unwrap();
    fs::write(
        dir.path().join("agent/standard-version.toml"),
        format!(
            r#"
standard = "jankurai"
standard_version = "0.10.0"
paper_edition = "2026.05-ed9"
auditor_version = "{ver}"
schema_version = "{schema}"
target_stack = "rust-ts-vite-react-postgres-bounded-python"

[[artifact]]
id = "paper-source"
path = "paper/jankurai.tex"
version_field = "paper_edition"
version = "2026.05-ed9"

[[artifact]]
id = "paper-render"
path = "paper/jankurai.pdf"
version_field = "paper_edition"
version = "2026.05-ed9"

[[artifact]]
id = "paper-agent-md"
path = "paper/jankurai.md"
version_field = "paper_edition"
version = "2026.05-ed9"

[[artifact]]
id = "coding-standard"
path = "docs/agent-native-standard.md"
version_field = "standard_version"
version = "0.10.0"

[[artifact]]
id = "agent-standard-brief"
path = "agent/JANKURAI_STANDARD.md"
version_field = "standard_version"
version = "0.10.0"

[[artifact]]
id = "ux-qa-runtime"
path = "packages/ux-qa"
version_field = "auditor_version"
version = "{ver}"
"#,
            ver = jankurai::model::AUDITOR_VERSION,
            schema = SCHEMA_VERSION,
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("paper")).unwrap();
    fs::write(
        dir.path().join("paper/jankurai.md"),
        "Paper edition: `2026.05-ed9`\nStandard version: `0.10.0`\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("paper/jankurai.tex"),
        "\\input{paper/tex/frontmatter}\n",
    )
    .unwrap();
    fs::write(dir.path().join("paper/jankurai.pdf"), "").unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    fs::write(
        dir.path().join("docs/agent-native-standard.md"),
        "Standard version: `0.10.0`\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("agent/JANKURAI_STANDARD.md"),
        "Standard version: `0.10.0`\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("packages/ux-qa")).unwrap();
    fs::write(
        dir.path().join("packages/ux-qa/package.json"),
        format!(
            "{{\n  \"name\": \"@jankurai/ux-qa\",\n  \"version\": \"{}\"\n}}\n",
            jankurai::model::AUDITOR_VERSION
        ),
    )
    .unwrap();
    fs::write(
        dir.path().join("agent/audit-policy.toml"),
        format!(
            "minimum_score = 85\nfail_on = [\"critical\", \"high\"]\nadvisory_on = [\"medium\", \"low\"]\nstandard_version = \"0.10.0\"\nauditor_version = \"{}\"\nschema_version = \"{}\"\npaper_edition = \"2026.05-ed9\"\ntarget_stack = \"rust-ts-vite-react-postgres-bounded-python\"\n",
            jankurai::model::AUDITOR_VERSION,
            SCHEMA_VERSION,
        ),
    )
    .unwrap();

    check_versions(dir.path()).unwrap();
}

/// jk-egk: when agent/audit-policy.toml's auditor_version drifts away from
/// the AUDITOR_VERSION constant, check_versions must reject the repo so the
/// policy file stays in lock-step with the manifest axis.
#[test]
fn audit_policy_auditor_version_mismatch_fails() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("VERSION"),
        format!("{}\n", env!("CARGO_PKG_VERSION")),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("crates/jankurai")).unwrap();
    fs::write(
        dir.path().join("crates/jankurai/Cargo.toml"),
        format!(
            "[package]\nname = \"jankurai\"\nversion = \"{}\"\n",
            env!("CARGO_PKG_VERSION")
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("agent")).unwrap();
    fs::write(
        dir.path().join("agent/standard-version.toml"),
        format!(
            r#"
standard = "jankurai"
standard_version = "0.10.0"
paper_edition = "2026.05-ed9"
auditor_version = "{ver}"
schema_version = "{schema}"
target_stack = "rust-ts-vite-react-postgres-bounded-python"
"#,
            ver = jankurai::model::AUDITOR_VERSION,
            schema = SCHEMA_VERSION,
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("paper")).unwrap();
    fs::write(
        dir.path().join("paper/jankurai.md"),
        "Paper edition: `2026.05-ed9`\nStandard version: `0.10.0`\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("docs")).unwrap();
    fs::write(
        dir.path().join("docs/agent-native-standard.md"),
        "Standard version: `0.10.0`\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("agent/JANKURAI_STANDARD.md"),
        "Standard version: `0.10.0`\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("packages/ux-qa")).unwrap();
    fs::write(
        dir.path().join("packages/ux-qa/package.json"),
        format!(
            "{{\n  \"name\": \"@jankurai/ux-qa\",\n  \"version\": \"{}\"\n}}\n",
            jankurai::model::AUDITOR_VERSION
        ),
    )
    .unwrap();
    // Deliberately stale auditor_version literal — must be rejected.
    fs::write(
        dir.path().join("agent/audit-policy.toml"),
        format!(
            "minimum_score = 85\nfail_on = [\"critical\", \"high\"]\nadvisory_on = [\"medium\", \"low\"]\nstandard_version = \"0.10.0\"\nauditor_version = \"0.0.0-stale\"\nschema_version = \"{}\"\npaper_edition = \"2026.05-ed9\"\ntarget_stack = \"rust-ts-vite-react-postgres-bounded-python\"\n",
            SCHEMA_VERSION,
        ),
    )
    .unwrap();

    let err = check_versions(dir.path()).expect_err("stale audit-policy auditor_version must fail");
    let msg = err.to_string();
    assert!(
        msg.contains("agent/audit-policy.toml auditor_version"),
        "error should name agent/audit-policy.toml auditor_version, got: {msg}"
    );
    assert!(
        msg.contains("0.0.0-stale"),
        "error should mention the stale value, got: {msg}"
    );
}
