# Mobile follow-ups (deferred from the v1 mobile-support PR)

Status: planning. Not in scope for the v1 mobile-support PR
(`docs/decisions/mobile_app_support_plan.md`). Each item below was
in earlier drafts of that plan, was cut to keep the v1 PR focused,
and should ship in a separate follow-up.

---

## 1. Dogfood policy (formerly §12.3 of the mobile-support plan)

**Why deferred.** Good engineering practice, but does not belong in
a PR meant to *add* mobile reviews — calibration of newly-shipped
rules against real-world repos is a separate validation step,
gated on the rules existing first.

**Scope when revived (reconstructed from the
2026-05-14 change-log entry in
`docs/decisions/mobile_app_support_plan_change_log.md`):**

### 1.1 Mandatory dogfood test
A PR-blocking pre-open gate: run `jankurai audit` against a
real public Expo / RN repo (selection criteria below) before the
PR opens, capture observed false-positive (FP) rates per mobile
rule, and decide remediations against the tier-FP ceilings.

### 1.2 Tier-FP ceilings
Per-rule FP-rate ceilings on the dogfood corpus:

| Rule tier | Ceiling |
|---|---|
| Hard rules (HLT-044, HLT-045, HLT-047) | ≤ 5% |
| Soft-presence rules (HLT-046, HLT-050) | ≤ 20% |
| Heuristic rules (HLT-051; OTA-safety detector — no HLT-ID assigned — if/when revived per §2) | ≤ 40% |

The 1.25× rule-of-thumb applies across tiers: when a rule's
measured FP rate is ≤ 1.25× its ceiling, prefer recalibration;
above 1.25×, jump tier (path-scope for hard rules, downgrade for
soft, remove-from-v1 for heuristics).

### 1.3 Four remediation paths
Decision table indexed by rule-tier × FP-rate band:

| Tier | FP band | Remediation |
|---|---|---|
| Hard | 5–6.25% (≤1.25× ceiling) | **Recalibrate** rule body (one pass max) |
| Hard | 6.25–10% | **Path-scope** via `agent/mobile-allowlist.toml` (hard-tier escape valve; HLT-044 + HLT-047 already enrolled) |
| Hard | > 10% | **Downgrade** to soft + medium confidence |
| Soft (presence) | 20–25% | **Recalibrate** (one pass max) |
| Soft (presence) | > 25% | **Downgrade** to advisory-only |
| Heuristic | 40–50% | **Recalibrate** once |
| Heuristic | > 50% | **Remove-from-v1** (reserve ID slot, don't recycle) |

One recalibration pass max per row — if it doesn't bring the
rule under ceiling on the next dogfood run, jump tier.

### 1.4 Greenfield comparison + No-new-fixture
- The dogfood run measures FP rate against an established repo
  (production for ≥ 6 months). A greenfield Expo/RN repo is the
  comparison baseline (just-created via `npx create-expo-app`, no
  production history); each rule's expected greenfield findings
  are documented for adopters in `docs/profiles/*.md`.
- The dogfood remediation path **must not add new fixtures**.
  Fixture material is canonicalized through `conformance/`;
  dogfood evidence is captured in the PR description.

### 1.5 Dogfood timing in the §10 commit sequence
**Normative ordering: dogfood runs after sub-commit 4j and
before commit 6** (between the last detector and the
standard-version bump). Dogfood-driven downgrades rebase **into
the original commits** (interactive rebase of commits 1 / 3 /
4a / the relevant 4x sub-commit) rather than landing as a
mid-branch fixup commit, so the final history reads as if the
ceiling was honored from the start.

### 1.6 Rebase mechanics
Three approaches for the dogfood-driven rebase:
1. Interactive rebase with editor on PowerShell — primary path.
2. Scripted via `$env:GIT_SEQUENCE_EDITOR` — for repeatability.
3. Non-interactive `git revert` fallback — for `remove-from-v1`
   where the rebase complexity outweighs the cleanliness
   benefit.

HLT-035 composition note: unpushed-branch rewrite is **not** an
HLT-035 violation; the rebase happens before `git push`.
Workflow is human-contributor-only — agent harness forbids
`git rebase -i`.

### 1.7 PR-description recalibration-count field
PR description must include one line per modified rule:
`HLT-XXX recalibration passes: N`. The §12.2-equivalent
delivery-criteria grep-gate checks the line's presence.
Self-enforces the "one recalibration pass per row" discipline.

### 1.8 First-run story numerical fill-in (deferred companion)
The two-pass authoring pattern for `docs/profiles/expo-ts.md`
and `docs/profiles/rn-bare-ts.md` (commit 3 ships
`<populate from §12.3>` placeholders, commit 7 fills them in
after dogfood) is part of the same deferred scope. v1 ships the
profile docs in qualitative single-pass form (categories of
expected findings, no numeric counts); the numerical version
ships with the dogfood PR.

---

## 2. OTA-safety detector + native-API surface index

**HLT-ID assignment.** No HLT-ID is reserved in v1 for this rule.
When the follow-up PR ships, it picks the next free slot after
`HLT-051` (i.e. `HLT-052-MOBILE-OTA-SAFETY` assuming no other
mobile rule lands between v1 and the follow-up). The follow-up PR
extends the §3 rule registry table in `mobile_app_support_plan.md`
with the new row and updates the §3 footnote range accordingly.

**Why deferred from v1.** The rule shipped at
`hardness: soft, confidence: medium` in earlier drafts of the
v1 plan, paired with a hand-authored
`agent/mobile-native-api-surface.toml`. Both were cut to keep
the v1 PR scope tight: the heuristic detector would land at
heuristic-tier confidence with no real-repo calibration data
behind it, and the surface index added a maintenance contract
(per-RN-major-version re-validation) to an already-large PR.

**Scope when revived:**

### 2.1 v1 ship (in the follow-up PR)
- Detector `crates/jankurai/src/audit/language_rules/mobile_expo.rs`
  containing the entire OTA-safety heuristic (Expo Update path +
  CodePush path; surface-agnostic across Expo-managed /
  Expo-bare / CodePush).
- Hand-authored `agent/mobile-native-api-surface.toml` v1
  surface index (stanza shape preserved from the 2026-05 draft:
  `schema_version`, `rn_min_version`, `[[native_module]]` rows
  with `name` / `platform` / `source_link` / `rn_version_first_seen`
  / `reason`).
- Malformed-file handling: detector emits one finding with
  `mode: surface-index-malformed`, `confidence: high`, and
  skips per-payload scanning for that audit run.
- Conformance fixture `conformance/fixtures/mobile-ota-safety-fail/`
  + matching expected JSON.
- Tests `hlt0XX_emits_below_high_confidence` and
  `hlt0XX_surface_index_malformed_emits_setup_error_finding`
  (where `0XX` is whichever HLT number the follow-up PR
  assigns — the two-mode confidence ladder).
- Maintenance contract documented in `docs/BAD_EXPO.md`:
  contributors add entries via PR citing `source_link`;
  re-validate on each RN major version.

### 2.2 Promotion to `hardness: hard, confidence: high`
A second future PR (after 2.1) must demonstrate:
- Surface index revised based on a real-repo calibration corpus
  assembled in the promotion PR. Target measured FP rate ≤ 5%
  on the corpus, with per-rule FP / FN counts documented.
- A schema `schemas/mobile-native-api-surface.schema.json`
  added (v1 ships the TOML without a JSON schema; promotion
  adds the schema).
- A new test asserts the detector consults the on-disk surface
  index (mutate one entry to a synthetic value, assert the
  synthetic value appears as a triggered detection on a
  fixture) — catches the silent-fallback-to-hard-coded-list
  regression.
- The `confidence == "medium"` assertion in
  `hlt0XX_emits_below_high_confidence` is **replaced** (not
  deleted — the test continues to exist) with a pin to
  whichever confidence the measured FP rate supports.

### 2.3 Honest trade-off
The OTA-safety follow-up ships heuristic-only because the v1
surface index would be hand-authored from public RN source
inspection, not data-driven calibration. It will miss
detections (false negatives) and may over-fire on legitimate
JS-only payloads that import a flagged module without calling
it. The `soft / medium` classification is the honest answer for
the first ship; promotion to hard depends on calibration data
that the follow-up PR collects, not asserts.

---

## 3. Integration with the mobile dogfood PR (item 1)

If item 2 ships before item 1, the OTA-safety detector's
heuristic ceiling (≤ 40% per §1.2) becomes a normative gate for
the follow-up. If item 1 ships first, the OTA-safety follow-up
runs the dogfood loop against its own rule before opening its
PR and applies the §1.3 remediation table to its own findings.
