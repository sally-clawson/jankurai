# Mobile App Support Plan — Change Log

Tracks the hardening loop applied to `mobile_app_support_plan.md` across
multiple review rounds. Each round is `review → audit → hardening pass →
next review`. The goal of the loop is to reach a state where only
polish-level recommendations surface — substantive issues converge to
zero.

## Loop trajectory

| Round | Reviewers | Substantive items found | Lines before | Lines after | Growth |
|---|---|---|---|---|---|
| 0 (original) | — | — | 1,517 | — | — |
| 1 | 3× Sonnet | ~15 | 1,517 | 2,092 | +38% |
| 2 | 3× Sonnet | ~9 (+6 polish) | 2,092 | 2,419 | +16% |
| 3 | 3× Opus | 16 (+~6 polish) | 2,419 | 2,822 | +17% |
| 4 | 3× Opus | 14 (1 structural blocker, 13 local) | 2,822 | 3,326 | +18% |
| 5 | 3× Opus | 17 (1–2 structural, 15 local) | 3,326 | 3,684 | +11% |
| 6 | 3× Opus | 9 (1 structural — predicted; 8 local) | 3,684 | 3,898 | +6% |
| 7 | 3× Opus | 3 (0 structural, 3 local — predicted exactly) | 3,898 | 4,007 | **+3%** |
| 8 (scope reduction) | user decision | dogfood policy removal | 3,638 | 3,275 | **−10%** |
| 9 (scope reduction) | user decision | HLT-050 + surface index removal | 3,610 | 3,456 | **−4%** |
| 10 (renumber) | user decision | HLT-051/HLT-052 → HLT-050/HLT-051 (contiguous IDs) | 3,456 | 3,443 | **−0.4%** |

## Scope reductions

### 2026-05-15 — Mobile rule IDs renumbered to contiguous (HLT-051/HLT-052 → HLT-050/HLT-051)

**User decision.** "For the sake of consistency, let's move the
numbering for the rules after 50 down 1. It would be confusing to
have no 50, but a 51 and 52." The previous cull left HLT-050 as a
reserved-but-vacant slot with HLT-051 and HLT-052 occupying the
upper end of the mobile range; this entry compacts the IDs into a
contiguous `HLT-044`–`HLT-051` range and discards the reserved
slot.

**Rename mapping (one-way; no IDs collide with their predecessors
in the resulting state):**

- Old `HLT-051-MOBILE-DEEPLINK-TRUST` → new
  `HLT-050-MOBILE-DEEPLINK-TRUST`.
- Old `HLT-052-MOBILE-A11Y` → new `HLT-051-MOBILE-A11Y`.
- Old `HLT-050` reserved-but-vacant slot — **removed**.
- Earlier-cull OTA-safety detector + native-API surface index that
  previously claimed the `HLT-050` slot — now has **no HLT-ID
  assigned** in v1. When revived per `mobile_followups.md` §2, it
  picks the next free slot after `HLT-051` (expected:
  `HLT-052-MOBILE-OTA-SAFETY`).

**Rename mechanics.** Two-pass global rename via temporary marker
token to avoid collision (`HLT-052` → marker → `HLT-051`, then
`HLT-051` → `HLT-050`, then marker → `HLT-051`). Applied to
`mobile_app_support_plan.md`; manually applied to
`mobile_followups.md` (which had been authored against the
pre-renumber state). Historical change-log entries (2026-05-14 and
the earlier rounds R1–R7) are **not** rewritten — they document
the IDs as they were at the time and remain accurate within their
dated context. Readers cross-referencing those entries against
current canonical IDs should translate via the mapping above.

**Cleanup pass after the mechanical rename:**

- §3 rule registry table: dropped the `| HLT-050 | _(reserved)_ |`
  row that was added in the 2026-05-15 cull.
- §3 prose paragraph: rewrote "eight detectors ship in v1
  (HLT-044–HLT-049, HLT-051–HLT-052)" → "Mobile rules occupy
  `HLT-044`–`HLT-051` — eight contiguous detectors"; dropped
  "HLT-050 is a reserved-but-vacant slot" sentence.
- §3 footnote (`agent/JANKURAI_STANDARD.md:210` extension):
  collapsed split range "HLT-044–HLT-049 and HLT-051–HLT-052" to
  "HLT-044–HLT-051"; removed the "HLT-050 is a reserved-but-vacant
  slot" paragraph.
- §4: BAD_MOBILE.md/BAD_EXPO.md OTA-safety omission notes updated
  to "the corresponding rule (no HLT-ID assigned in v1)".
- §5 profile-doc "Rules emitting" range: simplified to `HLT-044`–`HLT-051`.
- §6.1 rule-registration order: removed the "skipping the vacant
  HLT-050 slot" caveat; the list now reads as contiguous.
- §6.2 fixture caveat: updated to "no `mobile-ota-safety-fail/`
  fixture because the OTA-safety detector is deferred" (HLT-ID no
  longer named).
- §6.2 negative-gating ranges: collapsed
  `HLT-044–HLT-049, HLT-050–HLT-051` → `HLT-044`–`HLT-051`;
  removed "(HLT-050 is the reserved-but-vacant slot)"
  parenthetical.
- §6.5 `mobile-fast` coverage line: "HLT-044..049 and HLT-050..052
  minus HLT-049" → "HLT-044..051 minus HLT-049"; rule-count of 7
  IDs preserved (still HLT-044..048 + HLT-050..051).
- §6.6 `mobile_findings_set_mobile_platform_when_applicable`
  per-rule mapping: HLT-051 row (deeplink trust) became HLT-050;
  HLT-052 row (a11y) became HLT-051. Same physical content.
- §6.6 cross-cutting tests (`hlt0XX_*` test names): existing tests
  for deeplink trust and a11y don't carry numeric IDs in their
  names; the renames are body-only references.
- §6.6 lane-coverage assertion shape: set-of-IDs equality
  `{HLT-044, …, HLT-050, HLT-051}` cleaned up (removed parenthetical
  about HLT-050 being absent from the union — it's now present).
- §6.6 `REGISTERED_MOBILE_IDS` end-of-branch value: simplified
  parenthetical.
- §6.7 audience-note: "HLT-046, HLT-050, or HLT-051" → "HLT-046 or
  HLT-050" (HLT-051 is now A11Y, not promotion-gated); §6.7 prose
  "Two rules ship at lower-than-aspirational severity (HLT-046,
  HLT-050)" — HLT-050 now refers to deeplink trust; OTA-safety
  paragraph rephrased to "(no HLT-ID assigned in v1)".
- §10 commit-6 subject line: "HLT-044..049 and HLT-050..052 …
  HLT-050 slot remains reserved" → "HLT-044..051".
- §10 sub-commit 4a description: "no mobile_expo.rs — HLT-050
  deferred" → "no mobile_expo.rs — OTA-safety detector deferred
  per docs/decisions/mobile_followups.md §2".
- §10 cheat-sheet rows: 4h carries
  `HLT-050-MOBILE-DEEPLINK-TRUST` (was HLT-051); 4i carries
  `HLT-051-MOBILE-A11Y` (was HLT-052).
- §11 standard-table extension instruction: "HLT-044–HLT-049 and
  HLT-050–HLT-051 (HLT-050 reserved …)" → "HLT-044–HLT-051 (eight
  contiguous rows)".
- §11 `every_rule_id_is_documented_in_the_standard` reference:
  "HLT-044..049 and HLT-050..052" → "HLT-044..051".
- §13 deferred list: the two HLT-050 entries (OTA-safety detector
  vs deeplink-trust live-CDN validation) previously collided under
  the renumber. OTA-safety entry rewritten without an HLT-ID;
  deeplink-trust entry continues to reference `HLT-050` (which is
  now deeplink trust).
- §12 success criteria: simplified ID ranges.

**`docs/decisions/mobile_followups.md` updated:**

- §1.2 dogfood tier-FP ceilings table: soft-presence row
  `(HLT-046, HLT-051)` → `(HLT-046, HLT-050)`; heuristic row
  `(HLT-052; HLT-050 if/when revived)` → `(HLT-051; OTA-safety
  detector — no HLT-ID assigned — if/when revived per §2)`.
- §2 entire section rewritten: title `HLT-050-MOBILE-OTA-SAFETY` →
  `OTA-safety detector + native-API surface index`; added an
  explicit "HLT-ID assignment" preamble explaining the rule will
  take the next free slot after `HLT-051` when revived (expected
  `HLT-052-MOBILE-OTA-SAFETY`); test names in §2.1/§2.2 changed to
  `hlt0XX_*` placeholders since the ID isn't decided yet.
- §3 integration paragraph: removed `HLT-050` references; replaced
  with "the OTA-safety detector".

**No bead consequences.** No active beads reference the renumbered
IDs; the v1 mobile-support work hasn't been dispatched.

### 2026-05-15 — HLT-050 detector + surface index removed (PR scope cull)

**User decision.** "Drop HLT-050 and the index it proposes" to keep
the v1 mobile-support PR on scope. The detector body (originally
slated to live in `crates/jankurai/src/audit/language_rules/mobile_expo.rs`),
its hand-authored `agent/mobile-native-api-surface.toml` v1 surface
index, the malformed-mode handling contract, the maintenance
contract, and the §6.7 promotion criteria all moved out of the plan.
Disposition: **deferred to `docs/decisions/mobile_followups.md` §2**
(new file in this same change). The §3 rule-ID slot remains reserved
(`HLT-050` _(reserved)_ row in the rule registry table) so a future
revival can ship under the original number without renumber churn.

**Removed from `mobile_app_support_plan.md`:**

- §3 rule-registry row for `HLT-050-MOBILE-OTA-SAFETY` replaced with
  a reserved-slot placeholder.
- §4 HLT-050 disclaimer paragraph; `BAD_MOBILE.md` / `BAD_EXPO.md`
  bullets rewritten to note OTA-safety anti-patterns are
  intentionally omitted from v1.
- §5 triage-order entry for HLT-050.
- §6.1 `mobile_expo.rs` module assignment (module not created in
  v1); HLT-050 dropped from rule-registration list and presence-only
  rules enumeration.
- §6.1 surface-field table row for HLT-050.
- §6.2 `mobile-ota-safety-fail/` fixture and its expected JSON;
  fixture totals updated 9 fail → 8 fail (13 total → 12).
- §6.4 owner-map / test-map entry for
  `agent/mobile-native-api-surface.toml`.
- §6.5 `mobile-fast` lane rule list narrowed (HLT-050 removed from
  `rules_covered`); Capacitor `has_rn` rule list narrowed.
- §6.6 HLT-050 near-miss row in §C; HLT-050 row in
  `mobile_findings_set_mobile_platform_when_applicable`;
  `hlt050_emits_below_high_confidence` and
  `hlt050_surface_index_malformed_emits_setup_error_finding` tests
  removed; `agent/mobile-native-api-surface.toml` removed from the
  `mobile-e2e` routing-forbidden file list; per-module ownership
  pins drop HLT-050; `REGISTERED_MOBILE_IDS` end-of-branch set
  reduced from `{HLT-044..HLT-052}` to the eight-entry shipping set;
  §G / §H fixture-count floors updated (23→22 fixtures, 25→24
  expected JSONs); `nine rules` references rephrased to "eight
  shipping rules"; per-rule integration test count updated.
- §6.7 entire HLT-050 promotion criterion section (v1 surface-index
  contract, stanza shape, version-floor reconciliation, routing,
  malformed-file handling, maintenance contract, promotion-to-hard
  criteria, v1 trade-off paragraph).
- §10.0 cheat sheet 4h row (HLT-050 sub-commit); renumbered 4i→4h
  (HLT-051) and 4j→4i (HLT-052) globally; "10 sub-commits" → "9
  sub-commits"; standard-version commit-6 subject line.
- §10.1 sub-commit 4h scope; 4a-scope description excludes
  `mobile_expo.rs`.
- §11 standard rule-registry-table extension limits updated.
- §12 success-criteria HLT-ID ranges narrowed.
- §13 deferred-list HLT-050 promotion bullet **replaced** with a
  full HLT-050 deferral pointer to `mobile_followups.md` §2;
  `schemas/mobile-native-api-surface.schema.json` deferral bullet
  merged into the same pointer.

**New file in this change:**

- `docs/decisions/mobile_followups.md` — captures the deferred
  HLT-050 detector + surface index scope (§2) AND reconstructs the
  removed §12.3 dogfood policy from the 2026-05-14 change log entry
  (§1) so future PR authors have a single home for both deferred
  bodies of work.

**Renumber mechanics.** The 4h sub-commit's deletion required a
two-pass global rename of sub-commit labels (`4i → 4h, 4j → 4i`)
done via a temporary marker token to avoid collision (replace `4j`
→ marker, replace `4i` → `4h`, replace marker → `4i`). 32 `4j`
references and 5 `4i` references rewrote correctly; all `4b–4i`,
`4a–4j`, etc. ranges audited post-pass.

**Bead consequences:** to be assessed when the v1 mobile-support
work is dispatched into beads. No active beads reference HLT-050
yet (the work hasn't started); any future beads that would have
targeted sub-commit 4h or `mobile_expo.rs` should be re-opened
against the `mobile_followups.md` follow-up PR scope instead.

### 2026-05-14 — §12.3 dogfood policy removed

**User decision** (not a reviewer-driven hardening round). The
mandatory dogfood test, tier-FP ceilings (≤5% hard / ≤20%
soft-presence / ≤40% heuristic), four-path remediation decision
table (recalibrate / path-scope / downgrade / remove-from-v1),
and rebase-into-history mechanics were all removed from this
PR's scope. Rationale from the user: "It is good engineering
practice but does not belong in a PR meant to add mobile
reviews." Disposition chosen: **delete entirely** — no §13
successor entry.

**Removed:**

- §12.3 in its entirety (Selection criteria, What to capture,
  Acceptance bar, four remediation paths, decision table,
  Greenfield comparison, No-new-fixture).
- §10 "Dogfood timing (normative — between 4j and 6)" subsection.
- §10 "Rebase mechanics for §12.3 downgrades" subsection
  (Approaches 1–3, HLT-035 composition note, "Why not a
  `mobile-downgrade-fixup` commit?" defence).
- §10.0 cheat-sheet "§12.3 remediation paths" block.
- §10.0 cheat-sheet "Rebase mechanics for §12.3 downgrades" line.
- §10.1 "Commit 7 scope (rename rationale)" two-pass-authoring
  framing — collapsed to a single bullet list of files commit 7
  touches.
- §12.2 delivery criteria bullets for "Dogfood evidence pinned in
  the PR description" and "No first-run-story placeholders
  remain".
- §5 first-run story two-pass authoring framing — rewritten as a
  qualitative single-pass section: profile docs describe
  categories of expected findings, not numeric counts.

**Rephrased (kept but with calibration-data references made
generic):**

- §6.7 HLT-046 promotion criterion: "dogfood corpus from §12" →
  "real-repo calibration corpus measured in the promotion PR".
- §6.7 HLT-050 promotion criterion: "§12.3 dogfood corpus" →
  "calibration corpus assembled in the promotion PR".
- §6.7 closing trade-off paragraph: "dogfood data" → "real-repo
  calibration data".
- §6.8 opening sentence: motivation switched from "§12.3
  path-scoped allowlist remediation requires a v1 artifact" to
  "HLT-044 ships hard and will hit legitimate test/fixture/example
  trees in adopter repos; the allowlist is the v1 escape valve".
- §6.8 signal-taxonomy table (Suppressed-count summary row):
  removed "The §12.3 dogfood evidence section should record N per
  rule" sentence.
- §6.8 closing line about the empty allowlist file: "exercised by
  fixtures during the dogfood remediation path" → "exercised by
  tempdir synthetic fixtures in the 4b allowlist test suite".
- §1 personas: removed §12.3 / dogfood / rebase-mechanics
  references from both primary and secondary persona
  descriptions.
- §13 HLT-050 entry: "dogfood data the v1 PR does not collect at
  scale" → "real-repo calibration data the v1 PR does not
  collect".

**Kept unchanged (intentionally):**

- All nine rule classifications in §3 (HLT-044 hard/high through
  HLT-052 soft/low) — the v1-downgraded rules (HLT-046, HLT-050,
  HLT-051) keep their classifications; promotion contracts in
  §6.7 still reference future calibration as a promotion
  obligation.
- `agent/mobile-allowlist.toml` artifact (§6.8) — still ships
  empty in 4b as the HLT-044 escape valve, motivated by the
  hard-rule false-positive surface in adopter repos.

**Bead consequences:**

- jk-369.20 (4.12 Dogfood test) — closed with reason, no
  execution.
- jk-0m7.4 (7.4 docs/profiles/*.md first-run-story numerical
  fill-in) — closed with reason, no execution.
- jk-1fz.2 (3.3 docs/profiles/expo-ts.md) — updated: first-run
  story ships qualitative in commit 3; placeholder tokens
  forbidden.
- jk-1fz.3 (3.4 docs/profiles/rn-bare-ts.md) — updated: same as
  3.3.
- jk-0m7.5 (7.5 final delivery gate) — updated: removed
  `grep -RF '<populate from §12.3'` gate, removed dogfood
  evidence requirement, removed recalibration-pass-count field.

Round-3 found more items than round 2 partly because Opus reads more
thoroughly, and partly because round 2's reshapes (deferred
capture-bundle, growing-constant test pattern, placeholder mobile-e2e
lane) introduced new surface that needed its own hardening.

Round-4 stayed roughly flat (14 vs 16) but **structural density
dropped to 1** (R4-1 mobile_allowlist artifact). The R4 reviewers
broadly agreed: R2 said "polish-only with two carve-outs," R3 said
"not polish-only — two blockers, but small ones," R1 said "four
substantive blockers" but three of them were 1–2 paragraph fixes.

Round-5 found 17 items, slightly above the R4-prediction of "≤8
local items" but split 1–2 structural / 15 local. **Growth rate
dropped** (R5 grew the plan +11% vs R4's +18%), suggesting
diminishing returns on each round. R5 also reflected back R4's
introductions: R5-1 (stale test-↔-commit map) is the structural
item the change log explicitly predicted for R5 ("§10 commit
ordering vs §6.6 test↔commit map — both have been edited every
round; the map is now ~20 rows and may have stale cells"); R5-2
(allowlist over-use) closed a security gap R4 introduced when it
added the per-entry allowlist hygiene but not aggregate-abuse
detection.

Round-6 found **9 items, the lowest count of the loop** (item
count peaked at R5's 17 and has now dropped almost 50%). One
structural item (R6-1: `agent/allowlist-justifications.md` not in
`generatedPaths`) — exactly the prediction the change log made
for R6 in the R5 entry ("R5-14's `agent/allowlist-justifications.md`
stub … doesn't appear in any `generatedPaths` list yet").
**Growth rate dropped to +6%** — the smallest expansion of any
round. Two of three reviewers (R2, R3) explicitly verdicted R6
as "polish-only with one structural carve-out" — i.e. the loop
has converged; R7 may be skipped per R3's recommendation, or run
as a lightweight verification round.

**Round-7 — LOOP CONVERGED.** R7 was run as the verification
round. Result: **3 substantive items, 0 structural, 0 flip-flops,
+3% growth** — every metric matched the R6-predicted shape ("0
structural, ≤3 local prose-polish items"). For the first time
in the loop, **all three reviewers said "polish-only" or
"ship it"**:
- R1 (technical): "Polish-only with two carve-outs (S1+S2), ~6
  lines total. Ship a minimal patch then close the loop."
- R2 (execution): "**Ship it.** 0 structural, 3 polish, all
  optional. No remaining blockers. The loop converged at R6."
- R3 (product/UX): "Polish-only with one carve-out. Ship after
  applying S1+S2+S3 (~20 lines)."

R7-1 through R7-6 close the named items. **No R8 is warranted.**
The flip-flop watch is preserved below as an archival reference
for any future maintenance edits; active loop monitoring stops.

---

## Round 1 hardening (R1-1 .. R1-14)

Driven by 3× Sonnet reviewers (technical / execution / product).

| ID | Subject | Outcome |
|---|---|---|
| R1-1 | Pin HLT-049 bundle-size measurement source | Added `jankurai capture-bundle` subcommand spec + `mobile-bundle` lane separation (kind:"build" vs "static"). |
| R1-2 | Restrict `is_mobile_path` to directory prefix only | Dropped the "transitively imports react-native" clause; restricted to `ios/`/`android/`. |
| R1-3 | Add monorepo `--mobile-root` override | Added `mobile_root: Option<PathBuf>` to `MobileSurface::detect`; three-step resolution (CLI flag → project config → auto-detect). |
| R1-4 | Promote commit 4 4a–4j split to mandatory | Required by §10; per-sub-commit `cargo test` green bar. |
| R1-5 | Specify evidence-field redaction contract | Added §7.1 with allowed/forbidden shapes for HLT-044 (extended in R3 to HLT-047 + manifest IDs). |
| R1-6 | Dogfood against a real public Expo repo | Added §12.3 dogfood test as PR-blocking pre-open gate. |
| R1-7 | Add HLT-050 graduation criterion | Added §6.7 graduation contracts — **originally tied to corpus-audit project** (later removed in R2). |
| R1-8 | Downgrade HLT-046/HLT-051 to soft until validity checked | §3 rule table updated; v1 ships presence-only at soft+medium. |
| R1-9 | Add RFC-gate timeout + escalation path | §1 added concrete dated checkpoints (RFC+2w/+4w/+8w). |
| R1-10 | Resolve `targetStackId` value pre-commit-3 | Pinned to `ts-react-native-expo` / `ts-react-native-bare` with full engine-consumption trace. |
| R1-11 | Archive or preserve `mobile_stack.md` explicitly | Explicitly preserved as the formal fallback artifact. |
| R1-12 | Expand §12 with delivery-completion criteria | Split §12 into 12.1 functional / 12.2 delivery / 12.3 dogfood. |
| R1-13 | Add first-run story to `docs/profiles/*.md` | Added required "First-run story" + "Adoption skip-list" sections to profile-doc template. |
| R1-14 | Pin owner-map cross-check on `mobile-permissions.toml` | Added HLT-045 third mode: unknown-owner cross-check at severity:medium, hardness:soft. |

---

## Round 2 hardening (R2-0 .. R2-14)

Driven by 3× Sonnet reviewers re-reviewing the post-R1 plan. The user
also directed (mid-round) that all references to a separate
"corpus-audit project" be removed because it's an unrelated effort —
this became R2-0.

| ID | Subject | Outcome |
|---|---|---|
| R2-0 | Strip all corpus-audit references | All mentions removed; §6.7 HLT-050 graduation now self-contained on a manually-curated `agent/mobile-native-api-surface.toml`. |
| R2-1 | Drop bare `<mobile_root>` from `is_mobile_path` | Prefix list restricted to named sub-dirs only; bare `<p>` would have created HLT-010 suppression hole at `apps/mobile/.env`. |
| R2-2 | Pin mobile-sub-root candidate-detection predicate | Normative algorithm with explicit exclusion list (`.git`, `node_modules`, `target`, dot-prefixed dirs). |
| R2-3 | Fix capture-bundle file lifecycle contradictions | Moved current-measurement to `agent/baselines/current.bundle-size.<platform>.json` (not `target/jankurai/...`); resolved git-ignore-vs-committed contradiction. |
| R2-4 | Remove HLT-049 from `mobile-fast.rules_covered` | HLT-049 now lives only in `mobile-bundle`. |
| R2-5 | Fix Expo-managed iOS-only Android-permission gap | Added §B test row for Expo-managed both-platforms; clarified HLT-045 routing scans `app.json` even when `android/` is absent. |
| R2-6 | Fix 4a stub catalog vacuous-test problem | Replaced subset-weakening with growing `REGISTERED_MOBILE_IDS` constant; each sub-commit appends one ID and asserts equality. |
| R2-7 | Defer `jankurai capture-bundle` subcommand | Deferred to follow-up PR; v1 ships only detector + `--current-bundle-size` flag. |
| R2-8 | Add design-redirect path to RFC escalation | Added third escalation outcome (substantive design redirect → new `docs/decisions/` entry). |
| R2-9 | Remove HLT-051 opt-in live-CDN flag from v1 | Removed `--validate-deeplink-trust=live` from v1 entirely (now v2 promotion criterion only); resolved §6.7 vs §7.1 contradiction. Extended §7.1 redaction to platform-manifest identifiers. |
| R2-10 | Specify owner-map absent-file behavior for HLT-045 | Normative bootstrap behavior: silently skip unknown-owner mode, emit one-shot soft advisory. |
| R2-11 | First-run-story numbers two-pass authoring | Commit 3 ships `<populate from §12.3>` placeholders; commit 7 fills in after dogfood. §12.2 grep-gate prevents shipping placeholders. |
| R2-12 | Specify or defer `mobile-e2e` lane | Specified as v1 name-only placeholder with skeletal stanza (echo command, empty `rules_covered`). |
| R2-13 | Fix §6.6 §H stale test-name reference | `hlt045_two_modes_…` → `hlt045_three_modes_…`. |
| R2-14 | Adopt tiered FP ceilings for §12.3 dogfood | Hard ≤5%, soft presence ≤20%, heuristic ≤40%. Remediations: recalibrate / downgrade. |

---

## Round 3 hardening (R3-1 .. R3-16)

Driven by 3× Opus reviewers re-reviewing the post-R2 plan.

| ID | Subject | Outcome |
|---|---|---|
| R3-1 | Pin native-API surface index as v1 deliverable | `agent/mobile-native-api-surface.toml` now in §6.4 routing, §10 commit 4h scope, §13 schema-deferral list. Normative stanza shape (no JSON schema in v1). Malformed-file handling = `mode: surface-index-malformed` finding at medium/soft. Maintenance contract in `BAD_EXPO.md`. |
| R3-2 | Fix mobile-e2e false-green hazard | Lane command now `echo … && exit 2` (non-zero by design). Added §6.6 assertion that no test-map entry routes any path to `mobile-e2e` in v1. timeout_seconds dropped 60 → 10. |
| R3-3 | Resolve REGISTERED_MOBILE_IDS location ambiguity | Pinned to top of `crates/jankurai/tests/mobile_bad_behavior.rs` as `pub const`. `mobile_common.rs` rejected (pub(crate) cross-crate invisibility). One-append-per-sub-commit rule pinned. |
| R3-4 | Per-sub-commit test landing map | Replaced "bucket C → commit 4" with detailed per-sub-commit table. Per-rule tests land in the rule's owning sub-commit (4b–4j); cross-cutting tests land at 4j. 4a-specific landing rules enumerated. |
| R3-5 | Specify `--current-bundle-size` CLI surface | Lives on `jankurai audit`; repeatable per-platform; platform inferred from file content; absent path = silent skip. No `--current-bundle-size-{ios,android}` variants. |
| R3-6 | Reconcile absent-owner-map advisory with HLT-003 | Documented that HLT-003 fires globally in absent-owner-map scenario; HLT-045 advisory is auxiliary, not replacement. §6.6 test now asserts both HLT-003 and HLT-045 fire. |
| R3-7 | Add HLT-047 storage-key redaction to §7.1 | Extended §7.1 scope to HLT-044 + HLT-047 + future rules. New `storage-key-pattern: <pattern-id>` evidence shape. New sibling test `mobile_storage_evidence_does_not_carry_key_name`. |
| R3-8 | Pin §7.1 manifest-key pointer syntax per file format | JSON files → RFC 6901 JSON Pointer; Info.plist → slash-joined plist key path; AndroidManifest.xml → XPath 1.0. FindingBuilder takes a `PointerFormat` enum + string. New `mobile_manifest_evidence_does_not_carry_identifier_values` test. |
| R3-9 | Add "remove from v1" remediation for heuristic-tier FP failures | §12.3 now has four remediations (recalibrate / path-scope / downgrade / remove-from-v1). Remove-from-v1 spells out the cross-cutting cleanup steps. ID slot is reserved, not recycled. |
| R3-10 | Add path-scoped suppression remediation for hard-rule FP failures | `[[mobile_allowlist]]` section in `agent/owner-map.json` for hard rules (HLT-044 specifically). Documented in `BAD_MOBILE.md` as the v1 escape valve. Heuristic/soft-presence tiers don't get allowlists. |
| R3-11 | Specify partial-commit state on RFC design-redirect | Branch abandoned in place; existing commits preserved as history; redirected plan's §10 explicitly states salvage strategy if any. No history-rewriting on the abandoned branch. |
| R3-12 | Rename commit 7 + add profile-doc fill-in bullet | Commit 7 subject now includes "first-run-story numerical fill-in." Explicit §10 bullet list for commit 7 scope. |
| R3-13 | Fix dogfood ordering — between 4j and 6 | Normative: dogfood runs **after 4j and before 6**, not 6→7. Documented dogfood-driven downgrade workflow (interactive rebase of commits 1/3/4a/6 rather than mid-branch fixup commits). |
| R3-14 | Add user-persona paragraph to §1 | Two personas pinned: primary (small TS-on-RN team using `jankurai audit` locally + in CI) and secondary (Jankurai contributor running audit against third-party repo). Out-of-scope personas listed. |
| R3-15 | Bump absent-owner-map advisory to severity:medium | Bumped from `severity:low` to `severity:medium` (still `hardness:soft`). Adopter dashboards filter `low` by default; the advisory exists to signal bypass-mitigation disabled state. |
| R3-16 | Tighten `mobile_lane_and_test_map_are_routed` assertion | Union of `rules_covered` across `mobile-fast` + `mobile-bundle` equals `{HLT-044..052}` exactly; `mobile-e2e.rules_covered` asserted **empty** so accidental additions can't silently satisfy the coverage assertion. |

---

---

## Round 4 hardening (R4-1 .. R4-14)

Driven by 3× Opus reviewers re-reviewing the post-R3 plan.

| ID | Subject | Outcome |
|---|---|---|
| R4-1 | Fix mobile_allowlist artifact (TOML-in-JSON contradiction + security spec) | **Structural fix.** R3-10 prescribed `[[mobile_allowlist]]` in `agent/owner-map.json` — TOML syntax in a JSON file with `additionalProperties: false`. Replaced with dedicated `agent/mobile-allowlist.toml` + new schema (§6.8). Three finding modes (overdue, unknown-owner, malformed) mirroring HLT-045's pattern. Allowlist suppresses HLT-044 hits but is itself audit-visible (audit summary records suppressed-count). Lands in commit 2 (schema) + 4b (file). |
| R4-2 | HLT-047 pattern enum normative + adopter docs | Pinned regex shapes per pattern-id (`looks_like_credential` / `_token` / `_session` / `_pii`) with dispatch order (credential→token→session→pii, first match wins). Added `hlt047_pattern_dispatch_order_is_credential_token_session_pii` test. Required `BAD_MOBILE.md` HLT-047 + HLT-044 entries enumerate the pattern classes with example shapes — closes the adopter-evidence-lookup gap. |
| R4-3 | Move JANKURAI_STANDARD rule-table to commit 2 | The `every_rule_id_is_documented_in_the_standard` test (§6.6 §F) covers new IDs automatically. If standard updates only in commit 6, test is red across every 4b–4i sub-commit. Split §9.1: rule-table additions land in commit 2 (alongside schemas); version-manifest bump stays in commit 6. Updated F-bucket commit mapping to 4j. |
| R4-4 | Fix HLT-050 confidence test vs malformed-file contradiction | §6.7 malformed-index finding emits at `confidence: high`; §6.6 `hlt050_emits_below_high_confidence` asserts every HLT-050 emits at `confidence: medium`. Scope the test's medium-assertion to per-payload findings (filter by `mode: surface-index-malformed` evidence label). Added paired test `hlt050_surface_index_malformed_emits_setup_error_finding` for the high-confidence path. |
| R4-5 | Interactive rebase PowerShell + agent guidance | Added "Rebase mechanics" subsection with three approaches: (1) interactive rebase with editor on PowerShell, (2) scripted `$env:GIT_SEQUENCE_EDITOR`, (3) non-interactive `git revert` fallback for remove-from-v1. Noted workflow is human-contributor-only (agent harness forbids `git rebase -i`). Added HLT-035 composition note: unpushed-branch rewrite is not a HLT-035 violation. |
| R4-6 | §12.3 remediation decision table | Replaced "preference order" prose with normative table: rule-tier × FP rate band → remediation. Hard rule 5–6.25% → recalibrate; 6.25–10% → path-scope; >10% → downgrade. Heuristic 40–50% → recalibrate once; >50% → remove-from-v1. Rule of thumb: ≤1.25× over ceiling = recalibrate; >1.25× = jump tier. One recalibration pass max per row. |
| R4-7 | Clarify team-mobile as adopter placeholder | Added §6.4 paragraph: `team-mobile` is a placeholder used in examples; Jankurai's own owner-map uses maintainer's actual handle (`@neverhuman`). Adopters substitute their own team IDs. Surface-index maintenance contract in `BAD_EXPO.md` cites the actual maintainer handle. §6.6 hermetic tests still use `team-mobile` (fine because tempdir). |
| R4-8 | Default mobile-e2e out of both profile lane lists | Both `expo-ts.json` and `rn-bare-ts.json` ship with `mobile-e2e` omitted from BOTH `requiredLanes` AND `optionalLanes`. Lane stays registered in `proof-lanes.toml` so §8 tool-adoption (`maestro`/`detox`) entries resolve, but no default invocation runs it. Adopters who want E2E opt in explicitly via local profile override. Prevents secondary-persona surprise-failure. |
| R4-9 | Third assertion on HLT-010 non-doubling test | Added part-3 assertion: a non-secret-pattern HLT-010 trigger inside the mobile sub-root still fires under HLT-010. Closes the failure mode where a wrong implementation (`if is_mobile_path(p) { return; }` at top of HLT-010) would pass parts 1+2 but blanket-suppress HLT-010 in mobile paths. |
| R4-10 | Clarify 4a vs 4b test-file creation | Pinned that `crates/jankurai/tests/mobile_bad_behavior.rs` is **created in 4b**, not 4a. 4a's `cargo test` runs cleanly because bucket B tests live in `mobile_common.rs`'s `#[cfg(test)]` block and bucket E2 extends existing `schema_contracts.rs`. Updated `REGISTERED_MOBILE_IDS` per-sub-commit list: 4a has no constant (file doesn't exist); 4b creates the file with the first entry. |
| R4-11 | Frame §6.7 as v2-concern for v1 readers | Added blockquote audience note at top of §6.7: "This section is non-actionable for v1 adopters; it pins the promotion contract for future Jankurai maintainers." Adopters consult relevant `BAD_*.md` entry instead. |
| R4-12 | Update flip-flop watch | Added two patterns to the watch: (1) §13 deferral-list growth — cumulative scope-reduction is a flip-flop risk if a future round re-includes something; (2) convergent restatements — HLT-051 "no v1 opt-in flag" is now stated in 3 places (§6.7, §7.1, §13); a consolidation that accidentally relaxes one should be caught. |
| R4-13 | Tighten REGISTERED_MOBILE_IDS ordering invariant | Added sort-assertion to `mobile_catalog_entries_reference_stable_hlt_rules`: constant must be in ascending HLT-ID lexicographic order at every sub-commit. Catches the rebase-reorder failure mode where a 4b inserting HLT-045 before HLT-044 would still equal a one-element expectation but be the wrong rule. |
| R4-14 | Polish — XPath namespace, FindingBuilder API sketch, version reconciliation | (a) §7.1 XPath example now notes the Jankurai XPath layer pre-binds `android` namespace; documents both namespace-aware and `local-name()` fallback forms. (b) Added 30-line `FindingBuilder::evidence_redacted` API sketch with `PointerFormat` enum, `RedactedEvidence` variants, and HLT-051/HLT-045 call-site examples. (c) §6.7 `rn_min_version="0.74"` reconciled with §3 HLT-048 "RN ≥ 0.82" — surface index is a pattern catalog, HLT-048 is a configuration-currency rule; different thresholds, different purposes. |

---

---

## Round 5 hardening (R5-1 .. R5-17)

Driven by 3× Opus reviewers re-reviewing the post-R4 plan. All
three reviewers reported "no flip-flops detected" against the R4
watch list.

| ID | Subject | Outcome |
|---|---|---|
| R5-1 | Fix §6.6 test↔commit map — 6 R3/R4-introduced tests missing | **Structural.** Added 6 rows for `hlt044_allowlist_*` (3 tests + 1 new over-use test), `hlt047_pattern_dispatch_order`, `mobile_storage_evidence_does_not_carry_key_name`, `mobile_manifest_evidence_does_not_carry_identifier_values`. Exactly the failure mode the change log predicted for R5. |
| R5-2 | Add allowlist over-use meta-rule (`mode: allowlist-overbroad`) | **Structural security gap.** R4-1's per-entry hygiene didn't catch aggregate abuse. Added fourth allowlist mode firing on (a) single entry suppresses ≥10 candidates, (b) glob has `**` at depth ≤2 below mobile root, (c) cumulative suppression >50% of HLT-044 candidates. severity:medium, hardness:soft. New `hlt044_allowlist_four_modes_overbroad_fires` test. |
| R5-3 | Fix Approach 2 PowerShell escaping | R4-5 shipped broken inline `-Command` syntax (3 concrete bugs: unbalanced quotes, `\|` grep-BRE not .NET, `$args[0]` empty in `-Command`). Replaced with external `tools/mark-edit.ps1` + `GIT_SEQUENCE_EDITOR` pointing at `-File`. |
| R5-4 | Fix §12.3 decision table 1.25× off-by-one for hard tier | Hard tier had a path-scope band 6.25–10% not derivable from the 1.25× principle. Reconciled by making the 1.25× rule apply to all tiers for recalibrate-vs-jump-tier; hard rules additionally get path-scope as an extra tier (HLT-044-specific accommodation explicitly documented). |
| R5-5 | Pin §6.8 allowlist fixtures as tempdir | The four `hlt044_allowlist_*` tests use tempdir synthetic fixtures, mirroring `hlt045_owner_map_absent_…` pattern. §G count unaffected. |
| R5-6 | §6.4 add mobile-allowlist schema to routing list | One-line addition next to other mobile schemas. |
| R5-7 | §7.1 XPath single-quote escaping | Documented detector responsibility for choosing quoting style at emit time when attribute value contains `'`. `concat()` workaround for mixed-quote case. |
| R5-8 | §6.6 §H per-tuple assertion clarification | Added explicit H-per-tuple row: `mobile-permissions-fail` per-tuple presence lands at 4c (fixture's owning sub-commit), not 4j. |
| R5-9 | §6.8 suppressed-count output-format pin | Pinned as free-text markdown line: `HLT-044 allowlist-suppressed: N matches across M entries`. No new schema field; commit-2 scope unchanged. Also added top-level-malformed-file handling mirror to §6.7. |
| R5-10 | Add §10.0 cheat sheet | Added 30-line cheat sheet at top of §10: commit list with per-commit self-test command + per-sub-commit checklist + §12.3 remediation paths + rebase mechanics summary. §10 now has navigable entry surface. |
| R5-11 | HLT-047 BAD_MOBILE.md remediation subsection requirement | Added action-guidance requirement: each pattern class must have a "Remediation" subsection with secure-storage replacement (Keychain/EncryptedSharedPreferences), explicit note that HLT-047 has no v1 allowlist, and a 5–10 line example PR diff. Same requirement for HLT-044 patterns. |
| R5-12 | team-mobile forward reference at first use | Added inline parenthetical at §6.3 first use (line 851) and §6.7 maintenance-contract use, both pointing forward to §6.4's team-ID convention paragraph. |
| R5-13 | §12.3 PR-description recalibration-count field | Required field: `HLT-XXX recalibration passes: N` per modified rule. §12.2 grep-gate extended to check presence. Self-enforces the "one pass per row" discipline. |
| R5-14 | §6.8 proof_path bootstrap example | Added bootstrap path: `jankurai init` scaffolds `agent/allowlist-justifications.md` stub with heading structure; first allowlist entries point `proof_path` into that stub. Reduces friction for fresh-repo adopters without weakening the schema requirement. |
| R5-15 | §1 secondary persona expanded | Split secondary into two related operators: (a) Jankurai contributor implementing this PR (runs §10 + §12.3 + rebase mechanics), (b) third-party evaluator (gets §7.1 redaction protection). Both share audit-output contract. |
| R5-16 | §10 4b heaviest-commit rationale | Documented that 4b has ~12 surfaces and is intentionally heaviest because HLT-044 carries three load-bearing infrastructures (HLT-010 non-doubling, redaction API first consumer, allowlist artifact). Reviewers should expect 2–3× the review time vs 4c–4j. |
| R5-17 | Update change log | This row. |

---

---

## Round 6 hardening (R6-1 .. R6-11)

Driven by 3× Opus reviewers re-reviewing the post-R5 plan. All
three reviewers confirmed **zero flip-flops** against the R5
watch list (now 13 named signals). Two reviewers verdicted
"polish-only with one structural carve-out"; one verdicted "not
polish-only — six items, but all within one round of convergence."

| ID | Subject | Outcome |
|---|---|---|
| R6-1 | Fix `agent/allowlist-justifications.md` generatedPaths gap | **Structural — predicted by change log.** Added the path to both profile templates' `generatedPaths`; added §5 bootstrap-stub specification (full markdown stub shape + heading templates); pinned `mergePolicy` as inferred `keep-existing`; added §6.4 routing entry; added §6.6 bucket A test `mobile_profiles_declare_allowlist_justifications_stub_in_generated_paths`; expanded §10 commit-3 subject to name the stub explicitly. |
| R6-2 | Pin allowlist-overbroad cumulative-ratio formula | Replaced "50% of HLT-044 candidates" prose with explicit `suppressed / (suppressed + emitted) > 0.5` (strict inequality), bounded form, divide-by-zero guard. Added fourth `(d) zero-candidate boundary` sub-fixture to `hlt044_allowlist_four_modes_overbroad_fires`. |
| R6-3 | Enforcement test for BAD_MOBILE.md remediation content | Added §6.6 §F test `bad_mobile_md_carries_remediation_subsections_for_hlt044_and_hlt047` that parses the markdown, asserts each pattern-class has a `### Remediation` H3 within 30 lines, ≥1 bullet matching `/Keychain|EncryptedSharedPreferences|SecureStore|env var/`, ≥1 fenced code block. Lands in 4j. ~30 lines. |
| R6-4 | Cheat-sheet commit-2 drift | One-word fix: §10.0 commit-2 row now says `JANKURAI_STANDARD + agent-native-standard rule-table extension`. |
| R6-5 | Mobile-allowlist schema test landing clarification | Added explicit `E1-allowlist-realrepo` table row: real-repo validation lands in 4b (when the empty TOML file is created); commit 2 ships schema + synthetic-fixture validation only. |
| R6-6 | Add `mobile_allowlist_schema_parses_and_fixture_validates` to §6.6 §E1 | Closed the parallel gap to R5-1: added the test name to §E1's enumerated list, with full negative-case spec (extra field, missing required, rule_id outside enum, malformed expires). |
| R6-7 | `tools/mark-edit.ps1` provenance | Pinned as uncommitted contributor-local helper. Not tracked under owner-map (would fire HLT-003). Two acceptable locations (in-repo `tools/` with local-gitignore, or out-of-repo `$HOME/.jankurai/scripts/`). Approach 2 is a personal CI recipe, not a v1 PR deliverable. |
| R6-8 | HLT-047 false-positive closure path | Extended `agent/mobile-allowlist.toml` `rule_id` enum to include `HLT-047-MOBILE-STORAGE` with a tight `path_glob` constraint (**no `**` segments**). Schema enforces per-rule-id conditional. Detector contract updated to consult allowlist for both HLT-044 and HLT-047. §12.3 path-scope band rewritten to list both rules with their respective FP classes. Closes the "HLT-047 false positive re-emits every audit" gap without weakening the "no allowlist for soft/heuristic" invariant. |
| R6-9 | Allowlist signal taxonomy table | Added single canonical 6-row table to §6.8 (signal label / trigger / severity / mode label / what-to-do). Required in `BAD_MOBILE.md` HLT-044 verbatim. R6-3 test extended to assert table presence. |
| R6-10 | Polish bundle | §9.4 CHANGELOG bullet adds `mobile-allowlist` schema + new CLI flags. §10.0 decision-rule reworded (1.25× applies to all tiers; jump-tier paths differ). §10.0 ↔ §10.1 sync note added. Cheat-sheet 4i row no longer mentions Android-XPath (asymmetric). |
| R6-11 | Update change log | This row. |

---

---

## Round 7 hardening (R7-1 .. R7-6) — LOOP CONVERGENCE ROUND

Driven by 3× Opus reviewers re-reviewing the post-R6 plan. **All
three reviewers verdicted polish-only / "ship it"** — the first
round of the loop where the convergence verdict was unanimous.
Zero structural items, zero flip-flops. R6's prediction of
"0 structural, ≤3 local prose-polish items" was met exactly.

| ID | Subject | Outcome |
|---|---|---|
| R7-1 | Add table-assertion clause to §6.6 §F R6-3 test spec | Three-line addition closing the predicted-by-R6 gap: §6.8 claimed the `bad_mobile_md_carries_remediation_subsections_for_hlt044_and_hlt047` test asserts the signal-taxonomy table, but the §6.6 test spec didn't list it. Now lists 6 taxonomy-row label substring matches alongside the Remediation-subsection assertions. Test grew from ~30 → ~40 lines. |
| R7-2 | Pin HLT-044/HLT-047 allowlist precedence + per-rule aggregation | Convergent R1-S2 + R3-S2. Detector contract now explicitly states: entries are rule-scoped (HLT-044 entry doesn't suppress HLT-047 candidates and vice versa); `mode: allowlist-overbroad` sub-conditions compute per-rule_id; HLT-047 cannot fire the glob-depth sub-condition (its schema constraint already rejects `**`); suppressed-count summary lines are per-rule. Closes the multi-rule edge cases R6-8 introduced but didn't state. |
| R7-3 | Add HLT-047 allowlist tests + extend schema negative cases | Added two new §C cross-tests landing in 4e: `hlt047_allowlist_suppresses_matched_path` (tempdir fixture proving HLT-047 entries scope to HLT-047 candidates) + `hlt047_allowlist_rejects_double_star_glob` (proving the per-rule conditional schema constraint fires `mode: allowlist-malformed` on HLT-047 `**` while HLT-044 `**` passes). Extended R6-6's negative-case enumeration with the parallel-stanza assertion. |
| R7-4 | Add §6.8 signal taxonomy intro + actionable "what to do" pointers | Adopter-friendliness fix. Added 4-paragraph reader's guide before the table (three contexts: audit summary, repo-score.json findings, PR review); pointed each "What to do" cell at canonical docs anchors (`agent/allowlist-justifications.md` stub, schema file, §12.3 dogfood evidence, BAD_MOBILE.md HLT-044 Remediation). Closes R3-S3. |
| R7-5 | Polish — 4b cheat-sheet test count + commit-3 row + commit-4b subject | (a) §10.0 commit-4b row changed "3-mode + over-use tests" to "4 allowlist tests (suppress / 3-mode / over-use / absent)" for accuracy; (b) §10.0 commit-3 row mentions `agent/allowlist-justifications.md` stub; (c) §10.1 commit-4b subject expanded to mention all four allowlist tests + 3-part non-doubling + evidence redaction. Persona language drift deferred — all three R7 reviewers verdicted it as essentially absent / stylistic only. |
| R7-6 | Update change log + declare loop convergence | This row. Marks the loop as CONVERGED at R7. Future maintenance edits use the flip-flop watch as a checklist for not-regressing but the active review-harden loop stops. |

---

## Final loop summary

| Round | Items | Structural | Growth | Flip-flops | Convergence verdict |
|---|---|---|---|---|---|
| 1 | 15 | reshape | +38% | — | initial hardening |
| 2 | 9 | 2 | +16% | 0 | localizing |
| 3 | 16 | 2 | +17% | 0 | localizing |
| 4 | 14 | 1 | +18% | 0 | nearly polish |
| 5 | 17 | 1–2 | +11% | 0 | converging |
| 6 | 9 | 1 | +6% | 0 | convergence round |
| 7 | **3** | **0** | **+3%** | **0** | **CONVERGED — ship it** |

**Trajectory shape:**
- Item count peaked at R5 (17), then halved each round: R6=9, R7=3.
- Growth rate fell monotonically after R3: 18% → 11% → 6% → 3%.
- Structural item count fell monotonically: 2 → 2 → 2 → 1 → 1–2 → 1 → **0**.
- Flip-flop count: **0 across all six monitored rounds** (R2–R7).
- Prediction accuracy: every named R6 → R7 prediction hit, and
  the R7 prediction's "≤3 local items" was met exactly.

**The hardening loop converged in 7 rounds.** Plan grew from
1,517 lines (R0) to 4,007 lines (R7) — 2.64× growth, all
additive. The change log captures the full provenance of every
substantive edit and the rationale for every deferral.

The plan is ready to gate on the maintainer RFC verdict per §1.

---

## Flip-flop watch

Tracks items that have been reversed, re-introduced, or oscillated
across rounds. **No true flip-flops have occurred so far** — every
item below is on a single iterative-refinement trajectory, not a
back-and-forth. Recording them anyway so future rounds can detect
emerging oscillation.

### Iteratively-touched surfaces (multiple rounds, single direction)

**1. `mobile-e2e` lane** — touched in every round, but on a single
trajectory toward "honest placeholder":
- R1: name only, no spec.
- R2 (R2-12): spec'd as skeletal placeholder with `command="echo
  'mobile-e2e v1 placeholder …'"`, `rules_covered = []`,
  `timeout_seconds = 60`.
- R3 (R3-2): added `&& exit 2` to prevent false-green; tightened
  `timeout_seconds` to 10; added §6.6 assertion forbidding any
  test-map entry from routing to the lane.
- **Watch**: if a future round removes the lane entirely after
  three rounds of spec'ing it, that would be a real flip-flop.
  Likelihood: low — the lane is referenced from profile-doc
  `optionalLanes` and §8 tool-adoption (`maestro`/`detox`); removing
  it would force cleanup across those too. Defer-but-keep is the
  stable equilibrium.

**2. Commit-4 sub-commit gating** — touched in every round, single
trajectory toward "per-rule per-sub-commit equality":
- R1: 4a–4j split offered as optional.
- R2 (R2-6): made mandatory; introduced subset-weakening on the
  catalog identity test.
- R3 (R3-4 + R3-3): replaced subset-weakening with growing
  `REGISTERED_MOBILE_IDS` constant equality check; pinned constant
  location to test file; replaced "bucket C → commit 4" with
  detailed per-sub-commit landing map.
- **Watch**: this surface is now load-bearing for build-pipeline
  correctness; if a future reviewer recommends collapsing the
  split or relaxing the equality bar, treat that as a real
  flip-flop signal (the trajectory has been toward tighter
  per-sub-commit gates).

**3. `jankurai capture-bundle` subcommand** — clean deferral, not
flip-flop:
- R1 (R1-1): added as in-scope for the v1 PR, alongside HLT-049
  detector.
- R2 (R2-7): deferred entirely to a follow-up PR. v1 ships only
  the detector + `--current-bundle-size` flag. Documented in §13.
- R3: untouched on this surface (added CLI spec for the flag in
  R3-5 but no change to deferral status).
- **Watch**: if a future round reintroduces capture-bundle as
  in-scope without explicit rationale for the change, that's a
  flip-flop. The current trajectory is "single-PR scope reduction
  via deferral."

**4. HLT-050 graduation dependency** — clean direction change in
response to user instruction (not a reviewer flip-flop):
- R1 (R1-7): graduation tied to a separate "corpus-audit project."
- R2 (R2-0): all corpus-audit references stripped per **user
  direction** (the corpus-audit project is unrelated to this plan).
  Replaced with self-contained `agent/mobile-native-api-surface.toml`.
- R3 (R3-1): pinned the surface index as a v1 deliverable with
  full spec (stanza shape, routing, malformed-file handling,
  maintenance contract).
- **Watch**: not a flip-flop signal because the change was
  user-directed, not reviewer-driven. If a future round suggests
  re-introducing an external dependency for HLT-050 graduation,
  that's a flip-flop with the user direction.

### Section-level rework counts

Sections touched in multiple rounds (≥2):
- §1 (preamble + RFC gate): R1, R2, R3 — escalation, design-redirect,
  partial-commit, persona. Each round added clarification, not
  reversal.
- §5 profile docs: R1 (first-run story added), R2 (two-pass
  authoring), R3 (no change). Single trajectory.
- §6.1 `MobileSurface`: R1 (import-graph clause), R2 (dropped bare
  `<p>` from `is_mobile_path`, added candidate predicate), R3 (no
  change). Single trajectory.
- §6.3 HLT-045: R1 (third mode added), R2 (absent-owner-map
  behavior), R3 (severity bump + HLT-003 composition). Single
  trajectory — each round adds defense-in-depth.
- §6.5 bundle-size: R1 (measurement source pinned), R2 (capture
  deferred), R3 (CLI surface spec). Single trajectory.
- §6.6 test inventory: every round. Per-sub-commit map (R3) is
  the biggest reshape.
- §6.7 graduation contracts: R1 (added with corpus-audit dep), R2
  (corpus-audit removed, self-contained), R3 (HLT-050 surface
  index pinned as v1 deliverable). Direction change in R2 driven
  by user direction, not reviewer flip-flop.
- §7.1 redaction: R1 (added for HLT-044), R2 (extended to manifest
  identifiers), R3 (extended to HLT-047 + per-file-format pointer
  syntax). Single trajectory — defense expanded each round.
- §10 commit ordering: every round. Most-touched section but on a
  single trajectory toward tighter per-sub-commit gating.
- §12.3 dogfood: R1 (added as PR-blocking gate), R2 (tier ceilings
  added), R3 (four remediations + dogfood ordering pinned).
- §13 deferral list: every round, growing each time. Not flip-flop;
  each deferral is a deliberate scope reduction.

### Genuine flip-flop signals (archival reference for future maintenance edits)

The loop converged at R7, so these signals no longer drive active
review rounds. They remain as a checklist for any maintenance edit
to verify it does not re-open a closed decision. Maintenance PRs
touching §3, §6.1, §6.3, §6.5, §6.7, §6.8, §7.1, §10, §12.3, or
§13 should grep this list to confirm no signal is tripped.

These would be red flags if they appeared:

- **`mobile-e2e` removed from v1 entirely** after four rounds of
  spec'ing the placeholder. (R4 strengthened the placeholder by
  defaulting it out of profile lanes — that's narrowing, not
  removal.)
- **Commit 4 sub-commit split collapsed** back to a single commit
  after four rounds of tightening.
- **Capture-bundle subcommand re-introduced as in-scope** without
  explicit decision-entry justification.
- **HLT-051 live-CDN flag re-introduced into v1** after R2 removed
  it. The "no v1 opt-in flag" statement now lives in three places
  (§6.7, §7.1, §13) per R4-12; a consolidation that accidentally
  relaxes any one of them is the flip-flop signal.
- **Subset-weakening on `REGISTERED_MOBILE_IDS`** re-introduced.
  (R4-13 added a sort-assertion on top of equality; further
  weakening would now require also defeating the sort check.)
- **HLT-046 or HLT-051 promoted back to `hardness:hard`** without
  the §6.7 promotion criteria being satisfied.
- **`mobile_allowlist` re-introduced into `agent/owner-map.json`**
  after R4-1 moved it to its own file. (Reviewers from previous
  rounds suggested this; the decision to use a dedicated TOML is
  load-bearing for the security review process.)
- **Path-scoped allowlist extended to soft / heuristic rules in
  v1** — explicitly forbidden by §12.3 / §6.8. Heuristic rules
  with high FP rates should be removed-from-v1, not allowlisted.
  (R6-8 extended the allowlist to HLT-047, which is **hard-tier**;
  this is consistent with the invariant. The watch fires only on
  extension to **soft** or **heuristic** rules.)
- **JANKURAI_STANDARD rule-table addition moved back to commit 6**
  after R4-3 split it. The split is required for the
  `every_rule_id_is_documented_in_the_standard` test to stay
  green across 4b–4i.
- **HLT-047 pattern dispatch order changed** without re-running
  dogfood. The order (credential→token→session→pii) is biased
  toward security-sensitivity and is asserted by a §6.6 test.
- **`mode: allowlist-overbroad` removed or weakened from `severity:
  medium` to `severity: low`** (added in R5-2 as the
  aggregate-abuse defense for the v1 escape valve). The medium
  tier is what survives standard severity filters.
- **HLT-047 BAD_MOBILE.md remediation requirement weakened to
  enumeration-only** (R5-11 added secure-storage replacement +
  example PR diff requirements on top of just enumeration).
- **§12.3 PR-description recalibration field made optional** (R5-13
  made it required; weakening returns the "one pass per row"
  discipline to honor system).

None of these are present in the current round. If any appears in a
future review's substantive findings, surface it explicitly as a
flip-flop before deciding to act on it.

**R7 verification results — all three reviewers confirmed zero flip-flops** (final monitored round):

- R1 (technical): "None. Spot-checked against every signal in the
  R6 watch list." Listed: mobile-e2e exit-2 placeholder; commit-4
  split mandatory; capture-bundle deferred; HLT-051 no-v1-CDN
  triple-stated in §6.7/§7.1/§13; REGISTERED_MOBILE_IDS equality
  + sort assertion; mobile_allowlist remains in dedicated TOML;
  allowlist scope hard-tier-only invariant intact; HLT-047
  dispatch order unchanged. ✓
- R2 (execution): "None. Verified against all 13 named signals in
  the change log's R6 watch list." Same enumeration as R1. ✓
- R3 (product/UX): "None. Verified against the named signals."
  Noted R6-8's hard-tier extension to HLT-047 is consistent
  with the "hard rules only" invariant, not a violation. ✓

The loop sustained **zero flip-flops across all six monitored
rounds** (R2 through R7). Six consecutive rounds of zero
regressions on every named decision is the strongest convergence
signal the loop can produce.

**R6 verification results — all three reviewers confirmed:**

- R1 (technical): "None. Verified against every named signal in the
  change log's R5 watch." ✓
- R2 (execution): "None of the named flip-flop signals are present.
  Spot-checked: `mobile-e2e` still spec'd as exit-2 placeholder
  (line 354-360), still defaulted out of profile lanes,
  routing-forbidden assertion intact; commit-4 sub-commit split
  intact at 4a–4j with mandatory framing; capture-bundle still
  deferred; HLT-051 'no v1 opt-in flag' stated in §6.7, §7.1, §13
  — all three sites consistent; `REGISTERED_MOBILE_IDS` equality
  + sort assertion both retained; `mobile_allowlist` remains in
  `agent/mobile-allowlist.toml`, not in owner-map.json; allowlist
  scope still restricted to HLT-044 only (note: R6-8 extended to
  HLT-047 with a hardness-tier consistent extension, not a
  violation); allowlist-overbroad still at severity:medium;
  HLT-047 BAD_MOBILE.md remediation still requires secure-storage
  + no-allowlist note + PR diff; §12.3 recalibration field still
  required." ✓
- R3 (product/UX): "None. Allowlist still in `agent/mobile-allowlist.toml`,
  not in owner-map.json. Allowlist now extends to HLT-047 (R6-8) but
  HLT-047 is hard-tier so the 'HLT-044 only' invariant phrased in
  R3-10 / R4-1 actually said 'hard rules only' — extension to a
  second hard rule is consistent. HLT-051 deferred in three sites.
  HLT-047 dispatch order intact. Subset-weakening not present;
  sort assertion retained. `mobile-e2e` lane remains spec'd as
  exit-2 placeholder." ✓

Note on R6-8: extending the allowlist to HLT-047 is **not** a
flip-flop against the "Path-scoped allowlist extended to soft /
heuristic rules in v1" signal. That signal forbids extending to
**soft / heuristic** tiers; HLT-047 is **hard-tier**, and the
underlying invariant is "hard rules may have escape valves; soft
and heuristic must not." R6-8 stays within that invariant. The
flip-flop watch is updated below to phrase this more precisely.

**R5 verification results — all three reviewers confirmed:**

- R1: "None [detected]. Checked against every named signal in the
  change log's R4 watch." ✓
- R2: "None. Verified each of the named watch items against
  current §3/§5/§6.7/§7.1/§13/§6.8." ✓
- R3: "None. R4-1 moved the allowlist into its own TOML file (per
  the change log's named flip-flop signal); this round confirms
  it remains in `agent/mobile-allowlist.toml`. Allowlist is
  restricted to HLT-044 only, matching R3-10's prohibition on
  extending to soft/heuristic tiers. HLT-051
  `--validate-deeplink-trust=live` remains deferred in all three
  sites. HLT-047 dispatch order remains credential→token→session→pii.
  Subset-weakening not present; sort assertion retained.
  `mobile-e2e` lane remains spec'd as exit-2 placeholder." ✓

### Patterns added to the watch in R4

Two new categories of flip-flop risk surfaced by R4 reviewers but
not yet observed as actual reversals:

- **§13 deferral-list cumulative growth.** Every round since R1
  has added to §13 (capture-bundle in R2; mobile-native-api-surface
  schema, HLT-046 API coverage, HLT-051 CDN in R2/R3; mobile-e2e
  content in R3; HLT-050 promotion data in R3). The scope-reduction
  trajectory is the right direction, but a future round
  re-including a deferred item (e.g. "ship the surface-index
  schema; it's three lines of JSON Schema") would be a real
  flip-flop. Treat any future "re-include a §13 item" recommendation
  as a flip-flop signal requiring explicit justification.
- **Convergent restatements drift.** Several decisions are now
  stated in multiple places (HLT-051 no-v1-CDN in §6.7/§7.1/§13;
  HLT-050 v1 ships heuristic-only in §3/§6.7/§13; mobile-e2e
  v1-placeholder in §5/§13). A future round that "consolidates"
  these into one canonical statement is fine, but a consolidation
  that accidentally relaxes a decision (e.g. drops the "no v1
  opt-in" qualifier from §7.1 while keeping it in §6.7) is a
  silent flip-flop. R4 reviewers (R3 specifically) flagged this
  as a watch target.

---

## Convergence assessment

| Round | Substantive items | Top-N convergent (multi-reviewer) | Net direction |
|---|---|---|---|
| 1 | ~15 | ~6 | Initial hardening — large net positive change. |
| 2 | ~9 | 3 (mobile-e2e, REGISTERED_MOBILE_IDS, native-API index spec gap) | Smaller, more localized. |
| 3 | 16 | 4 (native-API v1 deliverable, per-sub-commit test landing, mobile-e2e false-green, REGISTERED_MOBILE_IDS location) | More items than R2, but most are 1–3 paragraph fixes. Two real structural items (R3-1, R3-4). |
| 4 | 14 | 2 (mobile_allowlist TOML-in-JSON, HLT-047 pattern enum + adopter docs) | Item count stable but structural density dropped to 1 (R4-1). 13 of 14 are local fixes. Two reviewers (R2, R3) verdicted "polish-only with carve-outs"; one (R1) verdicted "not polish-only" on the structural item alone. |
| 5 | 17 | 2 (stale test↔commit map, allowlist over-use meta-rule) | Item count slightly above R4 due to careful reading; structural density 1–2 (R5-1 was predicted; R5-2 is a security gap closed against R4-introduced surface). Growth rate dropped to +11% (vs R4's +18%). All three reviewers verified zero flip-flops. Verdicts: R1 "≤1 structural ✓"; R2 "not polish-only — S1 PowerShell + S2 table off-by-one"; R3 "not polish-only — one structural blocker, three UX issues." |
| 6 | 9 | 1 (generatedPaths gap — predicted) | **Lowest item count of the loop** (peak was R5's 17; R6 ≈ 50% drop). One structural item, predicted by the change log. Growth rate +6% — the smallest expansion of any round. Two of three reviewers verdicted "polish-only with one structural carve-out." Zero flip-flops. R6-8 extends allowlist to HLT-047 (hard-tier — consistent with the "hard rules only" invariant, not a soft/heuristic violation). |
| 7 | **3** | **0** | **Loop converged.** 0 structural items, 3 local prose-polish items, +3% growth (smallest of the loop). **All three reviewers verdicted "polish-only" / "ship it"** — first round with unanimous convergence verdict. R7-1 closed the predicted §6.6 table-assertion gap; R7-2 pinned the multi-rule precedence; R7-3 added the parallel HLT-047 tests; R7-4 added adopter-friendly framing to the signal taxonomy. No flip-flops. The change log's R6 predictions for R7 hit on every metric. |

Round 4's item count was 14 vs the predicted ≤5 — the prediction
was wrong. But the qualitative claim (mostly local fixes) was
right: 13 of 14 R4 items are 1–2 paragraph fixes. The **structural
density continued to drop** (R3 had 2 structural items; R4 has 1).
The prediction failure suggests that "≤N items" is the wrong
convergence metric; "≤N structural items" is the better one.

**Round 5 results vs R4 prediction:** the structural prediction
(≤1) was approximately correct (1–2 structural items, depending
on R5-2 classification — it's a security gap, debatably structural).
The local-item prediction (≤8) was off (R5 had 15 local). Two of
the three R5 predictions for structural-issue type also hit:
- "§10 commit ordering vs §6.6 test↔commit map" — predicted, became R5-1. ✓
- BAD_*.md content under-specification — predicted, became R5-11. ✓
- Cross-section dependency drift (§6.7 ↔ §6.8 ↔ §7.1 ↔ §12.3) — partially manifested in R5-3 (§10 broken PowerShell from R4-5) and R5-4 (§12.3 table off-by-one) but not the consolidation-drift I worried about. The "convergent restatements" risk (HLT-051 stated in 3 places) was specifically verified by R3 with no drift detected.

**Round 6 results vs R5 prediction:** all four R6 watch
predictions were validated:
- "§10.0 cheat sheet (R5-10) vs §10.1+ detail prose consistency" — predicted, became R6-4 (commit-2 row drift). ✓
- "`allowlist-overbroad` mode edge cases" — predicted, became R6-2 (divide-by-zero / undefined denominator). ✓
- "R5-11's BAD_MOBILE.md remediation requirement … no matching enforcement test" — predicted, became R6-3. ✓
- "`agent/allowlist-justifications.md` stub … doesn't appear in any `generatedPaths` list" — predicted, became R6-1. ✓

This is the first round where **every named prediction hit**, and
two of three reviewers explicitly verdicted "polish-only with one
structural carve-out." The structural item (R6-1) is itself a
predicted follow-through, not new structural surface.

**Round 7 results (final):** R6's prediction was 0 structural,
≤3 local items. R7 surfaced exactly **0 structural, 3 local**
items — the prediction hit on every metric for the first time.
All three reviewers verdicted "polish-only" / "ship it":

- R7-1 closed the §6.6 table-assertion gap (R6 predicted this).
- R7-2 pinned multi-rule precedence (convergent R1/R3 finding).
- R7-3 added the parallel HLT-047 allowlist tests.
- R7-4 added adopter-friendly intro to the signal taxonomy.
- R7-5 polished cheat-sheet rows for consistency.
- R7-6 (this entry) marks the loop as converged.

**No future rounds predicted or planned.** The loop converged at
R7. Maintenance edits to the plan should:

1. Grep the flip-flop watch list below to confirm no signal is
   tripped.
2. Update the change log only if the edit closes or re-opens a
   named decision; routine cross-reference fixes don't need
   change-log entries.
3. If a maintenance edit reopens substantive surface (new
   detectors, new artifacts, restructured commit ordering), run
   a single fresh review pass — not a multi-round loop — to
   verify no regressions.

The hardening loop's success criterion was "surface only polish
recommendations." That criterion was met at R7 by unanimous
reviewer consensus. The plan is ready for the §1 RFC verdict.
