# Profile: `rn-bare-ts` (React Native Bare, TypeScript)

The `rn-bare-ts` profile is a non-normative starting point for repositories
whose primary surface is a React Native application using the bare workflow
(native `ios/` and `android/` directories under the repo root or
`apps/mobile/`, no Expo prebuild). Selecting this profile at
`jankurai init` time scaffolds the mobile control files, baselines, and
proof lanes that the mobile rule family (`HLT-044`–`HLT-051`) expects on a
bare-RN repo, while leaving the audit engine's empirical
`MobileSurface` detection authoritative at audit time. The profile
declares intent; it does not gate rule firing. If a repo init'd as
`rn-bare-ts` later deletes its `ios/` directory, the mobile rules
de-gate themselves on the next `jankurai audit` run regardless of the
profile string. See `docs/decisions/mobile_app_support_plan.md` §5 and
§6.1 for the load-bearing distinction between profile and surface.

## Manifest summary

The values below are copied verbatim from
`crates/jankurai/templates/profiles/rn-bare-ts.json`. The JSON file is the
source of truth; if this doc and the manifest disagree, the manifest wins.

- **`id`**: `rn-bare-ts`
- **`displayName`**: `React Native Bare (TypeScript)`
- **`targetStackId`**: `ts-react-native-bare`
- **`requiredLanes`**: `fast`, `audit`, `mobile-fast`, `mobile-bundle`,
  `security`
- **`optionalLanes`**: (none)
- **`validationCommands`**:
  - `jankurai doctor --fail-on critical`
  - `jankurai audit . --mode advisory --json agent/repo-score.json --md agent/repo-score.md`
- **`generatedPaths`** (mobile-relevant additions over the non-mobile
  baseline):
  - `agent/mobile-permissions.toml`
  - `agent/mobile-allowlist.toml`
  - `agent/mobile-native-api-surface.toml`
  - `agent/baselines/main.bundle-size.ios.json`
  - `agent/baselines/main.bundle-size.android.json`
  - `agent/allowlist-justifications.md`
  - `docs/profiles/rn-bare-ts.md` (this file)
- **`mergePolicy`** (mobile-relevant entries):
  - `agent/mobile-permissions.toml`: `merge-toml`
  - `agent/mobile-allowlist.toml`: `merge-toml`
  - `agent/mobile-native-api-surface.toml`: `merge-toml`
  - `agent/baselines/main.bundle-size.ios.json`: `merge-json`
  - `agent/baselines/main.bundle-size.android.json`: `merge-json`

`mobile-e2e` is omitted from both `requiredLanes` and `optionalLanes` for
v1. The lane remains registered in `agent/proof-lanes.toml` as an exit-2
sentinel placeholder so the tool-adoption entries for Maestro/Detox have
a registered lane to reference, but no default profile invocation runs
it. Adopters with existing E2E infrastructure can opt in explicitly by
adding `"mobile-e2e"` to `optionalLanes` in a local profile override and
replacing the lane's placeholder `command` in their
`agent/proof-lanes.toml` with the real Maestro/Detox invocation.

## Rules emitting under this profile

The mobile rule family (`HLT-044`–`HLT-051`) is detector-gated by the
empirical `MobileSurface` predicates (presence of `ios/`, `android/`,
`package.json` `react-native` entries), not by the profile string. On a
bare-RN repo the full family is in scope:

- **`HLT-044-MOBILE-SECRETS`** — secrets or signing material checked into
  client bundles or assets; reuses `HLT-010-SECRET-SPRAWL` matchers.
- **`HLT-045-MOBILE-PERMISSIONS`** — permission added to `Info.plist` or
  `AndroidManifest.xml` without a matching entry in
  `agent/mobile-permissions.toml`.
- **`HLT-046-MOBILE-PRIVACY-MANIFEST`** — missing or unparseable
  `PrivacyInfo.xcprivacy`; iOS-only, gated on `has_ios_target`. v1 ships
  at `hardness: soft, confidence: medium` (presence/parseability only).
- **`HLT-047-MOBILE-STORAGE`** — secret-shaped keys in `AsyncStorage`,
  `SharedPreferences`, or `UserDefaults`.
- **`HLT-048-MOBILE-NATIVE-ARCH`** — RN legacy architecture or non-Hermes
  on RN ≥ 0.82; reads `package.json` and (when present) `app.json`.
- **`HLT-049-MOBILE-BUNDLE-SIZE`** — per-platform bundle-size regression
  versus the `agent/baselines/main.bundle-size.{ios,android}.json`
  baseline; ratchet-friendly.
- **`HLT-050-MOBILE-DEEPLINK-TRUST`** — missing or invalid
  `apple-app-site-association` / `assetlinks.json` for declared
  Universal/App Links. v1 ships at `hardness: soft, confidence: medium`
  (local presence + JSON shape only; live CDN/HTTPS validation is
  opt-in).
- **`HLT-051-MOBILE-A11Y`** — heuristic accessibility-label coverage
  across RN screens.

This list is informational. Authoritative rule descriptions, hardness,
severity floors, and owner docs live in
`docs/decisions/mobile_app_support_plan.md` §4 and the catalog
registrations in `crates/jankurai/src/audit/rules.rs`.

## Adoption notes

Initialize an existing bare-RN repo with:

```bash
jankurai init . --profile rn-bare-ts
```

The init scaffolds (or no-ops on already-present, per the per-path
`mergePolicy` table above): the mobile control files
(`agent/mobile-permissions.toml`, `agent/mobile-allowlist.toml`,
`agent/mobile-native-api-surface.toml`), empty per-platform bundle-size
baselines, the allowlist justifications stub
(`agent/allowlist-justifications.md`), and the workspace
`owner-map.json` / `test-map.json` / `proof-lanes.toml` shapes the mobile
rule family needs.

To disable a mobile rule on a specific path (e.g. a vendored legacy
screen folder that can't be migrated immediately), edit
`agent/owner-map.json` per the precedent established in `BAD_MOBILE.md`'s
rule-disable section. The `owner-map.json` mechanism is per-path, not
per-rule globally — global rule disables are a release-blocking
convention violation in v1. If a rule must be turned off everywhere,
file a `docs/decisions/` entry first.

The profile does not pin a React Native version. `HLT-048` reads the
installed RN version from `package.json` at audit time; the architecture
checks gate on RN ≥ 0.82 automatically.

## First-run story

This section describes what an adopter can expect from the first
`jankurai audit` run against a bare-RN repo. Counts are not claimed —
this PR does not produce calibration data — but the *categories* of
findings are stable enough to walk through.

### Scenario A: greenfield bare-RN repo

A repo freshly bootstrapped with `npx @react-native-community/cli init`
(or equivalent), no production history, no real users, no submitted
TestFlight or Play Console build. On the first audit:

- **Likely advisory findings**: `HLT-046` typically surfaces because
  `ios/<App>/PrivacyInfo.xcprivacy` is not part of the default RN
  template — the iOS bare workflow leaves privacy-manifest authorship
  to the developer. `HLT-051` typically surfaces because the boilerplate
  `App.tsx` and any sample screens lack `accessibilityLabel` props.
  `HLT-048` may surface if the template still ships with the legacy
  bridge enabled or Hermes disabled.
- **Likely-clean rules**: `HLT-044` and `HLT-047` typically pass on a
  greenfield repo — there are no committed secrets or storage calls
  yet. `HLT-049` passes trivially because the baseline files are
  freshly seeded as empty. `HLT-050` passes because no Universal/App
  Links are declared.
- **Hard findings**: rare on greenfield. `HLT-045` only fires if the
  template was modified to add permissions without seeding
  `agent/mobile-permissions.toml`.

### Scenario B: established bare-RN repo

A repo in production for six months or more, with real declared
permissions, real bundle output, and a non-trivial commit history. On
the first audit:

- **Additional hard findings to expect**: `HLT-044` may surface if `.env`
  files, signing keys, or release-build credentials were ever committed
  (including in old history; the matcher reuses
  `HLT-010-SECRET-SPRAWL`'s patterns, which scan the working tree).
  `HLT-045` typically surfaces because production permissions exist in
  `Info.plist` and `AndroidManifest.xml` that have never been mirrored
  into `agent/mobile-permissions.toml`. `HLT-047` may surface if the app
  uses `AsyncStorage` or platform key-value stores for session tokens or
  similar secret-shaped keys.
- **Additional advisory findings to expect**: `HLT-049` becomes
  meaningful once a real bundle has been seeded into the baseline —
  the first run after seeding will pass, then subsequent runs surface
  regressions. `HLT-050` may surface if the app declares Universal or
  App Links but the corresponding
  `.well-known/apple-app-site-association` and `assetlinks.json` files
  are missing or malformed in the repo.
- **Triage order**: hard findings first (`HLT-044` committed secrets,
  `HLT-045` undeclared permissions, `HLT-047` insecure storage), then
  platform-store-risk advisories (`HLT-046` privacy manifest, `HLT-050`
  deep-link trust), then perf and a11y advisories (`HLT-049` bundle
  size, `HLT-051` accessibility labels, `HLT-048` native architecture).

### Privacy and data handling

For the mobile rule family in v1, `jankurai audit` runs entirely
on-device. Evidence fields in findings are redacted per the policy in
`docs/decisions/mobile_app_support_plan.md` §7.1 — secret values that
match a matcher are reported by location and pattern class, never by
literal content. `HLT-050`'s live CDN validation (HTTPS fetch of the
declared deep-link manifests) is **opt-in and off by default**; the v1
default checks only the local repo copy. When an adopter runs
`jankurai audit` against a third-party repository, this is the contract
that no secret content flows into the output `repo-score.json` or
`repo-score.md` artifact.

### What to do when a finding is wrong

False positives are expected, especially on `HLT-047` (heuristic
matcher) and `HLT-051` (presence-only). Two escape hatches exist:

- **Per-path disable** via `agent/owner-map.json` (the same mechanism
  used by `BAD_MOBILE.md`'s rule-disable precedent). Scope the
  suppression to the narrowest matching path glob; do not disable rules
  workspace-wide.
- **Pattern-class refinement** via the rule's matcher inputs
  (`agent/mobile-allowlist.toml` for `HLT-044`/`HLT-047`,
  `agent/mobile-permissions.toml` for `HLT-045`). Refining the matcher
  is preferred over disabling the rule.

If neither path is appropriate — e.g. the matcher itself is buggy —
file an issue against the rule registration in
`crates/jankurai/src/audit/rules.rs` rather than disabling the rule
across paths it would otherwise catch.

## Adoption skip-list

The following opt-outs are explicitly recommended during ramp-up. Each
entry is dated; the date is the suppression's *recommendation* date, not
an automatic expiry — adopters review the skip-list on each
`jankurai upgrade` run and prune entries that are no longer needed.

- **2026-05-15 — `HLT-051` on legacy screen directories.** Adopters with
  a pre-existing `apps/mobile/src/legacy/` or equivalent folder of
  screens predating the Jankurai adoption can disable `HLT-051` for
  that path in `agent/owner-map.json` until the screens are migrated.
  Re-enable rule-by-rule as each screen is touched.
- **2026-05-15 — `HLT-049` until baselines are seeded.** The bundle-size
  baselines (`agent/baselines/main.bundle-size.{ios,android}.json`) ship
  empty from `jankurai init`. Until an adopter runs a real release
  build and seeds the baselines from the resulting bundle, `HLT-049`
  emits noise. Disable the rule path-wide in `owner-map.json` for the
  bundle output directories until the first seeded baseline lands.
- **2026-05-15 — `HLT-050` on apps that do not use deep links.** Bare-RN
  apps that intentionally do not declare Universal Links or App Links
  can disable `HLT-050` workspace-wide via the per-path mechanism (use
  the repo root path glob). Re-enable when deep-link support is
  introduced.
- **2026-05-15 — `HLT-048` during incremental Hermes migration.** Apps
  in the middle of migrating off the legacy bridge to the new
  architecture (or to Hermes) can disable `HLT-048` for the duration of
  the migration window. Re-enable after the migration lands; the rule
  is the gate that prevents the migration from silently regressing.

This list is non-exhaustive and non-binding. The skip-list exists so
adopters know which suppressions are *expected* during ramp-up rather
than convention violations — it is not an escape hatch from the rules
themselves. Any suppression not on this list, and any suppression that
outlives its recommendation context, should be reviewed against the
`docs/decisions/` convention before landing in `owner-map.json`.
