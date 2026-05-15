# Bad EXPO Behavior: Comprehensive Guide

This document organizes the worst Expo behaviors that are inexcusable in production.

Severity is carried by the rule registry (see `docs/decisions/mobile_app_support_plan.md` §3), not by per-item tags in this catalog. The sections below are flat, topical, and unranked within a section.

## Known Best Practices

To counteract the anti-patterns listed below, ensure adherence to these core Expo best practices:

- **Pick one workflow per project and commit to it**: A managed Expo project either stays managed (no `ios/` or `android/` checked in) or makes a deliberate, recorded transition to bare. Half-bare-half-managed is not a workflow.
- **Treat `app.json` / `app.config.{js,ts}` as a typed contract**: Every native capability the app uses appears as a declared `plugins` entry or platform-specific config, never as drive-by edits to generated native files.
- **Use Expo Go only for early prototyping**: Production behavior is reproduced through a development build (`expo-dev-client`) or an EAS Build, never by handing testers an Expo Go QR code.
- **Configure EAS Build profiles per environment**: `development`, `preview`, and `production` profiles in `eas.json` are populated, distinct, and pinned to the correct channels, bundle identifiers, and resource classes.
- **Govern EAS Update with explicit channels and runtime versions**: Updates ship to a named channel and target a runtime version the binary in the field can actually execute.

## 1. Bare-workflow regressions inside managed projects

1. Checking in `ios/` or `android/` directories alongside an `app.json` that still claims to be a managed Expo project.
2. Hand-editing files under `ios/` or `android/` and expecting `expo prebuild` to preserve those edits.
3. Running `expo prebuild` against a managed project to fix a single native quirk, then committing the generated native dirs without recording the workflow transition.
4. Treating the output of `expo prebuild` as canonical source while also editing `app.json` config plugins that contradict it.
5. Mixing managed and bare patterns by adding native dependencies through `npm install` without a matching config plugin or prebuild step.
6. Adding native modules that require linking inside a managed project without first migrating to a development build or bare workflow.
7. Calling native APIs from JavaScript that are unavailable in Expo Go and assuming the managed workflow will silently pick them up.
8. Editing `Podfile`, `Podfile.lock`, `build.gradle`, `settings.gradle`, or `AndroidManifest.xml` by hand inside a project whose `app.json` is the declared source of truth.
9. Keeping stale `ios/` and `android/` directories in version control after deciding to remain managed.
10. Branching some developers onto bare and others onto managed for the same repo without a recorded decision and migration plan.
11. Running `pod install` manually inside a managed workflow because a feature appeared not to work, instead of declaring the dependency through Expo's plugin system.
12. Patching node_modules to make a native module compile in Expo Go instead of moving the project to a development build.
13. Documenting a project as "Expo managed" in the README while shipping native code only a bare workflow can actually compile.

## 2. Stale or missing `app.json` config plugins

1. Adding a native dependency (camera, location, notifications, secure storage, biometric auth, background tasks) without the matching `expo.plugins` entry in `app.json` or `app.config.{js,ts}`.
2. Listing a config plugin in `expo.plugins` but not in `dependencies` (or vice versa), so prebuild silently no-ops or fails.
3. Pinning `app.json` to a config-plugin version older than the installed package version, causing drift between the plugin contract and the native code it generates.
4. Removing a native dependency from `package.json` without removing its config plugin from `app.json`, leaving zombie native code in prebuild output.
5. Storing per-environment configuration (API URLs, OAuth client IDs, sentry DSNs) as hardcoded literals in `app.json` instead of resolving them through `app.config.{js,ts}` with `process.env`.
6. Declaring permissions only in generated `Info.plist` / `AndroidManifest.xml` and not in `expo.ios.infoPlist` / `expo.android.permissions` / `expo.plugins` config-plugin entries — the next `expo prebuild` will overwrite the manifest.
7. Adding `extra` fields to `app.json` for runtime configuration but never reading them through `expo-constants`, so the values silently never reach the running app.
8. Skipping `expo install <pkg>` in favor of `npm install <pkg>` for Expo SDK packages, getting a version that the active SDK does not support, and relying on Metro to "figure it out."
9. Pasting a config plugin into `expo.plugins` without the options object the plugin's README documents as required.
10. Maintaining diverged `app.json` and `app.config.{js,ts}` files in the same repo, where the JS form silently shadows the JSON form and one of the two becomes stale.
11. Editing `app.json` only when a feature breaks, instead of treating it as the manifest that drives the next prebuild.
12. Failing to bump `expo.runtimeVersion` (or its policy) when adding a native dependency, so EAS Update ships JS that cannot run on the binary in users' hands.

## 3. Expo Go reliance for production behavior

1. Distributing an Expo Go QR code as the "beta" build to testers, customers, or stakeholders.
2. Treating Expo Go as a substitute for a development build in any team that ships native code or custom config plugins.
3. Concluding a feature works in production because it works in Expo Go, despite Expo Go bundling a different native runtime than the production binary.
4. Running QA, smoke tests, or release verification inside Expo Go instead of a build that matches the production native footprint.
5. Documenting setup instructions that begin with "install Expo Go" for any project with a config plugin, custom native module, or planned App Store / Play Store release.
6. Demoing native-only features (in-app purchase, push notifications, background location, biometric auth) inside Expo Go and reporting them as working, even though Expo Go does not actually execute those code paths.
7. Filing bugs against the production app based on Expo Go reproduction without confirming the bug exists in a development build or EAS Build.
8. Shipping `expo-dev-client` as a dependency but never producing or distributing a development build, leaving the team on Expo Go in practice.
9. Treating the Expo Go SDK version as a project SDK pin: upgrading the project's `expo` package because Expo Go on a developer's phone updated.
10. Recommending Expo Go as the path for customers to "preview" features that depend on permissions Expo Go does not request.
11. Skipping the move from Expo Go to a development build "until later" while continuously merging code that adds native dependencies.

## 4. Missing per-environment EAS Build profiles

1. Shipping a project with `eas.json` that defines only a `production` profile, forcing every developer build, internal preview, and TestFlight upload to share the same configuration.
2. Pointing `development`, `preview`, and `production` profiles at the same bundle identifier / application ID, so production installs collide with internal builds on testers' devices.
3. Hardcoding the same release channel across every profile, defeating the purpose of per-environment EAS Update routing.
4. Embedding production API keys, OAuth client IDs, Sentry DSNs, or push credentials into the `production` profile and silently inheriting them into `preview` and `development` through `extends`.
5. Defining a profile that overrides `env` without ever reading those variables through `app.config.{js,ts}` or `expo-constants`, so the override is decorative.
6. Omitting `distribution` (`internal` vs. `store`) from non-production profiles, causing EAS to default-route TestFlight uploads through the wrong channel.
7. Leaving `resourceClass` unset on profiles that build native code, so builds queue against an undersized class and time out under load.
8. Setting `node`, `yarn`, or `cocoapods` versions on one profile and not another, producing different binaries from the same JS sources depending on which profile invoked the build.
9. Sharing `credentialsSource: "remote"` across profiles without documenting which credentials each profile actually uses, so a rotation in one environment silently breaks another.
10. Adding new profiles to `eas.json` without adding matching entries to CI workflows, so the profile exists but is never invoked.
11. Removing or renaming a profile while leaving CI scripts, release docs, or App Store Connect submission flows referencing the old name.
12. Treating `eas.json` as a generated artifact and regenerating it from a template on every release, blowing away per-environment intent.

## 5. Missing EAS Update channel discipline

1. Publishing every EAS Update to a single shared channel (typically `default` or `production`) regardless of which binary the update is intended for.
2. Targeting a channel that no released binary subscribes to, so the update ships to zero devices and the dashboard shows green.
3. Mismatching `runtimeVersion` between the binary in the field and the update being published, so devices reject the update silently.
4. Hardcoding `runtimeVersion` as a string literal that drifts from the native code's actual capabilities after every prebuild.
5. Skipping the `runtimeVersion.policy` selection (`sdkVersion`, `nativeVersion`, `appVersion`, or `fingerprint`) and relying on the default, then being surprised when an update goes to or skips devices unexpectedly.
6. Pointing `production` and `preview` channels at the same update branch, so an internal preview becomes a production release the moment it is published.
7. Publishing an update without re-running the JS bundle's tests against the binary it targets — channel + runtime version + bundle compatibility is a contract, not an assumption.
8. Leaving stale branches subscribed to `production` after a rollback, so the next `eas update --channel production` republishes the bad bundle.
9. Manually editing channel-to-branch mappings in the EAS dashboard without recording the change in repo, so the production routing exists only in EAS server state.
10. Treating EAS Update as a hot-patch path for native code: bundling new native dependencies and assuming the JS-only update will activate them.
11. Shipping configuration changes (feature flags, endpoint URLs, kill switches) exclusively through EAS Update without a recovery path for devices that never check in.
12. Publishing updates from a developer laptop without a CI gate, so the channel state depends on who ran `eas update` last.
13. Failing to record the commit SHA, channel, runtime version, and submitter for each published update, leaving on-call with no way to attribute a regression in the field.

## Out of scope for v1

OTA-update-touches-native-code anti-patterns are intentionally omitted from v1. See `docs/decisions/mobile_followups.md` §2 for the deferred OTA-safety detector and native-API surface index work; those anti-patterns will land alongside that follow-up, not in this catalog.
