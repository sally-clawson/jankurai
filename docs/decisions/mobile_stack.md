# Claude Code Prompt: Add Mobile App Considerations to Jankurai

## Mission

Extend jankurai so it can audit and govern mobile app repositories with the same rigor it currently applies to Rust/TS/Postgres backends. Mobile apps fail in ways the existing rule families don't cover: App Store rejections, permission creep, bundle bloat, native architecture drift, missing privacy manifests, plaintext on-device secrets, unsafe OTA updates.

You are adding new **optional profiles** and **rule families**. You are not changing the core CLI surface, mutating existing schemas, or relaxing the standard. The standard remains stack-neutral; mobile profiles are non-normative reference bundles, mirroring how `rust-ts-postgres` is non-normative today.

## Scope: opinionated

This contribution is deliberately narrow. Mobile profiles ship for **TypeScript-on-React-Native only**:

- `expo-ts` — primary profile, Expo managed workflow.
- `rn-bare-ts` — secondary profile for teams that genuinely require bare workflow (native modules Expo cannot wrap).

**Out of scope for this PR:** native Swift, native Kotlin, and Flutter profiles. They are not excluded forever — they are deferred until community demand pulls them in. The rationale: jankurai's value proposition is bounded, evidence-carrying AI-assisted development, and TypeScript-on-RN is where the AI-tooling leverage is highest. Pre-building infrastructure for stacks the contributor (and apparently the maintainer) does not personally use violates the project's own discipline.

**However, iOS and Android platform-level rule families are in scope** because every Expo or RN app still has an `Info.plist`, `AndroidManifest.xml`, privacy manifest, permission declarations, and signing surface. Native-platform concerns apply to every cross-platform app; native-language profiles do not.

## Read these files in order before touching anything

Do not skip. If any of these conflicts with this prompt, that file wins.

1. `CLAUDE.md`, `AGENTS.md`, `GEMINI.md` — the agent rules for this repo, including the Rust-first / no-Python constraint.
2. `README.md` — public framing.
3. `docs/mission.md` — what jankurai is and isn't.
4. `docs/agent-native-standard.md` — the standard.
5. `docs/architecture.md` — how the crates fit together.
6. `docs/audit-rubric.md` — how findings are scored.
7. `docs/language-bad-behavior.md` — the BAD_*.md doc pattern, index.
8. `docs/BAD_TYPE.md`, `docs/BAD_COPY.md`, `docs/BAD_release.md`, `docs/BAD_CI.md` — representative examples of the documentation voice and severity model you must match.
9. `agent/tool-adoption.toml` — how tools register.
10. `schemas/` — current report schemas. Note additive-only rule.
11. `crates/jankurai/` — locate the rule registry and the place profiles like `rust-ts-postgres` are declared.
12. `paper/jankurai.md` — paper framing, especially the "standard is stack-neutral" and "non-normative profile" sections.
13. `conformance/` — the fixture pattern you will mirror for mobile rules.
14. `CONTRIBUTING.md` — PR rules.

After reading, run jankurai's own kickoff against the repo:

```
jankurai kickoff . \
  --intent "Add expo-ts and rn-bare-ts mobile profiles, BAD_*.md catalogs, and rule families to jankurai" \
  --out target/jankurai/mobile-kickoff.json \
  --md target/jankurai/mobile-kickoff.md
```

Use the kickoff output to shape the plan before opening any tracked file.

## Non-negotiables

- **Rust-first.** Do not add Python for repo tools, proof lanes, or any audit logic. New crates go under `crates/`. Python is only allowed for the documented `python/ai-service` exception, which does not apply here.
- **Additive schemas only.** Maintain backwards compatibility on public report schemas. New finding categories add variants; they do not mutate existing fields.
- **Deterministic findings.** Every new rule family produces a finding with a stable rule ID, severity, file path (with line range when applicable), and a remediation hint.
- **Voice match.** Every new `BAD_*.md` doc follows the existing structure: scope, anti-patterns with code examples, severity classification (inexcusable / hard / advisory) following `BAD_COPY.md`, and a tool matrix.
- **Generated-zone discipline.** Fixtures or schemas that are generated go under a `agent/generated-zones.toml` entry, not hand-edited.
- **Proof obligations.** Every new rule family ships with positive and negative fixtures under `conformance/mobile/<rule-family>/` and unit tests in the owning crate.
- **Repo score must not regress.** Current advisory score is 97/100. Treat regressions as merge-blocking.
- **No scope creep into native or Flutter profiles.** If you find yourself drafting `swift-ios` or `flutter` support, stop. That is a separate future PR.

## Deliverable shape: phased PRs

Ship one phase at a time. Do not open a mega-PR. Each PR includes its kickoff JSON path, proof receipts, and `jankurai witness` output in the description.

### Phase 0 — RFC issue (no code)

Open a GitHub issue titled **"RFC: Mobile profiles and rule families (TypeScript-on-RN)."** Include:

- Problem statement: enumerate mobile failure modes the current ruleset misses, with one concrete example per mode.
- Proposed profile names: `expo-ts` (primary), `rn-bare-ts` (secondary). State explicitly that native Swift/Kotlin and Flutter profiles are deferred until community demand emerges.
- Proposed `BAD_*.md` docs and severity model. Note that `BAD_IOS.md` and `BAD_ANDROID.md` ship despite the absence of native-language profiles, because their concerns apply to every cross-platform app's native surface.
- Proposed rule family IDs (match the existing ID convention — read the registry first to confirm the prefix and casing).
- Proposed `agent/tool-adoption.toml` entries with modes (auto / advisory / external_advisory).
- Schema changes (additions only, with examples).
- Opt-in story: how does an existing Rust-only audit stay unchanged when these rules ship?
- Open questions for maintainers.

Write the issue body to `target/jankurai/mobile-rfc.md` first. **Stop and surface it for human review before submitting to GitHub.** Wait for maintainer feedback before Phase 1.

### Phase 1 — Documentation only

Smallest, most reviewable. Match the voice of existing `BAD_*.md` docs exactly. Files to add:

- `docs/BAD_MOBILE.md` — cross-platform mobile anti-patterns: hardcoded API keys / signing material in client bundles, plaintext secret storage on device, missing certificate pinning for sensitive APIs, untrusted deep-link handlers, missing accessibility labels, hardcoded user-facing strings (no i18n), bundle-size regressions, missing offline error handling, OTA update payloads that would crash on incompatible native binaries.
- `docs/BAD_RN.md` — React Native specifics: legacy architecture usage on RN 0.82+, untyped native modules, manual navigation config in projects that should use file-based routing, `FlatList` for long lists where `FlashList` applies, `AsyncStorage` as primary store, missing Hermes, JS-bridge work in animation hot paths, missing Reanimated worklet annotations.
- `docs/BAD_EXPO.md` — Expo specifics: bare-workflow regressions in managed projects, missing or stale `app.json` config plugins, OTA updates that ship native-touching JS, `expo-go` reliance for production builds, missing EAS Build profiles per environment, missing EAS Update channel discipline.
- `docs/BAD_IOS.md` — iOS platform-surface anti-patterns that apply to any cross-platform app: missing `PrivacyInfo.xcprivacy` entries, missing App Tracking Transparency prompts where required, over-broad entitlements, missing app-bound domains for Universal Links, `UserDefaults` for secrets instead of Keychain, `NSAllowsArbitraryLoads` left enabled.
- `docs/BAD_ANDROID.md` — Android platform-surface anti-patterns that apply to any cross-platform app: over-broad permissions, exported components without manifest restrictions, plaintext `SharedPreferences` for secrets, untrusted intent handling, missing R8/ProGuard for release builds, cleartext traffic enabled in network security config.

Note: no `BAD_FLUTTER.md`, no `BAD_SWIFT.md`, no `BAD_KOTLIN.md`. Out of scope.

Score each anti-pattern as **inexcusable / hard / advisory** matching the `BAD_COPY.md` severity model.

Update `docs/language-bad-behavior.md` index to link the new catalogs.

PR strategy: one PR per catalog if maintainers prefer fine-grained review; otherwise group `BAD_RN.md` + `BAD_EXPO.md`, and `BAD_IOS.md` + `BAD_ANDROID.md`. Cross-platform `BAD_MOBILE.md` ships alone first.

### Phase 2 — Profile definitions

Locate the mechanism that defines `rust-ts-postgres` (likely `crates/jankurai/src/profile.rs` or similar — read the source). Add mobile profiles as non-normative bundles of file-presence checks, expected tool-adoption entries, and proof-lane defaults.

Two profiles:

- `expo-ts` — Expo managed workflow + TypeScript strict + EAS Build + Maestro proof lane + Sentry receipts. This is the primary mobile profile.
- `rn-bare-ts` — bare React Native + TypeScript strict + Detox or Maestro. Narrow secondary for teams that cannot avoid bare workflow.

Each profile gets a doc page under `docs/profiles/<name>.md` mirroring the documentation for `rust-ts-postgres`. Both profiles share the iOS and Android rule families from Phase 3 — those fire on any profile that declares a native platform surface, not on a specific native-language profile.

### Phase 3 — Rule families and audit integration

Implement the rules from Phase 1 catalogs in the audit engine. Each rule:

- Stable rule ID matching the existing naming scheme.
- Severity, file path, line range, remediation hint.
- Positive and negative fixtures under `conformance/mobile/<rule-family>/`.
- Unit tests in the owning crate.
- Profile-gated: mobile rules do not fire on Rust-only repos. iOS and Android platform rules fire on any mobile profile (`expo-ts` or `rn-bare-ts`).

High-priority rule families (ship in roughly this order):

- `mobile-secrets` — API keys, tokens, signing material in client-shipped code or assets.
- `mobile-permissions` — permission additions in `Info.plist`, `AndroidManifest.xml`, or Expo `app.json` without an accompanying justification entry in an owner-map-style file.
- `mobile-privacy-manifest` — iOS `PrivacyInfo.xcprivacy` presence and required-reason API declarations.
- `mobile-storage` — `AsyncStorage` / `SharedPreferences` / `UserDefaults` usage for keys matching secret-ish patterns.
- `mobile-native-arch` — RN legacy architecture or non-Hermes usage on RN 0.82+.
- `mobile-bundle-size` — bundle-size delta vs baseline, ratchet-friendly.
- `mobile-ota-safety` — EAS Update / CodePush configs that would push native-incompatible JS.
- `mobile-deeplink-trust` — Universal Links / App Links verification file checks (apple-app-site-association, assetlinks.json).
- `mobile-a11y` — heuristic accessibility-label coverage, advisory only.

### Phase 4 — Tool adoption catalog

Add entries to `agent/tool-adoption.toml`:

- `maestro` — E2E proof lane for mobile. `auto`, mode `advisory` until established.
- `detox` — alternative E2E for RN bare. `advisory`.
- `eas-build` — build witness, surfaces EAS build IDs as audit evidence. `auto`.
- `ios-privacy-manifest` — `auto`, checks `PrivacyInfo.xcprivacy`.
- `android-manifest-audit` — `auto`, `AndroidManifest.xml` checks.
- `mobile-bundle-size` — `auto`, ratchet-supporting.
- `expo-doctor` — `external_advisory`, bridges Expo's own diagnostics.

### Phase 5 — Schema, paper, and release notes

- Extend `schemas/` with additive mobile-finding fields.
- Update `paper/jankurai.md` and `paper/jankurai.tex` to list `expo-ts` as an additional non-normative reference profile alongside `rust-ts-postgres`. Do not change the stack-neutrality claim. Mention `rn-bare-ts` as a narrow secondary.
- Update `CHANGELOG.md` and `VERSION` per the repo's release conventions.
- Update `README.md`'s feature matrix to mention TypeScript-on-RN mobile coverage.

## Proof lane for this work

You are dogfooding jankurai's own workflow to ship changes to jankurai. For each PR:

```
jankurai kickoff . --intent "<phase intent>" \
  --out target/jankurai/<phase>-kickoff.json \
  --md target/jankurai/<phase>-kickoff.md

jankurai context-pack . --changed <paths> \
  --max-tokens 6000 \
  --out target/jankurai/<phase>-context-pack.json \
  --md target/jankurai/<phase>-context-pack.md

jankurai prove . --changed <paths> \
  --plan-out target/jankurai/<phase>-proof-plan.json \
  --plan-md target/jankurai/<phase>-proof-plan.md

jankurai audit . --mode advisory \
  --json target/jankurai/<phase>-repo-score.json \
  --md target/jankurai/<phase>-repo-score.md

jankurai witness . --changed-from origin/main \
  --baseline agent/baselines/main.repo-score.json \
  --out target/jankurai/<phase>-merge-witness.json \
  --md target/jankurai/<phase>-merge-witness.md
```

PR description must reference these artifacts by path. Treat your own PR as the merge-witness exemplar.

## What success looks like

- A user runs `jankurai init . --profile expo-ts --level full` on a fresh Expo project and gets a working scaffold with mobile-aware owner map, generated zones, proof lanes, and CI.
- A user runs `jankurai audit .` against a known-bad mobile fixture under `conformance/mobile/` and sees deterministic findings matching the `BAD_*.md` catalogs.
- Maintainers can review each PR in under an hour.
- The repo's own advisory score stays at or above 97/100.
- A future contributor who wants Flutter, Swift, or Kotlin profile support can add them in a separate, focused PR without needing to refactor this work.

## Style and workflow rules

- Small commits, conventional commit messages.
- One PR per phase minimum; split further if any phase exceeds ~600 lines of diff.
- No drive-by refactors. Touch only what the phase requires.
- Before every push: `cargo fmt --all`, `cargo test -p jankurai`, `just fast`, `just score`, `git diff --check`.
- Keep `reference/` read-only; do not hand-edit generated artifacts.
- Route every changed path through `agent/owner-map.json` and `agent/test-map.json`.
- If you discover the existing code makes one of these phases impossible without breaking change, **stop and surface that to the human** rather than working around it.
- If a maintainer comment in the RFC issue requests adding a native or Flutter profile to this PR, **decline politely and propose a follow-up PR.** Scope discipline is the point.

## First action

Run `jankurai kickoff` with the intent above, then draft the RFC issue to `target/jankurai/mobile-rfc.md`. Stop and present the RFC draft for human review before opening any tracked file or any GitHub issue.