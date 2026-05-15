# Profile: `expo-ts` (Expo, TypeScript)

The `expo-ts` profile is the non-normative reference scaffold for an
Expo-managed React Native app written in TypeScript. It assumes the
managed-workflow surface (a single JavaScript bundle per platform, Expo's
config-plugin model for native customization, and the Expo Application
Services build pipeline as the path to native binaries) and the mobile rule
family `HLT-044` through `HLT-051`. Adopting the profile is opt-in via
`jankurai init . --profile expo-ts`; it is not the default for any repo and
does not claim to describe every Expo project.

## Manifest summary

The fields below are reproduced verbatim from
`crates/jankurai/templates/profiles/expo-ts.json` so the doc and the
template do not drift. The manifest is the source of truth; this section
is a reader aid.

`targetStackId`:

```text
ts-react-native-expo
```

`generatedPaths`:

```text
AGENTS.md
CLAUDE.md
GEMINI.md
README-jankurai-scaffold.md
.agents/agents.md
.agents/skills/jankurai/SKILL.md
.agents/workflows/jankurai-audit.md
.agents/workflows/jankurai-context-pack.md
.agents/workflows/jankurai-kickoff.md
.agents/workflows/jankurai-prove.md
.agents/workflows/jankurai-witness.md
.agents/workflows/jankurai-repair-plan.md
.claude/skills/jankurai/SKILL.md
.cursor/rules/jankurai.mdc
.github/copilot-instructions.md
.github/instructions/jankurai.instructions.md
.github/instructions/jankurai-web.instructions.md
.github/workflows/jankurai.yml
agent/JANKURAI_STANDARD.md
agent/audit-policy.toml
agent/boundaries.toml
agent/security-policy.toml
agent/tool-adoption.toml
agent/generated-zones.toml
agent/owner-map.json
agent/proof-lanes.toml
agent/standard-version.toml
agent/test-map.json
agent/jankurai-install.toml
agent/ux-qa.toml
agent/mobile-permissions.toml
agent/mobile-allowlist.toml
agent/mobile-native-api-surface.toml
agent/baselines/main.bundle-size.ios.json
agent/baselines/main.bundle-size.android.json
agent/allowlist-justifications.md
contracts/AGENTS.md
contracts/README.md
docs/agent-native-standard.md
docs/architecture/README.md
docs/decisions/README.md
docs/exceptions/README.md
docs/ide-integrations.md
docs/install.md
docs/profiles/expo-ts.md
ops/AGENTS.md
tools/security-lane.sh
tools/jankurai-hooks/pre-commit
tools/jankurai-hooks/prepare-commit-msg
```

`requiredLanes`:

```text
fast
audit
mobile-fast
mobile-bundle
security
```

`optionalLanes`:

```text
(none)
```

`validationCommands`:

```text
jankurai doctor --fail-on critical
jankurai audit . --mode advisory --json agent/repo-score.json --md agent/repo-score.md
```

The full JSON template — including `mergePolicy`, `agentAdapters`,
`ciTemplates`, `docs`, `securityControls`, `uxControls`, `contractSystem`,
and `dbPolicy` — lives at
`crates/jankurai/templates/profiles/expo-ts.json`. Read the template, not a
paraphrase of it, when wiring CI or reviewing scaffolded files.

## Rules emitting under this profile

The mobile rule family fires whenever the audit detects an active mobile
surface (`has_rn`, `has_expo_managed`, `has_ios_target`, or
`has_android_target`). All eight rules below can emit under `expo-ts`; the
catalog content lives in `docs/BAD_MOBILE.md`, `docs/BAD_EXPO.md`,
`docs/BAD_RN.md`, `docs/BAD_IOS.md`, and `docs/BAD_ANDROID.md`. The rule
registry (`crates/jankurai/src/audit/rules.rs`) is canonical for tier and
status.

- `HLT-044-MOBILE-SECRETS` — secrets or signing material in the JavaScript
  bundle or any client-shipped asset. Hard.
- `HLT-045-MOBILE-PERMISSIONS-DRIFT` — iOS `Info.plist` usage-string keys
  or Android `<uses-permission>` entries with no approved stanza in
  `agent/mobile-permissions.toml`. Hard.
- `HLT-046-MOBILE-PRIVACY-MANIFEST-GAP` — missing or stale
  `PrivacyInfo.xcprivacy` entries for an API the app uses. Soft.
- `HLT-047-MOBILE-STORAGE` — plaintext storage (e.g. `AsyncStorage`,
  `UserDefaults`, `SharedPreferences`) of a key name that pattern-matches
  credential, token, session, or PII shapes. Hard.
- `HLT-048-MOBILE-CERT-PINNING-GAP` — sensitive-API hosts fetched without
  certificate pinning. Advisory.
- `HLT-049-MOBILE-BUNDLE-REGRESSION` — a platform bundle that grew beyond
  the baseline in `agent/baselines/main.bundle-size.{ios,android}.json`.
  Soft.
- `HLT-050-MOBILE-DEEPLINK-TRUST` — deep-link, Universal-Link, or App-Link
  handlers reached without server-side validation, or manifest entries
  binding a link host with no matching domain-association file. Presence
  check; soft.
- `HLT-051-MOBILE-A11Y-MISSING-LABEL` — interactive components (button,
  pressable, link) with no accessibility label. Advisory.

The rule numbering is contiguous after the 2026-05-15 renumber (the
former HLT-052 a11y rule moved into the HLT-051 slot when the deferred
OTA-safety detector vacated HLT-050; see
`docs/decisions/mobile_app_support_plan_change_log.md`). `HLT-052` is
reserved for the eventual OTA-safety promotion, not occupied today.

## Adoption notes

An existing repo opts into `expo-ts` with a dry-run first:

```bash
jankurai init . --profile expo-ts --mode advisory --dry-run \
  --plan-json target/jankurai/init-plan.json
```

Review the planned actions — every `generatedPaths` entry appears in the
plan with its `mergePolicy` action (most mobile-specific paths are
`merge-toml`, `merge-json`, or `keep-existing`). Apply when the plan looks
right:

```bash
jankurai init . --profile expo-ts --mode advisory --yes
jankurai doctor . --fail-on critical
jankurai audit . --mode advisory \
  --json target/jankurai/repo-score.json \
  --md target/jankurai/repo-score.md
```

`init --yes` scaffolds the mobile-specific paths (`agent/mobile-*.toml`,
`agent/baselines/main.bundle-size.{ios,android}.json`,
`agent/allowlist-justifications.md`) only if they are missing; existing
files are merged per the manifest's `mergePolicy`. The
`agent/allowlist-justifications.md` stub is `keep-existing` — adopters
who already maintain a justifications doc keep theirs untouched.

To disable a mobile rule for a specific path (rather than the whole
repo), add a per-path owner entry to `agent/owner-map.json` and route
that path through a rule-suppression table per the
`docs/BAD_MOBILE.md` "Reader's guide" pattern. Repo-wide rule disable is
not the supported escape valve; `agent/mobile-allowlist.toml` is the
documented per-rule, per-path suppression surface for `HLT-044` and
`HLT-047`.

## First-run story

The first time `jankurai audit` runs against an existing Expo/TypeScript
repo, the operator should expect a categorical pattern of findings, not
a calibrated count. This PR does not produce calibration data. The
narrative below describes which rule *families* light up on which kinds
of repo and in what order an adopter should triage them.

### Reference scenario 1: greenfield Expo/RN repo

The greenfield case is a repo just created from `npx create-expo-app`
with no production history. The audit typically surfaces:

- `HLT-046` — Expo's project template does not ship a populated
  `PrivacyInfo.xcprivacy`, and adopters routinely forget to add one
  before the first TestFlight build.
- `HLT-051` — generated screens use `Pressable` and `TouchableOpacity`
  without `accessibilityLabel` props; the template defaults do not set
  them.

What is typically *absent* from a greenfield audit: `HLT-044` (no
production code has been committed yet, so no secrets have leaked),
`HLT-045` (the template ships a minimal permission set with the
matching `agent/mobile-permissions.toml` scaffold), `HLT-049` (no
bundle baseline has been seeded yet — without a baseline file the rule
has nothing to regress against), and `HLT-047` (no real storage call
sites yet).

### Reference scenario 2: established repo (in production ≥ 6 months)

An established Expo/RN repo with real users, real permissions, and
real bundle size typically surfaces the greenfield categories *plus*
findings tied to the repo's history:

- `HLT-044` if any `.env`, build script, or fixture ever carried a
  literal credential. Git history retention means a deleted line still
  counts as committed evidence; the secret is treated as compromised
  until rotated.
- `HLT-045` if any new `<uses-permission>` or `Info.plist` key landed
  without the matching approved stanza in
  `agent/mobile-permissions.toml`. This is the most common
  established-repo finding because permissions accrete as features
  ship.
- `HLT-049` if a bundle baseline has been seeded under
  `agent/baselines/` and the current bundle has grown past it.
  Established repos typically have a baseline; greenfield repos
  typically do not yet.
- `HLT-050` if any `Linking.addEventListener` or
  `intent-filter`/Universal-Link entry routes to feature code without
  server-side validation, or if `apple-app-site-association` /
  `assetlinks.json` is missing for a bound host.

The categorical pattern is the takeaway: greenfield repos surface
*presence-checked* gaps (manifest entries the template did not seed,
a11y attributes the template did not set), while established repos
additionally surface *history-laden* findings (committed secrets,
drifted permission lists, bundle growth, deep-link surfaces).
**Specific finding counts are a calibration artifact this PR does not
produce.** Adopters should not expect the first audit to match a
fixed number; they should expect the *categories* above to be the
shape of the report.

### Suggested triage order

The mobile rule family is precision-first but mixes hardness tiers.
Triage findings in this order so an adopter spends remediation time
where it pays back fastest:

1. **Hard findings first.** `HLT-044` (secrets/signing material) and
   `HLT-045` (manifest permission drift) are the highest-confidence,
   highest-impact classes. `HLT-044` requires credential rotation
   before any code edit; `HLT-045` requires either an approved stanza
   in `agent/mobile-permissions.toml` or removing the permission
   request. Do not move on to advisories with hard findings open.
2. **Platform-store-risk advisories next.** `HLT-046` (missing
   `PrivacyInfo.xcprivacy` entries) and `HLT-050` (untrusted
   deep-link / Universal-Link / App-Link handlers) carry submission
   and account-takeover consequences respectively. Both are soft
   today but block real release lanes when ignored.
3. **Perf and accessibility advisories last.** `HLT-049` (bundle
   regression) and `HLT-051` (missing accessibility labels) are
   advisory in v1. They are real signal, but they should not crowd
   out the security and store-risk classes during initial adoption.

`HLT-047` (plaintext storage of credential/token/session/PII keys)
and `HLT-048` (cert-pinning gap on sensitive-API hosts) sit
alongside the hard tier on the security spectrum — treat `HLT-047`
the same as `HLT-044` (it is hard) and `HLT-048` slightly above the
perf/a11y advisories when sensitive-API traffic is in scope.

### Privacy and data handling

`jankurai audit` runs entirely on-device for the mobile rule family
in v1; no source content leaves the operator's machine to a Jankurai
service, because none exists. Evidence fields are redacted per
`docs/decisions/mobile_app_support_plan.md` section 7.1: pattern IDs
and byte ranges, never the matched secret value or storage-key name.
This contract addresses the section 1 **third-party-evaluator**
persona — a researcher, security reviewer, or pre-adoption assessor
running `jankurai audit` against a public Expo/RN repo, including via
a GitHub Action installed by a third party. Their output artifact is
allowed to flow into third-party CI logs and PR descriptions because
the artifact carries no secret content by construction. `HLT-050`'s
live-CDN validation of `apple-app-site-association` and
`assetlinks.json` is opt-in and off by default — the v1 default is
presence-only, no network traffic.

### What to do when a finding is wrong

The mobile rule family is precision-first, but real false positives
exist (a feature-flag key named `secret_mode`, a fixture file with an
illustrative dummy credential, a legacy screen path that genuinely
cannot be migrated yet). Two suppression surfaces are available:

- **Per-path owner override** via `agent/owner-map.json` — the right
  surface for "this rule does not apply to this directory at all."
  See `docs/BAD_MOBILE.md` "Reader's guide" for the path-routing
  pattern.
- **Path-scoped allowlist entry** in `agent/mobile-allowlist.toml`
  for `HLT-044` and `HLT-047` — the right surface for "this specific
  path has a known-false-positive pattern hit; here is the
  justification." Entries are dated, owner-attributed, and cite a
  heading in `agent/allowlist-justifications.md`. See
  `docs/BAD_MOBILE.md` HLT-044 Allowlist signal taxonomy for the
  six-row "what does this mean / what should I do" reference.

The preferred response to a hard-tier finding is always the
underlying fix (credential rotation, secure-storage migration,
permission justification, deep-link server-side validation) — not
the suppression. Allowlist entries are an escape valve, not a
default response, and reviewer skepticism applies to any PR that
adds one.

### Deferred lanes

`mobile-e2e` is a v1 placeholder lane in `agent/proof-lanes.toml`.
Its `command` is `echo … && exit 2` — the non-zero exit is
**load-bearing**: a placeholder that exited 0 would let CI mark the
lane PASS and land a false-green claim in merge-witness artifacts,
which is the exact false-positive failure mode `HLT-008` exists to
prevent. The lane is reserved for the v2 Maestro/Detox integration
described in
`docs/decisions/mobile_app_support_plan.md` section 13.

`mobile-e2e` is omitted from both `requiredLanes` and
`optionalLanes` in the `expo-ts` manifest. The default `jankurai
init` invocation does **not** wire CI to call it. An operator who
opens the audit report and sees `exit 2` from `mobile-e2e` should
read it as "intentionally non-functional in v1, not broken." The
secondary third-party-evaluator persona is the reason the lane is
not in `optionalLanes` by default — a fresh `jankurai audit` against
an unfamiliar repo should not show a CI-red lane and invite a
report-as-broken-tool response.

**Explicit opt-in path.** Adopters who already have Maestro or
Detox wired into their CI and want Jankurai to gate on the existing
E2E lane opt in explicitly:

1. Override the profile locally by copying
   `crates/jankurai/templates/profiles/expo-ts.json` to a repo-local
   path (e.g. `agent/profiles/expo-ts.local.json`) and adding
   `"mobile-e2e"` to that file's `optionalLanes` array.
2. Replace the `mobile-e2e` lane's `command` in
   `agent/proof-lanes.toml` with the real Maestro/Detox invocation,
   keeping the lane name, `kind`, and `requires_network` settings
   intact.
3. Run `jankurai init . --profile-file agent/profiles/expo-ts.local.json
   --mode advisory --dry-run` to confirm the override resolves;
   apply with `--yes` when the plan looks right.

This path is documented here, not enforced by the v1 profile, so
operators who do not have an existing E2E lane do not see a
phantom red lane on first run.

## Adoption skip-list

The skip-list is a release-with-confidence section, not an escape
hatch. Each entry is dated; the date is the day the suppression was
declared so reviewers know the entry is meant to be temporary and
revisited. Use these patterns sparingly; the goal is to ramp into
full coverage, not to permanently exclude code.

- **2026-05-15 — `HLT-051` on `apps/mobile/src/legacy/`.** Disable
  accessibility-label checking on legacy screens that are slated for
  rewrite but ship today. Add a per-path entry in
  `agent/owner-map.json` routing
  `apps/mobile/src/legacy/` to an owner who can carry the
  remediation; revisit when the legacy directory is fully migrated.
- **2026-05-15 — `HLT-049` until a bundle baseline is seeded.** A
  greenfield repo has no `agent/baselines/main.bundle-size.{ios,android}.json`
  to regress against. Seed the baseline with a deliberate first
  release build, commit it, then let the rule fire on subsequent
  growth. The skip is implicit while the baseline file is absent;
  document the seed-date in the baseline JSON when you create it.
- **2026-05-15 — `HLT-044` on `apps/mobile/__fixtures__/`.** Add a
  narrow `[[entry]]` to `agent/mobile-allowlist.toml` with
  `rule_id = "HLT-044-MOBILE-SECRETS"`, an exact-directory
  `path_glob`, a near-future `expires` date (typically +6 months),
  and a `proof_path` pointing at the
  `## HLT-044 test-fixture suppression` heading in
  `agent/allowlist-justifications.md`. Fixture credentials are not
  production secrets and should not block CI, but the suppression
  is narrow and dated, not blanket.
- **2026-05-15 — `HLT-048` until cert-pinning is wired.**
  Certificate-pinning configuration is non-trivial in Expo managed
  workflow (it typically requires a config plugin or a custom
  development build). Until pinning lands, leave the advisory
  visible — it is the reminder, not a blocker. No suppression
  entry is needed; the advisory tier does not apply a hard cap.
- **2026-05-15 — `HLT-046` until `PrivacyInfo.xcprivacy` is
  populated.** Greenfield repos and any repo upgrading to a
  privacy-manifest-required Expo SDK level commonly hit this
  before the first App Store submission. The remediation is to
  populate the manifest with entries matching the SDK and API
  surface the app actually uses; in the meantime the advisory
  stays visible as the open work item. No suppression entry
  needed.
