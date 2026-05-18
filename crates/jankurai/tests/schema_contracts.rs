use std::fs;
use std::path::PathBuf;

use jankurai::model::{
    FileInfo, AUDITOR_VERSION, PAPER_EDITION, SCHEMA_VERSION, STANDARD_VERSION, TARGET_STACK_ID,
};
use jankurai::validation::{self, ArtifactSchema};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
}

#[test]
fn coverage_schemas_parse_and_fixtures_validate() {
    let repo = repo_root();
    let sources_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/coverage-sources.schema.json")).unwrap(),
    )
    .unwrap();
    let audit_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/coverage-audit.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        sources_schema["$id"],
        "https://jankurai.dev/schemas/coverage-sources.schema.json"
    );
    assert_eq!(
        audit_schema["$id"],
        "https://jankurai.dev/schemas/coverage-audit.schema.json"
    );

    let config = fs::read_to_string(
        repo.join("crates/jankurai/tests/fixtures/coverage/minimal_coverage_sources.toml"),
    )
    .unwrap();
    validation::validate_coverage_sources_toml_text(&repo, &config).unwrap();

    let audit = serde_json::json!({
        "schema_version": 1,
        "generated_by": "jankurai coverage audit",
        "repo_root": ".",
        "config_path": "agent/coverage-sources.toml",
        "strict": false,
        "changed_from": null,
        "summary": {
            "status": "pass",
            "sources_total": 1,
            "sources_present": 1,
            "sources_missing": 0,
            "hard_findings": 0,
            "soft_findings": 0
        },
        "sources": [{
            "id": "fixture-lcov",
            "kind": "line_coverage",
            "format": "lcov",
            "mode": "required",
            "status": "pass",
            "artifact_paths": ["coverage/lcov.info"],
            "matched_artifact": "coverage/lcov.info",
            "applies_to": ["crates/**/*.rs"],
            "owner": "tools",
            "lane": "coverage-audit",
            "metrics": {"total_lines": 1},
            "parser_warnings": []
        }],
        "findings": []
    });
    validation::validate_value(&repo, ArtifactSchema::CoverageAudit, &audit).unwrap();
}

#[test]
fn copy_code_schema_parses_and_report_validates() {
    let repo = repo_root();
    let schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/copy-code.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema["$id"],
        "https://jankurai.dev/schemas/copy-code.schema.json"
    );

    let files = vec![
        FileInfo {
            rel_path: "src/a.rs".into(),
            name: "a.rs".into(),
            suffix: ".rs".into(),
            size: 32,
            line_count: 1,
            text: "pub fn run() { println!(\"hi\"); }\n".into(),
            is_generated: false,
            is_code: true,
        },
        FileInfo {
            rel_path: "src/b.rs".into(),
            name: "b.rs".into(),
            suffix: ".rs".into(),
            size: 32,
            line_count: 1,
            text: "pub fn run() { println!(\"hi\"); }\n".into(),
            is_generated: false,
            is_code: true,
        },
    ];
    let report = jankurai::audit::copy_code::scan_files(
        &repo,
        &files,
        jankurai::audit::copy_code::CopyCodeOptions::default(),
    );
    validation::validate_serializable(&repo, ArtifactSchema::CopyCode, &report).unwrap();
    assert_eq!(report.summary.hard_classes, 1);
    assert_eq!(report.classes[0].language, "rust");
}

#[test]
fn adoption_plan_schema_parses_and_fixture_validates() {
    let repo = repo_root();
    let schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/adoption-plan.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema["$id"],
        "https://jankurai.dev/schemas/adoption-plan.schema.json"
    );
    assert!(schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|key| key == "recommended_profile"));

    let fixture = serde_json::json!({
        "schema_version": "1.0.0",
        "command": "jankurai adopt",
        "status": "complete",
        "generated_at": "0",
        "source_root": ".",
        "mode": "observe",
        "requested_profile": "auto",
        "recommended_profile": "migration-target",
        "risk_tier": "medium",
        "detected_surfaces": ["node"],
        "source_stack": "typescript/express",
        "target_stack": "rust-ts-postgres",
        "liability_score": 48,
        "audit_score": null,
        "safe_commands": ["jankurai audit . --mode advisory"],
        "tool_rollout": [],
        "stop_conditions": ["stop if workflow enforces a score gate"],
        "next_milestones": ["review plan"],
        "artifacts": ["target/jankurai/adoption-plan.json"],
        "warnings": []
    });
    validation::validate_value(&repo, ArtifactSchema::AdoptionPlan, &fixture).unwrap();
}

#[test]
fn score_history_schemas_parse_and_fixture_validate() {
    let repo = repo_root();
    let entry_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/score-history-entry.schema.json")).unwrap(),
    )
    .unwrap();
    let export_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/score-history-export.schema.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(
        entry_schema["$id"],
        "https://jankurai.dev/schemas/score-history-entry.schema.json"
    );
    assert_eq!(
        export_schema["$id"],
        "https://jankurai.dev/schemas/score-history-export.schema.json"
    );

    let entry = serde_json::json!({
        "schema_version": "1.1.0",
        "standard_version": "0.8.0",
        "auditor_version": "0.8.0",
        "generated_at": "2026-05-05T00:00:00Z",
        "run_id": "run-1",
        "repo_id": "sha256:repo",
        "repo_remote": "https://example.com/org/repo.git",
        "branch": "main",
        "commit": "abc123",
        "dirty_worktree": false,
        "scope": "full",
        "changed_paths": ["README.md"],
        "score": 91,
        "raw_score": 95,
        "finding_count": 1,
        "hard_findings": 0,
        "soft_findings": 1,
        "decision": "pass",
        "minimum_score": 85,
        "caps_applied": [],
        "report_fingerprint": "sha256:report",
        "input_fingerprint": "sha256:input",
        "policy_fingerprint": "sha256:policy",
        "repo_score_json_path": "agent/repo-score.json",
        "repo_score_md_path": "agent/repo-score.md"
    });
    validation::validate_value(&repo, ArtifactSchema::ScoreHistoryEntry, &entry).unwrap();

    let export = serde_json::json!({
        "schema_version": "1.1.0",
        "command": "jankurai history export",
        "history": "agent/score-history.jsonl",
        "window": 3,
        "source": "auto",
        "repo_id": "sha256:repo",
        "history_bytes": 128,
        "sample_count": 1,
        "latest_generated_at": "2026-05-05T00:00:00Z",
        "latest_commit": "abc123",
        "rows": [entry],
        "summary": {
            "source": "auto",
            "repo_id": "sha256:repo",
            "history_bytes": 128,
            "sample_count": 1,
            "latest_generated_at": "2026-05-05T00:00:00Z",
            "latest_commit": "abc123",
            "first_score": 91,
            "latest_score": 91,
            "score_delta": 0,
            "best_score": 91,
            "worst_score": 91,
            "latest_decision": "pass",
            "high_or_critical_latest": 0,
            "decision": "pass"
        }
    });
    validation::validate_value(&repo, ArtifactSchema::ScoreHistoryExport, &export).unwrap();
}

#[test]
fn cell_registry_and_manifest_schemas_parse() {
    let repo = repo_root();
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/cell-manifest.schema.json")).unwrap(),
    )
    .unwrap();
    let registry: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/cell-registry.schema.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(
        manifest["$id"],
        "https://jankurai.dev/schemas/cell-manifest.schema.json"
    );
    assert_eq!(
        registry["$id"],
        "https://jankurai.dev/schemas/cell-registry.schema.json"
    );
    assert_eq!(
        registry["properties"]["cells"]["items"]["$ref"],
        "cell-manifest.schema.json"
    );

    let required = manifest["required"].as_array().unwrap();
    for key in [
        "cell_id",
        "version",
        "lifecycle",
        "install_strategy",
        "conflict_policy",
        "certification_evidence",
        "proof_commands",
        "rollback_notes",
        "certification_status",
    ] {
        assert!(required.iter().any(|value| value == key));
    }
    assert_eq!(
        manifest["properties"]["proof_lanes"]["items"]["type"],
        "string"
    );

    let proof_receipt: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proof-receipt.schema.json")).unwrap(),
    )
    .unwrap();
    let proofbind_witness: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proofbind-witness.schema.json")).unwrap(),
    )
    .unwrap();
    let proofbind_obligations: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proofbind-obligations.schema.json")).unwrap(),
    )
    .unwrap();
    let proofmark_receipt: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proofmark-receipt.schema.json")).unwrap(),
    )
    .unwrap();
    let proof_plan: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proof-plan.schema.json")).unwrap(),
    )
    .unwrap();
    let proof_verification: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proof-verification.schema.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(
        proof_receipt["$id"],
        "https://jankurai.dev/schemas/proof-receipt.schema.json"
    );
    assert_eq!(
        proofbind_witness["$id"],
        "https://jankurai.dev/schemas/proofbind-witness.schema.json"
    );
    assert_eq!(
        proofbind_obligations["$id"],
        "https://jankurai.dev/schemas/proofbind-obligations.schema.json"
    );
    assert_eq!(
        proofmark_receipt["$id"],
        "https://jankurai.dev/schemas/proofmark-receipt.schema.json"
    );
    assert_eq!(
        proof_plan["$id"],
        "https://jankurai.dev/schemas/proof-plan.schema.json"
    );
    assert_eq!(
        proof_verification["$id"],
        "https://jankurai.dev/schemas/proof-verification.schema.json"
    );
    assert_eq!(proof_receipt["properties"]["lane"]["type"], "string");
    assert_eq!(proof_plan["properties"]["changed_paths"]["type"], "array");
    assert!(proof_plan["properties"].get("route_decisions").is_some());
    assert!(proof_receipt["properties"].get("plan_digest").is_some());
    assert!(proof_receipt["properties"]
        .get("artifact_digests")
        .is_some());
    assert_eq!(
        proofbind_witness["properties"]["surfaces"]["items"]["properties"]["surface_type"]["enum"],
        serde_json::json!([
            "rust_public_api",
            "authz_boundary",
            "input_boundary",
            "sql_query",
            "db_migration",
            "cli_command",
            "mcp_tool",
            "unsafe_or_process_sink",
            "business_invariant"
        ])
    );
    assert!(proofbind_obligations["properties"]
        .get("obligations")
        .is_some());
    assert!(proofmark_receipt["properties"]
        .get("obligation_results")
        .is_some());
    assert!(proof_verification["properties"]
        .get("manifest_fingerprints")
        .is_some());

    let benchmark_suite: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/benchmark-suite.schema.json")).unwrap(),
    )
    .unwrap();
    let benchmark_report: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/benchmark-report.schema.json")).unwrap(),
    )
    .unwrap();
    let certification: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/certification.schema.json")).unwrap(),
    )
    .unwrap();
    let governance_policy: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/governance-policy.schema.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(
        benchmark_suite["$id"],
        "https://jankurai.dev/schemas/benchmark-suite.schema.json"
    );
    let bs_required = benchmark_suite["required"].as_array().unwrap();
    for key in ["fixtures", "tasks"] {
        assert!(bs_required.iter().any(|value| value == key));
    }
    assert!(benchmark_suite["properties"].get("fixtures").is_some());
    assert!(benchmark_suite["properties"].get("tasks").is_some());

    assert_eq!(
        benchmark_report["$id"],
        "https://jankurai.dev/schemas/benchmark-report.schema.json"
    );
    let br_required = benchmark_report["required"].as_array().unwrap();
    for key in ["results", "summary", "target_stack_id"] {
        assert!(br_required.iter().any(|value| value == key));
    }
    assert!(benchmark_report["properties"].get("results").is_some());
    assert!(benchmark_report["properties"].get("summary").is_some());

    assert_eq!(
        certification["$id"],
        "https://jankurai.dev/schemas/certification.schema.json"
    );
    let cert_required = certification["required"].as_array().unwrap();
    for key in [
        "standard_version",
        "score",
        "conformance_level",
        "proof_receipt_index",
        "security_receipt_index",
        "ux_receipt_index",
        "contract_db_receipt_index",
    ] {
        assert!(cert_required.iter().any(|value| value == key));
    }
    assert!(certification["properties"]
        .get("findings_summary")
        .is_some());
    assert!(certification["properties"].get("provenance").is_some());

    assert_eq!(
        governance_policy["$id"],
        "https://jankurai.dev/schemas/governance-policy.schema.json"
    );
    let gp_required = governance_policy["required"].as_array().unwrap();
    for key in [
        "minimum_score",
        "fail_on",
        "rule_change_policy",
        "exception_policy",
    ] {
        assert!(gp_required.iter().any(|value| value == key));
    }
    assert!(governance_policy["properties"]
        .get("update_channel")
        .is_some());
    assert_eq!(
        governance_policy["properties"]["update_channel"]["enum"],
        serde_json::json!(["draft", "beta", "stable", "lts"])
    );

    let evidence_index: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/evidence-index.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        evidence_index["$id"],
        "https://jankurai.dev/schemas/evidence-index.schema.json"
    );
    assert_eq!(evidence_index["properties"]["plan_path"]["type"], "string");
    let ei_props = evidence_index["properties"].as_object().unwrap();
    assert!(ei_props.contains_key("ux_qa_report_path"));
    assert!(ei_props.contains_key("security_evidence_path"));
    assert!(ei_props.contains_key("repo_score_json_path"));
    assert!(ei_props.contains_key("coverage_audit_path"));
    assert!(ei_props.contains_key("sarif_path"));
    assert!(ei_props.contains_key("github_step_summary_path"));
    assert!(ei_props.contains_key("repair_queue_jsonl_path"));
    assert!(ei_props.contains_key("boundaries_manifest_path"));
    assert!(ei_props.contains_key("ux_qa_report_digest"));
    let ei_required = evidence_index["required"].as_array().unwrap();
    for key in [
        "ux_qa_report_path",
        "ux_qa_report_digest",
        "security_evidence_path",
        "repo_score_json_path",
        "coverage_audit_path",
        "sarif_path",
        "github_step_summary_path",
        "repair_queue_jsonl_path",
        "boundaries_manifest_path",
    ] {
        assert!(
            !ei_required.iter().any(|v| v == key),
            "companion path {key} must stay optional"
        );
    }
    assert!(evidence_index["properties"].get("plan_digest").is_some());
    assert!(evidence_index["properties"]
        .get("manifest_fingerprints")
        .is_some());
    assert!(evidence_index["properties"]
        .get("command_digests")
        .is_some());
    assert!(evidence_index["properties"].get("log_digests").is_some());
    assert!(evidence_index["properties"]
        .get("artifact_digests")
        .is_some());
    assert!(evidence_index["properties"]
        .get("receipt_digests")
        .is_some());
    assert!(evidence_index["properties"]
        .get("coverage_verdicts")
        .is_some());

    let init_profile: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/init-profile.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        init_profile["$id"],
        "https://jankurai.dev/schemas/init-profile.schema.json"
    );

    let security_evidence: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/security-evidence.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        security_evidence["$id"],
        "https://jankurai.dev/schemas/security-evidence.schema.json"
    );
    assert_eq!(security_evidence["properties"]["lane"]["const"], "security");
    assert!(security_evidence["properties"].get("policy").is_some());
    assert!(security_evidence["properties"].get("commands").is_some());

    let proof_verification: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/proof-verification.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        proof_verification["$id"],
        "https://jankurai.dev/schemas/proof-verification.schema.json"
    );
    assert!(proof_verification["properties"].get("verdict").is_some());
    assert!(proof_verification["properties"]
        .get("manifest_fingerprints")
        .is_some());
    assert!(proof_verification["properties"]
        .get("coverage_verdicts")
        .is_some());

    let postmortem_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/postmortem.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        postmortem_schema["$id"],
        "https://jankurai.dev/schemas/postmortem.schema.json"
    );
    assert_eq!(
        postmortem_schema["properties"]["failure_mode"]["enum"],
        serde_json::json!([
            "aspirational-spec",
            "env-prerequisite",
            "interop-runtime",
            "equivalence-gap",
            "cutover-rollback",
            "perf-regression"
        ])
    );
    let postmortem = serde_json::json!({
        "schema_version": "1.0.0",
        "postmortem_id": "alpha",
        "title": "Missing env bootstrap",
        "owner": "tools",
        "failure_mode": "env-prerequisite",
        "severity": "high",
        "blocker_type": "env-prerequisite",
        "summary": "The migration stalled because the required environment variable was absent.",
        "evidence": [
            "MODEL_HMAC_KEY was not present",
            "local handoff could not start"
        ],
        "actions": [
            "document the prerequisite in the runbook",
            "add a preflight check before the cutover step"
        ],
        "notes": ["captured after a failed handoff"],
        "source": "docs/incidents/alpha.md",
        "recorded_at": "2026-05-11T00:00:00Z"
    });
    validation::validate_value(&repo, ArtifactSchema::Postmortem, &postmortem).unwrap();

    let doctor_receipt: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/doctor-receipt.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        doctor_receipt["$id"],
        "https://jankurai.dev/schemas/doctor-receipt.schema.json"
    );
    assert!(
        doctor_receipt["properties"]["diagnostics"]["items"]["properties"]
            .get("kind")
            .is_some()
    );

    let context_pack: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/context-pack.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        context_pack["$id"],
        "https://jankurai.dev/schemas/context-pack.schema.json"
    );
    assert!(context_pack["properties"].get("included_files").is_some());
    assert!(context_pack["properties"]
        .get("source_trust_summary")
        .is_some());

    let kickoff_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/kickoff.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        kickoff_schema["$id"],
        "https://jankurai.dev/schemas/kickoff.schema.json"
    );
    assert!(kickoff_schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|key| key == "clarifying_questions"));
    assert!(kickoff_schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|key| key == "forbidden_paths"));
    assert!(kickoff_schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|key| key == "proof_lanes"));
    assert!(kickoff_schema["properties"]
        .get("implementation_steps")
        .is_some());
    assert!(kickoff_schema["properties"]
        .get("parallel_packets")
        .is_some());
    assert!(kickoff_schema["properties"]
        .get("forbidden_paths")
        .is_some());
    assert!(kickoff_schema["properties"].get("proof_lanes").is_some());

    let kickoff = serde_json::json!({
        "schema_version": "1.0.0",
        "command": "jankurai kickoff",
        "generated_at": "2026-05-05T00:00:00Z",
        "repo": ".",
        "intent": "Add a README clarification",
        "agent": "generic",
        "changed_paths": [],
        "read_first": ["AGENTS.md", "agent/JANKURAI_STANDARD.md"],
        "route_decisions": [],
        "generated_zone_touches": [],
        "ownership_boundaries": [],
        "forbidden_paths": ["reference/", "target/"],
        "proof_lanes": ["fast", "audit"],
        "clarifying_questions": [{
            "id": "scope",
            "question": "Which exact files or directories are in scope?",
            "reason": "kickoff needs concrete changed paths before it can hand off bounded work for `Add a README clarification`",
            "suggested_paths": [],
            "blocking": true
        }],
        "implementation_steps": [{
            "order": 1,
            "title": "Read the kickoff sources",
            "files": ["AGENTS.md", "agent/JANKURAI_STANDARD.md", "docs/agent-native-standard.md", "docs/mission.md", "docs/moonshot.md", "README.md", "docs/artifact-contracts.md", "docs/testing.md", "agent/owner-map.json", "agent/test-map.json", "agent/generated-zones.toml", "agent/proof-lanes.toml"],
            "commands": [],
            "notes": "Start from the repo guardrails and policy maps before editing."
        }],
        "parallel_packets": [],
        "stop_conditions": ["stop before editing until the blocking clarifying questions are answered"],
        "expected_receipts": ["target/jankurai/kickoff.json", "target/jankurai/kickoff.md"],
        "next_commands": ["jankurai context-pack . --changed README.md --max-tokens 6000 --out target/jankurai/context-pack.json --md target/jankurai/context-pack.md"]
    });
    validation::validate_value(&repo, ArtifactSchema::Kickoff, &kickoff).unwrap();

    for (file, id) in [
        (
            "merge-witness.schema.json",
            "https://jankurai.dev/schemas/merge-witness.schema.json",
        ),
        (
            "score-diff.schema.json",
            "https://jankurai.dev/schemas/score-diff.schema.json",
        ),
        (
            "score-trend.schema.json",
            "https://jankurai.dev/schemas/score-trend.schema.json",
        ),
        (
            "rule-registry.schema.json",
            "https://jankurai.dev/schemas/rule-registry.schema.json",
        ),
        (
            "rule-verify.schema.json",
            "https://jankurai.dev/schemas/rule-verify.schema.json",
        ),
    ] {
        let schema: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(repo.join("schemas").join(file)).unwrap())
                .unwrap();
        assert_eq!(schema["$id"], id);
        assert!(schema["required"]
            .as_array()
            .unwrap()
            .iter()
            .any(|key| key == "schema_version"));
    }

    let repair_plan: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/repair-plan.schema.json")).unwrap(),
    )
    .unwrap();
    let repair_pr_draft: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/repair-pr-draft.schema.json")).unwrap(),
    )
    .unwrap();
    let optimization_report: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/optimization-report.schema.json")).unwrap(),
    )
    .unwrap();
    let exception_expiry_report: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/exception-expiry-report.schema.json")).unwrap(),
    )
    .unwrap();
    let repair_packet: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/repair-packet.schema.json")).unwrap(),
    )
    .unwrap();
    let repair_run: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/repair-run.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        repair_plan["$id"],
        "https://jankurai.dev/schemas/repair-plan.schema.json"
    );
    let rp_required = repair_plan["required"].as_array().unwrap();
    assert!(rp_required.iter().any(|value| value == "packets"));
    for key in [
        "plan_mode",
        "planned_edits",
        "planned_commands",
        "proof_lanes",
        "rollback_guidance",
        "human_approval_requirements",
    ] {
        assert!(rp_required.iter().any(|value| value == key));
    }
    assert_eq!(repair_plan["properties"]["plan_mode"]["const"], "dry-run");
    assert_eq!(
        repair_plan["properties"]["planned_edits"]["items"]["properties"]["operation"]["enum"],
        serde_json::json!([
            "modify",
            "regenerate",
            "review-only",
            "none",
            "append-text",
            "replace-exact",
            "create-file"
        ])
    );
    let planned_edit_props = repair_plan["properties"]["planned_edits"]["items"]["properties"]
        .as_object()
        .unwrap();
    for key in [
        "finding_fingerprint",
        "rule_id",
        "apply_strategy",
        "match_text",
        "replacement_text",
        "append_text",
        "create_text",
    ] {
        assert!(planned_edit_props.contains_key(key));
    }
    assert_eq!(
        repair_packet["$id"],
        "https://jankurai.dev/schemas/repair-packet.schema.json"
    );
    let packet_required = repair_packet["required"].as_array().unwrap();
    for key in ["repair_eligibility", "risk_level", "eligibility_reason"] {
        assert!(packet_required.iter().any(|value| value == key));
    }
    assert_eq!(
        repair_packet["properties"]["repair_eligibility"]["enum"],
        serde_json::json!([
            "auto-safe",
            "agent-assisted",
            "human-required",
            "never-auto"
        ])
    );
    assert_eq!(
        repair_run["$id"],
        "https://jankurai.dev/schemas/repair-run.schema.json"
    );
    let run_required = repair_run["required"].as_array().unwrap();
    for key in [
        "execution_mode",
        "auto_pr_status",
        "risk_summary",
        "blocked_packets",
        "applied_edits",
        "skipped_edits",
        "files_written",
        "proof_lanes",
    ] {
        assert!(run_required.iter().any(|value| value == key));
    }
    assert_eq!(
        repair_run["properties"]["status"]["enum"],
        serde_json::json!(["complete", "blocked", "failed"])
    );
    assert_eq!(
        repair_run["properties"]["execution_mode"]["enum"],
        serde_json::json!(["dry-run", "fixture-apply", "real-apply"])
    );
    assert_eq!(
        repair_run["properties"]["auto_pr_status"]["enum"],
        serde_json::json!([
            "not-requested",
            "eligible-dry-run-only",
            "blocked",
            "prepared",
            "created"
        ])
    );
    assert!(repair_run["properties"].get("auto_pr_draft").is_some());
    assert!(repair_run["properties"].get("git_mutation").is_some());
    assert!(repair_run["properties"].get("github_pr").is_some());
    let auto_pr_draft_props = repair_run["properties"]["auto_pr_draft"]["properties"]
        .as_object()
        .unwrap();
    for key in [
        "status",
        "branch_name",
        "commit_title",
        "pr_title",
        "planned_changed_paths",
        "proof_lanes",
        "artifact_links",
        "git_mutation_allowed",
        "github_mutation_allowed",
    ] {
        assert!(auto_pr_draft_props.contains_key(key));
    }
    let git_mutation_props = repair_run["properties"]["git_mutation"]["properties"]
        .as_object()
        .unwrap();
    for key in [
        "status",
        "base_branch",
        "head_branch",
        "base_sha",
        "head_sha",
        "commit_title",
        "files_committed",
        "rollback_command",
        "remote",
        "pushed",
    ] {
        assert!(git_mutation_props.contains_key(key));
    }
    let github_pr_props = repair_run["properties"]["github_pr"]["properties"]
        .as_object()
        .unwrap();
    for key in [
        "status",
        "draft",
        "remote",
        "base_branch",
        "head_branch",
        "command",
    ] {
        assert!(github_pr_props.contains_key(key));
    }
    assert!(repair_run["properties"]
        .get("proof_evidence_index")
        .is_some());

    assert_eq!(
        optimization_report["$id"],
        "https://jankurai.dev/schemas/optimization-report.schema.json"
    );
    let opt_required = optimization_report["required"].as_array().unwrap();
    for key in [
        "mode",
        "context_size_before_bytes",
        "context_size_after_bytes",
        "estimated_tokens_before",
        "estimated_tokens_after",
        "context_files",
        "benchmark_summary",
        "findings",
        "proof_requirements",
    ] {
        assert!(opt_required.iter().any(|value| value == key));
    }
    assert_eq!(
        optimization_report["properties"]["mode"]["enum"],
        serde_json::json!(["all", "token", "performance", "dependency", "dead-code"])
    );
    assert!(optimization_report["properties"]
        .get("context_files")
        .is_some());
    assert!(optimization_report["properties"]
        .get("benchmark_summary")
        .is_some());
    assert!(optimization_report["properties"].get("findings").is_some());

    assert_eq!(
        exception_expiry_report["$id"],
        "https://jankurai.dev/schemas/exception-expiry-report.schema.json"
    );
    let expiry_required = exception_expiry_report["required"].as_array().unwrap();
    for key in [
        "exception_root",
        "warning_days",
        "total_exceptions",
        "expired_count",
        "expiring_soon_count",
        "invalid_count",
        "exceptions",
        "proof_requirements",
    ] {
        assert!(expiry_required.iter().any(|value| value == key));
    }
    assert_eq!(
        exception_expiry_report["properties"]["status"]["enum"],
        serde_json::json!(["complete", "blocked", "failed"])
    );
    let expiry_item_props = exception_expiry_report["properties"]["exceptions"]["items"]
        ["properties"]
        .as_object()
        .unwrap();
    for key in [
        "path",
        "code",
        "owner",
        "reason",
        "expires",
        "migration_plan",
        "proof_lane",
        "status",
        "repair_options",
        "notes",
    ] {
        assert!(expiry_item_props.contains_key(key));
    }

    assert_eq!(
        repair_pr_draft["$id"],
        "https://jankurai.dev/schemas/repair-pr-draft.schema.json"
    );
    let draft_required = repair_pr_draft["required"].as_array().unwrap();
    for key in [
        "source_plan",
        "status",
        "execution_mode",
        "branch_name",
        "commit_title",
        "pr_title",
        "pr_body",
        "planned_changed_paths",
        "eligible_packets",
        "blocked_packets",
        "proof_lanes",
        "artifact_links",
        "residual_risk",
        "safety_notes",
        "git_mutation_allowed",
        "github_mutation_allowed",
    ] {
        assert!(draft_required.iter().any(|value| value == key));
    }
    assert_eq!(
        repair_pr_draft["properties"]["status"]["enum"],
        serde_json::json!(["draft-only", "blocked", "failed"])
    );
    assert_eq!(
        repair_pr_draft["properties"]["execution_mode"]["enum"],
        serde_json::json!(["dry-run"])
    );
    assert!(repair_pr_draft["properties"]
        .get("eligible_packets")
        .is_some());
    assert!(repair_pr_draft["properties"]
        .get("blocked_packets")
        .is_some());

    let boundaries: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/boundaries.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        boundaries["$id"],
        "https://jankurai.dev/schemas/boundaries.schema.json"
    );
    let b_required = boundaries["required"].as_array().unwrap();
    assert!(b_required.iter().any(|value| value == "stack"));
    assert!(b_required.iter().any(|value| value == "queues"));
    assert!(boundaries["properties"]
        .get("audited_runtime_boundary")
        .is_some());
    let boundary_evidence: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/boundary-evidence.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        boundary_evidence["$id"],
        "https://jankurai.dev/schemas/boundary-evidence.schema.json"
    );
    let boundary_evidence_fixture = serde_json::json!({
        "boundary_id": "runtime-payload",
        "classification": "audited-runtime-payload",
        "runtime_language": "python",
        "paths": ["runtime_payload/python/**/*.py"],
        "files": [
            {
                "path": "runtime_payload/python/payload.py",
                "sha256": "sha256:0000000000000000000000000000000000000000000000000000000000000000"
            }
        ],
        "checks": [
            { "id": "manifest-coverage", "status": "passed" }
        ],
        "summary": { "passed": true, "failed_count": 0 }
    });
    validation::validate_value(
        &repo,
        ArtifactSchema::BoundaryEvidence,
        &boundary_evidence_fixture,
    )
    .unwrap();

    let ux_policy: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/ux-qa-policy.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        ux_policy["$id"],
        "https://jankurai.dev/schemas/ux-qa-policy.schema.json"
    );
    assert!(ux_policy["properties"].get("artifactRoot").is_some());
    assert!(ux_policy["properties"].get("outputRoot").is_some());

    let ux_report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(repo.join("schemas/ux-qa.schema.json")).unwrap())
            .unwrap();
    assert_eq!(
        ux_report["$id"],
        "https://jankurai.dev/schemas/ux-qa.schema.json"
    );
    let ur_required = ux_report["required"].as_array().unwrap();
    assert!(ur_required.iter().any(|value| value == "reports"));
    assert!(
        ux_report["$defs"]["uxQaReport"]["properties"]["schemaVersion"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "1.2.0")
    );
    assert!(
        ux_report["$defs"]["uxQaReport"]["properties"]["schemaVersion"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "1.3.0")
    );
    assert!(
        ux_report["$defs"]["uxQaReport"]["properties"]["schemaVersion"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .any(|value| value == "1.4.0")
    );
    assert!(ux_report["$defs"].get("uxQaAccessibilitySummary").is_some());
    assert!(ux_report["$defs"].get("uxQaArtifactCoverage").is_some());
    assert!(ux_report["$defs"]
        .get("uxQaVisualBaselineSummary")
        .is_some());
    assert!(ux_report["$defs"]["uxQaArtifact"]["properties"]
        .get("sha256")
        .is_some());

    let tool_adoption_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/tool-adoption.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        tool_adoption_schema["$id"],
        "https://jankurai.dev/schemas/tool-adoption.schema.json"
    );
    assert!(tool_adoption_schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .any(|value| value == "tools"));
    let tool_fixture = serde_json::json!({
        "schema_version": "1.0.0",
        "tools": [
            { "id": "audit-ci", "mode": "auto" },
            { "id": "security", "mode": "required" }
        ]
    });
    validation::validate_value(&repo, ArtifactSchema::ToolAdoption, &tool_fixture).unwrap();

    let repo_score: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/repo-score.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        repo_score["$id"],
        "https://jankurai.dev/schemas/repo-score.schema.json"
    );
    let rs_required = repo_score["required"].as_array().unwrap();
    for key in [
        "paper_edition",
        "target_stack_id",
        "target_stack",
        "repo",
        "scope",
        "caps_applied",
        "hard_rules",
        "profile_structure",
        "decision",
        "git",
        "policy",
        "tool_adoption",
    ] {
        assert!(
            rs_required.iter().any(|value| value == key),
            "repo-score schema must require `{key}` for audit contract parity"
        );
    }
    assert_eq!(
        repo_score["properties"]["decision"]["$ref"],
        "#/$defs/reportDecision"
    );
    assert!(repo_score["$defs"].get("dimensionResult").is_some());
    assert!(repo_score["$defs"].get("scope").is_some());
    assert!(repo_score["properties"].get("ux_qa").is_some());
    assert!(repo_score["properties"].get("profile_structure").is_some());
    assert_eq!(
        repo_score["properties"]["profile_structure"]["$ref"],
        "#/$defs/profileStructureReadiness"
    );
    assert!(repo_score["$defs"].get("profileStructureCell").is_some());
    assert!(repo_score["$defs"]
        .get("profileStructureReadiness")
        .is_some());
    assert_eq!(
        repo_score["properties"]["ux_qa"]["$ref"],
        "#/$defs/uxQaReadiness"
    );
    assert!(repo_score["properties"].get("tool_adoption").is_some());
    assert_eq!(
        repo_score["properties"]["tool_adoption"]["$ref"],
        "#/$defs/toolAdoptionReadiness"
    );
    let ux_ready = &repo_score["$defs"]["uxQaReadiness"];
    assert!(ux_ready["properties"].get("artifact").is_some());
    let ux_art = &repo_score["$defs"]["uxQaReportArtifactSummary"];
    assert!(ux_art["properties"]
        .get("artifact_counts_by_kind")
        .is_some());
    assert!(ux_art["properties"]
        .get("accessibility_violation_total")
        .is_some());
    assert!(ux_art["properties"]
        .get("artifact_fingerprint_count")
        .is_some());
    assert!(ux_art["properties"]
        .get("visual_baseline_missing")
        .is_some());
    assert!(ux_art["properties"]
        .get("visual_baseline_changed")
        .is_some());
    assert!(ux_art["properties"].get("visual_baseline_review").is_some());
    assert!(ux_art["properties"].get("visual_baseline_block").is_some());
    let tool_ready = &repo_score["$defs"]["toolAdoptionReadiness"];
    assert!(tool_ready["properties"].get("items").is_some());
    assert!(tool_ready["properties"].get("missing").is_some());
    assert_eq!(
        repo_score["$defs"]["toolAdoptionItem"]["properties"]["status"]["enum"],
        serde_json::json!([
            "not_applicable",
            "missing",
            "configured",
            "ci_evidence",
            "artifact_verified"
        ])
    );
    assert!(repo_score["properties"].get("security_evidence").is_some());
    assert_eq!(
        repo_score["properties"]["security_evidence"]["$ref"],
        "#/$defs/securityEvidenceReadiness"
    );
    let sec_ready = &repo_score["$defs"]["securityEvidenceReadiness"];
    assert!(sec_ready["properties"].get("artifact").is_some());
    assert!(repo_score["properties"].get("boundaries").is_some());
    assert_eq!(
        repo_score["properties"]["boundaries"]["$ref"],
        "#/$defs/boundariesReadiness"
    );
    let b_ready = &repo_score["$defs"]["boundariesReadiness"];
    assert!(b_ready["properties"].get("artifact").is_some());
    assert!(b_ready["properties"].get("reclassifications").is_some());
    assert!(repo_score["$defs"]
        .get("boundaryReclassification")
        .is_some());
}

#[test]
fn mobile_tool_adoption_entries_validate() {
    // Per mobile_app_support_plan.md §6.6 E3 + §8: load agent/tool-adoption.toml,
    // validate against the schema, assert each of the seven §8 mobile entries is
    // present (by `id`) and that each entry's `mode` is a valid enum value
    // (`auto | required | advisory | disabled`). Do NOT pin specific mode values
    // — §13 anticipates advisory→required promotions in follow-up PRs.
    let repo = repo_root();
    let toml_text = fs::read_to_string(repo.join("agent/tool-adoption.toml")).unwrap();
    let validated = jankurai::validation::validate_tool_adoption_toml_text(&repo, &toml_text)
        .expect("agent/tool-adoption.toml must validate against tool-adoption.schema.json");

    let tools = validated["tools"]
        .as_array()
        .expect("validated tool-adoption.toml must expose a `tools` array");

    let valid_modes = ["auto", "required", "advisory", "disabled"];
    let mobile_ids = [
        "maestro",
        "detox",
        "eas-build",
        "ios-privacy-manifest",
        "android-manifest-audit",
        "mobile-bundle-size",
        "expo-doctor",
    ];

    for expected_id in mobile_ids {
        let entry = tools
            .iter()
            .find(|t| t.get("id").and_then(|v| v.as_str()) == Some(expected_id))
            .unwrap_or_else(|| {
                panic!(
                    "agent/tool-adoption.toml must contain a [[tools]] entry with id = \"{expected_id}\" (mobile_app_support_plan.md §8)"
                )
            });
        let mode = entry
            .get("mode")
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| {
                panic!("tool-adoption entry `{expected_id}` must have a string `mode` field")
            });
        assert!(
            valid_modes.contains(&mode),
            "tool-adoption entry `{expected_id}` has mode `{mode}` which is not in the schema enum {valid_modes:?} (schemas/tool-adoption.schema.json:20)"
        );
    }
}

#[test]
fn vibe_coverage_schemas_parse_and_source_validates() {
    let repo = repo_root();
    let source_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/vibe-coverage-source.schema.json")).unwrap(),
    )
    .unwrap();
    let report_schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/vibe-coverage-report.schema.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(
        source_schema["$id"],
        "https://jankurai.dev/schemas/vibe-coverage-source.schema.json"
    );
    assert_eq!(
        report_schema["$id"],
        "https://jankurai.dev/schemas/vibe-coverage-report.schema.json"
    );
    assert_eq!(
        report_schema["properties"]["issues"]["items"]["$ref"],
        "vibe-coverage-source.schema.json#/$defs/issue"
    );
    assert_eq!(
        source_schema["properties"]["schema_version"]["const"],
        "1.10.0"
    );
    let issue_required = source_schema["$defs"]["issue"]["required"]
        .as_array()
        .unwrap();
    for key in [
        "canonical_group",
        "source_issue_kind",
        "detector_status",
        "evidence_status",
        "reviewed",
    ] {
        assert!(
            issue_required.iter().any(|value| value == key),
            "vibe coverage source issue must require `{key}`"
        );
    }
    for key in [
        "canonical_group_counts",
        "detector_status_counts",
        "evidence_status_counts",
    ] {
        assert!(
            report_schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .any(|value| value == key),
            "vibe coverage report must require `{key}`"
        );
    }

    let source = fs::read_to_string(repo.join("agent/vibe-coverage.toml")).unwrap();
    let value = validation::validate_vibe_coverage_source_toml_text(&repo, &source).unwrap();
    validation::validate_value(&repo, ArtifactSchema::VibeCoverageSource, &value).unwrap();
}

#[test]
fn repair_run_schema_requires_execution_mode() {
    let repo = repo_root();
    let mut run: serde_json::Value = serde_json::json!({
        "schema_version": "1.0.0",
        "repo": ".",
        "plan": "plan.json",
        "generated_at": "0",
        "status": "complete",
        "dry_run": true,
        "auto_pr_requested": false,
        "auto_pr_status": "not-requested",
        "max_risk": "medium",
        "planned_packets": 0,
        "risk_summary": {"low": 0, "medium": 0, "high": 0, "critical": 0},
        "blocked_packets": [],
        "applied_edits": [],
        "skipped_edits": [],
        "files_written": [],
        "proof_lanes": [],
        "notes": []
    });
    run.as_object_mut().unwrap().remove("execution_mode");

    let error = jankurai::validation::validate_value(&repo, ArtifactSchema::RepairRun, &run)
        .expect_err("missing execution_mode should fail validation");
    let message = error.to_string();
    assert!(
        message.contains("execution_mode"),
        "expected execution_mode validation failure, got {message}"
    );
}

#[test]
fn repair_run_examples_validate_across_execution_modes() {
    let repo = repo_root();

    let base_run = || {
        serde_json::json!({
            "schema_version": "1.0.0",
            "repo": ".",
            "plan": "plan.json",
            "generated_at": "0",
            "status": "complete",
            "execution_mode": "dry-run",
            "dry_run": true,
            "auto_pr_requested": false,
            "auto_pr_status": "not-requested",
            "max_risk": "medium",
            "planned_packets": 1,
            "risk_summary": {"low": 1, "medium": 0, "high": 0, "critical": 0},
            "blocked_packets": [],
            "applied_edits": [],
            "skipped_edits": [],
            "files_written": [],
            "proof_lanes": ["audit"],
            "notes": ["fixture receipt"]
        })
    };

    let dry_run = base_run();
    validation::validate_value(&repo, ArtifactSchema::RepairRun, &dry_run).unwrap();

    let mut fixture_apply = base_run();
    fixture_apply["execution_mode"] = serde_json::json!("fixture-apply");
    fixture_apply["dry_run"] = serde_json::json!(false);
    fixture_apply["proof_evidence_index"] =
        serde_json::json!("target/jankurai/p13-fixture-evidence-index.json");
    fixture_apply["applied_edits"] = serde_json::json!([{
        "finding_fingerprint": "sha256:fixture",
        "path": "docs/notes.md",
        "apply_strategy": "append-text",
        "before_sha256": "sha256:before",
        "after_sha256": "sha256:after",
        "status": "applied"
    }]);
    fixture_apply["files_written"] = serde_json::json!(["docs/notes.md"]);
    validation::validate_value(&repo, ArtifactSchema::RepairRun, &fixture_apply).unwrap();

    let mut real_apply = base_run();
    real_apply["execution_mode"] = serde_json::json!("real-apply");
    real_apply["dry_run"] = serde_json::json!(false);
    real_apply["proof_evidence_index"] =
        serde_json::json!("target/jankurai/p13-real-evidence-index.json");
    real_apply["applied_edits"] = serde_json::json!([{
        "finding_fingerprint": "sha256:real",
        "path": "docs/notes.md",
        "apply_strategy": "append-text",
        "before_sha256": "sha256:before",
        "after_sha256": "sha256:after",
        "status": "applied"
    }]);
    real_apply["files_written"] = serde_json::json!(["docs/notes.md"]);
    validation::validate_value(&repo, ArtifactSchema::RepairRun, &real_apply).unwrap();

    let mut real_apply_git = real_apply.clone();
    real_apply_git["git_mutation"] = serde_json::json!({
        "status": "committed",
        "base_branch": "main",
        "head_branch": "jankurai/repair/abc123",
        "base_sha": "abc123",
        "head_sha": "def456",
        "commit_sha": "def456",
        "commit_title": "Repair docs",
        "files_committed": ["docs/notes.md"],
        "rollback_command": "git -C . reset --hard abc123",
        "remote": "origin",
        "pushed": true
    });
    validation::validate_value(&repo, ArtifactSchema::RepairRun, &real_apply_git).unwrap();

    let mut real_apply_github = real_apply_git.clone();
    real_apply_github["auto_pr_requested"] = serde_json::json!(true);
    real_apply_github["auto_pr_status"] = serde_json::json!("created");
    real_apply_github["github_pr"] = serde_json::json!({
        "status": "created",
        "draft": true,
        "url": "https://example.test/pr/42",
        "remote": "origin",
        "base_branch": "main",
        "head_branch": "jankurai/repair/abc123",
        "command": ["gh", "pr", "create", "--draft"]
    });
    validation::validate_value(&repo, ArtifactSchema::RepairRun, &real_apply_github).unwrap();
}

#[test]
fn update_plan_and_receipt_schemas_expose_optional_version_fields() {
    let repo = repo_root();
    let update_plan: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/update-plan.schema.json")).unwrap(),
    )
    .unwrap();
    let update_receipt: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/update-receipt.schema.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(
        update_plan["$id"],
        "https://jankurai.dev/schemas/update-plan.schema.json"
    );
    assert_eq!(
        update_receipt["$id"],
        "https://jankurai.dev/schemas/update-receipt.schema.json"
    );

    let plan_required = update_plan["required"].as_array().unwrap();
    assert!(
        !plan_required.iter().any(|key| key == "latest_version"),
        "update plan must keep latest_version optional"
    );
    for key in ["latest_version", "warnings", "actions", "artifacts"] {
        assert!(
            update_plan["properties"].get(key).is_some(),
            "update plan schema must expose optional `{key}`"
        );
    }
    for key in [
        "resolved_source",
        "reexec_command",
        "post_upgrade_score_command",
        "post_upgrade_score_mode",
        "post_upgrade_score_json",
        "post_upgrade_score_md",
    ] {
        assert!(
            update_plan["properties"].get(key).is_some(),
            "update plan schema must expose optional `{key}`"
        );
    }

    let receipt_required = update_receipt["required"].as_array().unwrap();
    assert!(
        !receipt_required.iter().any(|key| key == "latest_version"),
        "update receipt must keep latest_version optional"
    );
    for key in [
        "latest_version",
        "actions",
        "commands_run",
        "next_command",
        "residual_risk",
        "artifacts",
        "resolved_source",
        "reexec_command",
        "post_upgrade_score_command",
        "post_upgrade_score_mode",
        "post_upgrade_score_json",
        "post_upgrade_score_md",
    ] {
        assert!(
            update_receipt["properties"].get(key).is_some(),
            "update receipt schema must expose optional `{key}`"
        );
    }

    let plan = serde_json::json!({
        "schema_version": "1.0.0",
        "command": "jankurai update",
        "status": "outdated",
        "generated_at": "2026-05-06T00:00:00Z",
        "repo_root": repo.display().to_string(),
        "current_version": env!("CARGO_PKG_VERSION"),
        "latest_version": "0.8.12",
        "standard_version": STANDARD_VERSION,
        "auditor_version": AUDITOR_VERSION,
        "schema_contract_version": SCHEMA_VERSION,
        "paper_edition": PAPER_EDITION,
        "target_stack_id": TARGET_STACK_ID,
        "update_channel": "stable",
        "source": "auto",
        "offline": true,
        "client_start": false,
        "self_update_requested": true,
        "self_update_available": true,
        "install_state": "installed",
        "install_manifest_path": "agent/jankurai-install.toml",
        "state_path": "target/jankurai/update/state.json",
        "plan_path": "target/jankurai/update/update-plan.json",
        "md_path": "target/jankurai/update/update-plan.md",
        "resolved_source": {
            "requested_source": "auto",
            "resolved_source": "local",
            "source_url": "https://example.test/jankurai.git",
            "latest_version": "0.8.12",
            "install_command": [
                "cargo",
                "install",
                "--path",
                "crates/jankurai",
                "--locked",
                "--force"
            ],
            "install_root": ".",
            "reason": "local checkout is newer"
        },
        "reexec_command": "cargo run -p jankurai -- update . --offline",
        "post_upgrade_score_command": "cargo run -p jankurai -- score . --json agent/repo-score.json --md agent/repo-score.md",
        "post_upgrade_score_mode": "standard",
        "post_upgrade_score_json": "agent/repo-score.json",
        "post_upgrade_score_md": "agent/repo-score.md",
        "warnings": ["manual review queued"],
        "actions": [{
            "path": "agent/jankurai-install.toml",
            "action": "update",
            "reason": "refresh version pins",
            "current_hash": "sha256:current",
            "desired_hash": "sha256:desired",
            "merge_policy": "keep-existing"
        }],
        "artifacts": [
            "target/jankurai/update/update-plan.json",
            "target/jankurai/update/update-plan.md",
            "target/jankurai/update/state.json"
        ]
    });
    validation::validate_value(&repo, ArtifactSchema::UpdatePlan, &plan).unwrap();

    let receipt = serde_json::json!({
        "schema_version": "1.1.0",
        "command": "jankurai update",
        "created_at": "2026-05-06T00:00:00Z",
        "repo_root": repo.display().to_string(),
        "current_version": env!("CARGO_PKG_VERSION"),
        "latest_version": "0.8.12",
        "update_channel": "stable",
        "source": "auto",
        "self_update_requested": true,
        "self_update_applied": false,
        "repo_update_applied": true,
        "resolved_source": {
            "requested_source": "auto",
            "resolved_source": "local",
            "source_url": "https://example.test/jankurai.git",
            "latest_version": "0.8.12",
            "install_command": [
                "cargo",
                "install",
                "--path",
                "crates/jankurai",
                "--locked",
                "--force"
            ],
            "install_root": ".",
            "reason": "local checkout is newer"
        },
        "reexec_command": "cargo run -p jankurai -- update . --offline",
        "post_upgrade_score_command": "cargo run -p jankurai -- score . --json agent/repo-score.json --md agent/repo-score.md",
        "post_upgrade_score_mode": "standard",
        "post_upgrade_score_json": "agent/repo-score.json",
        "post_upgrade_score_md": "agent/repo-score.md",
        "actions": [{
            "path": "agent/jankurai-install.toml",
            "action": "update",
            "reason": "refresh version pins",
            "current_hash": "sha256:current",
            "desired_hash": "sha256:desired",
            "merge_policy": "keep-existing"
        }],
        "commands_run": ["cargo install --path crates/jankurai --locked --force"],
        "next_command": "cargo install --path crates/jankurai --locked --force",
        "residual_risk": ["local checkout still needs a follow-up refresh"],
        "artifacts": [
            "target/jankurai/update/update-plan.json",
            "target/jankurai/update/update-plan.md",
            "target/jankurai/update/state.json"
        ]
    });
    validation::validate_value(&repo, ArtifactSchema::UpdateReceipt, &receipt).unwrap();
}

#[test]
fn agent_control_plane_schemas_parse_and_repo_fixtures_validate() {
    let repo = repo_root();
    for (path, load) in [
        (
            "schemas/owner-map.schema.json",
            "https://jankurai.dev/schemas/owner-map.schema.json",
        ),
        (
            "schemas/test-map.schema.json",
            "https://jankurai.dev/schemas/test-map.schema.json",
        ),
        (
            "schemas/generated-zones.schema.json",
            "https://jankurai.dev/schemas/generated-zones.schema.json",
        ),
        (
            "schemas/proof-lanes.schema.json",
            "https://jankurai.dev/schemas/proof-lanes.schema.json",
        ),
        (
            "schemas/standard-version.schema.json",
            "https://jankurai.dev/schemas/standard-version.schema.json",
        ),
        (
            "schemas/audit-policy.schema.json",
            "https://jankurai.dev/schemas/audit-policy.schema.json",
        ),
        (
            "schemas/finding.schema.json",
            "https://jankurai.dev/schemas/finding.schema.json",
        ),
        (
            "schemas/repair-queue.schema.json",
            "https://jankurai.dev/schemas/repair-queue.schema.json",
        ),
    ] {
        let v: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(repo.join(path)).unwrap()).unwrap();
        assert_eq!(v["$id"], load);
    }

    let owner = fs::read_to_string(repo.join("agent/owner-map.json")).unwrap();
    jankurai::validation::validate_owner_map_json_text(&repo, &owner).unwrap();
    let tests = fs::read_to_string(repo.join("agent/test-map.json")).unwrap();
    jankurai::validation::validate_test_map_json_text(&repo, &tests).unwrap();
    let zones = fs::read_to_string(repo.join("agent/generated-zones.toml")).unwrap();
    jankurai::validation::validate_generated_zones_toml_text(&repo, &zones).unwrap();
    let lanes = fs::read_to_string(repo.join("agent/proof-lanes.toml")).unwrap();
    jankurai::validation::validate_proof_lanes_toml_text(&repo, &lanes).unwrap();
    let lanes_json: toml::Value = toml::from_str(&lanes).unwrap();
    let first_lane = lanes_json["lane"].as_array().unwrap().first().unwrap();
    assert!(first_lane.get("command_id").is_some());
    assert!(first_lane.get("kind").is_some());
    assert!(first_lane.get("cost").is_some());
    assert!(first_lane.get("rules_covered").is_some());
    assert!(first_lane.get("required_artifacts").is_some());
    let standard = fs::read_to_string(repo.join("agent/standard-version.toml")).unwrap();
    jankurai::validation::validate_standard_version_toml_text(&repo, &standard).unwrap();
    let audit = fs::read_to_string(repo.join("agent/audit-policy.toml")).unwrap();
    jankurai::validation::validate_audit_policy_toml_text(&repo, &audit).unwrap();
}

#[test]
fn migration_prompt_verification_schema_validates() {
    let repo = repo_root();
    let value = serde_json::json!({
        "schema_version": "1.0.0",
        "command": "jankurai migrate verify-prompt",
        "status": "complete",
        "decision": "pass",
        "repo": ".",
        "document": "prompt.md",
        "claims_total": 1,
        "claims_verified": 1,
        "claims_invalid": 0,
        "claims_review": 0,
        "claims": [{
            "claim_type": "path-line",
            "claim": "src/lib.rs:1",
            "decision": "verified",
            "evidence": ["src/lib.rs:1"],
            "note": "ok"
        }]
    });
    validation::validate_value(&repo, ArtifactSchema::MigrationPromptVerification, &value).unwrap();
}

#[test]
fn migration_slice_risk_schema_validates() {
    let repo = repo_root();
    let value = serde_json::json!({
        "schema_version": "1.0.0",
        "command": "jankurai migrate slice-risk",
        "status": "complete",
        "decision": "block",
        "repo": ".",
        "plan": "plan.json",
        "slice_id": "demo",
        "slice_status": "candidate",
        "risk_level": "high",
        "check_env": true,
        "signals_total": 1,
        "critical_signals": 1,
        "high_signals": 0,
        "medium_signals": 0,
        "low_signals": 0,
        "env_checks": [{
            "name": "MODEL_HMAC_KEY",
            "present": false
        }],
        "signals": [{
            "kind": "torch-load-without-weights-only",
            "severity": "critical",
            "decision": "block",
            "evidence": ["src/model.py:10"],
            "recommendation": "add explicit weights_only=True",
            "path": "src/model.py",
            "line": 10
        }],
        "recommendations": ["add shadow/equivalence gate before cutover"]
    });
    validation::validate_value(&repo, ArtifactSchema::MigrationSliceRisk, &value).unwrap();
}

// -----------------------------------------------------------------------------
// Mobile / Epic 2 schema validation tests (jk-9vn.6)
//
// The schemas under test here (mobile-permissions, bundle-size-baseline,
// mobile-allowlist) use JSON Schema 2020-12 keywords that the crate's internal
// validator (`crate::validation`) does not yet recognise: `format`, `if`,
// `then`, and `not`. Wiring them through `ArtifactSchema` would require
// extending the production validator, which is outside the scope of this
// integration-test bead.
//
// Instead, this module ships a focused, test-only mini-validator
// (`mini_validate`) that implements just enough JSON Schema 2020-12 to exercise
// the constructs these three schemas use. It is intentionally NOT a general
// JSON Schema engine; do not reuse it for production validation.
// -----------------------------------------------------------------------------

mod mobile_schemas {
    use serde_json::Value;

    /// Validate `instance` against the given JSON Schema 2020-12 `schema`,
    /// returning `Ok(())` on success or `Err(message)` on the first failure.
    ///
    /// Supports the keywords used by mobile-permissions, bundle-size-baseline,
    /// and mobile-allowlist: type (object/array/string/integer/boolean),
    /// required, properties, additionalProperties: false, enum, minimum,
    /// format (date, date-time), allOf, if/then, not { pattern }.
    pub fn mini_validate(schema: &Value, instance: &Value) -> Result<(), String> {
        validate_node(schema, instance, "$")
    }

    fn validate_node(schema: &Value, instance: &Value, path: &str) -> Result<(), String> {
        if let Some(constant) = schema.get("const") {
            if instance != constant {
                return Err(format!(
                    "{path}: expected constant {constant}, found {instance}"
                ));
            }
        }
        if let Some(enum_values) = schema.get("enum").and_then(Value::as_array) {
            if !enum_values.iter().any(|candidate| candidate == instance) {
                return Err(format!(
                    "{path}: value {instance} is not in enum {enum_values:?}"
                ));
            }
        }
        if let Some(ty) = schema.get("type").and_then(Value::as_str) {
            match ty {
                "object" => validate_object(schema, instance, path)?,
                "array" => validate_array(schema, instance, path)?,
                "string" => {
                    let text = instance
                        .as_str()
                        .ok_or_else(|| format!("{path}: expected string, found {instance}"))?;
                    if let Some(format) = schema.get("format").and_then(Value::as_str) {
                        validate_format(text, format, path)?;
                    }
                    if let Some(not_schema) = schema.get("not") {
                        if validate_node(not_schema, instance, path).is_ok() {
                            return Err(format!("{path}: value {instance} matched `not` branch"));
                        }
                    }
                }
                "integer" => {
                    if !is_integer(instance) {
                        return Err(format!("{path}: expected integer, found {instance}"));
                    }
                    if let Some(min) = schema.get("minimum").and_then(Value::as_f64) {
                        let v = instance.as_f64().unwrap_or(0.0);
                        if v < min {
                            return Err(format!("{path}: value {v} below minimum {min}"));
                        }
                    }
                }
                "boolean" if !instance.is_boolean() => {
                    return Err(format!("{path}: expected boolean, found {instance}"));
                }
                _ => {}
            }
        } else if schema.get("properties").is_some() || schema.get("required").is_some() {
            // Some sub-schemas in `if`/`then` omit `type` but still constrain
            // object shape via `properties`/`required`.
            validate_object(schema, instance, path)?;
        }

        if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
            let text = instance
                .as_str()
                .ok_or_else(|| format!("{path}: expected string for pattern check"))?;
            let regex = regex::Regex::new(pattern)
                .map_err(|e| format!("{path}: bad pattern `{pattern}`: {e}"))?;
            if !regex.is_match(text) {
                return Err(format!(
                    "{path}: value `{text}` does not match pattern `{pattern}`"
                ));
            }
        }

        if let Some(not_schema) = schema.get("not") {
            if validate_node(not_schema, instance, path).is_ok() {
                return Err(format!("{path}: value matched `not` branch"));
            }
        }

        if let Some(all_of) = schema.get("allOf").and_then(Value::as_array) {
            for (idx, branch) in all_of.iter().enumerate() {
                validate_node(branch, instance, &format!("{path}/allOf[{idx}]"))?;
            }
        }

        if let Some(if_schema) = schema.get("if") {
            if validate_node(if_schema, instance, &format!("{path}/if")).is_ok() {
                if let Some(then_schema) = schema.get("then") {
                    validate_node(then_schema, instance, &format!("{path}/then"))?;
                }
            } else if let Some(else_schema) = schema.get("else") {
                validate_node(else_schema, instance, &format!("{path}/else"))?;
            }
        }

        Ok(())
    }

    fn validate_object(schema: &Value, instance: &Value, path: &str) -> Result<(), String> {
        let object = instance
            .as_object()
            .ok_or_else(|| format!("{path}: expected object, found {instance}"))?;

        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for key in required.iter().filter_map(Value::as_str) {
                if !object.contains_key(key) {
                    return Err(format!("{path}: missing required property `{key}`"));
                }
            }
        }

        let mut defined = Vec::new();
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (key, prop_schema) in properties {
                defined.push(key.clone());
                if let Some(value) = object.get(key) {
                    validate_node(prop_schema, value, &format!("{path}/{key}"))?;
                }
            }
        }

        if let Some(Value::Bool(false)) = schema.get("additionalProperties") {
            for key in object.keys() {
                if !defined.iter().any(|d| d == key) {
                    return Err(format!(
                        "{path}: additional property `{key}` is not allowed"
                    ));
                }
            }
        }

        Ok(())
    }

    fn validate_array(schema: &Value, instance: &Value, path: &str) -> Result<(), String> {
        let items = instance
            .as_array()
            .ok_or_else(|| format!("{path}: expected array, found {instance}"))?;
        if let Some(item_schema) = schema.get("items") {
            for (idx, item) in items.iter().enumerate() {
                validate_node(item_schema, item, &format!("{path}[{idx}]"))?;
            }
        }
        Ok(())
    }

    fn validate_format(text: &str, format: &str, path: &str) -> Result<(), String> {
        match format {
            "date" => chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
                .map(|_| ())
                .map_err(|e| format!("{path}: `{text}` is not a valid date: {e}")),
            "date-time" => chrono::DateTime::parse_from_rfc3339(text)
                .map(|_| ())
                .map_err(|e| format!("{path}: `{text}` is not a valid date-time: {e}")),
            _ => Ok(()),
        }
    }

    fn is_integer(value: &Value) -> bool {
        value.as_i64().is_some()
    }
}

#[test]
fn mobile_permissions_schema_parses_and_fixture_validates() {
    use mobile_schemas::mini_validate;

    let repo = repo_root();
    let schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/mobile-permissions.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema["$id"],
        "https://jankurai.dev/schemas/mobile-permissions.schema.json"
    );
    assert_eq!(schema["additionalProperties"], serde_json::json!(false));
    assert_eq!(
        schema["properties"]["permission"]["items"]["additionalProperties"],
        serde_json::json!(false)
    );
    assert_eq!(
        schema["properties"]["permission"]["items"]["properties"]["platform"]["enum"],
        serde_json::json!(["ios", "android", "expo"])
    );
    assert_eq!(
        schema["properties"]["permission"]["items"]["properties"]["expires"]["format"],
        "date"
    );

    // Synthetic well-formed fixture validates.
    let ok = serde_json::json!({
        "schema_version": "1.0.0",
        "permission": [{
            "platform": "ios",
            "key": "NSCameraUsageDescription",
            "owner": "@neverhuman",
            "reason": "QR code scanning for onboarding",
            "proof_path": "docs/proof/ios-camera.md",
            "expires": "2026-12-31"
        }]
    });
    mini_validate(&schema, &ok).expect("well-formed mobile-permissions fixture must validate");

    // Negative: each of the 6 required per-entry fields missing.
    for field in [
        "platform",
        "key",
        "owner",
        "reason",
        "proof_path",
        "expires",
    ] {
        let mut bad = ok.clone();
        bad["permission"][0].as_object_mut().unwrap().remove(field);
        let err = mini_validate(&schema, &bad).expect_err(&format!(
            "removing required field `{field}` must fail validation"
        ));
        assert!(
            err.contains(field) || err.contains("required"),
            "error for missing `{field}` should mention it: {err}"
        );
    }

    // Negative: additionalProperties rejection on per-entry.
    let mut extra_entry = ok.clone();
    extra_entry["permission"][0]
        .as_object_mut()
        .unwrap()
        .insert("undocumented".into(), serde_json::json!("nope"));
    mini_validate(&schema, &extra_entry)
        .expect_err("unexpected per-entry property must be rejected");

    // Negative: additionalProperties rejection on root.
    let mut extra_root = ok.clone();
    extra_root
        .as_object_mut()
        .unwrap()
        .insert("undocumented".into(), serde_json::json!("nope"));
    mini_validate(&schema, &extra_root).expect_err("unexpected root property must be rejected");

    // Negative: platform enum rejection (e.g. "windows").
    let mut bad_platform = ok.clone();
    bad_platform["permission"][0]["platform"] = serde_json::json!("windows");
    mini_validate(&schema, &bad_platform).expect_err("platform `windows` must be rejected");

    // Negative: expires format violation.
    let mut bad_expires = ok.clone();
    bad_expires["permission"][0]["expires"] = serde_json::json!("not-a-date");
    mini_validate(&schema, &bad_expires).expect_err("non-date expires must be rejected");
}

#[test]
fn bundle_size_baseline_schema_parses_and_fixture_validates() {
    use mobile_schemas::mini_validate;

    let repo = repo_root();
    let schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/bundle-size-baseline.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema["$id"],
        "https://jankurai.dev/schemas/bundle-size-baseline.schema.json"
    );
    assert_eq!(schema["additionalProperties"], serde_json::json!(false));
    assert_eq!(
        schema["properties"]["platform"]["enum"],
        serde_json::json!(["ios", "android"])
    );
    assert_eq!(
        schema["properties"]["total_bytes"]["minimum"],
        serde_json::json!(0)
    );
    assert_eq!(schema["properties"]["captured_at"]["format"], "date-time");

    let ok = serde_json::json!({
        "schema_version": "1",
        "platform": "ios",
        "captured_at": "2026-05-10T12:00:00Z",
        "total_bytes": 1048576,
        "top_modules": [
            { "name": "react-native", "bytes": 524288 }
        ],
        "not_applicable": false
    });
    mini_validate(&schema, &ok).expect("well-formed bundle-size-baseline fixture must validate");

    // Negative: each of the 6 required root fields missing.
    for field in [
        "schema_version",
        "platform",
        "captured_at",
        "total_bytes",
        "top_modules",
        "not_applicable",
    ] {
        let mut bad = ok.clone();
        bad.as_object_mut().unwrap().remove(field);
        let err = mini_validate(&schema, &bad).expect_err(&format!(
            "removing required field `{field}` must fail validation"
        ));
        assert!(
            err.contains(field) || err.contains("required"),
            "error for missing `{field}` should mention it: {err}"
        );
    }

    // Negative: platform enum rejection.
    let mut bad_platform = ok.clone();
    bad_platform["platform"] = serde_json::json!("windows");
    mini_validate(&schema, &bad_platform).expect_err("platform `windows` must be rejected");

    // Negative: total_bytes minimum (negative value) rejection.
    let mut bad_total = ok.clone();
    bad_total["total_bytes"] = serde_json::json!(-1);
    mini_validate(&schema, &bad_total).expect_err("negative total_bytes must be rejected");

    // Negative: captured_at format violation.
    let mut bad_captured = ok.clone();
    bad_captured["captured_at"] = serde_json::json!("yesterday");
    mini_validate(&schema, &bad_captured).expect_err("non-date-time captured_at must be rejected");

    // Negative: additionalProperties rejection on root.
    let mut extra_root = ok.clone();
    extra_root
        .as_object_mut()
        .unwrap()
        .insert("undocumented".into(), serde_json::json!("nope"));
    mini_validate(&schema, &extra_root).expect_err("unexpected root property must be rejected");
}

#[test]
fn mobile_allowlist_schema_parses_and_fixture_validates() {
    use mobile_schemas::mini_validate;

    let repo = repo_root();
    let schema: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(repo.join("schemas/mobile-allowlist.schema.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        schema["$id"],
        "https://jankurai.dev/schemas/mobile-allowlist.schema.json"
    );
    assert_eq!(schema["additionalProperties"], serde_json::json!(false));
    assert_eq!(
        schema["properties"]["entry"]["items"]["additionalProperties"],
        serde_json::json!(false)
    );
    assert_eq!(
        schema["properties"]["entry"]["items"]["properties"]["rule_id"]["enum"],
        serde_json::json!(["HLT-044-MOBILE-SECRETS", "HLT-047-MOBILE-STORAGE"])
    );
    assert_eq!(
        schema["properties"]["entry"]["items"]["properties"]["expires"]["format"],
        "date"
    );
    // Conditional path_glob (R6-8): HLT-047 path_glob must not contain `**`.
    let conditional = &schema["properties"]["entry"]["items"]["allOf"][0];
    assert_eq!(
        conditional["if"]["properties"]["rule_id"]["const"],
        "HLT-047-MOBILE-STORAGE"
    );
    assert_eq!(
        conditional["then"]["properties"]["path_glob"]["not"]["pattern"],
        "\\*\\*"
    );

    // Synthetic well-formed fixture validates (synthetic-only per bead -
    // real-repo validation lands in 4.2c).
    let ok = serde_json::json!({
        "schema_version": "1.0.0",
        "entry": [{
            "rule_id": "HLT-044-MOBILE-SECRETS",
            "path_glob": "app/secrets/**/*.ts",
            "owner": "@neverhuman",
            "reason": "legacy fixture exception",
            "proof_path": "docs/proof/mobile-secrets.md",
            "expires": "2026-12-31"
        }, {
            "rule_id": "HLT-047-MOBILE-STORAGE",
            "path_glob": "app/storage/cache.ts",
            "owner": "@neverhuman",
            "reason": "exact-path storage exception",
            "proof_path": "docs/proof/mobile-storage.md",
            "expires": "2026-12-31"
        }]
    });
    mini_validate(&schema, &ok).expect("well-formed mobile-allowlist fixture must validate");

    // Negative: each of the 6 required per-entry fields missing.
    for field in [
        "rule_id",
        "path_glob",
        "owner",
        "reason",
        "proof_path",
        "expires",
    ] {
        let mut bad = ok.clone();
        bad["entry"][0].as_object_mut().unwrap().remove(field);
        let err = mini_validate(&schema, &bad).expect_err(&format!(
            "removing required field `{field}` must fail validation"
        ));
        assert!(
            err.contains(field) || err.contains("required"),
            "error for missing `{field}` should mention it: {err}"
        );
    }

    // Negative: rule_id enum rejection (unknown rule).
    let mut bad_rule = ok.clone();
    bad_rule["entry"][0]["rule_id"] = serde_json::json!("HLT-999-UNKNOWN");
    mini_validate(&schema, &bad_rule).expect_err("unknown rule_id must be rejected");

    // Negative: HLT-047 + path_glob containing `**` (R6-8 conditional).
    let bad_047_glob = serde_json::json!({
        "schema_version": "1.0.0",
        "entry": [{
            "rule_id": "HLT-047-MOBILE-STORAGE",
            "path_glob": "app/storage/**/*.ts",
            "owner": "@neverhuman",
            "reason": "should be rejected by R6-8",
            "proof_path": "docs/proof/mobile-storage.md",
            "expires": "2026-12-31"
        }]
    });
    mini_validate(&schema, &bad_047_glob)
        .expect_err("HLT-047 path_glob containing `**` must be rejected (R6-8)");

    // Positive: HLT-044 + path_glob containing `**` is allowed (conditional
    // only applies to HLT-047).
    let ok_044_glob = serde_json::json!({
        "schema_version": "1.0.0",
        "entry": [{
            "rule_id": "HLT-044-MOBILE-SECRETS",
            "path_glob": "app/secrets/**/*.ts",
            "owner": "@neverhuman",
            "reason": "** allowed for HLT-044",
            "proof_path": "docs/proof/mobile-secrets.md",
            "expires": "2026-12-31"
        }]
    });
    mini_validate(&schema, &ok_044_glob)
        .expect("HLT-044 path_glob containing `**` must be allowed");

    // Negative: additionalProperties rejection on per-entry.
    let mut extra_entry = ok.clone();
    extra_entry["entry"][0]
        .as_object_mut()
        .unwrap()
        .insert("undocumented".into(), serde_json::json!("nope"));
    mini_validate(&schema, &extra_entry)
        .expect_err("unexpected per-entry property must be rejected");

    // Negative: expires format violation.
    let mut bad_expires = ok.clone();
    bad_expires["entry"][0]["expires"] = serde_json::json!("not-a-date");
    mini_validate(&schema, &bad_expires).expect_err("non-date expires must be rejected");

    // ---- Real-repo validation (sec 6.6 §E1-allowlist-realrepo carve-out
    // landed in 4.2c per the §E1 commit-ordering note). On-Jankurai
    // `agent/mobile-allowlist.toml` is the empty stub (`schema_version =
    // "1.0.0"` plus `entry = []`); structural validation must pass and
    // exercise zero stanza-level validation. The empty-entries case is
    // explicitly part of the contract per §E1 ("Empty `permission`/`entry`
    // array (the v1 Jankurai-repo case) passes structural validation").
    let allowlist_text = fs::read_to_string(repo.join("agent/mobile-allowlist.toml"))
        .expect("agent/mobile-allowlist.toml must exist (empty stub per sec 6.8)");
    let allowlist_toml: toml::Value =
        toml::from_str(&allowlist_text).expect("agent/mobile-allowlist.toml must parse as TOML");
    let allowlist_json: serde_json::Value = serde_json::to_value(&allowlist_toml)
        .expect("toml::Value → serde_json::Value must succeed for mobile-allowlist");
    mini_validate(&schema, &allowlist_json)
        .expect("real-repo agent/mobile-allowlist.toml must validate against the schema");
    // Pin the empty-stub contract: schema_version present, `entry` is
    // a well-formed empty array. The day a real `[[entry]]` row lands
    // on Jankurai these assertions will need updating — at that point
    // the stanza-level negative cases above already cover validation
    // strength, so the empty-stub pin can be relaxed.
    assert_eq!(
        allowlist_json["schema_version"],
        serde_json::json!("1.0.0"),
        "on-Jankurai mobile-allowlist.toml must declare schema_version 1.0.0"
    );
    assert_eq!(
        allowlist_json["entry"], serde_json::json!([]),
        "on-Jankurai mobile-allowlist.toml stays an empty stub per sec 6.8 (entries exercise via tempdir fixtures, not on-repo)"
    );
}

#[test]
fn finding_schema_documents_mobile_platform_enum() {
    let repo = repo_root();
    let text = fs::read_to_string(repo.join("schemas/finding.schema.json")).unwrap();
    let schema: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        schema["$id"],
        "https://jankurai.dev/schemas/finding.schema.json"
    );

    // Documentation-only assertion: schema declares mobile_platform with the
    // expected enum. Behavioral test for the finding schema lives in Epic 4.
    assert_eq!(
        schema["properties"]["mobile_platform"]["enum"],
        serde_json::json!(["ios", "android", "cross"])
    );

    // Belt-and-braces text assertion: ensure the enum appears in raw schema
    // text so a future schema rewrite that strips the property is caught even
    // if the JSON shape mutates.
    assert!(
        text.contains("\"mobile_platform\""),
        "finding schema text must mention `mobile_platform`"
    );
    assert!(
        text.contains("\"ios\"") && text.contains("\"android\"") && text.contains("\"cross\""),
        "finding schema text must list mobile_platform enum members"
    );
}

#[test]
fn jankurai_baselines_currently_seeded_inert() {
    // Per docs/decisions/mobile_app_support_plan.md sec 6.5 + sec 6.6 §E2:
    // on the Jankurai repo itself (no mobile app present), both bundle-size
    // baselines ship as **inert seeds** so the HLT-049 detector is routable
    // but emits zero findings against this repo. This test exists to catch
    // accidental edits to those seed values; the day a real mobile app lands
    // in this repo, this test becomes deletable in one line.
    //
    // The behavior contract for not_applicable handling is carried by
    // hlt049_not_applicable_flag_is_load_bearing (§C) + the §6.2 negative-
    // gating fixtures; this is purely a seed-convention guard.
    let repo = repo_root();
    for platform in ["ios", "android"] {
        let path = repo
            .join("agent/baselines")
            .join(format!("main.bundle-size.{platform}.json"));
        let text = fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
        let baseline: serde_json::Value = serde_json::from_str(&text)
            .unwrap_or_else(|err| panic!("parse {}: {err}", path.display()));
        assert_eq!(
            baseline["platform"],
            platform,
            "{} platform field must match filename platform",
            path.display()
        );
        assert_eq!(
            baseline["not_applicable"],
            serde_json::Value::Bool(true),
            "{} must seed not_applicable=true while Jankurai has no mobile app",
            path.display()
        );
        assert_eq!(
            baseline["total_bytes"],
            serde_json::json!(0),
            "{} must seed total_bytes=0",
            path.display()
        );
        assert_eq!(
            baseline["top_modules"],
            serde_json::json!([]),
            "{} must seed top_modules=[]",
            path.display()
        );
    }
}
