# Mobile App Repo Support — Implementation Plan (rev 2)

**Supersedes the phased rollout in `docs/decisions/mobile_stack.md`** and the
first draft of this file. The original document split work into Phase 0 (RFC)
through Phase 5 (paper/release notes) and gated each phase on maintainer review
of the previous one. This plan folds the implementation work into a single
delivery; testing happens against the full surface, not phase-by-phase.

`mobile_stack.md` is **preserved**, not deleted. It is the formal fallback
artifact named by the pre-execution gate below; deleting it would orphan the
fallback path. Earlier draft text in this file said it "may be removed later"
— that hedge is rescinded. Any future archival is a separate decision logged
in its own `docs/decisions/` entry, not a side-effect of this PR.

The RFC at https://github.com/neverhuman/jankurai/issues/6 is informational
context only; this plan, not the RFC's phasing, controls.

> **Pre-execution gate.** The RFC is logged as awaiting a maintainer verdict
> (see local memory `mobile_profile_in_flight.md`; RFC filed 2026-05-14). The
> single-PR delivery in §10 must not start until the maintainer either signs
> off on the RFC or explicitly approves bypassing it.
>
> **Escalation schedule** (concrete dates, not relative phrases):
>
> - **2026-05-28** (RFC + 2 weeks): if no maintainer response, post a
>   short check-in comment on neverhuman/jankurai#6 referencing this
>   plan and asking for a verdict or a redirect. Do not start §10 work.
> - **2026-06-11** (RFC + 4 weeks): if still no response, post a second
>   comment proposing one of two named next steps —
>   (a) maintainer-approved bypass to start single-PR delivery per §10,
>       or
>   (b) revert to phased delivery per `mobile_stack.md` Phases 1–5 with
>       each phase gated on its own maintainer review (Phase 0/RFC is
>       already shipped) and treat the rest of this plan as a checklist
>       applied across phases.
>   This is an **escalation request**, not unilateral authorization;
>   neither option starts work without an explicit maintainer reply.
> - **2026-07-09** (RFC + 8 weeks): if still no response, the contributor
>   may close out the RFC in the thread, document the outcome in a new
>   `docs/decisions/` entry, and stand down the plan pending a future
>   maintainer-driven restart. No code lands.
>
> **Design-redirect path (any escalation point).** If the maintainer
> responds with a substantive design redirect — e.g. "rework this as
> a separate binary," "drop the profile JSON approach and use Rust
> consts," "scope mobile rules to iOS only for v1" — neither the
> single-PR delivery in §10 nor the `mobile_stack.md` phased fallback
> applies. The contributor (a) opens a new `docs/decisions/` entry
> documenting the redirect, naming this plan as the prior approach
> and citing the maintainer comment by URL, (b) marks this plan
> superseded with a header link to the new entry, (c) suspends
> §10 commit work — **no further commits land on the existing
> branch**, and (d) opens a replanning conversation with the
> maintainer using the new decision entry as the starting point. A
> partial-redirect (e.g. "rework HLT-049 only, keep everything
> else") follows the same path: open a new decision entry scoped
> to the redirected sub-area; do not free-interpret as approval of
> the unredirected parts.
>
> **What happens to commits already on the branch.** Default
> behavior: the branch is **abandoned in place**. Existing
> commits remain in their unpushed state (or are reverted on the
> remote if previously pushed via a follow-up revert commit, not
> a force-push). The new `docs/decisions/` entry's §10 explicitly
> states whether any of commits 1–3 (docs catalogs, schema
> additions, profile templates) are salvageable into the
> redirected approach; if so, the redirected plan's commit list
> cherry-picks them onto a new branch from `origin/main`. Do
> **not** rewrite history on the abandoned branch to "clean up"
> for the redirect — preserve the history as evidence of the
> design conversation.
>
> If the maintainer requires phased delivery at any escalation point,
> revert to Phases 1–5 of `mobile_stack.md` as documented above.

## 1. Goal

Extend Jankurai so it audits and governs **TypeScript-on-React-Native** mobile
app repos with the same evidence-carrying discipline it applies to
Rust/TS/Postgres backends. Two new non-normative reference profiles:

- `expo-ts` — primary, Expo managed workflow.
- `rn-bare-ts` — narrow secondary, bare React Native + TypeScript.

**Personas (named here because downstream calibration decisions
depend on them).** This plan serves two distinct operators:

- **Primary: small TS-on-RN team (≤ 10 engineers)** adopting
  Jankurai mid-stream on an existing app to gate AI-assisted
  commits. They run `jankurai audit` locally and in CI on every
  PR. They consume findings via terminal output and PR-comment
  bots. The §6.3 absent-owner-map advisory and §5 first-run
  defaults serve this persona. They are the audience for
  `docs/profiles/expo-ts.md` adoption notes.
- **Secondary: Jankurai contributor or third-party evaluator.**
  Two related operators sharing the same audit-output surface:
  - The **Jankurai contributor implementing this PR** (the
    operator running §10 commit work). The §10 process serves
    this operator specifically; sections that read like
    "implementer process" (the §10 cheat sheet) are written for
    them.
  - The **third-party evaluator** running `jankurai audit`
    against a public Expo/RN repo for research, security review,
    or pre-adoption assessment. They may be running the tool as
    a GitHub Action installed by a third party. The §7.1
    redaction contract protects this persona's output artifacts
    from leaking the audited repo's secrets / identifiers into
    publicly-visible logs.

  Both secondary operators share the same audit-output contract
  and the same §7.1 redaction expectations; the distinction
  matters mainly for which §10 content is contributor-facing vs
  adopter-facing.

Out of scope as primary personas: AI agents running unattended
in CI (covered as a secondary consumer of the same artifacts —
agents read `repo-score.json` like humans read terminal output,
but no specific agent-prompt UX is designed for here), enterprise
security teams (different posture would require an audit-log /
SIEM integration not in v1).

Native Swift, native Kotlin, and Flutter profiles are **out of scope** and stay
deferred. iOS- and Android-**platform** rules are in scope because every
cross-platform app ships `Info.plist`, `AndroidManifest.xml`, a privacy
manifest, and a signing surface regardless of language.

## 2. Non-negotiables

- Rust-first. No Python additions.
- Schemas evolve additively; no field mutations on existing public schemas.
- Findings are deterministic and populate **every required field** in
  `schemas/finding.schema.json` (see §7), not just the headline ones.
- Generated artifacts route through `agent/generated-zones.toml`; no hand edits.
- Every rule ships paired positive/negative fixtures under
  `conformance/fixtures/mobile-*-{pass,fail}/`, an expected report under
  `conformance/expected/mobile-*-fail.repo-score.json` (plus merge-witness where
  the existing fixtures carry one), and unit tests in the owning crate.
- Repo's own advisory score stays ≥ 97/100 post-merge.
- Profile-gated firing: mobile rules must not fire on Rust-only repos.
- Every changed path is routed through `agent/owner-map.json` and
  `agent/test-map.json` (§6.4).

## 3. Rule registry slot

Last used rule ID in `agent/JANKURAI_STANDARD.md` is
`HLT-043-COPY-PASTE-BAD-BEHAVIOR` (line 208). Mobile rules occupy
`HLT-044`–`HLT-051` — eight contiguous detectors. An earlier draft
included an OTA-safety rule and its native-API surface index; both
are deferred per `docs/decisions/mobile_followups.md` §2 and, when
revived, will ship under a new HLT-ID (the next free slot after
`HLT-051`). No HLT-ID is reserved in v1.

Each rule populates `severity` and `hardness` per
`schemas/finding.schema.json` (severity ∈ `critical|high|medium|low`,
hardness ∈ `hard|soft`). The "advisory" tier in `BAD_MOBILE.md` maps to
`hardness: soft`; "hard block" maps to `hardness: hard`. Severity is the
auditor's per-finding judgment within the rule's hardness class.

| ID | Name | Category | Hardness | Severity floor | Owner doc | Notes |
|---|---|---|---|---|---|---|
| `HLT-044-MOBILE-SECRETS` | secrets/signing material in client bundles/assets | mobile-security | hard | high | `BAD_MOBILE.md` (Hard Block) | reuses secret-pattern matchers from `HLT-010-SECRET-SPRAWL` (`crates/jankurai/src/audit/` — locate the existing matcher module before reimplementing) |
| `HLT-045-MOBILE-PERMISSIONS` | permission added without entry in `agent/mobile-permissions.toml` | mobile-platform | hard | high | `BAD_IOS.md`, `BAD_ANDROID.md` (split by manifest) + `BAD_EXPO.md` for `app.json` | scans `Info.plist`, `AndroidManifest.xml`, Expo `app.json` |
| `HLT-046-MOBILE-PRIVACY-MANIFEST` | missing/incomplete `PrivacyInfo.xcprivacy` and required-reason APIs | mobile-platform | soft | medium | `BAD_IOS.md` | iOS-only; gated on presence of an iOS app target. **v1 downgrade**: detector ships at `hardness: soft, confidence: medium` because v1 only checks file presence + parseability (plist XML parses, `NSPrivacyAccessedAPITypes` non-empty), not API-call coverage. Promotion to `hardness: hard, confidence: high` requires the validity contract documented in §6.7 (machine-checkable required-reason API coverage). |
| `HLT-047-MOBILE-STORAGE` | secret-ish keys in `AsyncStorage` / `SharedPreferences` / `UserDefaults` | mobile-security | hard | medium | `BAD_MOBILE.md` (Hard Block) + `BAD_RN.md`/`BAD_IOS.md`/`BAD_ANDROID.md` for surface-specific examples | name-pattern + heuristic match |
| `HLT-048-MOBILE-NATIVE-ARCH` | RN legacy architecture or non-Hermes on RN ≥ 0.82 | mobile-rn | soft | medium | `BAD_RN.md` | reads `package.json` + `app.json` |
| `HLT-049-MOBILE-BUNDLE-SIZE` | per-platform bundle-size regression vs baseline | mobile-perf | soft | medium | `BAD_MOBILE.md` (Advisory) | ratchet-friendly |
| `HLT-050-MOBILE-DEEPLINK-TRUST` | missing/invalid `apple-app-site-association` or `assetlinks.json` for declared Universal/App Links | mobile-platform | soft | medium | `BAD_IOS.md` + `BAD_ANDROID.md` | **v1 downgrade**: detector ships at `hardness: soft, confidence: medium` because v1 only checks local file presence + JSON parseability + required-key presence, not live CDN/HTTPS serving or cert-fingerprint validity. An empty `{}` file passes presence but fails in production. Promotion to `hardness: hard, confidence: high` requires the validity contract documented in §6.7. |
| `HLT-051-MOBILE-A11Y` | heuristic accessibility-label coverage on RN screens | mobile-a11y | soft | low | `BAD_RN.md` + `BAD_MOBILE.md` (Advisory) | |

The footnote at `agent/JANKURAI_STANDARD.md:210` must be extended so the mobile
IDs aren't silently absorbed into the bad-behavior family (the existing line
already has loose framing — HLT-038, HLT-041, HLT-042 don't use the
`-BAD-BEHAVIOR` suffix — but lumping the mobile-platform / mobile-perf /
mobile-a11y IDs into "bad-behavior" would compound that drift). New text:

> `HLT-029-RUST-BAD-BEHAVIOR` is detector-backed now. `HLT-030` through
> `HLT-043` are detector-backed catalog IDs in the bad-behavior family.
> `HLT-044`–`HLT-051` are detector-backed mobile catalog IDs spanning
> the `mobile-security`, `mobile-platform`, `mobile-rn`, `mobile-perf`,
> and `mobile-a11y` categories (see §3).

## 4. Documentation deliverables (`docs/BAD_*.md`)

All five catalogs ship together. File names use **uppercase** suffixes
(`BAD_MOBILE.md`, `BAD_RN.md`, `BAD_EXPO.md`, `BAD_IOS.md`,
`BAD_ANDROID.md`), matching the dominant convention in `docs/`: 10 of the
12 existing `BAD_*.md` files are uppercase (`BAD_CI.md`, `BAD_COPY.md`,
`BAD_RUST.md`, …). The two lowercase exceptions (`BAD_gittools.md`,
`BAD_release.md`) are common-noun topics, not acronyms or platform names,
so they are not the precedent to follow for mobile-platform docs. Do not
introduce additional casing variants.

The repo has two distinct catalog styles, and the mobile docs split across
both deliberately:

- **`BAD_MOBILE.md` follows the detector-tier-aware style of `BAD_COPY.md`
  and `BAD_COMMENTS.md`**: explicit "Never Excused Hard Classes" and
  "Advisory Classes" sections (matching the section names in `BAD_COPY.md:17`
  and `:29`), because the cross-platform detector decides severity per finding.
- **`BAD_RN.md`, `BAD_EXPO.md`, `BAD_IOS.md`, `BAD_ANDROID.md` follow the
  flat-topical-catalog style of `BAD_TYPE.md`, `BAD_RUST.md`, `BAD_SQL.md`,
  `BAD_CI.md`**: numbered/named topical sections, no per-item severity tags.
  Severity is carried by the rule registry (§3), not the doc.

The doc-↔-rule mapping in the table above is normative; each catalog opens with
a short "Rules emitting from this doc" list so a reader can cross-reference
without scanning §3.

- `docs/BAD_MOBILE.md` — cross-platform anti-patterns (secrets in bundles,
  plaintext on-device secret storage, missing cert pinning on sensitive APIs,
  untrusted deep-link handlers, missing a11y labels, hardcoded user-facing
  strings, bundle-size regressions, missing offline error handling). Hard /
  advisory sections labeled explicitly. **OTA-safety anti-patterns are
  intentionally omitted from v1** — see `docs/decisions/mobile_followups.md`
  §2; the corresponding rule (no HLT-ID assigned in v1) and its
  native-API surface index are deferred.
- `docs/BAD_RN.md` — RN-specific (legacy architecture on RN ≥ 0.82, untyped
  native modules, manual nav config where file-based routing applies,
  `FlatList` where `FlashList` belongs, `AsyncStorage` as primary store,
  missing Hermes, JS-bridge work in animation hot paths, missing Reanimated
  worklet annotations). Flat topical catalog.
- `docs/BAD_EXPO.md` — Expo-specific (bare-workflow regressions inside managed
  projects, stale/missing `app.json` config plugins, `expo-go` reliance for
  production, missing per-env EAS Build profiles, missing EAS Update channel
  discipline). Flat topical catalog. **OTA-update-touches-native-code
  anti-patterns are intentionally omitted from v1** — see
  `docs/decisions/mobile_followups.md` §2.
- `docs/BAD_IOS.md` — iOS platform surface (missing `PrivacyInfo.xcprivacy`
  entries, missing ATT prompts where required, over-broad entitlements,
  missing app-bound domains for Universal Links, `UserDefaults` for secrets
  instead of Keychain, `NSAllowsArbitraryLoads`). Flat topical catalog.
- `docs/BAD_ANDROID.md` — Android platform surface (over-broad permissions,
  exported components without manifest restrictions, plaintext
  `SharedPreferences` for secrets, untrusted intent handling, missing
  R8/ProGuard for release, cleartext traffic enabled). Flat topical catalog.

Update `docs/language-bad-behavior.md` to add five index entries linking the
new catalogs.

## 5. Profile definitions

Profile registration uses the existing JSON-template mechanism, not new Rust
data structures. See `crates/jankurai/src/init/profiles.rs` for the full
pattern — read it end-to-end before editing. The relevant landmarks today:

- `include_str!` constants at lines 7-13 (`RUST_TS_POSTGRES_JSON` and six
  siblings).
- `BUNDLED_PROFILE_IDS` slice at lines 16-24 (7 existing entries).
- `load_*` helpers at lines 123-149, each delegating to `load_profile`.
- `resolve_profile()` match at lines 202-217 — **hardcoded match arms**,
  not driven by `BUNDLED_PROFILE_IDS`.
- `normalize_profile_id()` at lines 219-229 — only the canonical profile
  IDs are accepted in the right-hand side; aliases live in the left.

Implementing the two new profiles therefore requires **four** coordinated
edits in `profiles.rs`, all in the same commit (commit 3 in §10):

1. Two new JSON templates: `crates/jankurai/templates/profiles/expo-ts.json`
   and `crates/jankurai/templates/profiles/rn-bare-ts.json`. Shape conforms
   to `schemas/init-profile.schema.json` (see "Required manifest fields"
   below — every required field populated).
2. Two new `include_str!` constants near the existing block (lines 7-13).
3. Two new entries in `BUNDLED_PROFILE_IDS` (lines 16-24).
4. Two new `load_*` helpers mirroring `load_rust_ts_postgres` (lines
   123-149) **and** two new match arms in `resolve_profile()` (lines
   202-217) returning those helpers.

If any of the four edits lands without the others, at least one of the three
contract tests in §"Bundled-profile contract tests" below will fail.

**Required manifest fields.** `schemas/init-profile.schema.json:6-21` makes
the following fields required (no `additionalProperties: false`, so extras
are tolerated but not useful):

- `id` (string, must equal the filename stem and the `BUNDLED_PROFILE_IDS`
  entry — see contract tests below).
- `displayName` (string).
- `targetStackId` (string). **Pinned values** for the two new profiles:
  - `expo-ts` profile ⇒ `targetStackId: "ts-react-native-expo"`.
  - `rn-bare-ts` profile ⇒ `targetStackId: "ts-react-native-bare"`.

  **Engine-consumption verification (resolved pre-commit-3, not a TODO):**
  the audit engine treats `targetStackId` as an **opaque identifier**.
  Path of consumption: profile JSON → `init::profiles::ProfileManifest.target_stack_id: String`
  (`crates/jankurai/src/init/profiles.rs:30`) → written into the
  scaffolded version manifest as `target_stack` by
  `init::merge::merge_versions` (`crates/jankurai/src/init/merge.rs:71`,
  `:176`) → rendered into init reports (`init/plan.rs:118`) and audit
  reports (`render.rs:38-39`).
  `schemas/init-profile.schema.json:6-21` accepts `id` (and by extension
  `targetStackId`) as an open string with no enum validation.
  `crates/jankurai/src/versions.rs:97` compares `target_stack` against
  the **`TARGET_STACK_ID` constant** (`crates/jankurai/src/model.rs:8`,
  value `"rust-ts-vite-react-postgres-bounded-python"`), but that check
  runs only on Jankurai's **own** source-checkout manifest, not on
  consumer profiles. The constant is the canonical Jankurai-repo stack
  ID, not a closed list profiles must match. Therefore inventing new
  stack IDs for mobile profiles is safe; the chosen names follow the
  existing hyphen-separated convention used by `ts-react-vite`,
  `rust-postgres`, `migration-target`, etc.
  Do **not** add the two new IDs to the `TARGET_STACK_ID` constant or
  to the `versions.rs:97` check — that check is intentionally scoped to
  the primary Jankurai-repo stack.
- `generatedPaths` (array of strings). **Required entries for the
  two new mobile profiles** (closes the R5-14 / R6-1 gap; both
  templates ship with this path enumerated):
  - `agent/mobile-permissions.toml`
  - `agent/mobile-allowlist.toml`
  - `agent/baselines/main.bundle-size.ios.json`
  - `agent/baselines/main.bundle-size.android.json`
  - `agent/allowlist-justifications.md` (scaffolded by `jankurai
    init` as a stub — see "Bootstrap-stub specification" below)
  - plus the standard non-mobile entries the templates inherit
    from `rust-ts-postgres.json` (verify against that template).

  **Bootstrap-stub specification for `agent/allowlist-justifications.md`.**
  The stub shape (rendered by `jankurai init`):

  ```markdown
  # Mobile allowlist justifications

  This file documents the rationale behind each `[[entry]]` in
  `agent/mobile-allowlist.toml`. Allowlist entries' `proof_path`
  field references a heading in this file (or any other tracked
  doc). The stub is scaffolded with the heading templates below;
  fill in the body when you add an allowlist entry.

  ## HLT-044 test-fixture suppression

  *(fill in: which test directories, why the keys in them are not
  production credentials)*

  ## HLT-044 example-corpus suppression

  *(fill in: example/demo code paths, why the keys in them are
  illustrative)*

  ## HLT-047 false-positive suppression

  *(fill in: storage keys that pattern-match but are not sensitive
  — typically feature-flag names or display-only state. Each entry
  cites the exact key path.)*
  ```

  `mergePolicy` for this path is **`keep-existing`** (`.md`
  inferred policy per `inferred_merge_policy` — verified against
  `crates/jankurai/src/init/profiles.rs:177-192` before commit 3;
  see contract tests). No explicit `mergePolicy` entry required
  unless the inferred-policy table evolves.
- `requiredLanes` (array of strings; reference lane names defined in
  `agent/proof-lanes.toml`).
- `optionalLanes` (array of strings).
- `agentAdapters` (array of strings).
- `ciTemplates` (array of strings).
- `docs` (array of strings).
- `securityControls` (array of strings).
- `uxControls` (array of strings).
- `contractSystem` (array of strings).
- `dbPolicy` (array of strings).
- `validationCommands` (array of strings).

Plus the optional but **effectively required** `mergePolicy` map — required
in practice because `bundled_profiles_declare_all_non_keep_merge_policies`
will fail without it (see contract tests below).

**The manifest does NOT carry "rule families that fire" or "file-presence
checks."** Rule firing is governed at audit time by file-presence inside the
`mobile_*.rs` detectors (§6.1), not by anything in the profile JSON. The
profile JSON is purely an init/scaffolding contract: which files `jankurai
init` creates, which lanes it wires up, which docs it points at. Crib field
values from an existing template (`crates/jankurai/templates/profiles/rust-ts-postgres.json`
is the closest comparable) and adapt for the Expo/RN surface.

**Proof lane registration.** `mobile-fast`, `mobile-e2e`, and `mobile-bundle`
are new lane names. The lane definitions go in `agent/proof-lanes.toml`
with the existing schema (each `[[lane]]` block carries `name`, `command`,
`purpose`, `command_id`, `kind`, `cost`, `rules_covered`,
`required_artifacts`, `timeout_seconds`, `requires_network`, `destructive`
— see `agent/proof-lanes.toml` lines 3-14 for the canonical shape).
`mobile-fast` and `mobile-bundle` are specified in §6.5 (their full
shape — `kind`, `requires_network`, `command`, `rules_covered` — is
pinned there).

**`mobile-e2e` is a v1 placeholder that exits non-zero** with the
following minimum stanza. The non-zero exit is **load-bearing**:
a placeholder that exits 0 would let CI mark the lane PASS and
land a false-green claim in merge-witness artifacts — the exact
false-positive failure mode HLT-008 exists to prevent.

- `name = "mobile-e2e"`
- `kind = "build"`
- `requires_network = true`
- `command = "echo 'mobile-e2e v1 placeholder — Maestro/Detox integration deferred per §13; opt out via profile optionalLanes' && exit 2"`
- `purpose = "Reserved for Maestro/Detox E2E integration (v2); v1 exits non-zero by design"`
- `rules_covered = []`  *(no rules in v1 — the lane is reserved,
  not exercised)*
- `destructive = false`
- `timeout_seconds = 10`  *(echo + exit; no reason to allow 60s)*

The exit-2 sentinel is documented in `docs/profiles/expo-ts.md`'s
"Deferred lanes" subsection so an operator who opts into the lane
and sees the failure understands the lane is intentionally
non-functional in v1, not broken.

**`mobile-e2e` is in NEITHER `requiredLanes` NOR `optionalLanes`
for v1 profiles.** Both `expo-ts.json` and `rn-bare-ts.json` ship
with `mobile-e2e` omitted from both arrays. The lane stays
registered in `agent/proof-lanes.toml` so the §8
`maestro` / `detox` tool-adoption entries have a lane to point at
when the v2 promotion PR fills in the content — but **no default
profile invocation runs the lane**. This prevents the secondary
persona (third-party evaluator running an audit against an
unfamiliar repo) from seeing a CI-red lane on a fresh `jankurai
audit` invocation and reasonably reporting it as a broken tool.
Adopters who want E2E in v1 (e.g. they have Maestro already wired
into their CI and want Jankurai to gate on it) opt in explicitly
by adding `"mobile-e2e"` to `optionalLanes` in their local
profile override and replacing the lane's `command` in their
`agent/proof-lanes.toml` with the real Maestro/Detox invocation.
Document the explicit-opt-in path in `docs/profiles/expo-ts.md`'s
"Deferred lanes" subsection alongside the placeholder rationale.

**`mobile-e2e` is forbidden as a routing target in v1.** No entry
in `agent/test-map.json` may route any path to `mobile-e2e`. A
test routed to an exit-2 lane would inherit the failure and
adopters can't bypass it. The §6.6
`mobile_rules_not_leaked_into_non_mobile_lanes` test is extended
to additionally assert that **no test-map entry under
`crates/jankurai/src/audit/language_rules/mobile_*.rs` or the
mobile fixture/profile paths names `mobile-e2e` as its lane**.
(The lane appears only in profile-doc `optionalLanes` arrays and
in `agent/proof-lanes.toml` itself.)

Alternative considered and rejected: removing `mobile-e2e` from
this PR entirely. Reason for rejection: the profile-doc
`optionalLanes` arrays already reference `mobile-e2e`, and removing
it would force the §8 tool-adoption entries for `maestro` /
`detox` to point at no lane at all. The non-zero placeholder is
the honest compromise.

`rules_covered` for mobile lanes must list the relevant
`HLT-044`–`HLT-051` IDs **only when those rules are actually
exercised by the lane**. The §6.6 `mobile_proof_lane_rules_resolve_to_registered_ids`
test catches the regression where a lane lists a rule it doesn't
exercise. The profile manifest's `requiredLanes` / `optionalLanes`
arrays reference these lane names as strings.

**Tool-adoption registration.** The mobile tool-adoption entries in §8 go in
`agent/tool-adoption.toml`, not in the profile manifest. The profile
manifest does not have a tool-adoption field.

`schemas/init-profile.schema.json` has **no profile-ID enum**; the `id` field
is an open string. No schema edit is required for profile registration.

**Bundled-profile contract tests that will run on commit 3 (§10).** All three
tests live in `crates/jankurai/src/init/profiles.rs` and must pass at the
end of the commit, not just at end of branch:

- `template_json_files_match_bundled_profile_id_list` (lines 238-262): the
  set of `crates/jankurai/templates/profiles/*.json` stems must equal
  `BUNDLED_PROFILE_IDS` exactly. Add the two JSON files **and** the two slice
  entries in the same commit.
- `each_bundled_manifest_id_matches_its_bundle_key` (lines 264-277): for
  every entry in `BUNDLED_PROFILE_IDS`, `resolve_profile(repo, id)` must
  succeed and the loaded manifest's `id` field must equal the slice entry.
  This is the test that forces the `load_*` helpers and `resolve_profile()`
  match arms to land in the same commit as the slice/template additions.
- `bundled_profiles_declare_all_non_keep_merge_policies` (lines 280-301):
  each bundled profile must declare `mergePolicy`, and for every
  `generatedPaths` entry whose suffix infers to a non-`keep-existing` action
  (anything ending in `.json`, `.toml`, `.gitignore`, `Justfile`, or matching
  `AGENTS.md` / `agent/JANKURAI_STANDARD.md`), the manifest must declare
  the matching explicit policy. Audit the new profiles' `generatedPaths`
  lists against `inferred_merge_policy` (lines 177-192) before committing.

Profile docs (new directory). No `docs/profiles/` directory exists today and
no per-profile reference doc exists for `rust-ts-postgres` to mirror; the
shape is therefore defined here, not deferred to maintainer guidance:

- `docs/profiles/expo-ts.md`
- `docs/profiles/rn-bare-ts.md`

Each profile doc follows this structure (reference voice: `docs/install.md`
and `docs/architecture.md` — narrative reference docs, **not** the
catalog-style `BAD_*.md` files):

1. One-paragraph summary stating that the profile is non-normative and what
   stack surface it expects.
2. **Manifest summary** section listing `targetStackId`, `generatedPaths`,
   `requiredLanes`, `optionalLanes`, `validationCommands` — copied from the
   JSON template, not paraphrased.
3. **Rules emitting under this profile** — a list of `HLT-044`–`HLT-051`
   with one-line descriptions. (This is informational prose, not a
   manifest field — see "rule firing" caveat above.)
4. **Adoption notes** — how an existing repo opts in (`jankurai init . --profile <id>`),
   what files the init scaffolds, and how to disable mobile rules per-path
   via `agent/owner-map.json`.
5. **First-run story** (required, normative). A walkthrough of what
   happens on the first `jankurai audit` against an existing repo
   that has never used Jankurai. Each profile doc carries its own
   first-run narrative because the surface differs. The section is
   authored **qualitatively** in commit 3 — describing the categories
   of findings an adopter can expect, not numeric counts. This PR
   does not gather the calibration data needed to claim specific
   counts.

   The section covers, at minimum:
   - **Two reference scenarios**: a **greenfield** Expo/RN repo
     (just-created from `npx create-expo-app`, no production
     history) and an **established** repo (in production for ≥ 6
     months, real permissions, real bundle size). For each,
     describe the *categories* of findings an adopter should
     expect — e.g. greenfield repos commonly surface HLT-046
     (missing `PrivacyInfo.xcprivacy`) and HLT-051 (a11y label
     gaps), while established repos additionally surface HLT-044
     if env files were ever checked in, HLT-045 missing
     permission justifications, and HLT-049 if a bundle baseline
     has been seeded. **Do not claim specific counts** — counts
     are a calibration artifact this PR does not produce.
   - **Suggested triage order**: hard findings first (HLT-044
     secrets, HLT-045 missing justifications), then advisory
     findings tied to platform-store risk (HLT-046, HLT-050),
     then perf/a11y advisories (HLT-049, HLT-051).
   - **Privacy and data handling** (cross-references §7.1).
     One-paragraph statement: `jankurai audit` runs entirely on-
     device for the mobile rule family in v1; evidence fields
     are redacted per §7.1; HLT-050's live CDN validation is
     opt-in and off by default. When `jankurai audit` is run
     against a third-party repo, this is the user's contract
     that no secret content flows into the output artifact.
   - **What to do when a finding is wrong**: link to the
     `agent/owner-map.json` per-path disable mechanism and the
     "rule disable in `BAD_MOBILE.md`" precedent.
6. **Adoption skip-list** (recommended). Three to five concrete
   ways an adopting team can opt out of specific rules during
   ramp-up (e.g. "disable HLT-051 a11y in `apps/mobile/src/legacy/`
   via owner-map until the legacy screens are migrated"). This is
   a release-with-confidence section, not an escape hatch — the
   skip-list is documented and dated, so adopters know the
   suppression is meant to be temporary.

Add an index entry for `docs/profiles/` to `docs/language-bad-behavior.md` or
the closest existing index (verify; if no profile index exists, link the new
profile docs from `README.md`'s feature matrix only).

iOS and Android platform rules fire under either profile — they are not gated
on a hypothetical `swift-ios` or `kotlin-android` profile. Gating is
file-presence based (existence of an `ios/` target, `android/` target, or
matching Expo config).

## 6. Audit engine integration

### 6.1 Rule modules

**Profile vs. surface (load-bearing distinction — do not collapse).**
Two systems in this plan touch the concept "this is a mobile repo," and
they answer different questions for different consumers at different
lifecycle stages:

- The **profile** (`expo-ts` / `rn-bare-ts`, §5) is **intent declared
  at `jankurai init` time**. It is a single string written into the
  scaffolded version manifest as `target_stack` and drives which
  `agent/*.toml` files, baselines, owner-map shape, and proof lanes
  get generated. It is set once and is not re-validated.
- **`MobileSurface`** (this section) is **empirics re-detected on
  every `jankurai audit` run**. It reads `package.json`, `ios/`,
  `android/`, and `app.json` at audit time and exposes the
  per-predicate booleans that gate mobile rule firing.

**The two may disagree, and `MobileSurface` always wins for audit-time
gating.** A repo init'd as `rust-ts-postgres` that later grows an
`apps/mobile/` Expo workflow has a stale profile but a live mobile
surface; mobile rules fire anyway. A repo init'd as `rn-bare-ts` whose
`ios/` directory is later deleted has a stale profile but `has_expo_bare`
flips false; mobile rules silently de-gate. This is intentional —
empirics self-correct stale declarations.

**No audit-time code path consults the profile.** §5's `targetStackId`
verification block (lines 284-305) pins this: the engine treats
`target_stack` as an opaque identifier with no enum validation and no
gating consultation. Every `mobile_*.rs` rule's first action is
`let surface = ctx.mobile_surface();` — never "read the profile from
`agent/version.toml`." Reading the profile to gate rule firing is a
review-blocking convention violation in the same class as reading raw
file paths to gate firing.

**Why both exist.** A third-party evaluator running `jankurai audit`
via GitHub Action against a public Expo repo has no `jankurai init`
state and no selected profile. The audit must be standalone-correct
without one. Monorepos with `apps/web/` + `apps/mobile/` carry both
surfaces simultaneously, which the per-predicate booleans express
but a single profile string cannot. Collapsing the two systems —
either by gating audits on the profile or by deriving the profile
from `MobileSurface` at init time — would break one of those two
consumers.

The existing bad-behavior detectors (`HLT-030`–`HLT-043`) live under
`crates/jankurai/src/audit/language_rules/` (one file per language/topic:
`rust.rs`, `typescript.rs`, `sql.rs`, `docker.rs`, `ci.rs`, `git.rs`, etc.)
and are registered as catalog entries in `crates/jankurai/src/audit/rules.rs`
(see the `HLT-030`–`HLT-043` registrations at roughly lines 656-908). Mobile
rules follow the same pattern:

- Implementations in `crates/jankurai/src/audit/language_rules/` split by
  topic to mirror the existing convention: `mobile_rn.rs` (`HLT-048`,
  `HLT-051`), `mobile_ios.rs` (`HLT-046`, iOS half of `HLT-045` and
  `HLT-050`), `mobile_android.rs` (Android half of `HLT-045` and
  `HLT-050`), and `mobile_common.rs` (`HLT-044`, `HLT-047`, `HLT-049`,
  cross-platform half of `HLT-045` for Expo `app.json`). No
  `mobile_expo.rs` module ships in v1 — the Expo-specific OTA-safety
  rule earlier drafts placed there is deferred per
  `docs/decisions/mobile_followups.md` §2 and will get its own
  module + HLT-ID when revived.
- Each rule registered as a catalog entry in
  `crates/jankurai/src/audit/rules.rs` immediately following the existing
  `HLT-043-COPY-PASTE-BAD-BEHAVIOR` registration, in contiguous
  ascending HLT-ID order (`HLT-044`, `HLT-045`, `HLT-046`, `HLT-047`,
  `HLT-048`, `HLT-049`, `HLT-050`, `HLT-051`). Read the existing
  entries end-to-end before adding new ones — the catalog struct
  shape isn't quoted here on purpose.
- `mod.rs` in `language_rules/` gets the new module declarations.

Each rule:

- Emits findings via `crates/jankurai/src/audit/finding_builder.rs`, populating
  **every required field** in `schemas/finding.schema.json`
  (`severity`, `category`, `path`, `problem`, `agent_fix`, `evidence`,
  `check_id`, `hardness`, `confidence`, `evidence_kind`, `rerun_command`,
  `fingerprint`), the optional `rule_id`, and the new optional
  `mobile_platform` key (§7). The `confidence` field uses the enum
  `"high" | "medium" | "low"` per the existing `finding.schema.json`
  definition; mobile detectors emit `"medium"` for heuristic and
  presence-only rules (HLT-046, HLT-050, HLT-051) and `"high"`
  for deterministic rules (HLT-044, HLT-045, HLT-047, HLT-049, HLT-048).
  The HLT-046 / HLT-050 `"medium"` classification is the v1 downgrade
  pinned in §3 — promotion requires the validity contract in §6.7.
  Verify the enum exists in `finding.schema.json` before commit 2;
  if not, add it as a commit-2 schema edit.
- Gates execution through the canonical `MobileSurface` helper in
  `mobile_common.rs` (defined below) — never reads file paths directly to
  decide whether to fire. On Rust-only repos this short-circuits before any
  rule-specific file IO.
- Carries unit tests in the owning module file, matching the `#[cfg(test)]`
  pattern in `typescript.rs` / `rust.rs`.

**Surface-detection contract.** "Mobile" is not one predicate — it is a small
set of overlapping predicates (an iOS target, an Android target, a React
Native dep, an Expo managed workflow, an Expo bare workflow). To prevent the
nine detectors from drifting into nine slightly-different definitions of
"mobile repo," `mobile_common.rs` ships a single `MobileSurface` struct and
a single `detect_mobile_surface(repo) -> MobileSurface` constructor that is
the **only** code in the mobile family permitted to interpret raw file
presence. Every `mobile_*.rs` rule's first action is
`let surface = ctx.mobile_surface();` followed by an early return when its
required field(s) are false; reading raw paths for gating outside
`mobile_common.rs` is a review-blocking convention violation.

**Mobile-path classification for HLT-010 non-doubling.** Separate from
the boolean surface predicates, `MobileSurface` exposes
`is_mobile_path(&self, path: &Path) -> bool` returning `true` **iff**
the path is under one of the **mobile-root prefixes** (`ios/`,
`android/`, or the configured mobile sub-root from `mobile_root`
below — e.g. `apps/mobile/ios/`, `apps/mobile/android/`,
`apps/mobile/src/`). This is the predicate `HLT-044` uses to suppress
`HLT-010` double-emission on a shared secret-pattern hit (§3, footnote
on HLT-044 reusing HLT-010 matchers): a hit at
`is_mobile_path(p) == true` fires under HLT-044 only; a hit at
`is_mobile_path(p) == false` fires under HLT-010 only.

**`is_mobile_path` is directory-prefix only — no import-graph
traversal.** The previous draft considered classifying a file as
mobile when it "transitively imports a `react-native` module," which
would require a TypeScript/JavaScript import-graph walk at audit
time. This clause is **deliberately dropped** because:

- It requires a TS/JS parser inside `mobile_common.rs` with cycle
  handling, monorepo workspace resolution, and undefined behavior
  on TS path aliases — a heavy dependency for a single suppression.
- The cost is paid on every audit run, regressing the
  `mobile-fast` lane's static-scan property.
- The classification it tries to make is approximated correctly
  by `mobile_root`-prefix detection plus the configured sub-root
  (handles `apps/mobile/src/screens/Foo.tsx`).
- For non-prefix RN source files that contain genuine secret-like
  strings, HLT-044 still fires via `has_rn`-gated detection
  outside the suppression contract — those findings simply emit
  with `evidence_kind: "rn-source-non-prefix"` (note added in
  the finding builder) so they're distinguishable from prefix
  hits. Double-emission with HLT-010 in that case is acceptable
  because the two rules cite genuinely different concerns
  (RN-side secret leak vs. cross-cutting secret-sprawl).

The `mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl`
test in §6.6 exercises both prefix paths; `is_mobile_path` is the
only code path permitted to make this prefix classification.

**Monorepo sub-root override (`mobile_root`).** A `MobileSurface`
detected at the repo root is the common case for greenfield apps,
but RN/Expo apps are **typically embedded in a monorepo**
(`apps/mobile/`, `packages/mobile/`, etc.). `MobileSurface::detect`
therefore accepts an optional sub-root override `mobile_root:
Option<PathBuf>`. Resolution order:

1. Explicit CLI flag: `jankurai audit . --mobile-root apps/mobile`.
   Bypasses all auto-detection and pins the sub-root.
2. `jankurai-fixture.toml` (or the equivalent project config file
   already consulted by `jankurai audit`) carrying a
   `[mobile] root = "apps/mobile"` entry. Verify the actual config
   filename/section against `crates/jankurai/src/audit/mod.rs`
   before implementing — if no project-level config is currently
   consulted, skip option 2 and use options 1 + 3 only.
3. Auto-detect: scan **top-level directories of the repo root
   only** (no recursion) for **mobile-sub-root candidates**. A
   top-level directory `d` is a candidate iff **any** of the
   following hold:
   - `<d>/package.json` exists and lists `react-native` in its
     top-level `dependencies` map (devDependencies do **not**
     qualify here — a sub-root with only devDependency
     react-native is a tooling artifact, not the mobile app
     itself; this is narrower than the `has_rn` predicate, which
     accepts either, on purpose).
   - `<d>/ios/` directory exists.
   - `<d>/android/` directory exists.
   - `<d>/app.json` exists and parses to JSON containing a
     top-level `expo` object.

   Common non-mobile top-level directories that must **never**
   match (verified by the §B fallback test fixture): `.git/`,
   `node_modules/`, `target/`, `dist/`, `build/`, `docs/`,
   `scripts/`, any directory beginning with `.`.

   If **exactly one** candidate exists, use it: `mobile_root =
   Some(<d>)`. If **zero or multiple** candidates exist, fall
   back to the repo root (`mobile_root = None`) and emit a
   one-line stderr advisory naming the candidates found (if any)
   and pointing at `--mobile-root` to override.

When `mobile_root` resolves to `Some(p)`:

- All boolean predicates (`has_ios_target`, `has_android_target`,
  `has_rn`, `has_expo_*`) are evaluated against `p` instead of
  the repo root. `has_ios_target` fires on `<p>/ios/` or
  `<p>/app.json` with `expo.ios.bundleIdentifier`; same shape for
  Android.
- `is_mobile_path` prefix list expands to **only the named
  sub-directories**: `<p>/ios/`, `<p>/android/`, `<p>/src/`,
  `<p>/app/`. **The bare `<p>` prefix is deliberately excluded** —
  including `<p>` itself would classify `<p>/.env`,
  `<p>/babel.config.js`, `<p>/package.json`, and any other
  top-of-mobile-root files as mobile paths, which would silently
  suppress HLT-010 secret-sprawl hits in those files via the
  non-doubling logic. A `.env` in the mobile sub-root is a
  cross-cutting secret-management concern (HLT-010 territory), not
  a mobile-specific concern; both rules firing is the correct
  outcome there.
- The §6.2 `mobile-hl3-pass-minimal/` fixture **gains a sibling
  monorepo fixture** `conformance/fixtures/mobile-monorepo-hl3-pass-minimal/`
  with an `apps/mobile/` layout proving end-to-end that sub-root
  detection works. (Adds one fixture mini-repo + one expected JSON
  to the §6.2 inventory; total becomes 12 mini-repos + 12 expected
  JSONs.)
- The §B `MobileSurface` table gains a new row:
  `monorepo_with_apps_mobile_sub_root` — asserts auto-detected
  `mobile_root == Some("apps/mobile")`, all surface predicates
  fire on the sub-root, `is_mobile_path("apps/mobile/src/x.ts")`
  returns true, `is_mobile_path("apps/web/src/y.ts")` returns
  false. This **replaces** the previous deliberate-no-op
  `monorepo_nested_native_targets_are_invisible_from_root_audit`
  row from the earlier draft (the row is renamed and its assertion
  inverted from "invisible" to "auto-detected"). The
  `apps/web/` + `apps/mobile/ios/` row that asserts
  `has_ios_target: false` at the *repo root* with `mobile_root:
  None` is preserved as a separate row to pin the
  no-sub-root-configured fallback behavior.

The struct carries at least these boolean fields, each pinned to a single
definition in the field's doc-comment:

- `has_ios_target` — `ios/` directory exists OR Expo `app.json` declares
  `expo.ios.bundleIdentifier`. Capacitor, Cordova, and Expo-managed all
  qualify.
- `has_android_target` — `android/` directory exists OR Expo `app.json`
  declares `expo.android.package`.
- `has_rn` — `package.json` lists `react-native` as a direct dependency or
  devDependency. `react` alone is **not** sufficient (avoids firing on web
  React projects).
- `has_expo_managed` — `app.json` with an `expo` block exists AND neither
  `ios/` nor `android/` is checked in.
- `has_expo_bare` — `app.json` with an `expo` block exists AND at least one
  of `ios/` or `android/` is checked in.

The mapping of rules to required surface fields is normative:

| Rule | Required surface field(s) |
|---|---|
| `HLT-044-MOBILE-SECRETS` | `has_rn OR has_ios_target OR has_android_target` |
| `HLT-045-MOBILE-PERMISSIONS` | iOS half ⇒ `has_ios_target`; Android half ⇒ `has_android_target`; Expo `app.json` half ⇒ `has_expo_managed OR has_expo_bare` |
| `HLT-046-MOBILE-PRIVACY-MANIFEST` | `has_ios_target` |
| `HLT-047-MOBILE-STORAGE` | `has_rn OR has_ios_target OR has_android_target` |
| `HLT-048-MOBILE-NATIVE-ARCH` | `has_rn` |
| `HLT-049-MOBILE-BUNDLE-SIZE` | `has_rn` AND the matching baseline's `not_applicable` is `false` |
| `HLT-050-MOBILE-DEEPLINK-TRUST` | iOS half ⇒ `has_ios_target`; Android half ⇒ `has_android_target` |
| `HLT-051-MOBILE-A11Y` | `has_rn` (NOT plain `react`) |

`MobileSurface` carries a `#[cfg(test)]` block in `mobile_common.rs` with
table-driven inputs covering at minimum: bare Cargo-only repo, web React
repo (no `react-native`), RN-bare repo, Expo-managed repo, Expo-bare repo,
Capacitor / Cordova hybrid (native targets without RN), and a monorepo with
both `apps/web/` and `apps/mobile/`. These tests are the canonical
specification of each predicate — ambiguity is resolved by adding a row,
not by re-interpreting the field inside a downstream detector.

### 6.2 Conformance fixtures

Existing repo convention (verified against `conformance/fixtures/`): each
detector ships a single `<rule>-fail/` mini-repo plus a shared
`hl3-pass-minimal/` pass archetype. There is no `secret-sprawl-pass/` or
equivalent per-rule pass directory. Mobile follows the same convention —
**no per-rule pass fixtures**.

Deliverables:

- Eight `conformance/fixtures/mobile-<rule>-fail/` mini-repos (one per
  shipping rule — HLT-044, HLT-045, HLT-046, HLT-047, HLT-048, HLT-049,
  HLT-050, HLT-051; no `mobile-ota-safety-fail/` fixture because the
  OTA-safety detector is deferred per
  `docs/decisions/mobile_followups.md` §2) following the
  layout of `conformance/fixtures/secret-sprawl-fail/` (full mini-repo: own
  `agent/`, `docs/`, `jankurai-fixture.toml`, `Justfile`, `README.md`).
  The `mobile-bundle-size-fail/` fixture additionally ships its own
  `agent/baselines/main.bundle-size.ios.json` and
  `agent/baselines/main.bundle-size.android.json` with realistic prior
  totals so the regression detector has something to ratchet against
  (the fixture's measured size must exceed the seeded baseline). The
  fixture baselines have `not_applicable: false`, unlike the Jankurai-repo
  seeds described in §6.5. The `mobile-permissions-fail/` fixture must
  seed **all three §6.3 surface halves** so the conformance run
  exercises every `mobile_platform` value from the §C mapping:
  - An **iOS** `Info.plist` declaring a permission with no matching
    `[[permission]]` stanza (missing-justification ⇒ severity
    `high`/`hard`, `mobile_platform: "ios"`).
  - An **Android** `AndroidManifest.xml` declaring a different
    permission with no matching stanza (missing-justification ⇒
    severity `high`/`hard`, `mobile_platform: "android"`).
  - An **Expo** `app.json` block declaring a third permission with
    no matching stanza (missing-justification ⇒ severity
    `high`/`hard`, `mobile_platform: "cross"`).
  - A separate `[[permission]]` row whose `expires` is in the past
    (overdue ⇒ severity `low`/`soft`, `mobile_platform` matches the
    stanza's `platform` field).
  - A separate `[[permission]]` row whose `owner` field names a team
    ID not present in the fixture's `agent/owner-map.json` (unknown-
    owner ⇒ severity `medium`/`soft`, `mobile_platform` matches the
    stanza's `platform` field). The fixture's `owner-map.json` is
    self-contained so this assertion is hermetic.
  The expected `repo-score.json` records **five** HLT-045 findings.
  The §H runner assertion pins the breakdown by severity and
  `mobile_platform` rather than by total count, so adding additional
  near-miss stanzas later doesn't break it.
- One shared `conformance/fixtures/mobile-hl3-pass-minimal/` mini-repo
  proving the `expo-ts` profile gates HL3 cleanly with zero mobile findings.
  Mirrors the layout of `conformance/fixtures/hl3-pass-minimal/`.
- One sibling `conformance/fixtures/mobile-monorepo-hl3-pass-minimal/`
  mini-repo with an `apps/mobile/` layout proving end-to-end that
  the §6.1 monorepo sub-root detection works. The fixture lists
  `react-native` in `apps/mobile/package.json`, places
  `apps/mobile/ios/Info.plist` and `apps/mobile/android/AndroidManifest.xml`,
  and asserts `jankurai audit .` (no `--mobile-root` flag — auto-detect
  must work) produces zero `HLT-044`–`HLT-051` findings.
  Matching expected JSON.
- Eight `conformance/expected/mobile-<rule>-fail.repo-score.json` files
  (one per shipping rule) matching the shape of
  `conformance/expected/secret-sprawl-fail.repo-score.json`.
- One `conformance/expected/mobile-hl3-pass-minimal.repo-score.json`
  matching the shape of `conformance/expected/hl3-pass-minimal.repo-score.json`,
  plus a `mobile-hl3-pass-minimal.merge-witness.json` if `hl3-pass-minimal`
  ships one (verify).
- Where existing fail fixtures collectively ship
  `conformance/expected/fail-fixtures.merge-witness.json`, extend that file
  with the mobile fail-fixture entries rather than creating a parallel file.
- Two negative-gating pass fixtures (see paragraph below):
  `conformance/fixtures/rust-only-no-mobile-findings/` and
  `conformance/fixtures/web-react-no-mobile-findings/`, each with a matching
  `conformance/expected/<name>.repo-score.json` asserting **zero** findings
  in the `HLT-044`–`HLT-051` range.

Total: 12 fixture mini-repos (8 fail + 4 pass, including the monorepo
sibling), 12 expected JSONs, plus the extended shared
`fail-fixtures.merge-witness.json`.

**Negative gating fixtures.** The 8 fail fixtures and the
`mobile-hl3-pass-minimal/` archetype together prove that mobile rules
**fire when they should**. They do not prove the contrapositive — that on a
non-mobile repo, no `HLT-044`–`HLT-051` finding fires.
The Jankurai
self-audit cannot stand in for that proof: it ships the `MobileSurface`
helper itself, and the seeded `not_applicable: true` bundle-size baselines
from §6.5 silence `HLT-049` regardless of helper behavior. The two negative
fixtures above lock the contract end-to-end:

- `rust-only-no-mobile-findings/` — minimal Rust + Postgres mini-repo, no
  `package.json`, no `ios/`, no `android/`, no `app.json`. Catches the
  regression where a presence check is silently weakened (e.g. a future
  detector keys on `Cargo.toml` instead of consulting `MobileSurface`).
- `web-react-no-mobile-findings/` — minimal TS + React (web) mini-repo with
  `react` but **not** `react-native` in `package.json`, no `app.json`, no
  native targets. Catches the "any React looks like RN" regression in
  `has_rn` directly — the failure mode the §6.1 surface-detection contract
  was written to foreclose. The fixture must additionally seed **at least
  one intentionally-triggering non-mobile rule** (e.g. a deliberately weak
  `tsconfig.json` that fires an `HLT-030`-family TS rule) so the §H
  assertion that `observed_rules` is non-empty is meaningful — without a
  triggering non-mobile rule, the test could pass because the audit engine
  short-circuited entirely, not because mobile-rule gating worked.

These fixtures are the integration-level counterpart to the `MobileSurface`
unit tests in §6.1: the unit tests prove the helper behaves on synthetic
inputs; these fixtures prove the full audit pipeline respects the helper's
verdict.

### 6.3 Permission justification (`HLT-045`)

- New file `agent/mobile-permissions.toml`. Shape mirrors
  `agent/tool-adoption.toml` (top-level `schema_version` string + a
  `[[permission]]` array of stanzas):

  ```toml
  schema_version = "1.0.0"

  [[permission]]
  platform = "ios"                 # enum: "ios" | "android" | "expo"
  key      = "NSCameraUsageDescription"
  owner    = "team-mobile"         # matches owner-map team IDs (see §6.4 for team-ID convention — `team-mobile` is an adopter-facing placeholder, not a real Jankurai-side team)
  reason   = "scanning checkout QR codes"
  proof_path = "docs/profiles/expo-ts.md#camera-justification"
  expires  = "2026-12-31"          # ISO-8601 date; auditor flags overdue entries
  ```

- New schema `schemas/mobile-permissions.schema.json` with
  `additionalProperties: false` on both the root and each `permission`
  object, `required: ["schema_version", "permission"]` on the root, and
  `required: ["platform", "key", "owner", "reason", "proof_path", "expires"]`
  on each stanza. `platform` is an enum (`"ios" | "android" | "expo"`),
  `expires` matches `"format": "date"`.
- Audit cross-checks every permission declaration found in any of:
  `Info.plist`, `AndroidManifest.xml`, **and** Expo `app.json`'s
  `expo.ios.infoPlist`, `expo.android.permissions`, and
  `expo.plugins` config-plugin entries that imply permissions.
  Each manifest source is scanned independently and emits findings
  with the `mobile_platform` matching that source per §6.6's
  `mobile_findings_set_mobile_platform_when_applicable` mapping.
  Critically: an Expo-managed repo declaring permissions in
  `app.json` but **without** a checked-in `android/` directory
  still has its `app.json` `expo.android.permissions` scanned —
  the surface gate `has_android_target` is satisfied by the
  `expo.android.package` declaration alone (§6.1), and the
  detector's scan target is the `app.json` block, not the
  `AndroidManifest.xml` file. The detector body must **not** gate
  on `AndroidManifest.xml` file existence inside an Expo-managed
  flow; it gates on the surface predicate only and chooses its
  scan source per surface shape.

  Three distinct finding modes all fire under
  `HLT-045-MOBILE-PERMISSIONS`:
  - **Missing justification** — manifest declares a permission with no
    matching `[[permission]]` stanza. Cites the manifest path. Fires at the
    rule's `severity` floor (`high`), `hardness: hard`.
  - **Overdue `expires`** — `[[permission]]` row's `expires` is in the past.
    Cites the TOML row. Fires with `severity: low`, `hardness: soft` (a
    stale justification is an upkeep prompt, not a merge block).
  - **Unknown owner (v1 governance bypass mitigation)** — `[[permission]]`
    row's `owner` field names a team ID that does **not** appear in
    `agent/owner-map.json`'s team list. Cites the TOML row. Fires with
    `severity: medium`, `hardness: soft`. This closes the v1 self-approval
    bypass where a developer adds a `[[permission]]` stanza with an
    invented `owner: "team-i-just-made-up"` to satisfy the schema and
    silence the missing-justification finding. The owner-map team list
    is curated separately from this file, so the bypass cannot be
    self-served within a single PR without it also editing
    `agent/owner-map.json` (which is reviewable). A **far-future
    `expires` guard** (e.g. flagging `expires` more than 24 months out)
    is **deferred to v2 governance** — the owner cross-check is the
    minimum bypass mitigation for v1; the date guard is additive and
    can ship in a follow-up.

    **Absent owner-map behavior (normative bootstrap case).** When
    `agent/owner-map.json` does **not exist** at all (the bootstrap
    case for every brand-new mobile-only repo before any
    `jankurai init` has wired team routing), the unknown-owner
    mode **skips silently** — zero unknown-owner findings — and the
    detector emits a single `severity: medium, hardness: soft`
    advisory finding (separate, with
    `check_id == "HLT-045-MOBILE-PERMISSIONS"` and a distinguishing
    evidence label `mode: owner-map-absent`) pointing the operator
    at `agent/owner-map.json` and the §6.4 routing convention. This
    one-shot advisory fires at most once per audit run (deduplicate
    by absence-of-file, not per-stanza). Crashing on missing
    owner-map and silently disabling the bypass mitigation are both
    failure modes pinned to fail the §6.6 §C test row covering this
    case.

    **Severity is `medium`, not `low`.** Adopter dashboards
    routinely filter `severity: low` out of CI noise; the advisory
    fires precisely to signal that the v1 unknown-owner bypass
    mitigation is **disabled** on this run, which is the wrong
    signal to lose. `medium` is the lowest tier that survives a
    standard severity filter, and `hardness: soft` keeps the
    advisory non-merge-blocking — the new repo can still merge,
    but the bypass-disabled state is visible.

    **Composition with `HLT-003-OWNERLESS-PATH`.** Jankurai's own
    standard (`agent/JANKURAI_STANDARD.md`) defines
    `HLT-003-OWNERLESS-PATH` to hard-block any path lacking an
    owner-map entry. In a true absent-owner-map scenario, **every**
    changed mobile path is owner-less by definition, so HLT-003
    fires globally and dominates the audit signal. The
    `mode: owner-map-absent` HLT-045 advisory does **not replace**
    HLT-003 — it is auxiliary, scoped specifically to the
    HLT-045 unknown-owner bypass mitigation being disabled. An
    operator seeing both should treat HLT-003 as the primary
    setup-gap signal and the HLT-045 advisory as a secondary
    indicator that, even once HLT-003 is resolved by creating the
    file, the bypass-mitigation will only activate when the team
    list has real entries. The §6.6
    `hlt045_owner_map_absent_emits_one_advisory_and_skips_unknown_owner_mode`
    test (below) asserts that **both** HLT-003 and the HLT-045
    advisory fire in the absent-owner-map fixture, so future
    readers don't misread the advisory as the entire bootstrap
    signal.
  The rule's `severity` floor of `high` is the **floor for the
  missing-justification mode only**; the overdue and unknown-owner
  modes ride under the same rule ID but emit at advisory levels.
  Document this three-mode shape in `BAD_MOBILE.md` under the
  `HLT-045` entry.
- `agent/standard-version.toml` does **not** today enumerate non-paper agent
  TOML artifacts (verified — its `[[artifact]]` blocks cover paper, standard,
  agent-brief, ux-qa). Skip registration there. No entry needed in
  `generated-zones.toml` either: this is a hand-authored policy file, not
  generated.
- Add `agent/mobile-permissions.toml` and `schemas/mobile-permissions.schema.json`
  to `agent/owner-map.json` and `agent/test-map.json` per §6.4.

### 6.4 Owner-map / test-map routing

**Team-ID convention (`team-mobile` is a placeholder, not a real
team).** Throughout this plan, examples use `team-mobile` as the
owning team for mobile artifacts (in §6.3 `[[permission]]` stanzas,
§6.7 surface-index maintenance, §6.8 allowlist entries, etc.).
This name is an **adopter-facing placeholder**, not a Jankurai-side
literal:

- **Adopters** (the §1 primary persona) substitute their own team
  IDs. A team adopting Jankurai mid-stream into an existing repo
  defines whatever `team` IDs match its own org structure
  (`team-mobile`, `team-platform`, `@alice/@bob`, etc.) in
  `agent/owner-map.json` and references them from the mobile
  artifacts.
- **The Jankurai repo's own** `agent/owner-map.json` uses the
  maintainer's actual GitHub handle (`@neverhuman` as of this
  writing) for every mobile artifact owner. Examples in BAD_*.md
  catalogs and profile docs use `team-mobile` for clarity; the
  Jankurai-side `owner-map.json` does not.
- The §6.6 `hlt045_three_modes_…` and `hlt045_owner_map_absent_…`
  tests use synthetic owner-maps in tempdir (containing
  `team-mobile` as a fake team) — those tests are hermetic and
  the `team-mobile` literal is fine there.

Every new path is added to `agent/owner-map.json` and `agent/test-map.json`,
including:

- New source files under `crates/jankurai/src/audit/mobile_*.rs`.
- New `crates/jankurai/templates/profiles/expo-ts.json` and `rn-bare-ts.json`.
- New `agent/mobile-permissions.toml`, the two `agent/baselines/main.bundle-size.*.json`,
  `agent/mobile-allowlist.toml` (HLT-044 v1 path-scoped allowlist — see §6.8),
  and `agent/allowlist-justifications.md` (the bootstrap stub for
  `[[entry]] proof_path` references — see §5 generatedPaths spec).
- New `docs/BAD_MOBILE|RN|EXPO|IOS|ANDROID.md` and `docs/profiles/*.md`.
- New `schemas/mobile-permissions.schema.json`,
  `schemas/bundle-size-baseline.schema.json`, and
  `schemas/mobile-allowlist.schema.json` (§6.8).
- The 12 conformance fixture roots (8 `mobile-*-fail/` +
  `mobile-hl3-pass-minimal/` + `mobile-monorepo-hl3-pass-minimal/` +
  2 negative-gating `*-no-mobile-findings/`) and the matching 12
  `conformance/expected/` JSONs (§6.2).

Proof lanes: mobile audit rules route to the new `mobile-fast` /
`mobile-bundle` / `mobile-e2e` lanes registered in §5.

Both `agent/owner-map.json` and `agent/test-map.json` validate against
their own schemas in `schemas/`. Before adding routes:

- Verify every `team` ID used in owner-map entries already exists (or add it
  to the team list in the same commit).
- Verify every `lane` name used in test-map entries is registered in
  `agent/proof-lanes.toml` (commit 4 adds `mobile-fast` / `mobile-e2e` /
  `mobile-bundle`, so test-map entries referencing those lanes must land in
  commit 4 or later, not earlier).
- Run `cargo test -p jankurai` after editing both files — the schemas are
  enforced by validation tests.

### 6.5 Bundle-size baselines (`HLT-049`)

Two new baseline files under `agent/baselines/`:

- `agent/baselines/main.bundle-size.ios.json`
- `agent/baselines/main.bundle-size.android.json`

These are **not** the same shape as `agent/baselines/main.repo-score.json`
(which is a fingerprint-and-score snapshot keyed to the repo audit pipeline).
They are a new artifact kind with its own schema:

**Measurement source (normative — v1 scope).** `HLT-049` is a
static-file rule, not a build-time rule. The detector reads two
files, both already on disk before `jankurai audit` runs:

- The stored **baseline** at `agent/baselines/main.bundle-size.<platform>.json`
  (shape below), captured out-of-band.
- A **current-measurement file** at the **same shape** and the
  configurable path documented below.

**Current-measurement file location (v1 — fixture-and-CI-friendly):**

- Default path: `agent/baselines/current.bundle-size.<platform>.json`.
  Chosen over `target/jankurai/...` so the file lives next to its
  baseline sibling, can be committed if the consuming team wants
  per-branch ratchet history, and does not depend on the Rust
  `target/` convention being in a non-Rust consumer's `.gitignore`.
- Override path: `--current-bundle-size <path>` CLI flag on
  `jankurai audit`. Used by conformance fixtures to point at
  `conformance/fixtures/<name>/captured-bundle.<platform>.json`
  without polluting the default path. Per fixture, **commit** the
  captured-bundle file; for real consumer repos, the team's CI
  decides whether to commit current or rewrite it per-build (both
  patterns are valid).
- Idempotency: the detector reads the file once per audit
  invocation; staleness is the user's concern (the file's
  `captured_at` timestamp is visible in HLT-049 evidence so
  reviewers can spot a stale baseline). The detector does **not**
  define a staleness threshold; that lives in adopter convention.

**CLI surface (normative — `jankurai audit`):**

- The `--current-bundle-size <path>` flag lives on the `jankurai
  audit` subcommand (alongside the existing `--mobile-root` flag
  added in §6.1). It is registered in
  `crates/jankurai/src/commands/audit.rs` (or wherever the audit
  subcommand's argument parser lives — verify against the existing
  flag set before adding).
- **Repeatable per-platform.** The flag may appear multiple times
  in one invocation, once per platform file:
  `--current-bundle-size <ios-path> --current-bundle-size <android-path>`.
  Platform dispatch is by the **loaded file's `platform` field**,
  not by flag suffix. Two flags pointing at files with the same
  `platform` value is an error (rejected at argument-parse time
  with a clear message).
- **Default behavior when omitted.** No `--current-bundle-size`
  flag → for each platform `P` where a baseline file exists with
  `not_applicable: false`, the detector looks for
  `agent/baselines/current.bundle-size.<P>.json` at the resolved
  audit root (or the mobile sub-root, per §6.1). If that default
  path also doesn't exist, the detector skips silently for that
  platform per the §6.5 absent-current rule.
- **Absent-at-resolved-path = silent skip.** Whether the path
  came from a flag or the default, an absent file is a silent
  skip — same rule as absent-baseline. The four-row
  `hlt049_not_applicable_flag_is_load_bearing` test (§6.6 §C
  row 3) exercises this path with the flag pointed at a
  non-existent path; the implicit-default-absent path is also
  exercised by the test running with no flag.
- **No flag-suffix variants.** Earlier drafts implied
  `--current-bundle-size-ios` / `--current-bundle-size-android`
  as separate flags. This is **rejected**: it would force the
  detector to track which flag fed which platform-file, which
  duplicates the platform information already in the file's
  schema. One flag, repeatable, platform inferred from file
  content — that's the contract.

**How the current-measurement file gets written (deferred — see §13):**

- The v1 PR ships **only** the detector half of HLT-049, the
  schema, the baseline file, the fixtures (with hand-authored
  `captured-bundle.*.json` files), and the audit-side
  `--current-bundle-size` flag. The detector loads, compares,
  emits — nothing more.
- The `jankurai capture-bundle` subcommand that wraps
  `xcodebuild` / `gradle` to produce a real current-measurement
  file from a built app is **explicitly deferred to a follow-up
  PR**. Cross-platform bundler integration is non-trivial and
  version-sensitive, and the detector half is independently
  useful: any team can hand-author or shell-script their own
  current-measurement file and the detector validates it.
- The §13 deferral list calls this out explicitly so the v1 PR
  scope is unambiguous.

**Detector contract.** Load baseline and current. If either is
`not_applicable: true`, skip silently. If either file is absent,
skip silently per the §6.5 absent-baseline rule. Otherwise emit
HLT-049 when `current.total_bytes > baseline.total_bytes`.

**Lane separation (v1 scope-adjusted).** Two distinct proof lanes —
both registered in `agent/proof-lanes.toml`. Because v1 does not
ship a live bundle capture step, `mobile-bundle` exists primarily
to mark HLT-049 as a separately-gated rule for adopter CI; its
command is "run audit with the bundle-size lane active":

- `mobile-fast` — `kind = "static"`, `requires_network = false`,
  `command = "cargo test -p jankurai mobile_bad_behavior"`.
  Covers HLT-044..051 **minus HLT-049**. `rules_covered` lists
  HLT-044..048 and HLT-050..051 (seven IDs); HLT-049 is excluded
  because a CI system running only `mobile-fast` would otherwise
  report HLT-049 as covered when the current-measurement file was
  never produced.
- `mobile-bundle` — `kind = "static"` in v1 (becomes
  `kind = "build"` when the capture subcommand ships per §13),
  `requires_network = false` in v1 (becomes `true` post-capture),
  `command = "cargo test -p jankurai mobile_bad_behavior::hlt049"`.
  `rules_covered` includes **only** `HLT-049-MOBILE-BUNDLE-SIZE`.
  The lane in v1 verifies the detector runs against a
  current-measurement file produced by some out-of-band mechanism
  (hand-authored, shell-scripted, or eventually the deferred
  `capture-bundle` subcommand).

Verify the `kind` and `requires_network` fields exist in
`agent/proof-lanes.toml`'s existing schema before commit 4; if
either field is missing, add it as a commit-2 schema edit. The
named values (`"static"` vs `"build"`, boolean network flag) are
the documented signal; existing lanes use these or whatever the
real schema names them — match the existing convention.

**Why not just run the bundler inside the audit?** Considered and
rejected: it would convert `jankurai audit` from a static scan
into a multi-minute build step, regressing the `mobile-fast`
lane's speed property, requiring npm + xcodebuild + gradle on the
audit-runner PATH, and adding network resolution to a tool that
otherwise runs offline. The capture/audit split keeps the static
lane fast; the capture half is deferred to a follow-up PR so v1
doesn't have to ship a cross-platform bundler wrapper.

- New schema `schemas/bundle-size-baseline.schema.json`,
  `additionalProperties: false`, `required: ["schema_version", "platform",
  "captured_at", "total_bytes", "top_modules", "not_applicable"]`. Fields:
  - `schema_version`: string.
  - `platform`: enum `"ios" | "android"`.
  - `captured_at`: ISO-8601 timestamp.
  - `total_bytes`: integer, ≥ 0.
  - `top_modules`: array of `{ "name": string, "bytes": integer }` (top-N
    contributors; N defaults to 25 — document in the schema description).
  - `not_applicable`: boolean. When `true`, the `HLT-049` detector skips
    comparison and emits no finding regardless of measured size.

- **Absent-baseline behavior is normative.** When a mobile-surface repo
  is audited and the `agent/baselines/main.bundle-size.<platform>.json`
  file does not exist, the `HLT-049` detector **skips silently for
  that platform** — zero findings, no error, no configuration-prompt
  advisory. Rationale: first-time mobile audits are an expected case
  (the seeded files described above are how the repo onboards), and
  emitting an advisory finding on first-run would clutter the initial
  audit with noise. The seed convention (write the file with
  `not_applicable: true` during `jankurai init`) is the documented
  path to enable HLT-049 on a new repo. This decision is referenced
  by `hlt049_not_applicable_flag_is_load_bearing` row 3 in §6.6, and
  by the §6.2 negative-gating fixtures (which have no mobile surface
  and therefore never reach the baseline-lookup path; the absent-
  baseline decision matters only for the path between
  surface-detected and baseline-checked).

- On Jankurai's own repo (no mobile app present) both baselines are seeded
  with `not_applicable: true`, `total_bytes: 0`, `top_modules: []`,
  `captured_at` set to the commit's date. This makes `HLT-049` inert on the
  Jankurai repo itself while keeping the baseline files routable.

- Both baselines are auditor-produced when a real mobile app is present, so
  add entries to `agent/generated-zones.toml` with
  `write_policy = "auditor_output"`, mirroring the `agent/repo-score.json`
  zone. Source is the audit run; command points to the same
  `jankurai audit` invocation. Until a real mobile app exists, the seeded
  files are hand-authored stubs — note this explicitly in the
  `generated-zones.toml` entry as a one-line comment so the rationale
  doesn't get lost.

- Document the shape, the `not_applicable` semantics, and the seeding
  convention in `agent/baselines/README.md`.

### 6.6 Test inventory (normative)

This section is the single normative test checklist for the mobile work.
Every test below must exist by end of branch; the test↔commit mapping at
the end says which commit each one lands in. Patterns mirror the project's
existing test conventions — read the cited reference before writing the
new test so the new code matches the project's idioms.

**Reference patterns to match:**

- Per-rule integration tests → `crates/jankurai/tests/language_bad_behavior.rs`
  (corpus check, risky-emits-N, safe-emits-zero, out-of-scope-paths-quiet,
  lane-and-test-map-routed, catalog-stable-id, summary counts).
- Schema validation tests → `crates/jankurai/tests/schema_contracts.rs`
  (load schema, assert `$id`, validate a fixture via
  `validation::validate_value`, validate the real repo instance).
- Rule registry assertions → `crates/jankurai/tests/rule_registry_smoke.rs`
  (`language_bad_behavior_rules_are_registered` is the closest comparable).
- Conformance fixture inventory + runner →
  `crates/jankurai/tests/conformance_fixture_inventory.rs` and
  `crates/jankurai/tests/conformance_runner.rs` (count assertions and
  per-fixture decision/rule assertions).
- Per-detector unit tests live in the owning `mobile_*.rs` in a
  `#[cfg(test)]` block; mirror the `summary_reports_*` style in
  `crates/jankurai/src/audit/language_rules/typescript.rs`.

#### A. Bundled-profile contract (one new test)

The three existing tests under `crates/jankurai/src/init/profiles.rs`
`#[cfg(test)] mod bundled_profile_contract` (§5) cover the new profiles
automatically once their JSON templates, slice entries, helpers, and
match arms land. Re-run as the commit-3 self-test:

```
cargo test -p jankurai bundled_profile_contract
```

**New test (R6-1):** `mobile_profiles_declare_allowlist_justifications_stub_in_generated_paths`
asserts both `expo-ts.json` and `rn-bare-ts.json`'s `generatedPaths`
arrays contain the literal string `"agent/allowlist-justifications.md"`.
Lands in commit 3 alongside the template additions. Catches the
regression where a contributor adds the §6.8 bootstrap path doc
without wiring it into the profile manifest — the §6.8 first-use
adopter experience silently breaks otherwise (the `proof_path`
points at a file `jankurai init` never created).

#### B. `MobileSurface` unit tests (in `mobile_common.rs` `#[cfg(test)]`)

Canonical specification of the §6.1 surface-detection contract.

- `surface_detection_table_driven` — table-driven across the 7 repo shapes
  named in §6.1 (bare Cargo, web React, RN-bare, Expo-managed, Expo-bare,
  Capacitor/Cordova, monorepo with `apps/web` + `apps/mobile`). Each row
  asserts the **full** `MobileSurface` field set, not just the field under
  test. The table is the only place these predicates are pinned in tests
  — do not add per-shape named tests that re-assert the same rows, since
  the doc-comments on `MobileSurface` already name the load-bearing shapes
  (rust-only short-circuit, web-React-is-not-RN, Expo-managed-without-
  native-dirs-still-has-ios-target). New surface invariants are added as
  new rows, not new tests.

  **Monorepo rows — sub-root detection (rewritten from earlier draft):**
  the §6.1 surface predicates default to the **repo root** when no
  `mobile_root` is configured, but `MobileSurface::detect` accepts a
  `mobile_root: Option<PathBuf>` sub-root override resolved per the
  three-step order in §6.1 ("Monorepo sub-root override"). The §B
  table carries **two** monorepo rows that pin both paths:

  - `monorepo_with_apps_mobile_sub_root_auto_detected` — `apps/web/`
    + `apps/mobile/` with `apps/mobile/ios/`, `apps/mobile/android/`,
    and `apps/mobile/package.json` listing `react-native`. No
    `--mobile-root` flag, no project-config entry. The auto-detect
    step (option 3) finds exactly one candidate and sets
    `mobile_root == Some("apps/mobile")`. Asserts
    `has_ios_target: true`, `has_android_target: true`,
    `has_rn: true`, `is_mobile_path("apps/mobile/src/x.ts") == true`,
    `is_mobile_path("apps/web/src/y.ts") == false`.
  - `monorepo_no_sub_root_configured_falls_back_to_root` — repo
    layout with **two** mobile-sub-root candidates per the
    §6.1 candidate predicate:
    `apps/mobile/package.json` listing `react-native` in
    `dependencies` AND `packages/mobile-rn-bridge/package.json`
    listing `react-native` in `dependencies`. (The second
    candidate models a shared RN bridge package that's
    technically a mobile sub-root by the predicate but isn't
    the app entry.) Auto-detect finds two candidates, falls
    back to the repo root. Asserts `mobile_root == None`,
    `has_ios_target: false`, `has_rn: false`, and that an
    advisory was emitted naming both candidates and pointing at
    `--mobile-root`. The fixture must **not** include
    `node_modules/`, `target/`, `dist/`, or any dot-prefixed
    directory containing a `package.json` — those are
    excluded by the candidate predicate's exclusion list and a
    test that includes them would mask the exclusion logic
    being broken.

  The auto-detect "exactly one candidate" rule is the load-bearing
  choice: it covers the >90% case (one mobile app in the monorepo)
  without forcing every monorepo user to add a CLI flag, and degrades
  safely (with a discoverable advisory) when the heuristic can't
  decide.

  **Expo-managed both-platforms row (added by R2 hardening).** A
  pure Expo-managed repo (`app.json` declares both
  `expo.ios.bundleIdentifier` and `expo.android.package`; **no**
  `ios/` or `android/` directories checked in) asserts the
  cross-platform managed shape: `has_ios_target: true` (via the
  app.json OR clause), `has_android_target: true` (same), `has_rn:
  true`, `has_expo_managed: true`, `has_expo_bare: false`. Pinning
  this row catches the regression where `has_android_target` is
  silently re-defined as "android/ directory exists" without the
  OR clause — that regression would silently disable HLT-045's
  Android-permission scanning on every Expo-managed app, which is
  the dominant adoption case. The HLT-045 fixture spec in §6.2
  also seeds an Expo-managed-only sub-case for the same reason
  (the Expo `app.json` permissions half must scan even when no
  `android/` is present).

  **Capacitor/Cordova row — conformance coverage:** the §B table
  pins that a Capacitor/Cordova repo has `has_ios_target: true`,
  `has_android_target: true`, `has_rn: false`. Rules requiring
  `has_rn` (HLT-048, HLT-051) must therefore be silent on a
  Capacitor repo. **No
  conformance fixture for this case is added in this PR** — the
  §B unit test is the canonical specification, and adding a
  `capacitor-no-rn-findings/` mini-repo is a sizable artifact for a
  rule-set Jankurai's primary consumers are unlikely to hit in the
  first release. If a Capacitor user reports a false-positive after
  release, add the conformance fixture as a regression test then.

#### C. Per-rule integration tests (new `crates/jankurai/tests/mobile_bad_behavior.rs`)

One file mirroring `language_bad_behavior.rs` covers all eight shipping
HLT mobile rules (HLT-044..051 contiguous).

- (No `mobile_<rule>_fixture_corpus_covers_risky_and_safe_cases` test.)
  The needle-check pattern at `language_bad_behavior.rs:118-142` is
  **deliberately not mirrored here**. A static-text scan of fixture
  content is not a behavioral assertion — it would stay green if every
  detector were replaced with `return vec![]`. The risky-emits and
  near-miss tests below run `audit::run_audit()` against the fixture
  content and therefore both prove the fixture contains live trigger
  material **and** exercise the detector. Adding a parallel needle
  check on top of those would duplicate the fixture-content half
  without adding execution coverage.
- `mobile_<rule>_risky_fixtures_emit_<HLT>_findings` — one per rule. Copies
  the fail-fixture content into a `tempdir()`, runs `audit::run_audit()`,
  asserts **`>= N`** finding count (not `== N`). Asserts
  **`check_id == "HLT-04N-..."`** on the emitted finding(s) —
  `check_id` is a required schema field and is the load-bearing
  identity for which rule fired. (Earlier drafts referenced a
  `matched_term` field assertion; that field is not in
  `finding.schema.json`'s required-field list and is nowhere defined
  in this plan, so the assertion is omitted to avoid pinning a ghost
  field.)
  (Pattern: `language_bad_behavior.rs:145-189`.) The exact-count
  contract is carried by the conformance runner (§H) via the expected
  `repo-score.json`; this Rust-test layer asserts `>=` so a legitimate
  sensitivity improvement doesn't fail the unit suite for the wrong
  reason.

  **`evidence`-format assertion (`detector=mobile.<topic>.<id>` or
  similar) is deliberately omitted.** The previous draft asserted a
  substring on the evidence array, but the canonical evidence-entry
  format for mobile detectors is not pinned anywhere in this plan or
  the finding-builder section (§6.1 describes which fields are
  populated, not the string shape of `evidence` entries). A substring
  assertion against an undefined format would either fail constantly
  during implementation or silently match the empty intersection.
  Either pin a canonical evidence-entry shape in §6.1 (e.g. "every
  mobile finding's `evidence` array begins with an entry of the form
  `detector:mobile.<topic>.<rule_id>` followed by the
  rule-specific witness lines") and then reinstate the substring
  assertion, or leave the assertion off and rely on `check_id` for
  identity.
- `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings` —
  for each rule, prove that a fixture **deliberately containing a
  near-miss the detector must reject** emits zero rule-`<HLT>` findings.
  A clean Expo skeleton with no relevant code is **not** an acceptable
  safe variant: asserting "zero HLT-047 findings on a fixture with no
  AsyncStorage at all" proves nothing about discrimination. Required
  near-misses per rule:
  - `HLT-044` — string literal that looks like a known secret prefix
    (e.g. `sk_` test fixture key documented by Stripe as non-live) but
    is on the documented allowlist.
  - `HLT-045` — manifest permission that **is** present in
    `agent/mobile-permissions.toml` with a non-expired `expires`.
  - `HLT-046` — iOS target with a valid `PrivacyInfo.xcprivacy`
    declaring the required-reason API surface the code actually uses.
  - `HLT-047` — AsyncStorage key with a benign user-pref name
    (`user_pref_color`, `last_seen_tab`) — must not match secret
    heuristics.
  - `HLT-048` — RN ≥ 0.82 `package.json` with the New Architecture and
    Hermes both enabled.
  - `HLT-049` — bundle measurement **exactly equal** to baseline
    (`total_bytes == baseline.total_bytes`). The boundary condition
    is the load-bearing near-miss: a measurement well below baseline
    doesn't exercise the regression predicate's `>` vs `>=`
    distinction. Add a second sub-case at `baseline.total_bytes - 1`
    (one byte under) to anchor the strict-inequality direction. A
    "well below baseline" measurement adds no discrimination signal
    and should not be the test's primary safe case.
  - `HLT-050` — declared Universal Link **with** a valid
    `apple-app-site-association` and `assetlinks.json` checked in.
  - `HLT-051` — RN screen with explicit `accessibilityLabel` on every
    interactive element.
- `mobile_rules_stay_out_of_docs_tips_reference_and_generated_paths` —
  drop trigger strings in `docs/`, `tips/`, `reference/`, `generated/`;
  assert all eight shipping mobile rules (HLT-044..051) emit zero
  findings (pattern: `language_bad_behavior.rs:400-424`). **The
  fixture must plant a full-surface mobile repo** so every one of
  the eight rule bodies actually executes; otherwise zero findings is vacuous for the rules
  whose surface gate short-circuited. Required fixture surface:
  - `package.json` with `react-native ≥ 0.82` as a direct dependency
    plus `newArchEnabled: true` and Hermes enabled (so `HLT-048`'s
    surface is live without firing on the happy-path config).
  - `ios/` directory at repo root with an `Info.plist`, a
    `PrivacyInfo.xcprivacy`, and a checked-in
    `apple-app-site-association` (so `HLT-046` and the iOS half of
    `HLT-045` and `HLT-050` have their surfaces live).
  - `android/` directory at repo root with an `AndroidManifest.xml`
    and a checked-in `assetlinks.json` (so the Android halves of
    `HLT-045` and `HLT-050` have their surfaces live).
  - `app.json` with an `expo` block declaring both
    `expo.ios.bundleIdentifier` and `expo.android.package`.
  - `agent/baselines/main.bundle-size.{ios,android}.json` with
    `not_applicable: true`. **Do not** use `not_applicable: false`
    here: this path-exclusion test is about file-path filtering,
    not regression-detection, and using `not_applicable: true`
    keeps HLT-049 inert without forcing this fixture to seed both
    a baseline and a matching captured-bundle file via
    `--current-bundle-size` per §6.5. The `not_applicable: false`
    regression path is exercised end-to-end by
    `hlt049_not_applicable_flag_is_load_bearing` row 1 against a
    controlled fixture that **does** seed both files per the §6.5
    measurement-source contract.
  Drop the trigger strings inside `docs/`, `tips/`, `reference/`,
  `generated/` **and** inside path-specific subdirectories
  (`docs/ios/PrivacyInfo.xcprivacy`, `docs/android/AndroidManifest.xml`,
  `reference/agent/baselines/main.bundle-size.ios.json` with a regressing
  measurement, etc.). The platform-subdirectory triggers are the actual
  failure mode: a path filter that exempts `docs/` at the top level but
  forgets that `docs/ios/` is also documentation. A trigger string in
  bare `docs/some-note.md` is too dissimilar to a real
  `Info.plist`/`AndroidManifest.xml`/baseline file to be a fair test of
  the path filter.
- `hlt045_three_modes_fire_with_documented_severities` — single test
  exercising all three finding modes documented in §6.3:
  - missing-justification ⇒ `severity: high`, `hardness: hard`.
  - overdue `expires` ⇒ `severity: low`, `hardness: soft`.
  - unknown owner (team ID absent from `agent/owner-map.json`) ⇒
    `severity: medium`, `hardness: soft`.
  All three findings carry `rule_id == "HLT-045-MOBILE-PERMISSIONS"`.
  **The overdue stanza's `expires` must be computed at test runtime
  as `today() - 1 day`**, not a hardcoded ISO-8601 literal — otherwise
  the test pins a calendar date that may drift relative to the
  `mobile-permissions-fail/` conformance fixture's hardcoded date,
  creating two independent points of date-drift. The
  `mobile-permissions-fail/` fixture in §6.2 uses a hardcoded
  date — it must be pinned to **`1970-01-01`** (or any unambiguously-
  historical date) so the stanza is guaranteed to remain overdue
  forever without maintenance. Its expected `repo-score.json` must
  not pin the literal date in the finding message — just the
  severity, hardness, rule_id, and `mobile_platform`.
  **Unknown-owner sub-case fixture**: the test seeds a synthetic
  owner-map (in tempdir) containing teams `["team-mobile"]` and a
  permissions stanza with `owner = "team-fictional"`. The synthetic
  owner-map keeps the test hermetic — it must not depend on the
  real `agent/owner-map.json` content, which evolves independently.

- `hlt045_owner_map_absent_emits_one_advisory_and_skips_unknown_owner_mode` —
  separate test for the bootstrap case per §6.3 absent-owner-map
  rule. Constructs a tempdir mobile fixture with **no
  `agent/owner-map.json` file** plus a synthetic
  `agent/mobile-permissions.toml` containing one valid
  missing-justification trigger (manifest declares a permission
  with no matching stanza) and one stanza with an arbitrary
  `owner` value. Runs the audit, asserts:
  - Exactly one HLT-045 finding with
    `evidence` containing `mode: owner-map-absent`, severity
    `medium`, hardness `soft`.
  - The missing-justification finding still fires
    (`severity: high, hardness: hard`) — absent owner-map does
    not disable other modes.
  - **Zero** unknown-owner findings — the mode is silently
    disabled when the file is absent, not crash-on-missing.
  - **HLT-003-OWNERLESS-PATH also fires** on the absent-owner-map
    fixture (≥ 1 finding with `check_id ==
    "HLT-003-OWNERLESS-PATH"`). Pinning this assertion ensures
    future readers don't misread the HLT-045 advisory as the
    entire bootstrap signal — HLT-003 is the primary firing in
    this scenario per §6.3 composition note.
  Four assertions across one audit run pin the entire bootstrap
  contract.
- `hlt049_not_applicable_flag_is_load_bearing` — **before/after delta
  test**, replaces the older "silences findings" assertion. The
  **regressing fixture seeds both files** per the §6.5 measurement-
  source contract: an `agent/baselines/main.bundle-size.<platform>.json`
  baseline and a matching captured-bundle file at
  `conformance/fixtures/<fixture-name>/captured-bundle.<platform>.json`
  whose `total_bytes` exceeds the baseline. The captured-bundle
  file is committed into the fixture and the test invokes the
  audit with `--current-bundle-size
  conformance/fixtures/<fixture-name>/captured-bundle.<platform>.json`
  per the §6.5 override path. Run the audit four times against
  this fixture:
  1. baseline `not_applicable: false`, current present and
     regressing — assert ≥ 1 `HLT-049` finding fires.
  2. baseline `not_applicable: true`, current present and
     regressing — assert zero `HLT-049` findings (the
     `not_applicable` flag short-circuits regardless of current).
  3. baseline `not_applicable: false`, current **absent** (point
     `--current-bundle-size` at a non-existent path before the
     run) — per §6.5 absent-current behavior, the detector must
     **skip silently**: zero `HLT-049` findings. This is the
     first-time-audit case where the team hasn't yet produced a
     current measurement.
  4. baseline file **absent entirely** — per the normative decision
     in §6.5, the detector must **skip silently for that platform**:
     zero `HLT-049` findings, no error, no configuration-prompt
     advisory. Silent crash, panic, "treat absent as `false`" (which
     would block every first-time mobile audit), and "emit an
     advisory" (which would force every new mobile repo to disable
     the rule before its first audit) are all failure modes pinned
     to fail this row.
  The delta across the three rows is the contract — a single "silent
  with the flag on" assertion can pass for the wrong reason (detector
  broken everywhere, fixture baseline path mis-wired, etc.). **Run the
  iOS and Android halves as independent audit invocations** against
  separate single-baseline fixtures (one fixture has only the iOS
  baseline, the other only the Android baseline), not as one combined
  audit. That keeps the per-platform finding count unambiguous: row 1
  asserts `>= 1` finding for **the platform under test** and zero for
  the other. A combined fixture with both baselines regressing would
  emit two findings in row 1 and force the assertion language into
  knots; the independent-invocation design avoids the problem.
- `mobile_findings_set_mobile_platform_when_applicable` — per rule.
  Normative mapping (covers all eight shipping rules, including
  the multi-platform ones the earlier draft left open):
  - `HLT-044-MOBILE-SECRETS` ⇒ `"cross"`.
  - `HLT-045-MOBILE-PERMISSIONS` ⇒ depends on which half fired:
    iOS-manifest half ⇒ `"ios"`; Android-manifest half ⇒
    `"android"`; Expo `app.json` half ⇒ `"cross"` (the manifest
    declares both platforms in one file).
  - `HLT-046-MOBILE-PRIVACY-MANIFEST` ⇒ `"ios"`.
  - `HLT-047-MOBILE-STORAGE` ⇒ `"cross"`.
  - `HLT-048-MOBILE-NATIVE-ARCH` ⇒ `"cross"` (RN config, not
    platform-specific).
  - `HLT-049-MOBILE-BUNDLE-SIZE` ⇒ matches the regressing baseline
    file: iOS baseline regression ⇒ `"ios"`; Android baseline
    regression ⇒ `"android"`. The aggregate finding (if both
    baselines regress in one audit) is two separate findings, not
    one `"cross"` finding.
  - `HLT-050-MOBILE-DEEPLINK-TRUST` ⇒ iOS half ⇒ `"ios"`; Android
    half ⇒ `"android"`.
  - `HLT-051-MOBILE-A11Y` ⇒ `"cross"`.
  Per-rule assertions are kept here; the negative "field doesn't
  bleed onto non-mobile findings" assertion is **extracted to a
  separate single test** (`mobile_platform_field_absent_on_non_mobile_findings`,
  below) so the nine per-rule fixtures don't each have to seed a
  non-mobile rule hit.

  **Fixture invocations for the split rules** (HLT-045, HLT-049,
  HLT-050) — each half runs as an **independent audit invocation
  against a single-platform fixture**, not as one combined audit:
  - `HLT-045`: three sub-cases — iOS-only fixture (`ios/`,
    `Info.plist`, no `android/`, no `app.json`) asserts `"ios"`;
    Android-only fixture (`android/`, `AndroidManifest.xml`, no
    `ios/`, no `app.json`) asserts `"android"`; Expo-managed fixture
    (`app.json` with both `expo.ios` and `expo.android` blocks, no
    native dirs) asserts `"cross"`.
  - `HLT-049`: two sub-cases — iOS baseline regressing, Android
    baseline `not_applicable: true`, asserts `"ios"`; mirror for
    Android.
  - `HLT-050`: two sub-cases — iOS-only fixture asserts `"ios"`;
    Android-only fixture asserts `"android"`.
  Combined fixtures would produce two findings in one audit and
  require disambiguation by `path`/`evidence`, which is fragile;
  per-platform invocations keep each assertion a single-finding
  contract.
- `mobile_platform_field_absent_on_non_mobile_findings` — single
  load-bearing bleed test. Constructs one fixture that **simultaneously**
  triggers one mobile rule (any) and one non-mobile rule (e.g.
  `HLT-010-SECRET-SPRAWL` in a non-mobile path), runs the audit
  once, and asserts the `mobile_platform` field is set on the mobile
  finding and **absent** on the non-mobile finding. One fixture, one
  assertion, covers the cross-cutting contract that the new optional
  field doesn't leak onto unrelated rule families. **Choosing the
  non-mobile rule:** HLT-010 is acceptable if the trigger is in a
  non-mobile path — the §C non-doubling suppression is path-aware
  (it only suppresses HLT-010 when the hit is in a `MobileSurface`-
  classified mobile path), so HLT-010 in `crates/` or any other
  non-mobile path fires normally and the bleed assertion works.
  Choose an HLT-030-family TypeScript rule only if you want the
  test's correctness to be independent of any reasoning about the
  non-doubling suppression at all — that's a defensive choice, not
  a hard requirement. Implicit coverage
  of the inverse direction (a mobile rule firing on a non-mobile
  surface) is carried by the §6.2 negative-gating fixtures, which
  prevent any shipping mobile finding (HLT-044..051) from being
  emitted in the first place; no separate test is added
  for that direction because the rule bodies never run.
- `mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl` —
  **integration-level test** (moved from §D for the reason documented
  there). Uses the full audit catalog via `audit::run_audit()`, not
  an isolated in-memory context. **Three-part assertion** (the
  third part closes the "blanket-suppress HLT-010 in mobile paths"
  failure mode):
  1. A secret-pattern hit located in a **mobile path** (e.g. an RN
     screen file referenced by `MobileSurface`) fires under
     `HLT-044-MOBILE-SECRETS` exactly once and under
     `HLT-010-SECRET-SPRAWL` **zero** times — proves the
     non-doubling suppression is wired correctly.
  2. The **same** secret-pattern hit located in a **non-mobile path**
     (e.g. a `crates/` source file) fires under
     `HLT-010-SECRET-SPRAWL` exactly once and under `HLT-044` zero
     times — proves HLT-010 still works and the suppression isn't
     blanket-disabling it everywhere.
  3. An **HLT-010 trigger unrelated to secret-patterns** (e.g. a
     `.env`-file presence trigger that fires HLT-010 on a
     non-secret-pattern basis, or whatever non-secret-pattern
     HLT-010 sub-trigger exists in `secret_patterns.rs`) located
     **inside the mobile sub-root** (e.g.
     `apps/mobile/src/screens/Foo.tsx`) still fires under
     `HLT-010-SECRET-SPRAWL`. This nails the "non-doubling =
     suppression of a duplicate, not blanket suppression of
     HLT-010 in mobile paths" semantic. A wrong implementation
     like `if is_mobile_path(p) { return; }` at the top of
     HLT-010 would silently pass parts 1 and 2 but **fail part
     3** — exactly the failure mode the R3 reviewer flagged.
  Without all three halves, the test could pass against a future
  regression that accidentally disables HLT-010 in every path; that
  would be a far worse failure mode than a doubled finding. Mirrors
  the spirit of `gittools_surfaces_do_not_double_score_as_generic_git`
  (`language_bad_behavior.rs:1346-1356`) but with the explicit
  "non-mobile path still fires HLT-010" and "non-secret-pattern
  HLT-010 fires inside mobile path" halves added.
- `mobile_lane_and_test_map_are_routed` — pattern from
  `language_bad_behavior.rs:427-487`. Asserts the new
  `crates/jankurai/tests/mobile_bad_behavior.rs` test file has an
  entry in `agent/test-map.json` with the right
  `cargo test --test mobile_bad_behavior` command. **Fixture paths
  are routed via `conformance/fixtures/mobile-<rule>-fail/`** (see
  §6.2) — those paths get owner-map and test-map entries per §6.4,
  not a parallel `crates/jankurai/tests/fixtures/mobile_bad_behavior/`
  tree (no such tree exists; the earlier draft referenced one
  erroneously). The assertion verifies each
  `conformance/fixtures/mobile-<rule>-fail/` and
  `conformance/fixtures/mobile-hl3-pass-minimal/` and the two
  negative-gating fixtures have test-map entries pointing at the
  conformance runner test. **Lane-coverage assertion shape (pinned
  precisely, not "collectively list"):** the union of
  `rules_covered` across `mobile-fast` and `mobile-bundle` in
  `agent/proof-lanes.toml` equals `{HLT-044, HLT-045, HLT-046, HLT-047, HLT-048, HLT-049, HLT-050, HLT-051}` exactly.
  `mobile-e2e`'s `rules_covered` is asserted to be **empty** (it
  is a placeholder lane per §5; an empty `rules_covered` is
  permitted and is the correct v1 shape). The union takes only
  the two non-placeholder lanes so an accidental addition to
  `mobile-e2e.rules_covered` does not silently satisfy the
  coverage assertion.
- `mobile_rules_not_leaked_into_non_mobile_lanes` — separate test
  (split from the routing test above for diagnosability). Asserts no
  non-mobile lane in `agent/proof-lanes.toml` lists any
  `HLT-044`..`HLT-051` ID in its `rules_covered`. Catches the copy-paste regression where
  a Rust or SQL lane silently inherits a mobile rule and the proof
  system reports false coverage. Kept as its own test because a
  failure here vs. a failure in `mobile_lane_and_test_map_are_routed`
  has different remediation (remove an entry vs. add one).
  **Additionally asserts the `mobile-e2e` routing-forbidden rule:**
  for every test-map entry whose `path` is under
  `crates/jankurai/src/audit/language_rules/mobile_*.rs`,
  `agent/mobile-permissions.toml`,
  `agent/baselines/main.bundle-size.*.json`, any
  `conformance/fixtures/mobile-*/` tree, or any `docs/profiles/*.md`,
  the entry's `lane` must **not** equal `"mobile-e2e"`. The
  `mobile-e2e` placeholder exits non-zero by design (§5), so routing
  any real proof obligation through it would inherit the failure
  and produce a permanent red lane for v1 adopters. Catches the
  copy-paste regression where a contributor adds a test-map entry
  pointing at `mobile-e2e` thinking it's the canonical mobile lane.
- `mobile_catalog_entries_reference_stable_hlt_rules` — mirrors
  `catalog_entries_reference_stable_hlt_rules`
  (`language_bad_behavior.rs:512-572`). The union of `hlt_rule_id` across
  `mobile_rn::catalog()`, `mobile_ios::catalog()`,
  `mobile_android::catalog()`, `mobile_common::catalog()` must equal the
  `REGISTERED_MOBILE_IDS` constant defined at the top of
  `crates/jankurai/tests/mobile_bad_behavior.rs` (see §10's
  per-sub-commit invariants for the lifecycle and the
  one-append-per-sub-commit rule). At end-of-branch
  `REGISTERED_MOBILE_IDS == {HLT-044, HLT-045, HLT-046, HLT-047,
  HLT-048, HLT-049, HLT-050, HLT-051}`; mid-branch (during 4a–4i)
  the constant grows one entry per sub-commit and the test always
  asserts equality against the current constant value — never subset.
  **Split-rule semantics:** for the
  rules that fire from multiple modules (HLT-045 from `mobile_ios.rs`
  + `mobile_android.rs` + `mobile_common.rs`; HLT-050 from
  `mobile_ios.rs` + `mobile_android.rs`), each module's `catalog()`
  must return **one entry with the canonical `check_id`** (e.g.
  `"HLT-045-MOBILE-PERMISSIONS"`), not one entry per detector half.
  The union collapses by `check_id` before the equality check.
  Additionally assert that no two halves of the same logical rule
  emit different `check_id` values (e.g. no `HLT-045-IOS` /
  `HLT-045-ANDROID` split IDs) — the canonical ID is what §3 pins
  and what registry/proof-lane tests cross-reference.
  **Per-module ownership pins** (extends the union check, catches
  refactor drift): assert HLT-049 is in `mobile_common::catalog()`
  by ID, HLT-046 is in `mobile_ios::catalog()` by ID, HLT-048 is in
  `mobile_rn::catalog()` by ID, HLT-051 is in `mobile_rn::catalog()`
  by ID. The split rules (HLT-045, HLT-050) appear in multiple
  modules; assert each module they're supposed to live in contains
  them. This catches a future
  refactor that moves a rule out of its documented home — the union
  check alone would silently absorb the move.
- `mobile_proof_lane_rules_resolve_to_registered_ids` — for each new mobile
  lane in `agent/proof-lanes.toml`, every entry in `rules_covered` must
  resolve via `rules::lookup`. Catches typos and renamed-rule drift.
  **Not redundant with `mobile_catalog_entries_reference_stable_hlt_rules`
  above** despite the apparent overlap: a rule can be registered in
  the catalog (caught by the catalog test) but absent from every
  lane's `rules_covered` (only the proof-lane test would catch that),
  and a lane's `rules_covered` can name a stale ID that was renamed
  in the catalog (only the proof-lane test would catch that). Do not
  consolidate these into one test.

#### D. Per-detector unit tests (in each `mobile_*.rs` `#[cfg(test)]`)

Each of the five `mobile_*.rs` modules carries:

- `<topic>_summary_reports_hard_and_advisory_counts` — pattern from
  `language_bad_behavior.rs:489-509`. Uses an in-memory `AuditContext`
  built via `ctx_with_files`.

The HLT-044 / HLT-010 non-doubling test is **deliberately not** a
`#[cfg(test)]` unit test in `mobile_common.rs`. It lives in §C as
`mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl`,
because an isolated in-memory `AuditContext` may not load HLT-010's
catalog entries — and "zero HLT-010 findings" is vacuously true if
HLT-010 was never wired into the test's context. The integration-
level placement guarantees both rules are live; see §C for the full
specification.

#### E. Schema validation tests (extend `schema_contracts.rs`)

- `mobile_permissions_schema_parses_and_fixture_validates` — load
  `schemas/mobile-permissions.schema.json`, assert `$id ==
  https://jankurai.dev/schemas/mobile-permissions.schema.json`, validate
  a well-formed sample TOML via `validation::validate_value`, validate
  the real repo `agent/mobile-permissions.toml`. **Note on the
  real-repo validation:** Jankurai's own `agent/mobile-permissions.toml`
  is a stub with an empty `permission` array (per §6.3 — no mobile
  surface exists in the Jankurai repo itself, so no permissions are
  declared yet). Validating it confirms structural validity of the
  top-level keys (`schema_version` present, `permission` is a
  well-formed empty array) but exercises **zero stanza-level
  validation**. Stanza-level validation is covered exclusively by the
  negative cases below against synthetic inputs. Do not treat the
  real-repo validation as a stronger assertion than its current
  scope. **Negative validation
  cases are mandatory** — structural assertions on the schema file
  (`additionalProperties: false`, the `required` array) are not a
  substitute for proving the validator actually enforces them. Each of
  the following must produce a validation error:
  - A `[[permission]]` stanza with an extra unknown field (e.g.
    `"unexpected_field": true`) — proves `additionalProperties: false`
    is wired through to the validator, not just declared in the schema
    text.
  - A `[[permission]]` stanza missing each of the six required keys
    (`platform`, `key`, `owner`, `reason`, `proof_path`, `expires`) —
    one assertion per required field; proves the `required` list is
    load-bearing. (Six, not seven — the count matches the §6.3
    schema definition; the earlier "seven" was a typo.)
  - A stanza with `platform: "windows"` — proves the enum constraint
    rejects values outside `"ios" | "android" | "expo"`.
  - A stanza with `expires: "2026-13-45"` and one with `expires:
    "2026-12-31T00:00:00Z"` — proves `format: date` rejects both
    malformed dates and datetime strings.
- `bundle_size_baseline_schema_parses_and_fixture_validates` — same
  pattern. Load schema, assert `$id`, validate the seeded
  `agent/baselines/main.bundle-size.{ios,android}.json` against the
  schema. **Negative validation cases are mandatory** (same rationale
  as the permissions schema test above):
  - Baseline JSON with an extra unknown top-level field — proves
    `additionalProperties: false`.
  - Baseline JSON missing each of the six required keys
    (`schema_version`, `platform`, `captured_at`, `total_bytes`,
    `top_modules`, `not_applicable`) — proves the `required` list is
    enforced.
  - Baseline JSON with `platform: "web"` — proves the enum rejects
    non-mobile platforms.
  - Baseline JSON with `total_bytes: -1` — proves the `minimum: 0`
    constraint is enforced.
  **Do not** assert the seed values (`not_applicable: true`,
  `total_bytes: 0`, `top_modules: []`) here — those are seed-convention
  facts that will change the day a real mobile app lands in this repo,
  and pinning them in a schema test makes that future change break a
  test for the wrong reason. Seed-convention assertions go in a
  separate `jankurai_baselines_currently_seeded_inert` test that a
  future contributor can delete in one line; the behavior contract is
  already carried by `hlt049_not_applicable_flag_is_load_bearing` (§C)
  and the §6.2 negative-gating fixtures.
- `mobile_allowlist_schema_parses_and_fixture_validates` — same
  pattern as the permissions / bundle-size schema tests above
  (added in R6-6 to close the §6.6 §E1 enumeration gap that
  R5-1 missed). Load `schemas/mobile-allowlist.schema.json`,
  assert `$id == https://jankurai.dev/schemas/mobile-allowlist.schema.json`,
  validate a synthetic well-formed allowlist via
  `validation::validate_value`. **Real-repo validation lands in
  commit 4b, not commit 2** — the `agent/mobile-allowlist.toml`
  file is empty at commit 2 (the empty file lands in 4b per
  §6.8); commit 2's version of this test ships synthetic-fixture
  validation only, and commit 4b extends the same test to load
  the real-repo file. **Negative validation cases are mandatory**
  (same rationale as the permissions schema test):
  - Allowlist TOML with an extra unknown field on an `[[entry]]`
    stanza (e.g. `unexpected_field = true`) — proves
    `additionalProperties: false`.
  - Stanza missing each of the six required keys (`rule_id`,
    `path_glob`, `owner`, `reason`, `proof_path`, `expires`) —
    one assertion per field; proves the `required` list is
    load-bearing.
  - Stanza with `rule_id: "HLT-099-FAKE"` — proves the enum
    constraint rejects rule IDs outside the v1 enum
    (`HLT-044-MOBILE-SECRETS`, `HLT-047-MOBILE-STORAGE`).
  - Stanza with `rule_id: "HLT-047-MOBILE-STORAGE"` and
    `path_glob: "apps/mobile/**"` — proves the per-rule
    conditional `path_glob` constraint (R6-8) fires on the
    `**` segment for HLT-047 specifically and emits
    `mode: allowlist-malformed`. **A parallel stanza with
    `rule_id: "HLT-044-MOBILE-SECRETS"` and the same
    `path_glob: "apps/mobile/**"` must pass validation** —
    proving the constraint is rule-scoped, not blanket.
  - Stanza with `expires: "2027-13-45"` and one with
    `expires: "2027-05-14T00:00:00Z"` — proves `format: date`
    rejects malformed dates and datetime strings.
  Empty `permission`/`entry` array (the v1 Jankurai-repo case)
  passes structural validation; do not assert otherwise.
- `finding_schema_documents_mobile_platform_enum` — load
  `schemas/finding.schema.json`, assert the `mobile_platform` property
  exists with enum `["ios", "android", "cross"]` and is **not** in the
  required list. **Renamed from `..._advertises_...` and explicitly
  scoped as documentation-only:** because §7 documents that
  `finding.schema.json` has no `additionalProperties: false`, the enum
  is not behaviorally enforced on serialized findings at validate-time.
  Asserting "schema text contains the enum" was previously misleading
  shaped-like-a-behavior-test. The behavioral contract — that the
  finding builder sets the field to one of the three legal values — is
  carried by `mobile_findings_set_mobile_platform_when_applicable` and
  `mobile_platform_field_absent_on_non_mobile_findings` in §C. This
  test catches schema-text regressions (e.g. an editor accidentally
  dropping the enum array) but does not claim more.
- `mobile_tool_adoption_entries_validate` — extend the existing
  `tool_adoption_schema` block. Load `agent/tool-adoption.toml`,
  validate against the schema, assert each of the seven §8 entries
  is present (by `id`) and that each entry's `mode` is a valid enum
  value (`auto | required | advisory | disabled` per
  `schemas/tool-adoption.schema.json:20`). **Do not pin the specific
  `mode` value** from the §8 table — §13 explicitly anticipates
  follow-up PRs promoting `advisory` tools to `required` once
  adoption data is in, and pinning specific modes here would force
  this test to be edited every time that happens for reasons
  unrelated to schema validity. The §8 table is the design-time
  intent; mode evolution belongs in code review of the follow-up,
  not in a schema-validation test.
- `jankurai_baselines_currently_seeded_inert` — load the two seeded
  `agent/baselines/main.bundle-size.{ios,android}.json` and assert the
  current seed-convention values (`not_applicable: true`,
  `total_bytes: 0`, `top_modules: []`). This test exists to catch
  accidental edits to the seeds, not to pin behavior — it must be
  deletable in one line the day a real mobile app is added to this
  repo. **No corresponding self-audit silence test.** The end-to-end
  contract is already covered by `hlt049_not_applicable_flag_is_load_bearing`
  (§C, before/after delta on a controlled fixture) plus the §6.2
  `rust-only-no-mobile-findings/` negative-gating fixture; a third
  test asserting "Jankurai's own audit emits zero HLT-049" would pass
  trivially whether HLT-049 is correctly silenced by the flag or
  broken everywhere, and is therefore omitted on purpose.

#### F. Rule registry assertions (extend `rule_registry_smoke.rs`)

- `mobile_rules_are_registered` — table-driven block over all eight shipping rules,
  mirroring `language_bad_behavior_rules_are_registered`
  (`rule_registry_smoke.rs:104-168`). Per rule asserts: `category`
  matches §3 (`mobile-security` / `mobile-platform` / `mobile-rn` /
  `mobile-perf` / `mobile-a11y`), `lane` matches the registered proof
  lane, `cap_key == Some("mobile-<short>")`, `status ==
  RuleStatus::Stable`, `docs_url` points at the right `BAD_*.md`.
- The existing `every_rule_id_is_documented_in_the_standard`
  (`rule_registry_smoke.rs:198-216`) and `every_rule_has_repair_policy_metadata`
  (`:170-195`) cover the new IDs automatically once §9.1 ships the
  standard updates and §6.1 populates `repair_*` metadata. No new tests
  required; rerun to confirm.
- `bad_mobile_md_carries_remediation_subsections_for_hlt044_and_hlt047` —
  new test added in R6-3 to enforce the §7.1 content requirement
  (per pattern class: secure-storage replacement + suppression-path
  note + 5–10 line PR diff). The test parses
  `docs/BAD_MOBILE.md` and asserts:
  - For each `pattern-id` enumerated in §7.1's HLT-047 dispatch
    table (`looks_like_credential`, `looks_like_token`,
    `looks_like_session`, `looks_like_pii`): the `## HLT-047 …`
    section contains a subsection whose heading contains the
    pattern-id literal, followed within 30 lines by a `### Remediation`
    (or equivalent — `Remediation` substring in any H3/H4 within
    that range) header, with **≥ 1 bullet** matching the regex
    `/Keychain|EncryptedSharedPreferences|SecureStore|env\s+var/`
    (case-insensitive) and **≥ 1 fenced code block**.
  - For each secret pattern-id imported from
    `crates/jankurai/src/audit/secret_patterns.rs` (or the
    matcher module's enumeration point): the same structural
    assertion under `## HLT-044 …`.
  - **Signal taxonomy table assertion (R7-1 — closes the §6.8
    claim).** Under the `## HLT-044 …` section, assert the
    presence of a markdown table with **≥ 6 data rows** (not
    counting the header / separator rows) whose collective text
    contains case-insensitive substring matches for each of the
    six signal labels documented in §6.8's "Allowlist signal
    taxonomy": `Suppressed-count summary`, `Overdue entry`,
    `Unknown owner`, `Malformed entry`, `Overbroad entry`,
    `File-level malformed`. This pins R6-9's "required verbatim
    in BAD_MOBILE.md" contract in the test layer — without it
    the table assertion was honor-system.
  - The test fails closed: a missing pattern-class subsection,
    a missing `Remediation` header within 30 lines, a Remediation
    section with no bullet matching the secure-storage regex, a
    Remediation section with no fenced code block, or a missing
    signal-taxonomy table row, each fail the test with a
    diagnostic naming the missing element.
  Lands in **commit 4i** (after the last HLT-04X detector lands;
  enforces the content requirements R5-11 + R6-9 added on top of
  R4-2's pattern-class enumeration). Approx 40 lines of test
  code (up from R6's 30 — the taxonomy-table check is +10 lines).

#### G. Conformance fixture inventory (extend `conformance_fixture_inventory.rs`)

- Change the count assertion at line 17 from `== 10` to **`>= 22`**
  (10 existing + 8 mobile fail + 2 mobile pass + 2 negative-gating).
  The lower-bound form matches the §C "use `>= N`" principle: any
  future unrelated conformance fixture should not fail this test for
  the wrong reason. The **listed-name loop** below is the contract
  that guarantees the 12 mobile fixtures are present; the count is a
  floor, not an equality.
- Change the expected-JSON count at line 49 from `== 12` to **`>= 24`**
  for the same reason.
- Append the 12 mobile fixture names to the listed-name loop
  (`conformance_fixture_inventory.rs:19-30`). This loop carries the
  presence contract — an exact-equality count assertion is redundant
  with it once both fixture name and expected JSON name are checked.

#### H. Conformance runner decisions (extend `conformance_runner.rs`)

- Change `report.fixture_count`, `report.pass_count`, `report.fail_count`
  assertions (`conformance_runner.rs:29-31`) to **`>=` the new totals**
  (same `>=`-floor rationale as §G).
- For each `mobile-<rule>-fail`, assert `observed_audit_decision == "fail"`
  and `observed_rules` contains the expected `HLT-044`..`HLT-051` ID
  (no `mobile-ota-safety-fail/` fixture exists in v1 — see
  `docs/decisions/mobile_followups.md` §2).
- For `mobile-permissions-fail` **specifically**: the fixture seeds
  all three surface halves plus one overdue stanza plus one
  unknown-owner stanza per §6.2. Assert `observed_rules` contains
  `HLT-045-MOBILE-PERMISSIONS` and that the expected `repo-score.json`
  records the following per-tuple presence:
  - `>= 1` finding for each `(severity: high, hardness: hard,
    mobile_platform: X)` tuple where X ∈ `{"ios", "android",
    "cross"}` (the three missing-justification halves).
  - `>= 1` finding for the `(severity: low, hardness: soft)` tuple
    matching the overdue stanza's `mobile_platform`.
  - `>= 1` finding for the `(severity: medium, hardness: soft)`
    tuple matching the unknown-owner stanza's `mobile_platform`.
  Assert by **per-tuple presence**, not by total finding count or
  per-tuple exact count. A future change that adds a near-miss
  stanza, a second overdue stanza, or a fourth surface half should
  not break this test — the contract is "every documented tuple
  fires at least once," not "exactly N findings total." The §C
  `hlt045_three_modes_fire_with_documented_severities` unit test
  exercises the three modes via a hermetic synthetic owner-map in
  tempdir; this conformance-level assertion additionally exercises
  the real-fixture `agent/owner-map.json` lookup path and the
  Expo-half `"cross"` mapping end-to-end. The two layers together
  close both the test-isolation gap (unit test) and the real-file
  routing gap (conformance fixture).
- For `mobile-secrets-fail` **specifically**: assert the fixture's
  expected `repo-score.json` records **exactly one** finding with
  `check_id == "HLT-044-MOBILE-SECRETS"` and **zero** findings with
  `check_id == "HLT-010-SECRET-SPRAWL"` (the matchers are shared per
  §3 line 63; the catalog-level non-doubling test in §D doesn't prove
  the integration path doesn't double-count).
- For `mobile-hl3-pass-minimal`, `rust-only-no-mobile-findings`, and
  `web-react-no-mobile-findings`: assert
  `observed_audit_decision == "pass"` and `observed_rules` contains
  **zero** `HLT-044`..`HLT-051` IDs. **Additionally for
  `web-react-no-mobile-findings`:** assert `observed_rules` is **non-
  empty** (i.e. at least one non-mobile rule ran — pick any stable rule
  the web-React fixture is shaped to trigger, e.g. an `HLT-030`-family
  TypeScript rule from an intentionally-poor `tsconfig.json`).
  Otherwise the test goes green if the audit engine short-circuits the
  entire pipeline, not just the mobile rules.

#### Test ↔ commit mapping (cross-reference §10)

The §10 commit-4 split into 4a–4i (each sub-commit individually
green under `cargo test -p jankurai`) means buckets B, C, D, G, H
**cannot land as one chunk in "commit 4"** — they land
per-sub-commit. The table below decomposes the buckets accordingly.
Tests that depend on a rule's detector cannot land before that
rule's sub-commit; cross-cutting tests land at 4i after all rules
are in.

| Bucket | Test(s) | Lands in commit |
|---|---|---|
| A | Bundled-profile contract (existing 3) | 3 |
| B | `surface_detection_table_driven` + all `MobileSurface` rows | 4a (with `mobile_common.rs`) |
| C-per-rule | `mobile_<rule>_risky_fixtures_emit_<HLT>_findings`, `mobile_<rule>_safe_variant_with_near_miss_emits_no_<HLT>_findings`, the rule's row in `mobile_findings_set_mobile_platform_when_applicable` | the rule's owning sub-commit (4b for HLT-044, 4c for HLT-045, 4d for HLT-046, 4e for HLT-047, 4f for HLT-048, 4g for HLT-049, 4h for HLT-050, 4i for HLT-051) |
| C-cross | `mobile_secrets_does_not_double_score_with_hlt010_secret_sprawl` (needs HLT-044 + HLT-010 wired together) | 4b |
| C-cross | `mobile_secrets_evidence_does_not_carry_match_content` (HLT-044 redaction) | 4b |
| C-cross | `hlt044_allowlist_suppresses_matched_path` + `hlt044_allowlist_three_modes_fire_with_documented_severities` + `hlt044_allowlist_four_modes_overbroad_fires` + `hlt044_allowlist_absent_file_emits_no_findings` (§6.8) | 4b |
| C-cross | `hlt045_three_modes_fire_with_documented_severities` + `hlt045_owner_map_absent_emits_one_advisory_and_skips_unknown_owner_mode` | 4c |
| C-cross | `hlt047_pattern_dispatch_order_is_credential_token_session_pii` (§7.1 dispatch contract) | 4e |
| C-cross | `mobile_storage_evidence_does_not_carry_key_name` (HLT-047 redaction) | 4e |
| C-cross | `hlt047_allowlist_suppresses_matched_path` + `hlt047_allowlist_rejects_double_star_glob` (R7-3 — exercises HLT-047 half of the R6-8 dual-rule allowlist contract) | 4e |
| C-cross | `hlt049_not_applicable_flag_is_load_bearing` (4 rows) | 4g |
| C-cross | `mobile_rules_stay_out_of_docs_tips_reference_and_generated_paths` | 4i (needs all rules wired so zero-findings assertion is meaningful) |
| C-cross | `mobile_platform_field_absent_on_non_mobile_findings` | 4i |
| C-cross | `mobile_manifest_evidence_does_not_carry_identifier_values` (HLT-045/046/051 manifest-key redaction) | 4i |
| C-cross | `mobile_lane_and_test_map_are_routed`, `mobile_rules_not_leaked_into_non_mobile_lanes`, `mobile_catalog_entries_reference_stable_hlt_rules`, `mobile_proof_lane_rules_resolve_to_registered_ids` | 4i (cross-cutting; require all eight shipping rules registered) |
| D | Per-detector `<topic>_summary_reports_hard_and_advisory_counts` `#[cfg(test)]` | the topic's owning sub-commit (4b–4i for the module containing that topic) |
| E1 | Schema validation: `mobile_permissions_schema_*`, `bundle_size_baseline_schema_*`, `mobile_allowlist_schema_parses_and_fixture_validates` (R6-6), `finding_schema_documents_mobile_platform_enum` | 2 (lands with the schemas — see E1-allowlist-realrepo carve-out below for the allowlist-specific real-repo assertion) |
| E1-allowlist-realrepo | Real-repo validation assertion inside `mobile_allowlist_schema_parses_and_fixture_validates` (the assertion that loads `agent/mobile-allowlist.toml` from the actual repo and validates it against the schema) | 4b (the empty `agent/mobile-allowlist.toml` file lands in 4b per §6.8 — commit 2 ships the schema + a synthetic-fixture validation only, since the real-repo file doesn't exist yet at commit 2; the real-repo assertion is added to the same test in 4b) |
| E2 | `jankurai_baselines_currently_seeded_inert` | 4a (lands with the seeded baseline files in scaffolding) |
| E3 | `mobile_tool_adoption_entries_validate` | 5 (lands with `tool-adoption.toml` edits; landing earlier breaks `cargo test` because the entries don't exist yet) |
| F | `mobile_rules_are_registered` (rule-registry table) | 4i (after all rules registered; the standard-table additions land in commit 2 per §9.1) |
| F-content | `bad_mobile_md_carries_remediation_subsections_for_hlt044_and_hlt047` | 4i (enforces R5-11 §7.1 content requirement) |
| G | Conformance fixture inventory count assertion at `>= 22` | 4i (mid-branch the count is below 22 as fixtures land sub-commit by sub-commit; floor only fires at 4i) |
| G-incremental | Listed-name loop additions for `mobile-<rule>-fail/` fixtures | the rule's owning sub-commit (4b–4i) — append one name per sub-commit |
| H-per-rule | `conformance_runner.rs` per-fixture assertions for `mobile-<rule>-fail/` (basic `observed_rules` + decision) | the rule's owning sub-commit |
| H-per-tuple | `mobile-permissions-fail` per-tuple presence assertions (severity × hardness × `mobile_platform` breakdown — five tuples per §6.2) | 4c (lands with the HLT-045 fixture; per-rule assertion not cross-cutting because it only exercises HLT-045's mode space) |
| H-cross | Floor count assertions (`>= ` totals) + negative-gating fixture assertions | 4i |

**4a-specific landing rules (scaffolding sub-commit).** 4a creates
`mobile_common.rs` with `MobileSurface`, the permissions TOML stub,
the bundle baselines (with `not_applicable: true`), the
`mobile_*.rs` module skeletons returning empty `catalog()`, lane
registrations for `mobile-fast` / `mobile-bundle` / `mobile-e2e`
with **empty `rules_covered = []`** in all three, owner-map and
test-map entries for files actually created in 4a (no entries for
files that don't yet exist), and bucket B (`MobileSurface` unit
tests in `mobile_common.rs`'s `#[cfg(test)]`) + bucket E2 tests.

**4a does NOT create the integration test file.** The integration
test file `crates/jankurai/tests/mobile_bad_behavior.rs` and the
`REGISTERED_MOBILE_IDS` constant it contains are **created in
4b** (alongside the first per-rule test — `mobile_044_…`). A
contributor instinct to scaffold the test file in 4a with an
empty constant must be resisted: the file doesn't exist until
there is a real rule to register, and the cross-cutting
assertions inside it (lane-routing, catalog-equality, etc.) are
added in 4i only. The 4a sub-commit's `cargo test -p jankurai`
runs cleanly because (a) bucket B's tests live inside
`mobile_common.rs`'s `#[cfg(test)]` block (not the integration
test file), (b) bucket E2's seed-convention test lives in
`tests/schema_contracts.rs` (existing file extended in 4a), and
(c) no other test file references mobile catalog state yet. The lane-routing
tests (`mobile_lane_and_test_map_are_routed`,
`mobile_proof_lane_rules_resolve_to_registered_ids`) **do not**
exist as compiled assertions until 4i — they cannot pass mid-branch
because the lanes' `rules_covered` grow incrementally as each rule
lands. 4b–4i each append (a) the rule's ID to `REGISTERED_MOBILE_IDS`,
(b) the rule's ID to the appropriate lane's `rules_covered`, (c) the
rule's catalog entry and detector body, (d) the rule's fixture +
expected JSON, (e) the rule's owner-map and test-map entries, (f)
the rule's bucket-C-per-rule and bucket-D tests. The bucket-G floor
count assertion at `>= 22` lands as one line in 4i only.

E1/E2/E3 split rationale: bucket E used to be one row spanning three
commits, which made the implementation order ambiguous and could
have produced a red end-of-commit-4 `cargo test` if the tool-adoption
assertion landed early. Each sub-row's "lands in commit" is the
**earliest** commit at which the test can pass; landing it later is
fine, but landing it earlier breaks CI mid-branch.

End-of-branch gate: every test in A–H (E1, E2, E3 inclusive) must
pass under `cargo test -p jankurai`.

### 6.7 Rule graduation contracts

> **Audience note (v1 adopters: skip this section).** This
> section is **non-actionable for v1 adopters**. It pins the
> promotion contracts for future Jankurai maintainers — i.e.
> what a v2-promotion PR must demonstrate before reclassifying
> HLT-046 or HLT-050 to a higher hardness/confidence tier. v1
> ships these rules at the classified tier (`soft` / `medium` per
> §3); the documentation under each rule's entry in `BAD_*.md`
> describes their current behavior. Adopters who hit a finding
> from one of these rules don't need to consult §6.7; they
> consult the relevant `BAD_*.md` entry. §6.7 is here so the v2
> promotion bar is set in v1's documentation rather than
> negotiated later.

Two rules ship at lower-than-aspirational severity in this PR
(HLT-046, HLT-050). Each has a concrete, machine-checkable
promotion criterion. A future PR claiming to promote one of these
rules must add an assertion that the criterion is satisfied;
promotion without a referenced criterion is rejected at review.
The OTA-safety detector (no HLT-ID assigned in v1) is deferred
from v1 entirely; its promotion contract — including the
`agent/mobile-native-api-surface.toml` surface index, malformed-
file handling, maintenance contract, and the calibration-data
bar for promotion to hard/high — lives in
`docs/decisions/mobile_followups.md` §2 and lands when the
detector itself ships under a new HLT-ID (the next free slot
after `HLT-051`).

**HLT-046-MOBILE-PRIVACY-MANIFEST — promotion criterion.**
Current v1 detector: file presence + plist XML parses +
`NSPrivacyAccessedAPITypes` array non-empty. Promotion to
`hardness: hard, confidence: high` requires:

- A machine-readable index of Apple's required-reason APIs (the
  enumerated `NSPrivacyAccessedAPICategory*` values and their
  acceptable reason codes), with a documented capture source
  (Apple's developer docs URL + capture date).
- A code-scanner that identifies which required-reason APIs the
  app code calls. Minimum coverage: Objective-C selector references
  in `ios/` and JS-side calls to the matching React Native bridge
  modules. Calibrated false-positive rate ≤ 5% on a real-repo
  calibration corpus measured in the promotion PR.
- A test fixture exercising the "API called but not declared in
  PrivacyInfo.xcprivacy" failure path with a hard finding.

**HLT-050-MOBILE-DEEPLINK-TRUST — promotion criterion.**
Current v1 detector: local file presence + JSON parseability +
required-key presence (`applinks.details` for AASA;
`relation`/`target` for assetlinks). Promotion to `hardness: hard,
confidence: high` requires:

- For AASA: machine-checked validation of `applinks.details[].appIDs`
  matching the iOS bundle identifier in `Info.plist` /
  `expo.ios.bundleIdentifier`.
- For assetlinks: machine-checked validation of
  `target.package_name` matching the Android package in
  `AndroidManifest.xml` / `expo.android.package`, plus
  `target.sha256_cert_fingerprints` non-empty.
- A `--validate-deeplink-trust=live` flag added by the promotion
  PR enables live HTTPS fetch + serving + content-type +
  cert-pinning checks. The flag is **off by default** even in v2
  — `jankurai audit` stays a static-file scan in its default
  mode. The flag is **not added in v1**: no opt-in network call
  exists in this PR. This keeps the v1 "no off-device network
  calls in the mobile family" promise unconditional (see §7.1).
- Test fixtures for each negative case (mismatched bundle ID,
  empty cert fingerprints, malformed `applinks` structure).

### 6.8 Path-scoped allowlist (`HLT-044` only)

HLT-044 ships at `hardness: hard` and will hit legitimate test /
fixture / example trees in adopter repos that contain
secret-shaped tokens by design. The path-scoped allowlist defined
here is the v1 escape valve for those false positives. The
allowlist exists **only** for HLT-044 in v1; other hard rules
(HLT-045 missing-justification, HLT-047) do not get path-scoped
suppression because their
trigger surfaces (manifest declarations, storage-key call sites)
are deliberately broad and team-wide suppression would defeat
their purpose. Future rules may opt in by adding a row to the
schema's `rule_id` enum.

**New file: `agent/mobile-allowlist.toml`.**

```toml
schema_version = "1.0.0"

[[entry]]
rule_id     = "HLT-044-MOBILE-SECRETS"
path_glob   = "apps/mobile/__tests__/**"
owner       = "team-mobile"             # matches owner-map team IDs
reason      = "test fixtures contain placeholder Stripe keys (sk_test_*); never deployed"
proof_path  = "docs/profiles/expo-ts.md#hlt-044-test-fixture-suppression"
expires     = "2027-05-14"              # ISO-8601 date; auditor flags overdue entries
```

**New schema: `schemas/mobile-allowlist.schema.json`.**

- `additionalProperties: false` on both root and per-entry object.
- Root `required: ["schema_version", "entry"]`.
- Per-entry `required: ["rule_id", "path_glob", "owner",
  "reason", "proof_path", "expires"]`.
- `rule_id` is an enum; v1 enum is
  `["HLT-044-MOBILE-SECRETS", "HLT-047-MOBILE-STORAGE"]`
  (HLT-047 added in R6-8 with the tight-glob constraint
  documented below). Future rules opting in extend the enum
  additively.
- **`path_glob` per-rule constraint.** For HLT-044 entries the
  glob is unrestricted (the per-entry / glob-depth / cumulative
  overbroad-mode checks in §6.8 catch over-broad use). For
  HLT-047 entries the glob **must not contain `**`** — only
  exact-path or directory-prefix globs are permitted (e.g.
  `apps/mobile/src/features/flags.ts` or
  `apps/mobile/src/features/`, never `apps/mobile/**`). The
  schema enforces this via a conditional `pattern` constraint
  keyed on `rule_id`; a violating entry fires under
  `mode: allowlist-malformed`. Rationale: HLT-047 FP clusters
  are individual keys, not path trees; `**` would defeat the
  rule.
- `path_glob` is a string; gitignore-style glob syntax (matches
  the existing owner-map glob mechanism).
- `expires` matches `"format": "date"`.

**Detector contract (HLT-044 and HLT-047 in v1; tight glob for
HLT-047).** After each rule's matcher produces a candidate
finding, the detector consults `agent/mobile-allowlist.toml`. If
any entry where `rule_id` matches the candidate's `check_id` and
the candidate's `path` matches `path_glob`, the finding is
**suppressed** and the detector records a separate audit-level
counter, rendered in the audit summary's free-text markdown
output as a single line per rule of the form
`HLT-044 allowlist-suppressed: N matches across M entries`
(N = total suppressed, M = number of distinct `[[entry]]` rows
that fired at least one suppression). HLT-047 emits its own
parallel line.

**Precedence and per-rule aggregation (R7-2 — pinned explicitly
to close the multi-rule edge cases R6-8 implied but didn't
state):**

- **Entries are rule-scoped.** An `[[entry]]` with
  `rule_id = "HLT-044-MOBILE-SECRETS"` suppresses **only**
  HLT-044 candidates; it does **not** affect HLT-047 candidates
  on the same path. To suppress both rules at the same path, the
  allowlist must contain **two `[[entry]]` rows** (one per
  rule), each with its own `owner`, `reason`, `proof_path`,
  `expires`. The schema permits this; the conformance runner
  treats them as independent. Example: a fixture-tree path
  containing both hard-coded keys (HLT-044) and AsyncStorage
  test storage (HLT-047) needs two stanzas.
- **`mode: allowlist-overbroad` is computed per `rule_id`.** The
  three sub-conditions (per-entry suppression count ≥10, glob
  depth ≤2, cumulative ratio >0.5) each evaluate over the
  per-rule slice of candidates and suppressions. An HLT-047
  suppression count does not count toward an HLT-044 overbroad
  finding, and vice versa. The audit emits **one overbroad
  finding per rule** that exceeds a threshold, with the
  finding's `check_id` matching the triggering rule. HLT-047
  cannot fire the glob-depth condition because its tight
  `path_glob` constraint already rejects `**` at schema-validation
  time; only the per-entry count and cumulative ratio
  sub-conditions apply to HLT-047.
- **Suppressed-count summary lines are per-rule.** The audit
  emits one line per rule with non-zero suppression count; rules
  with zero suppressions produce no line. This keeps the summary
  scannable on real repos where one rule (typically HLT-044) is
  the dominant allowlist consumer. This is **free-text in the markdown summary
only** — no new schema field is added to `repo-score.json`, so
no commit-2 schema edit is required. Suppressed findings are
intentionally excluded from any future FP-rate measurement.
If the allowlist file is absent, no suppressions occur (absent
file ≠ error). If the file is malformed at the top level (TOML
parse error), the audit emits an `allowlist-file-malformed`
finding at `severity: high, hardness: hard, confidence: high`
under whichever rule was first attempting consultation (HLT-044
by §10 commit 4b ordering); mirrors §6.7's
surface-index-malformed handling. All suppression is skipped
for the run.

**Three finding modes fire under `HLT-044-MOBILE-SECRETS`** for
the allowlist (mirroring HLT-045's three-mode pattern):

- **Overdue entry** — `expires` is in the past. Cites the TOML
  row. `severity: low, hardness: soft`. The entry still suppresses
  matches until the operator updates or removes it; the advisory
  is a maintenance prompt.
- **Unknown owner** — `owner` names a team ID not in
  `agent/owner-map.json`'s team list (same governance mitigation
  as §6.3's HLT-045 unknown-owner mode). `severity: medium,
  hardness: soft`.
- **Malformed entry** — required field missing or `rule_id` not
  in the enum. `severity: high, hardness: hard, confidence: high`,
  `mode: allowlist-malformed`. The malformed entry is not honored
  (i.e. suppression does not apply); without this finding mode a
  malformed entry could silently disable HLT-044 suppression and
  leave the operator unaware.
- **Overbroad entry / aggregate over-use** — added by R5 hardening
  to close the aggregate-abuse gap (per-entry hygiene is necessary
  but not sufficient; a single `path_glob = "apps/mobile/src/**"`
  defeats HLT-044 entirely with one stanza, and no per-entry mode
  catches that). `severity: medium, hardness: soft`,
  `mode: allowlist-overbroad`. The mode fires when **any one** of
  the following conditions holds for a given audit run:

  1. **Per-entry suppression count** — a single `[[entry]]`
     suppresses **≥ 10 candidate findings** in the run. Cites the
     TOML row. The threshold is calibrated against the expected
     legitimate use (test-fixture trees: `__tests__/`,
     `__fixtures__/`, `examples/`, `e2e/` — each typically <10
     real-secret-shaped matches in a normal repo). Adopters with
     genuinely larger test corpora can document the elevated
     count in the entry's `reason` field and the over-use mode
     still fires; the soft hardness means it doesn't block merge,
     but the finding is visible.
  2. **Glob depth** — `path_glob` contains `**` at depth ≤ 2
     below the mobile root. Mobile root is the `mobile_root`
     resolved per §6.1 (e.g. `apps/mobile` in a monorepo, or
     `.` at repo root). Examples that fire: `**`, `apps/**`,
     `apps/mobile/**`. Examples that do NOT fire: `apps/mobile/__tests__/**`,
     `apps/mobile/src/legacy/**`. The depth-2 threshold catches
     "blanket-disable below the mobile root" patterns while
     permitting "blanket-disable a specific subtree."
  3. **Cumulative suppression ratio** — fires when
     `suppressed / (suppressed + emitted) > 0.5` (strict
     inequality at 0.5; the boundary case ratio == 0.5 does
     **not** fire). The denominator is "all HLT-044 candidate
     findings in the run, whether emitted or suppressed" —
     pinning the bounded form `[0, 1]` and rejecting the
     unbounded `suppressed / emitted` reading. **Zero-candidate
     guard:** when `suppressed + emitted == 0` (no HLT-044
     candidates fired at all on the run, e.g. on a clean repo),
     the condition does **not** fire — divide-by-zero is
     explicitly defined as non-firing, not "always-fires."
     Cites the audit run as a whole (no per-row TOML cite —
     the `path` field uses the allowlist file itself, the
     `evidence` carries a `mode: allowlist-overbroad` label plus
     `ratio: <pct>` for the measured percentage). This catches
     gradual over-use across many narrow entries that
     individually pass mode 1 but collectively defeat the rule.

  All three sub-conditions emit at `severity: medium, hardness:
  soft` so they appear on adopter dashboards (per the §6.3
  severity-tier discussion) without blocking merge — adopters
  with legitimate high suppression rates (e.g. a repo with a
  massive `__fixtures__/` tree) can accept the advisory; adopters
  who accidentally allowlisted too broadly see the signal and
  can narrow.

  **Rationale for not making this `hardness: hard`.** Marking
  over-use as merge-blocking would punish legitimate test-corpus
  use and create pressure to disable the allowlist entirely —
  defeating its purpose as the v1 escape valve. The soft
  classification surfaces the signal without forcing an
  adoption-vs-disable choice. Promotion to `hardness: hard` is a
  deferred §6.7-style criterion that future calibration work can
  pursue.

  **Test contract** (lands in 4b alongside the other allowlist
  tests): `hlt044_allowlist_four_modes_overbroad_fires` — fixture
  seeds **four** sub-cases:
  - (a) one entry with `path_glob = "apps/mobile/src/**"`
    (triggers glob-depth condition 2) plus a real HLT-044 trigger
    inside that glob;
  - (b) one entry that suppresses 12 synthetic HLT-044 candidates
    (triggers per-entry count condition 1);
  - (c) a fixture where `suppressed / (suppressed + emitted) > 0.5`
    (triggers cumulative-ratio condition 3);
  - (d) **zero-candidate boundary**: a clean fixture with no
    HLT-044 candidates (suppressed + emitted == 0) — assert
    **zero** `allowlist-overbroad` findings fire, pinning the
    divide-by-zero guard. Without this sub-case a sloppy
    implementation that fires on `0/0 ≈ NaN > 0.5` (or `+∞`)
    would pass parts (a)–(c) and still misbehave on clean repos.
  Run the audit; assert three `allowlist-overbroad` findings
  emitted in sub-cases a/b/c with the documented severities and
  `mode:` evidence labels including the triggering-condition
  identifier (e.g. `mode: allowlist-overbroad trigger:glob-depth`),
  and zero in sub-case d.

**Routing.** `agent/mobile-allowlist.toml` and
`schemas/mobile-allowlist.schema.json` get owner-map and test-map
entries per §6.4. Test-map points at the conformance runner.

**Fixture convention (normative).** The four `hlt044_allowlist_*`
tests use **tempdir synthetic fixtures**, not committed
`conformance/fixtures/` artifacts — mirroring the §6.6
`hlt045_owner_map_absent_…` pattern. Rationale: the allowlist
tests exercise governance modes (overdue/unknown-owner/malformed/overbroad)
against synthetic inputs that have no natural place in the
mini-repo fixture inventory, and adding four new committed
fixtures would inflate the §G `>= 22` floor without proportional
diagnostic value. The §G count is unaffected.

**Test inventory (new §6.6 §C tests, all land in 4b alongside
HLT-044):**

- `hlt044_allowlist_suppresses_matched_path` — fixture seeds
  one HLT-044 trigger inside `apps/mobile/__tests__/` and one
  outside; allowlist has an entry covering the `__tests__/`
  glob. Assert: zero findings emitted for the `__tests__/`
  hit; one finding emitted for the outside hit; the audit
  summary records one allowlist-suppressed match.
- `hlt044_allowlist_three_modes_fire_with_documented_severities`
  — fixture seeds (a) one overdue stanza (expires =
  `1970-01-01`), (b) one unknown-owner stanza, (c) one
  malformed stanza (missing `reason`). Assert three findings
  with the documented severities and `mode:` evidence labels.
- `hlt044_allowlist_four_modes_overbroad_fires` — separate
  test for the over-use meta-rule (spec'd in detail in the
  `mode: allowlist-overbroad` paragraph above). Covers the
  three sub-conditions (per-entry count, glob depth, cumulative
  ratio) with a single fixture.
- `hlt044_allowlist_absent_file_emits_no_findings` —
  fixture has no `agent/mobile-allowlist.toml`. Assert: no
  allowlist findings emitted; HLT-044 still fires on its own
  triggers (no implicit suppression).

**Reviewability.** The allowlist is a top-level repo file. Every
PR adding a row changes a tracked file under owner-map routing
(`team-mobile` per §6.4), so review is automatic via the standard
owner-map review process. The `proof_path` field forces the
adopter to write a justification doc; an empty or
unparseable `proof_path` is rejected at validation time. This is
the "review-visible" property the allowlist provides — every
suppression is a tracked diff against an owner-mapped file with a
written justification.

**Bootstrap path for fresh-repo adopters.** A repo that has just
run `jankurai init . --profile expo-ts` for the first time does
not yet have `docs/profiles/expo-ts.md` content of its own to
anchor `proof_path` against (the file exists from scaffolding
but only contains the profile's structural sections, not
adopter-specific justifications). For these adopters, the
canonical pattern is:

- **`jankurai init . --profile expo-ts` scaffolds a stub at
  `agent/allowlist-justifications.md`** (new file added to the
  profile's `generatedPaths` per §5). The stub contains a
  one-paragraph explanation of the allowlist mechanism and a
  template heading structure (`## HLT-044 test-fixture
  suppression`, `## HLT-044 example-corpus suppression`, etc.
  — one heading per anticipated suppression category).
- First-allowlist `[[entry]]` rows use
  `proof_path = "agent/allowlist-justifications.md#hlt-044-test-fixture-suppression"`
  pointing into the scaffolded stub. The adopter fills in the
  justification text under that heading before committing.
- Once the adopter writes profile-specific docs, they can
  migrate the `proof_path` to a more permanent location (e.g.
  `docs/profiles/expo-ts.md`). The §6.8 schema treats both as
  valid as long as the file exists and the anchor resolves.

This bootstrap path reduces the friction of writing the first
allowlist entry from "create a new docs file structure" to "fill
in a heading in a scaffolded stub" — keeping the friction
calibrated to discourage casual suppression without blocking
legitimate first-use.

**Reviewer skepticism note (documented in `BAD_MOBILE.md`).** The
allowlist is the v1 escape valve; it is **not** the path of least
resistance for handling HLT-044 or HLT-047 findings. Adopters
should first try recalibrating the matcher's allowlist patterns
(HLT-010 inherited allowlist for HLT-044; pattern-class tuning
for HLT-047), then matcher tuning. Path-scoped suppression should
be the third remediation, not the first; the `BAD_MOBILE.md`
entry includes this guidance to discourage allowlist-by-default.

**Allowlist signal taxonomy (single-table reference — required
in `BAD_MOBILE.md` under HLT-044 alongside the Remediation
subsections; R6-9 extends R5-11's content requirement).** Six
distinct allowlist signals an adopter may see; the table below
is the canonical interpretation, suitable for direct inclusion
in `BAD_MOBILE.md`.

**Reader's guide (R7-4 — small-TS-on-RN-team friendly).** An
adopter encounters these signals in three contexts:

1. **In the audit's free-text markdown summary** — the
   "Suppressed-count summary" line(s) appear once per rule that
   suppressed anything. Read these as **informational hygiene
   metrics**, not findings: a count of zero means no
   suppression happened; a count that spikes between audits
   (e.g. 2 → 47) signals an over-broad new entry, worth a
   spot-check.
2. **In the audit's `repo-score.json` findings list** — the
   five `mode: allowlist-*` finding modes appear as normal
   HLT-044 or HLT-047 findings with a `mode:` evidence label.
   Treat these as **first-class actionable**: each has a
   "What to do" cell that points at the canonical fix.
3. **On a PR adding a new `[[entry]]` row** — `mode:
   allowlist-overbroad` is the one to anticipate: it fires
   when the proposed glob is too wide. If you see it before
   merging your PR, narrow the glob (or split into multiple
   per-directory entries) before review.

**Bootstrap pointer.** First-allowlist adopters use the
`agent/allowlist-justifications.md` stub scaffolded by
`jankurai init` (see §6.8 "Bootstrap path for fresh-repo
adopters"). Every "What to do" cell below that references
"justification" or "documentation" points at headings inside
that stub.

| Signal label | Trigger | Severity / hardness | Check_id / mode | What to do |
|---|---|---|---|---|
| Suppressed-count summary | Audit summary line `HLT-XXX allowlist-suppressed: N matches across M entries` | informational (not a finding) | — | Compare N against the previous audit's count. A stable count = healthy; a spike = investigate the recently-added entry. |
| Overdue entry | `[[entry]]` row's `expires` date is in the past | low / soft | `HLT-044-MOBILE-SECRETS` or `HLT-047-MOBILE-STORAGE`; `mode: allowlist-overdue` | Update `expires` to a near-future date (typically +6 to +12 months) and re-confirm the justification heading in `agent/allowlist-justifications.md` still applies; or remove the entry if the suppression is no longer needed. Entry continues to suppress until the operator decides. |
| Unknown owner | `[[entry]]` row's `owner` field names a team ID not in `agent/owner-map.json` | medium / soft | `HLT-044-MOBILE-SECRETS` or `HLT-047-MOBILE-STORAGE`; `mode: allowlist-unknown-owner` | Either (a) add the team to `agent/owner-map.json` (preferred — the team should genuinely exist), or (b) change `owner` to a real team ID already present in the owner-map. Closes the bypass where an invented owner string self-approves an allowlist entry without owner-map review. |
| Malformed entry | `[[entry]]` row missing required field, `rule_id` outside enum, or HLT-047 `path_glob` containing `**` | high / hard | `HLT-044-MOBILE-SECRETS` or `HLT-047-MOBILE-STORAGE`; `mode: allowlist-malformed` | Fix the stanza per the schema (`schemas/mobile-allowlist.schema.json`). The malformed entry is **not** honored (suppression does not apply), so the underlying HLT-044 or HLT-047 trigger fires until the stanza is fixed. Run `jankurai audit` locally to confirm the stanza parses before re-pushing. |
| Overbroad entry / aggregate over-use | Per-entry suppression count ≥10, glob depth ≤2 below mobile root, or cumulative ratio >0.5 | medium / soft | `HLT-044-MOBILE-SECRETS`; `mode: allowlist-overbroad` (HLT-044 only — HLT-047's no-`**` constraint already prevents the glob-depth class, and HLT-047 use is per-key, not bulk) | Narrow the glob (e.g. from `apps/mobile/src/**` to `apps/mobile/src/legacy/**`), split the entry into per-directory entries, or migrate to genuine secure storage and remove the allowlist entry. The suppression continues until the operator narrows. See `BAD_MOBILE.md` HLT-044 Remediation for migration patterns. |
| File-level malformed | Top-level TOML parse error in `agent/mobile-allowlist.toml` | high / hard | `HLT-044-MOBILE-SECRETS`; `mode: allowlist-file-malformed` | Fix the TOML syntax — typically a missing closing bracket, unbalanced quotes, or a stray comma. **All allowlist suppression is disabled** for the run — every HLT-044 and HLT-047 candidate emits normally until the file parses. Test locally with `cargo run -p jankurai -- audit .` before pushing. |

The table is the canonical reference. `BAD_MOBILE.md`'s HLT-044
section must include this table verbatim (or a structurally
equivalent presentation with the same six rows and same columns).
The §6.6 `bad_mobile_md_carries_remediation_subsections_for_hlt044_and_hlt047`
test (R6-3) is extended to additionally assert the presence of a
table with at least six rows mentioning each of the six signal
labels in the §6.8 HLT-044 subsection of `BAD_MOBILE.md`.

**Schema commit ordering.** `schemas/mobile-allowlist.schema.json`
lands in commit 2 alongside the other schema additions (per §7).
The TOML file itself lands in 4b (HLT-044's owning sub-commit) —
empty file (`schema_version = "1.0.0"` plus zero `[[entry]]`
stanzas) shipped on the Jankurai repo, exercised by tempdir
synthetic fixtures in the 4b allowlist test suite.

## 7. Schema changes (additive only)

`schemas/finding.schema.json`:

- The schema does **not** set `additionalProperties: false`, so emitting new
  keys does not currently break validation. The edit below is a contract
  addition (documents the field, locks the enum) rather than a hard
  validation requirement. Downstream consumers that round-trip findings
  through their own schemas must be checked separately — grep for
  `finding.schema.json` references before relying on this.
- `evidence` stays `array<string>`. Do not restructure.
- Add **one** optional top-level key:
  - `mobile_platform`: enum `["ios", "android", "cross"]`.
- The `path` field (already required) carries the inspected
  manifest/bundle/source location. **Do not** introduce a second
  `mobile_artifact` field — the previous draft duplicated `path` for no
  semantic gain. If a rule needs to cite both a source file and a generated
  manifest, list the secondary location in the existing `evidence` array
  with a `"manifest: <relpath>"` prefix.
- `mobile_platform` defaults to absent and is set only by rules in the
  mobile family. Non-mobile rules must continue to omit it.

`schemas/init-profile.schema.json` — **no edit required**; the `id` field is
already an open string.

`schemas/mobile-permissions.schema.json` — new schema (§6.3).

`schemas/bundle-size-baseline.schema.json` — new schema (§6.5).

`schemas/mobile-allowlist.schema.json` — new schema (§6.8).

`schemas/repo-score.schema.json` and `schemas/rule-registry.schema.json` —
verify whether they enumerate rule IDs. If they do, extend additively. If they
treat rule IDs as opaque strings, no edit is needed. (Verification command:
`grep -nE "HLT-04[0-3]" schemas/repo-score.schema.json schemas/rule-registry.schema.json`
— if any match, an additive edit is required.)

### 7.1 Evidence-field redaction contract (normative)

The mobile rule family inherits HLT-010's secret-pattern matchers
(§3 footnote on HLT-044). Jankurai's audit output is a serialized
artifact that flows into CI logs, PR descriptions, and (when the
tool is run on a third-party repo via GitHub Action or equivalent)
into third-party-controlled storage. **A finding's `evidence`
array must not exfiltrate the matched secret value.**

The contract below is normative for **HLT-044, HLT-047, and any
future rule that surfaces identifier or content data from source
code or platform manifests**. The original HLT-010-matcher framing
was too narrow: HLT-047 fires on storage-key identifiers (e.g.
`AsyncStorage.setItem("customer_secret_token", …)`), and the key
name itself is sensitive — `customer_secret_token` in a third-party
audit artifact tells an attacker exactly which storage slot to
dump on a rooted device, and on Android `SharedPreferences` keys
round-trip into world-readable XML filenames.

**Allowed evidence entry shapes (mobile findings):**

- `path` line (always first entry): `"file: <relative-path>"`. Never
  absolute paths — those can leak working-directory layout when
  serialized in third-party CI.
- `byte-range` line: `"bytes: <start>-<end>"`. Inclusive 0-indexed
  byte offsets into the cited file. Reader can verify by inspecting
  the source file; the evidence itself carries no content.
- `pattern-label` line: `"pattern: <pattern-id>"` where `<pattern-id>`
  is the **stable identifier** of the matcher that fired (e.g.
  `aws_access_key_id`, `stripe_live_secret`, `generic_high_entropy`).
  Never the matched substring, even a truncated form. Pattern IDs
  are enumerated in `crates/jankurai/src/audit/secret_patterns.rs`
  (verify the module path before commit 2; if the matcher module is
  elsewhere, use that path in the redaction implementation).
- `detector-label` line (mirrors the §6.6 deferred shape): `"detector:
  mobile.<topic>.<rule_id>"`. Identifies which detector fired; no
  matched content.
- `surface` line (optional, mobile-only): `"surface: <field>"` where
  `<field>` is one of the §6.1 `MobileSurface` predicate names
  (e.g. `has_rn`, `has_expo_managed`). Documents which surface
  gating produced the finding.
- `storage-key-pattern` line (HLT-047 only): `"storage-key-pattern:
  <pattern-id>"` where `<pattern-id>` is the **stable identifier**
  of the storage-key class that fired (enumeration pinned below).
  Never the matched key identifier itself, even truncated. The
  pattern enumeration lives in `crates/jankurai/src/audit/storage_patterns.rs`
  (new module in 4e) alongside the matcher. The `bytes:` line on
  the same finding identifies the byte range of the call site, so
  a reviewer with repo access can read the key directly from the
  source file — but the audit artifact carries no copy of the
  identifier.

  **HLT-047 pattern enumeration (normative — pinned to keep
  audit replay deterministic across reviewer machines per the §2
  non-negotiable).** Four stable pattern IDs, evaluated in the
  order below (first match wins — later patterns are not checked
  once a match fires; this guarantees one pattern-id per finding):

  | Pattern ID | Trigger regex (case-insensitive, anchored to key-name word) | Example keys |
  |---|---|---|
  | `looks_like_credential` | `\b(secret\|password\|passwd\|priv(ate)?_?key\|api_?key\|access_?key\|client_?secret)\b` | `customer_secret`, `stripe_api_key`, `oauth_client_secret` |
  | `looks_like_token` | `\b(token\|bearer\|jwt\|refresh_?token\|access_?token\|auth_?token)\b` | `access_token`, `refresh_token`, `bearer_jwt` |
  | `looks_like_session` | `\b(session\|cookie\|csrf\|xsrf\|sid)\b` | `session_id`, `csrf_token`, `auth_cookie` |
  | `looks_like_pii` | `\b(ssn\|tax_?id\|national_?id\|passport\|dob\|birth_?date\|credit_?card\|ccnum)\b` | `ssn`, `dob`, `credit_card_num` |

  The dispatch order (credential → token → session → pii) is
  load-bearing: a key named `session_token` matches both
  `looks_like_token` and `looks_like_session`, and the
  credential→token→session→pii order biases toward the more
  security-sensitive class. The order is asserted by the §6.6
  test `hlt047_pattern_dispatch_order_is_credential_token_session_pii`
  (lands in 4e). Changing the order is a deliberate design
  decision requiring a §7.1 edit, not an implementation tweak.

  **Adopter-facing documentation requirement.** `docs/BAD_MOBILE.md`'s
  HLT-047 entry must include a "Pattern classes" subsection
  enumerating the four pattern IDs with one-line definitions and
  example storage-key shapes per class (the table above is the
  canonical source). An adopter seeing
  `storage-key-pattern: looks_like_pii` in evidence consults
  `BAD_MOBILE.md` to understand what triggered.

  **Action guidance requirement (per pattern class).** Each
  pattern-class entry in `BAD_MOBILE.md` must additionally
  include a **"Remediation"** subsection covering:
  - **Secure-storage replacement.** Specific named API per
    platform: `looks_like_credential` / `looks_like_token` →
    iOS Keychain (`SecItemAdd`) + Android EncryptedSharedPreferences
    or Keystore; `looks_like_session` → in-memory only, or
    iOS Keychain with `kSecAttrAccessibleAfterFirstUnlock`;
    `looks_like_pii` → encrypted-at-rest storage, never
    `UserDefaults` / plain `SharedPreferences`.
  - **Suppression path.** HLT-047 **does** get a path-scoped
    allowlist in v1 (R6-8 adoption-friendliness fix), but with
    a much tighter scoping constraint than HLT-044's:
    `agent/mobile-allowlist.toml` accepts entries with
    `rule_id = "HLT-047-MOBILE-STORAGE"` provided **`path_glob`
    contains no `**` segments** — i.e. only exact-key globs are
    permitted (e.g.
    `apps/mobile/src/features/flags.ts` matching the file
    containing a known FP like `feature_flag_secret_mode`).
    Rationale: HLT-047 false-positives cluster on individual
    feature-flag or display-only state keys, not broad path
    trees the way HLT-044 fixture clusters do; permitting `**`
    here would defeat the rule. The §6.8 schema's `path_glob`
    field gains a conditional validator: when `rule_id ==
    "HLT-047-MOBILE-STORAGE"`, the value must not contain the
    substring `**`. Malformed entries fire under the existing
    `mode: allowlist-malformed` finding mode. Genuine
    secure-storage migration (the Remediation subsection above)
    remains the **preferred** path; the tight allowlist is the
    documented escape valve for unavoidable false positives,
    not the default response. The §6.8 "Reviewer skepticism
    note" extends to HLT-047 allowlist entries.
  - **Example PR diff shape.** A 5–10 line code snippet showing
    the before/after of a typical migration (e.g.
    `AsyncStorage.setItem('token', t)` → `expo-secure-store`'s
    `SecureStore.setItemAsync('token', t)`). One snippet per
    class is enough; cover the most-common platform pair (RN +
    Expo for v1).

  The same Remediation-subsection requirement applies to §7.1's
  `pattern: <id>` enum for HLT-044 secret patterns:
  `docs/BAD_MOBILE.md`'s HLT-044 entry must enumerate the
  secret-pattern IDs imported from
  `crates/jankurai/src/audit/secret_patterns.rs` (or wherever the
  HLT-010 matcher lives) and provide per-pattern remediation
  (rotate the key + move to env vars or a managed-secret service
  like Expo's `EXPO_PUBLIC_*` for build-time only vs. server-side
  secrets that should never ship in a client bundle).

**Forbidden evidence entry shapes:**

- The matched substring (full or truncated). A 4-character prefix
  of a Stripe `sk_live_…` key is still partial credential
  exfiltration; truncation is not redaction.
- Surrounding code lines or context windows.
- Hex-encoded or base64-encoded matched values.
- Hash-of-match values (a hash of a low-entropy secret is reversible
  via rainbow table; a hash of a high-entropy secret is also
  observably the same hash across runs, which leaks "this same
  secret appears in N repos" metadata).
- **Identifier values from platform manifests** (added by R2
  hardening, formalized in R3). HLT-050 reads
  `applinks.details[].appIDs` (format `<TeamID>.<BundleID>`),
  `target.package_name` from `assetlinks.json`, and
  `target.sha256_cert_fingerprints`. HLT-045's Android half
  reads `expo.android.package`. HLT-046 reads
  `NSPrivacyAccessedAPIType` enum values. These are
  identifier-shaped but **must not appear as raw string values
  in evidence entries** when `jankurai audit` is run against a
  third-party repo — bundle IDs and Apple team IDs are
  PII-adjacent in that context. Evidence emission rule for
  manifest-key findings: cite the manifest path + a
  **format-specific key pointer** to the offending key, never
  the value. Reviewers verify by reading the manifest file
  directly.

  **Per-file-format pointer syntax (normative).** The pointer
  string's grammar depends on the file format:
  - **JSON files** (`apple-app-site-association`, `assetlinks.json`,
    `app.json`) — RFC 6901 JSON Pointer with leading slash and
    bracket-free array indices, e.g.
    `manifest-key: /applinks/details/0/appIDs`. Empty path
    component means the document root.
  - **`Info.plist` (XML)** — slash-joined plist key path matching
    `defaults read`-style output, e.g.
    `manifest-key: NSAppTransportSecurity/NSAllowsArbitraryLoads`.
    No array indices because plist `<dict>` is the dominant
    container; on the rare `<array>` case use bracketed indices
    (`NSPrivacyAccessedAPITypes[0]/NSPrivacyAccessedAPIType`).
  - **`AndroidManifest.xml` (XML)** — XPath 1.0 expression
    rooted at the document. Because `AndroidManifest.xml`
    binds the `android` XML namespace at the document root,
    bare prefixed attribute syntax (`@android:name=…`) requires
    a namespace-aware XPath evaluator with `android` pre-bound.
    The Jankurai XPath layer (added in 4h alongside HLT-050's
    Android-half detector) pre-binds the `android` prefix to
    `http://schemas.android.com/apk/res/android` so that
    `manifest-key:
    /manifest/uses-permission[@android:name='android.permission.CAMERA']`
    is a valid pointer. If the XPath layer used a strict no-binding
    evaluator, the equivalent local-name form is
    `manifest-key:
    /manifest/uses-permission[@*[local-name()='name']='android.permission.CAMERA']`;
    detectors may emit either form, but the namespace-aware form
    is preferred for readability and is what `BAD_ANDROID.md`
    examples show.

    **Single-quote escaping in attribute values.** XPath 1.0 has
    no escape mechanism for `'` inside a single-quoted string
    literal. A manifest attribute value containing a literal
    single-quote (e.g. `android:name="O'Brien.example"`) must
    be emitted by the detector using the **alternate quoting
    style**: switch to double-quoted XPath string literals
    (`[@android:name="O'Brien.example"]`). If the value also
    contains a literal double-quote, the detector must use
    XPath 1.0's `concat()` workaround
    (`[@android:name=concat('foo', "'", 'bar')]`). The detector
    is responsible for choosing the right quoting style at
    emit time — there is no single canonical form. The
    `FindingBuilder::evidence_redacted(...)` constructor's
    pointer-grammar validation (per the API sketch below)
    accepts both single- and double-quoted forms; the
    `concat()` form is a fallback for the rare mixed-quote
    case.

  The `FindingBuilder::evidence_redacted(...)` constructor takes
  a typed enum argument identifying the format (`PointerFormat::JsonPointer`,
  `PointerFormat::PlistKeyPath`, `PointerFormat::Xpath`) plus the
  pointer string; the builder validates the string against the
  format's grammar before serializing the evidence entry. An
  invalid pointer string fails fast at the detector site rather
  than producing malformed evidence.

**Implementation pin:** the redaction shape is enforced at the
`finding_builder.rs` layer, not at each detector site. Add a
`FindingBuilder::evidence_redacted(...)` constructor that accepts
the typed components and emits evidence entries in the documented
shape. HLT-044's detector **must not** call the raw `evidence(...)`
setter with a matched substring — review-blocking convention
violation.

**API sketch (illustrative — actual signatures live in `finding_builder.rs`):**

```rust
pub enum PointerFormat {
    JsonPointer,    // RFC 6901, leading slash
    PlistKeyPath,   // slash-joined plist keys
    Xpath,          // XPath 1.0 with `android` namespace pre-bound
}

pub enum RedactedEvidence<'a> {
    /// HLT-044: secret-pattern match (no value, only pattern-id + bytes).
    Secret {
        path: &'a Path,
        byte_range: (usize, usize),
        pattern_id: &'static str,        // from secret_patterns.rs
    },
    /// HLT-047: storage-key-pattern match (no key name, only pattern-id + bytes).
    StorageKey {
        path: &'a Path,
        byte_range: (usize, usize),
        pattern_id: &'static str,        // looks_like_credential etc.
    },
    /// HLT-045 / 046 / 051: manifest-key finding (no identifier values).
    ManifestKey {
        path: &'a Path,
        format: PointerFormat,
        pointer: &'a str,                // validated against format grammar
    },
}

impl FindingBuilder {
    pub fn evidence_redacted(&mut self, ev: RedactedEvidence<'_>) -> &mut Self { … }
}
```

Call-site examples:

```rust
// HLT-050 Android half — assetlinks.json target.package_name mismatch.
builder.evidence_redacted(RedactedEvidence::ManifestKey {
    path: Path::new("android/assetlinks.json"),
    format: PointerFormat::JsonPointer,
    pointer: "/0/target/package_name",
});

// HLT-045 Android half — AndroidManifest.xml CAMERA permission undeclared.
builder.evidence_redacted(RedactedEvidence::ManifestKey {
    path: Path::new("android/app/src/main/AndroidManifest.xml"),
    format: PointerFormat::Xpath,
    pointer: "/manifest/uses-permission[@android:name='android.permission.CAMERA']",
});
```

The `pointer` argument is validated against the chosen
`PointerFormat` grammar (RFC 6901 parser for JSON Pointer, simple
slash-split for plist, libxml2-style XPath compile-check for
XPath). A malformed pointer fails fast at the call site rather
than serializing into the audit artifact.

**Test contracts (new tests in §6.6 §C, both land in their owning
sub-commits — `mobile_secrets_…` in 4b, `mobile_storage_…` in 4e,
`mobile_manifest_…` in 4i after all manifest rules are in):**

- `mobile_secrets_evidence_does_not_carry_match_content` — runs
  the audit against the HLT-044 fail fixture (whose source seed
  is a realistic-shape but documented-allowlist secret), asserts
  the emitted HLT-044 finding's `evidence` array (a) contains a
  `pattern: <id>` entry, (b) contains a `bytes: <start>-<end>`
  entry, (c) does **not** contain any entry whose string value,
  after trimming whitespace, equals or contains the matched
  substring or any 4+ character substring of the matched value.
  The substring search anchors the redaction contract; without
  it, a regression that includes the matched value would pass
  the structural assertions.
- `mobile_storage_evidence_does_not_carry_key_name` — sibling
  test for HLT-047. Runs the audit against the HLT-047 fail
  fixture (whose source seeds an `AsyncStorage.setItem` call
  with a sensitive-shaped key like `customer_secret_token`).
  Asserts the emitted HLT-047 finding's `evidence` array (a)
  contains a `storage-key-pattern: <pattern-id>` entry, (b)
  contains a `bytes:` entry, (c) does **not** contain any entry
  whose string value equals or contains the storage key
  identifier or any 4+ character substring of it.
- `hlt047_allowlist_suppresses_matched_path` — added in R7-3 to
  close the R6-8 HLT-047 allowlist test gap. Tempdir synthetic
  fixture seeds: (a) an `AsyncStorage.setItem("feature_flag_secret_mode", …)`
  call at `apps/mobile/src/features/flags.ts` (HLT-047
  `looks_like_credential` trigger by dispatch order); (b) an
  `agent/mobile-allowlist.toml` with one stanza
  `rule_id = "HLT-047-MOBILE-STORAGE"`, `path_glob =
  "apps/mobile/src/features/flags.ts"`, valid required fields.
  Run the audit; assert zero HLT-047 findings emit (the
  allowlist suppresses the candidate). Also seeds a second
  `AsyncStorage.setItem(...)` at a path **outside** the
  allowlist glob and asserts that one DOES emit — proving the
  allowlist is scoped, not blanket.
- `hlt047_allowlist_rejects_double_star_glob` — paired test.
  Tempdir fixture seeds an `agent/mobile-allowlist.toml` with
  one stanza `rule_id = "HLT-047-MOBILE-STORAGE"`, `path_glob =
  "apps/mobile/**"` (the schema-conditional violation from R6-8).
  Run the audit; assert exactly one finding emits with
  `check_id == "HLT-044-MOBILE-SECRETS"` (the first rule
  attempting consultation — per the file-malformed handling) or
  `check_id == "HLT-047-MOBILE-STORAGE"` (whichever the
  implementation chooses to surface; both are defensible), and
  `mode == "allowlist-malformed"`, `severity == "high"`,
  `hardness == "hard"`. Assert the offending HLT-047 candidate
  at any `AsyncStorage.setItem(...)` site **still fires** —
  proving the malformed entry is not honored. Document the
  chosen `check_id` in the implementation; the test fixture
  asserts whichever was chosen.
- `mobile_manifest_evidence_does_not_carry_identifier_values` —
  sibling test for HLT-045/046/051 manifest-key findings. Runs
  the audit against the HLT-050 fail fixture (which seeds an
  `apple-app-site-association` with a realistic-looking
  `TeamID.BundleID` value). Asserts the emitted HLT-050
  finding's `evidence` array (a) contains a `manifest-key:`
  entry shaped as a JSON Pointer per §7.1, (b) does **not**
  contain the raw `<TeamID>.<BundleID>` value or any 4+
  character substring of it. Repeat the assertion for the
  HLT-045 Android-half and HLT-046 fixtures' manifest-key
  evidence entries.

**Third-party-repo scanning posture.** When `jankurai audit` is
run against a repo not owned by the invoking user (e.g. as a
GitHub Action installed by a third party, or in any automated
auditing pipeline), the redaction contract is the **only**
defense against credential exfiltration into output artifacts.
`jankurai audit` makes **no off-device network calls** for the
mobile rule family in v1 — full stop. Live CDN validation for
HLT-050 is a v2 promotion criterion only (see §6.7); no v1
opt-in flag exists. Document this posture once in
`docs/profiles/expo-ts.md`'s "Privacy and data handling"
subsection and reference §7.1 from there.

## 8. Tool adoption catalog

Add to `agent/tool-adoption.toml`. Modes are constrained to
`schemas/tool-adoption.schema.json:20` enum `["auto", "required", "advisory", "disabled"]`.
`external_advisory` (in the first draft) is not a valid mode.

The schema (`schemas/tool-adoption.schema.json:13-23`) allows only three
fields per `[[tool]]` block: `id`, `mode`, and optional `notes`. The
"Purpose" column below is the value to put in `notes` (or omit). There is
no separate `purpose` field.

| `id` | `mode` | `notes` (Purpose) |
|---|---|---|
| `maestro` | `advisory` | RN/Expo E2E proof lane |
| `detox` | `advisory` | bare-RN E2E alternative |
| `eas-build` | `auto` | build witness; surfaces EAS build IDs |
| `ios-privacy-manifest` | `auto` | `PrivacyInfo.xcprivacy` check |
| `android-manifest-audit` | `auto` | `AndroidManifest.xml` checks |
| `mobile-bundle-size` | `auto` | bundle-size ratchet |
| `expo-doctor` | `advisory` | bridges Expo's own diagnostics |

## 9. Standard, paper, README, changelog

### 9.1 Standard / version manifest

**Commit-2 split (rule-table addition vs. version bump).** The
rule registry table additions to `agent/JANKURAI_STANDARD.md` and
`docs/agent-native-standard.md` **must land in commit 2**, not
commit 6, because the existing `every_rule_id_is_documented_in_the_standard`
test (§6.6 §F) covers the new HLT-044..051 IDs **automatically**
once they appear in the catalog. If the standard updates only at
commit 6, that test is red across every 4b–4i sub-commit,
violating the per-sub-commit green invariant from §10. The
version bump (the `standard_version`/`auditor_version`/etc.
manifest fields) is unaffected by the test and stays in commit 6.

**Commit 2 scope (standard-table additions):**

- `agent/JANKURAI_STANDARD.md`: extend the rule registry table at
  lines 166-208 with `HLT-044`–`HLT-051` (eight contiguous rows)
  and update the footnote at line 210.
- `docs/agent-native-standard.md`: same rule additions in the
  long-form standard. Per `agent/standard-version.toml` lines
  50-58 (`agent-standard-brief` artifact: `path =
  "agent/JANKURAI_STANDARD.md"`, `source =
  "docs/agent-native-standard.md"`, `command = "manual brief
  update"`), the long-form doc is the source of truth and the
  brief is **manually mirrored** from it — there is no automated
  regeneration step, so edit both files and keep them in sync by
  hand.

**Commit 6 scope (version manifest bump):**

- `agent/standard-version.toml`: bump all four versions plus `published`:
  - `standard_version`: 0.9.0 → **0.10.0** (additive minor — new rule IDs
    are public surface, but no field mutations).
  - `schema_version`: 1.9.0 → **1.10.0** (additive minor — new schemas,
    one new optional field).
  - `auditor_version`: 1.3.0 → **1.4.0** (additive minor — nine new
    detectors, no behavior change to existing detectors).
  - `paper_edition`: "2026.05-ed8" → next sequential edition string
    following the existing `YYYY.MM-edN` convention (commit the value the
    paper build emits; don't pick by hand).
  - `published`: today's ISO date.
  Also bump every `version` field in the `[[artifact]]` blocks that reference
  the bumped version axes (e.g. `paper-source`, `paper-render`,
  `paper-agent-md` track `paper_edition`; `coding-standard` and
  `agent-standard-brief` track `standard_version`).

### 9.2 Paper

- `paper/jankurai.tex` is canonical (per `standard-version.toml:11-18`);
  edits go in `paper/jankurai.tex` plus any relevant partial under
  `paper/tex/`. Regenerate via `just paper`.
- `paper/jankurai.md` is the manual companion; update by hand to reflect the
  TeX edits.
- Content change: list `expo-ts` as an additional non-normative reference
  profile alongside `rust-ts-postgres`, with `rn-bare-ts` as a narrow
  secondary. **Do not** weaken the stack-neutrality claim — profiles remain
  non-normative.

### 9.3 README + badge

- `README.md` feature matrix: add a "TypeScript-on-React-Native mobile
  coverage" row.
- Regenerate badge state per `JANKURAI_STANDARD.md:82-83`:
  `cargo install --path crates/jankurai --locked --force`, then
  `jankurai badge --link agent/jankurai-badge.json --update-readme --check`.
- `agent/badge.toml`, `agent/jankurai-badge.json`, and
  `agent/jankurai-badge.svg` may need refresh if score deltas; do not
  hand-edit, run the badge command.

### 9.4 Changelog

- `CHANGELOG.md`: new entry listing new rule IDs, new profiles, new schemas
  (`mobile-permissions`, `bundle-size-baseline`, `mobile-allowlist`), the
  new optional `mobile_platform` finding field, the new optional
  `--current-bundle-size` and `--mobile-root` flags on `jankurai audit`,
  and the bumped versions.
- `VERSION`: bump to match the new `auditor_version` from §9.1 (the file
  currently contains `1.3.0`, matching `auditor_version`; it tracks the
  auditor, **not** `standard_version` or `schema_version`). So after §9.1
  this file becomes `1.4.0`.

## 10. Single-PR delivery (gated on RFC verdict)

### 10.0 Cheat sheet (read this first, prose below for detail)

§10 has accumulated ≥20 invariants across the hardening rounds.
For a contributor picking up the work cold, this cheat sheet is
the single-screen execution surface. Everything below §10.0 is
elaboration.

**Commit list (7 commits, 9 sub-commits inside commit 4):**

| # | Subject (abbreviated) | Self-test command |
|---|---|---|
| 1 | docs catalogs | `just check` |
| 2 | schemas (mobile-permissions, bundle-size-baseline, mobile-allowlist, finding mobile_platform) + JANKURAI_STANDARD + agent-native-standard rule-table extension | `cargo test -p jankurai schema_contracts` |
| 3 | profiles (expo-ts, rn-bare-ts templates + docs) + `agent/allowlist-justifications.md` stub in `generatedPaths` | `cargo test -p jankurai bundled_profile_contract` |
| 4a | scaffold mobile_common + skeletons + lanes (empty rules_covered) + baselines (not_applicable=true) + permissions/allowlist TOML stubs | `cargo test -p jankurai mobile_surface` |
| 4b | HLT-044 detector + allowlist file + 4 allowlist tests (suppress / 3-mode / over-use / absent) + redaction + non-doubling (3-part) | `cargo test -p jankurai mobile_bad_behavior` |
| 4c | HLT-045 detector (3 modes) + owner-map-absent test + per-tuple fixture assertions | `cargo test -p jankurai mobile_bad_behavior` |
| 4d | HLT-046 detector (presence v1) | `cargo test -p jankurai mobile_bad_behavior` |
| 4e | HLT-047 detector + pattern dispatch test + storage redaction test | `cargo test -p jankurai mobile_bad_behavior` |
| 4f | HLT-048 detector | `cargo test -p jankurai mobile_bad_behavior` |
| 4g | HLT-049 detector + `--current-bundle-size` flag + 4-row delta test | `cargo test -p jankurai mobile_bad_behavior` |
| 4h | HLT-050 detector (presence v1) | `cargo test -p jankurai mobile_bad_behavior` |
| 4i | HLT-051 detector + cross-cutting tests (lane routing, catalog identity, manifest redaction, count floors) | `cargo test -p jankurai` (full suite) |
| 5 | tool-adoption catalog | `cargo test -p jankurai tool_adoption` |
| 6 | standard-version manifest bump | `cargo test -p jankurai versions_smoke` |
| 7 | paper + README + CHANGELOG + badge | `just check` |

**Per-sub-commit checklist (4b through 4i, all must hold at end-of-sub-commit):**

- [ ] `cargo check -p jankurai` clean.
- [ ] `cargo test -p jankurai` green (full suite — no skips, no
      `#[ignore]`).
- [ ] One entry appended to `REGISTERED_MOBILE_IDS` in
      `crates/jankurai/tests/mobile_bad_behavior.rs` (in
      ascending HLT-ID order — sort assertion fires otherwise).
- [ ] One entry appended to the appropriate proof lane's
      `rules_covered` in `agent/proof-lanes.toml`.
- [ ] The rule's owning module's `catalog()` returns the new
      entry with the canonical `check_id`.
- [ ] The rule's `mobile-<rule>-fail/` fixture + expected JSON
      committed.
- [ ] The rule's `mobile_<rule>_*` per-rule tests landed (per
      §6.6 table).
- [ ] Owner-map and test-map entries for any new tracked files.
- [ ] PR-style commit message names which §6.6 tests moved from
      red/skip to green this sub-commit.

**§10.0 ↔ §10.1 sync note.** This cheat sheet summarizes §10.1+
content for cold-readability; §10.1+ is canonical. If the cheat
sheet and §10.1 ever disagree on a specific row, §10.1 wins.
Future hardening rounds touching §10 must update both surfaces.

---

### 10.1 Detailed invariants

Conditional on the pre-execution gate at the top of this doc. All of §4–§9
ship in one PR. Commits stay small and conventional, but they all land on the
same branch and merge together. **Commit 4 is split into nine sub-commits
(4a–4i); the split is mandatory, not optional** — see "Per-commit invariants"
below for rationale.

Commit ordering (each commit self-contained, buildable, and passing
`cargo test -p jankurai` at end of commit unless explicitly noted):

1. `docs(mobile): add BAD_MOBILE/RN/EXPO/IOS/ANDROID catalogs + index entry`
2. `feat(schema): add optional mobile_platform finding field + mobile-permissions + bundle-size-baseline + mobile-allowlist schemas + extend JANKURAI_STANDARD + agent-native-standard rule registry tables`
3. `feat(profiles): declare expo-ts and rn-bare-ts via templates + BUNDLED_PROFILE_IDS + docs/profiles/ + agent/allowlist-justifications.md stub in generatedPaths`
4. (split — see 4a–4i below)
5. `feat(tooling): register mobile tool-adoption lanes`
6. `chore(standard): bump standard-version manifest for HLT-044..051 (rule-registry tables already extended in commit 2)`
7. `chore(release): paper/README/changelog/badge + first-run-story numerical fill-in`

Commit 4 sub-commits:

4a. `feat(audit): scaffold mobile_common.rs with MobileSurface + permissions TOML stub + bundle baselines + mobile_rn.rs/mobile_ios.rs/mobile_android.rs module skeletons (no mobile_expo.rs — OTA-safety detector deferred per docs/decisions/mobile_followups.md §2)`
4b. `feat(audit): implement HLT-044-MOBILE-SECRETS detector + agent/mobile-allowlist.toml v1 allowlist + four-mode allowlist tests (suppress/three-modes/over-use/absent) + HLT-010 non-doubling (3-part) + evidence redaction + fixtures + tests`
4c. `feat(audit): implement HLT-045-MOBILE-PERMISSIONS detector (three modes) + fixtures + tests`
4d. `feat(audit): implement HLT-046-MOBILE-PRIVACY-MANIFEST detector (presence v1) + fixtures + tests`
4e. `feat(audit): implement HLT-047-MOBILE-STORAGE detector + fixtures + tests`
4f. `feat(audit): implement HLT-048-MOBILE-NATIVE-ARCH detector + fixtures + tests`
4g. `feat(audit): implement HLT-049-MOBILE-BUNDLE-SIZE detector + --current-bundle-size flag + fixtures + tests` (capture-bundle subcommand is deferred per §13)
4h. `feat(audit): implement HLT-050-MOBILE-DEEPLINK-TRUST detector (presence v1) + fixtures + tests`
4i. `feat(audit): implement HLT-051-MOBILE-A11Y heuristic detector + fixtures + tests + conformance runner extensions`

**Per-commit invariants:**

- **Commit 3** must add the two `templates/profiles/*.json` files, the two
  `BUNDLED_PROFILE_IDS` slice entries, and the two `docs/profiles/*.md` files
  atomically. The contract tests
  `template_json_files_match_bundled_profile_id_list` and
  `bundled_profiles_declare_all_non_keep_merge_policies` (see §5) will fail
  if the JSON and slice entries land separately, and the new profile manifests
  must declare a non-empty `mergePolicy` covering every non-`keep-existing`
  inferred path. Run `cargo test -p jankurai bundled_profile_contract` as the
  commit's self-test.

- **Commit 4 split is mandatory.** The earlier draft offered the 4a–4i split
  as optional ("if the diff is too large for review"). It is now required.
  Rationale: a single commit landing eight rule detectors plus twelve
  conformance fixture mini-repos plus twenty-plus named tests is unreviewable
  even by the author, and the test-commit mapping (§6.6) places buckets B,
  C, D, G, and H all in commit 4 — which means the post-commit `cargo test
  -p jankurai` becomes a single binary gate over the entire mobile surface.
  Per-sub-commit gating catches regressions at the per-rule level.

- **4b is the heaviest sub-commit by design — do not split further.**
  Walking the 4b scope: HLT-044 detector + secret-pattern matcher
  wiring + `is_mobile_path` exercised + `mobile-secrets-fail/`
  fixture + expected JSON + `agent/mobile-allowlist.toml` empty
  file + allowlist consult logic in the detector + four
  allowlist tests (suppresses-matched-path, three-modes,
  four-modes-overbroad, absent-file) + three-part HLT-010
  non-doubling test + `mobile_secrets_evidence_does_not_carry_match_content`
  redaction test + per-detector unit test + `REGISTERED_MOBILE_IDS`
  file creation + `mobile-fast` lane `rules_covered` append +
  owner-map and test-map entries + bucket G listed-name loop
  append + `FindingBuilder::evidence_redacted` API surface +
  `secret_patterns.rs` matcher module wiring. That's ~12
  distinct surfaces in one commit — larger than 4c through 4i
  combined.

  **Why not split into `4b-secrets-core` + `4b-allowlist`?**
  Considered and rejected. HLT-044 is unusual among the eight
  shipping rules because three load-bearing infrastructures land with it
  simultaneously: (a) the HLT-010 matcher reuse + non-doubling
  suppression (only meaningful once HLT-044 exists), (b) the
  `FindingBuilder::evidence_redacted` redaction API (the first
  consumer that exercises every variant), and (c) the
  `mobile-allowlist.toml` artifact (which suppresses HLT-044
  specifically — splitting it from the detector means either
  the allowlist file lands before the detector consults it
  (dead artifact) or after (detector emits over-broad findings
  in the intermediate state). The "heaviest sub-commit by
  design" framing is the honest accounting; downstream
  sub-commits 4c through 4i are deliberately lighter because
  4b paid the infrastructure cost. Reviewers should expect 4b
  to take ~2-3× the review time of 4c through 4i; the cheat
  sheet (§10.0) calls this out.

- **Per-sub-commit invariants for 4a–4i:**
  - Each sub-commit is buildable (`cargo check -p jankurai` passes).
  - Each sub-commit passes `cargo test -p jankurai` **at the end of the
    sub-commit**. The acceptance bar is that the test suite is green
    after each individual sub-commit, not just at end-of-branch. This
    forces each rule's tests to land **in** the same sub-commit as the
    detector, not in a separate later sub-commit.
  - 4a's `mobile_*.rs` skeletons return empty `catalog()` slices (not
    `unimplemented!()` — that would panic at registration time).
    Each 4b–4i sub-commit adds the rule's catalog entry to its
    owning module's `catalog()` and registers in `rules.rs`.
  - **Per-sub-commit catalog identity is asserted via a growing
    constant — no mid-branch subset weakening.** The
    `mobile_catalog_entries_reference_stable_hlt_rules` test
    (§6.6 §C) asserts catalog union **equals** a constant slice
    `REGISTERED_MOBILE_IDS` that grows with each sub-commit.
    **The constant's pinned location is the test file itself:**
    `pub const REGISTERED_MOBILE_IDS: &[&str] = …;` at the top of
    `crates/jankurai/tests/mobile_bad_behavior.rs`. This is the
    only location — `mobile_common.rs` is rejected because
    `pub(crate) const` is invisible across the integration-test
    crate boundary, and `pub const` in a library module pollutes
    the public API surface for a test-only constant. Each
    sub-commit of 4a–4i edits the constant to **append exactly
    one entry** alongside the catalog entry and detector code in
    that same sub-commit (no other edits to the constant in any
    sub-commit; appends only):
    - 4a: (no constant — the integration test file
      `crates/jankurai/tests/mobile_bad_behavior.rs` does not yet
      exist; see "4a-specific landing rules" below)
    - 4b: file created, `pub const REGISTERED_MOBILE_IDS: &[&str] = &["HLT-044-MOBILE-SECRETS"];`
    - 4c: `… &["HLT-044-MOBILE-SECRETS", "HLT-045-MOBILE-PERMISSIONS"];`
    - … one entry appended per sub-commit through 4i, in
      ascending HLT-ID order.

  - **Constant ordering is asserted.** The
    `mobile_catalog_entries_reference_stable_hlt_rules` test
    additionally asserts `REGISTERED_MOBILE_IDS` is sorted in
    ascending HLT-ID lexicographic order at every sub-commit. A
    rebase that reordered the 4b–4i sub-commits would pass the
    end-of-branch equality check (the set is the same) but break
    mid-branch gates silently (a 4b that inserted HLT-045 before
    HLT-044 would still be one entry, equal to a one-element
    expectation — but it would be the wrong rule). The sort
    assertion closes that gap. Implementation: a `let sorted =
    REGISTERED_MOBILE_IDS.to_vec(); sorted.sort(); assert_eq!(REGISTERED_MOBILE_IDS, &sorted[..]);`
    in the test body.
    - 4i: the constant equals the full eight-entry shipping set
      `{HLT-044, HLT-045, HLT-046, HLT-047, HLT-048, HLT-049,
      HLT-050, HLT-051}`.
    The test always asserts **equality** against the constant — at
    every sub-commit. This catches the regressions a subset check
    would miss: a rule registered under a typo'd ID (e.g.
    `HLT-045-MOBILE-PERMISSIONS-TYPO`) would not equal the
    expected entry and the sub-commit's `cargo test` would fail.
    The old "subset weakening" pattern from the prior draft is
    explicitly rejected because it makes the per-sub-commit gate
    vacuous on catalog correctness during precisely the window
    where each rule is landing.
  - Each sub-commit's PR-style summary line names which §6.6 tests
    moved from skip/red to green in that sub-commit — this is the
    paper trail the reviewer uses to follow the build.

- **Conformance fixture inventory note:** the §G count assertions
  (`>= 22`, `>= 24`) target end-of-branch totals. Mid-branch values
  may legitimately be lower as fixtures land sub-commit by
  sub-commit. The `>=` form is the load-bearing choice that allows
  this without breaking mid-branch `cargo test`.

- **Commit 7 scope.** Commit 7 covers the release-polish files:
  - Update `paper/jankurai.tex` and `paper/jankurai.md` for
    the §9.2 content additions.
  - Update `README.md` feature matrix per §9.3.
  - Update `CHANGELOG.md` and `VERSION` per §9.4.
  - Regenerate badge per §9.3.

## 11. Proof obligations for the merge

Run the standard merge loop against the branch. `<paths>` below means **the
actual list of files changed on the branch versus `origin/main`** — do not
pass a literal placeholder. Enumerate once at the top of the run and reuse
the same list across `context-pack` and `prove`.

The repo's primary shell is PowerShell on Windows (see top-level
environment); the POSIX block is provided for Git Bash / WSL / CI runners.
Pick one.

**PowerShell (Windows, primary):**

```powershell
$CHANGED = git diff --name-only origin/main...HEAD

jankurai kickoff . --intent "Add mobile app repo support" `
  --out target/jankurai/mobile-kickoff.json `
  --md target/jankurai/mobile-kickoff.md

jankurai context-pack . --changed @CHANGED --max-tokens 6000 `
  --out target/jankurai/mobile-context-pack.json `
  --md target/jankurai/mobile-context-pack.md

jankurai prove . --changed @CHANGED `
  --plan-out target/jankurai/mobile-proof-plan.json `
  --plan-md target/jankurai/mobile-proof-plan.md

jankurai audit . --mode advisory `
  --json target/jankurai/mobile-repo-score.json `
  --md target/jankurai/mobile-repo-score.md

jankurai witness . --changed-from origin/main `
  --baseline agent/baselines/main.repo-score.json `
  --out target/jankurai/mobile-merge-witness.json `
  --md target/jankurai/mobile-merge-witness.md
```

(`@CHANGED` splats array elements as separate args. If the `--changed` flag
expects a single space- or newline-joined argument instead, use
`($CHANGED -join ' ')`. Verify against `jankurai --help` for the installed
binary version before the first run.)

**POSIX (Git Bash / WSL / CI):**

```bash
# Capture the changed-path list once. Newline-delimited is fine; commands
# below accept either a space- or newline-separated argument expansion.
CHANGED=$(git diff --name-only origin/main...HEAD)

jankurai kickoff . --intent "Add mobile app repo support" \
  --out target/jankurai/mobile-kickoff.json \
  --md target/jankurai/mobile-kickoff.md

jankurai context-pack . --changed $CHANGED --max-tokens 6000 \
  --out target/jankurai/mobile-context-pack.json \
  --md target/jankurai/mobile-context-pack.md

jankurai prove . --changed $CHANGED \
  --plan-out target/jankurai/mobile-proof-plan.json \
  --plan-md target/jankurai/mobile-proof-plan.md

jankurai audit . --mode advisory \
  --json target/jankurai/mobile-repo-score.json \
  --md target/jankurai/mobile-repo-score.md

jankurai witness . --changed-from origin/main \
  --baseline agent/baselines/main.repo-score.json \
  --out target/jankurai/mobile-merge-witness.json \
  --md target/jankurai/mobile-merge-witness.md
```

Plus the binary refresh + badge + version checks (per
`JANKURAI_STANDARD.md:80-83`):

```
cargo install --path crates/jankurai --locked --force
jankurai version
jankurai versions
jankurai badge --link agent/jankurai-badge.json --update-readme --check
```

Plus the usual local lanes: `cargo fmt --all`, `cargo test -p jankurai`,
`just fast`, `just score`, `just conformance`, `just paper`,
`git diff --check`.

PR description must reference these artifacts by path.

## 12. Success criteria

Criteria split into two groups: **functional** (the software behaves as
specified — pass/fail of the rule set) and **delivery** (the PR is in a
mergeable state). Both must hold before the PR opens.

### 12.1 Functional criteria

- `jankurai init . --profile expo-ts --level full` scaffolds an Expo project
  with mobile-aware owner map, generated-zone entries, proof lanes, and CI.
- `jankurai audit .` against each `conformance/fixtures/mobile-*-fail/` fixture
  produces deterministic findings matching the corresponding expected
  `*.repo-score.json` and the `BAD_*.md` catalog entry.
- `jankurai audit .` against `mobile-*-pass/` fixtures (including
  `mobile-monorepo-hl3-pass-minimal/`) produces zero mobile findings.
- Audit on a Rust-only repo emits zero `HLT-044`–`HLT-049` or
  `HLT-050`–`HLT-051` findings — enforced by
  `conformance/fixtures/rust-only-no-mobile-findings/` (§6.2).
- Audit on a web-React-only repo (no `react-native` dep) emits zero
  `HLT-044`–`HLT-049` or `HLT-050`–`HLT-051` findings — enforced by
  `conformance/fixtures/web-react-no-mobile-findings/` (§6.2).
- A future contributor can add a Swift, Kotlin, or Flutter profile in a
  separate PR without refactoring this work.

### 12.2 Delivery criteria (gate the PR — do not open without these)

- All test buckets in §6.6 (A through H, including E1/E2/E3) green
  under `cargo test -p jankurai` from a clean checkout.
- `just check` green (the project-level lint/format/test umbrella;
  verify the exact target name in the top-level `Justfile`).
- `just paper` succeeds end-to-end: TeX compiles, `paper/jankurai.md`
  companion reflects the same content.
- `just conformance` green: all 12 mobile fixtures + the 10 existing
  fixtures pass the conformance runner.
- `cargo install --path crates/jankurai --locked --force` succeeds,
  then `jankurai versions` reports the bumped values from §9.1
  (`standard_version: 0.10.0`, `auditor_version: 1.4.0`,
  `schema_version: 1.10.0`, paper edition incremented).
- `jankurai badge --link agent/jankurai-badge.json --update-readme
  --check` is clean (no uncommitted badge drift).
- `CHANGELOG.md` carries the new entry per §9.4.
- `VERSION` file updated to `1.4.0` per §9.4.
- Repo's own advisory score holds ≥ 97/100 — verified by running
  `jankurai audit . --mode advisory` on the branch HEAD.
- Maintainer approval obtained on the PR (per §1 escalation path)
  before merge.

## 13. Deferred (explicitly out of scope for this PR)

- Swift/Kotlin/Flutter profiles.
- `jankurai capture-bundle` subcommand. The detector half of
  HLT-049 ships in this PR (loads, compares, emits) along with the
  schema, baselines, fixtures, and the `--current-bundle-size`
  audit flag. The subcommand that wraps `xcodebuild` /
  `gradle assembleRelease` / `.aab`/`.apk` walking to produce a
  real current-measurement file from a built app ships in a
  separate follow-up PR (`crates/jankurai/src/commands/capture_bundle.rs`
  is **not** added in this PR). v1 adopters who want HLT-049
  active hand-author or shell-script their own captured-bundle
  file; the audit consumes whatever file the
  `--current-bundle-size` flag points at. The `mobile-bundle`
  proof lane ships as `kind: "static"`, `requires_network: false`
  in v1 and is upgraded to `kind: "build"` when the capture
  subcommand lands.
- **OTA-safety detector + native-API surface index** (no HLT-ID
  assigned in v1; will get the next free slot after `HLT-051` when
  revived). Both deferred out of v1 entirely (earlier drafts
  shipped them at `hardness: soft, confidence: medium`). No
  `mobile_expo.rs` module is added in v1, and no
  `mobile-ota-safety-fail/` conformance fixture exists. The full
  follow-up scope (detector body, surface-index stanza shape,
  malformed-file handling, maintenance contract, promotion-to-hard
  criteria including the calibration corpus, and the deferred
  `schemas/mobile-native-api-surface.schema.json`) is documented in
  `docs/decisions/mobile_followups.md` §2.
- `HLT-050` (deeplink trust) live CDN / HTTPS validation. v1 ships
  file-presence + JSON parseability + required-key presence only.
  The `--validate-deeplink-trust=live` flag and live HTTPS fetch
  are v2 promotion criteria per §6.7; no v1 opt-in exists.
- `HLT-046` required-reason-API code coverage. v1 ships file
  presence + plist parses + `NSPrivacyAccessedAPITypes` non-empty.
  Code-level API-call coverage is a v2 promotion criterion per
  §6.7.
- `mobile-e2e` proof lane content beyond name registration — see
  §5 lane spec. Maestro/Detox integration depth is a follow-up PR.
- Per-platform CI templates beyond the proof-lane defaults; richer
  EAS/CodePush integration belongs to a follow-up tool-adoption PR.
- Promoting any of the four `auto`/`advisory` mobile tools to
  `required` — gated on real-world adoption data, not this PR.
