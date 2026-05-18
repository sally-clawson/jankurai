# AI-Coded Repo Audit Corpus — Planning Doc

Status: draft plan, not started
Created: 2026-05-13
Owner: cstaulbee@gmail.com

## Purpose

Stand up a separate research project that audits public GitHub repositories
generated or heavily assisted by AI coding tools (Claude Code, Codex CLI,
Gemini CLI / Jules, Cursor, Lovable, v0, bolt.new, etc.) to:

1. Produce evidence-grade documentation of common code pathologies in the wild,
   usable as a paper appendix and as marketing material for jankurai.
2. Mine new rule candidates that should graduate into the jankurai standard,
   strengthening and expanding the set of detected bad behaviors.

The rule-mining backlog is the **core purpose**; the paper appendix is a
secondary artifact.

## Decisions

- **Separate repo from `jankurai`.** Jankurai is a standard and conformance
  binary; corpus mining is a different artifact that *consumes* a pinned
  jankurai binary. Keeping it separate avoids self-marketing optics in the
  standards repo, lets the two release cadences diverge, and sidesteps
  jankurai's prohibition on expanding Python tooling in-tree.
- **No control corpus.** Pitfalls are pitfalls regardless of who wrote them.
  AI-coded sampling is a high-yield hunting ground, not the subject of a claim.
  This avoids fraught "AI is X% worse" framing and simplifies the pipeline.
- **Agent-as-reviewer**, not human-in-the-loop. Verifier and discoverer roles
  are separate agents (distinct prompts, ideally different model families).
  Calibrated by a small periodic human spot-check (~50 findings/quarter) to
  bound reviewer-agent precision drift.
- **Three-pass audit** per repo: existing jankurai rules, seeded candidate
  detectors with a `CAND-*` ID namespace, and an open-ended LLM discovery
  pass that emits self-invented category labels for clustering.
- **Python** for the orchestration layer. Project is mostly API calls,
  subprocess to `jankurai`, LLM SDK use, and SQL — Rust is overkill.

## Working names

Pick one later: `jankurai-corpus`, `vibescope`, `evidence-lane`.

## Architecture

```
  ┌──────────────┐    ┌─────────────┐    ┌──────────────────┐
  │  Harvester   ├───►│  Auditor    ├───►│  Findings store  │
  │  (per tool)  │    │ (3-pass)    │    │     (DuckDB)     │
  └──────────────┘    └─────────────┘    └────────┬─────────┘
                                                  │
                                                  ▼
                                       ┌──────────────────┐
                                       │ Reviewer agents  │
                                       │ (verify+discover)│
                                       └────────┬─────────┘
                                                │
                                                ▼
                                       ┌──────────────────┐
                                       │  Rule-proposal   │
                                       │  PRs → jankurai  │
                                       └──────────────────┘
```

### Data model (DuckDB)

```
repos(id, url, clone_sha, originating_tool, detection_confidence,
      sampled_at, primary_language, stars, license)

findings(id, repo_id, source[jankurai|candidate|discovery],
         rule_id, severity, file_path, line, evidence_snippet, raw_json)

reviews(finding_id, reviewer_agent_id, verdict[TP|FP|INTERESTING|UNCLEAR],
        rationale, reviewed_at)

candidate_detectors(id, description, detector_version,
                    samples_seen, tp_count, fp_count, precision, prevalence)

discovery_categories(id, label, exemplar_findings, cluster_size,
                     mapped_candidate_id)
```

### Three-pass auditor

1. `jankurai --json` at pinned version → existing rule findings.
2. Seeded candidate detectors (in-repo Python modules, `CAND-*` ID namespace).
3. Open-ended LLM discovery agent → free-form findings with self-invented
   category labels.

All three emit the same finding schema.

### Reviewer agents (two roles)

- **Verifier**: takes a candidate finding + evidence + repo context, returns
  `TP|FP|INTERESTING|UNCLEAR` with rationale. Runs on every candidate finding.
- **Discoverer**: runs the open-ended pass, different prompt and ideally a
  different model family from the Verifier to limit bias overlap.

Periodic human spot-check: sample 50 reviewed findings per quarter; compute
reviewer-agent precision against the spot-check labels.

## Initial seeded candidate detectors

| ID       | Detector                          | Approach |
|----------|-----------------------------------|----------|
| CAND-001 | Hallucinated imports              | Module referenced but not in declared deps and not stdlib |
| CAND-002 | Stub functions                    | Body is only `pass`, `...`, `TODO`, or `raise NotImplementedError` |
| CAND-003 | Assertion-free tests              | Test functions with zero assertions |
| CAND-004 | Half-applied refactor             | Old symbol name still present in N files after rename |
| CAND-005 | README vs. code contradiction     | LLM compares README claims to deps and entrypoints |
| CAND-006 | Fabricated API calls              | Function calls that don't resolve in project or deps |
| CAND-007 | Secret-shaped literals            | Regex sweep (AKIA, sk-, eyJ…, etc.) |
| CAND-008 | Useless defensive wrapping        | `try` block with no plausible raising operation |
| CAND-009 | Dead branches                     | Unreachable after literal-constant condition |

CAND-001..004 and CAND-007 are tree-sitter + simple static analysis.
CAND-005, CAND-006, CAND-008, CAND-009 need LLM help.

## Harvester priority

Detection confidence is recorded per repo so downstream analysis can filter.

1. **Claude Code** — `Co-Authored-By: Claude` / `Generated with Claude Code`
   commit footers. Highest signal.
2. **OpenAI Codex CLI** — codex-cli footer and scaffold patterns.
3. **Gemini CLI / Jules** — Google-side commit footers.
4. **Cursor** — `.cursorrules` / `.cursor/` directory presence. Lower
   attribution confidence; record accordingly.
5. **Lovable / v0 / bolt.new** — scaffold fingerprints and deploy-link
   patterns in README.

Bias note: high-signal sources will be over-represented. The bug-discovery
goal is unaffected, but the paper should disclose the sampling bias plainly.

## Discovery flow (for finding unknowns)

Open-ended audit → cluster free-form labels across the corpus → recurring
labels that don't map to any existing or seeded detector become **candidate
new detectors** → implement → measure precision and prevalence → graduate
into jankurai with a PR that cites corpus evidence.

## Walking-skeleton milestones

**M0 — Repo + skeleton (1–2 days)**
- New repo, Python project, DuckDB schema, pinned `jankurai`.
- One harvester (Claude Code footer) pulling 20 repos.
- `corpus harvest`, `corpus list` CLI.

**M1 — jankurai pass (1–2 days)**
- Clone each repo, run `jankurai --json`, store findings.
- `corpus audit`, `corpus report` CLI; first roll-up by rule ID.

**M2 — Seeded candidates (3–5 days)**
- Plugin interface (one Python module per detector).
- Implement CAND-001..004 and CAND-007 (cheap, static).
- Re-audit the 20-repo set; first candidate hit-rate numbers.

**M3 — Discovery pass (2–3 days)**
- Open-ended LLM audit on file samples.
- Free-form category extraction; naive embedding-based clustering.

**M4 — Reviewer agent (2–3 days)**
- Verifier agent on candidate findings.
- TP/FP per detector → precision per candidate.
- First human spot-check (50 findings).

**M5 — Scale + expand (ongoing)**
- Codex, Cursor, Lovable harvesters.
- Grow to 200–500 repos.
- Add CAND-005, CAND-006, CAND-008, CAND-009 (LLM-assisted).
- Rule-proposal workflow: candidate with strong precision and prevalence
  becomes a PR against `jankurai`, evidence cited.

## Definition of done — first useful artifact

After M4: a few hundred reviewed findings across ~20 repos, precision per
candidate detector, at least one emergent category from the discovery pass,
and a defensible answer to "what does jankurai miss." That is the smallest
version of the thing worth showing externally.

## Open questions

- Final repo name and license.
- Storage of cloned repos: ephemeral per audit, or retained snapshot at
  `clone_sha` for reproducibility? Retention has disk and possibly licensing
  implications.
- Whether to publish per-repo findings publicly or only aggregates. Public
  per-repo findings invite shaming optics; aggregates are safer.
- Reviewer agent model choice and prompt versioning policy.
