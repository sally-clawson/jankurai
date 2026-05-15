# Bad iOS Behavior: Comprehensive Guide

This document organizes the worst iOS platform-surface behaviors that are
inexcusable in production. It is the iOS-specific companion to `BAD_MOBILE.md`
and `BAD_ANDROID.md`; cross-platform anti-patterns live in `BAD_MOBILE.md` and
the React Native / Expo surfaces have their own catalogs.

## Rules emitting from this doc

Per `docs/decisions/mobile_app_support_plan.md` §3, the following detector IDs
can produce findings that point at this catalog:

- `HLT-045-MOBILE-PERMISSIONS` — iOS half (scans `Info.plist` for permission
  keys that have no matching entry in `agent/mobile-permissions.toml`).
- `HLT-046-MOBILE-PRIVACY-MANIFEST` — iOS-only; checks `PrivacyInfo.xcprivacy`
  presence, plist parseability, and that `NSPrivacyAccessedAPITypes` is
  non-empty.
- `HLT-047-MOBILE-STORAGE` — surface-specific iOS examples (secret-shaped
  keys in `UserDefaults`); cross-platform handling stays in `BAD_MOBILE.md`.
- `HLT-050-MOBILE-DEEPLINK-TRUST` — iOS half (looks for an
  `apple-app-site-association` file when Universal Links are declared and
  validates JSON parseability + `applinks.details` key presence).

### Current-tier behavior pinned in v1

Two of the rules above ship at lower-than-aspirational severity in v1; their
detector contracts are pinned here so an adopter who hits a finding knows
what the v1 detector actually checked and what a future promotion PR has
to add. The full promotion criteria live in
`docs/decisions/mobile_app_support_plan.md` §6.7.

- **`HLT-046-MOBILE-PRIVACY-MANIFEST` — v1 ships at `hardness: soft,
  confidence: medium`.** The detector verifies (a) file presence at the
  expected `PrivacyInfo.xcprivacy` path, (b) the plist parses as well-formed
  XML, and (c) `NSPrivacyAccessedAPITypes` is non-empty. It does **not**
  cross-check declared required-reason APIs against the iOS code that
  actually calls them; that coverage is the v2 promotion criterion in
  §6.7.
- **`HLT-050-MOBILE-DEEPLINK-TRUST` — v1 ships at `hardness: soft,
  confidence: medium`.** For iOS the detector verifies (a) local
  `apple-app-site-association` file presence when Universal Links are
  declared in `Info.plist` / `expo.ios.associatedDomains`, (b) the file
  parses as JSON, and (c) the required `applinks.details` key is present.
  It does **not** perform live HTTPS fetch, content-type checks, or
  `appIDs`-vs-`Info.plist` bundle-identifier matching; those are the v2
  promotion criteria in §6.7. An empty `{}` file passes v1 presence but
  fails in production at OS-level Universal-Link verification.

## Known Best Practices

To counteract the anti-patterns listed below, adhere to these core iOS
platform best practices:

- **Treat App Store Connect privacy contracts as code, not paperwork.** The
  `PrivacyInfo.xcprivacy` manifest, the App Tracking Transparency prompt,
  and the entitlements list are checked at submission and at runtime. Keep
  them in source control and review changes the same way you review code.
- **Store secrets in the Keychain, never in `UserDefaults`.** `UserDefaults`
  is a property list backed by an unencrypted file in the app sandbox;
  Keychain Services provides hardware-backed encryption and an
  access-control story tied to device unlock and biometrics.
- **Pin entitlements to the smallest set the feature actually needs.** Every
  entitlement broadens the attack surface and the review surface. Strip
  unused entitlements from `*.entitlements` files and re-derive them from
  the feature inventory at each release.
- **Validate Universal Links end-to-end, not just by declaring associated
  domains.** A declared `applinks:` domain that fails to serve a valid
  `apple-app-site-association` over HTTPS at `/.well-known/` (or the root)
  falls back to web links silently — confusing users and breaking deep
  navigation.
- **Never disable App Transport Security as a workaround.** `NSAllowsArbitraryLoads`
  exists for testing on lab networks, not for production. App Review
  rejects most production uses; the few approved exceptions need a written
  justification and a tight per-domain `NSExceptionDomains` scoping.

## 1. Missing `PrivacyInfo.xcprivacy` entries

1. Shipping an iOS target with no `PrivacyInfo.xcprivacy` file at all when
   the app uses any of Apple's required-reason APIs (file timestamps,
   system boot time, disk space, active keyboards, `UserDefaults`).
2. Shipping a `PrivacyInfo.xcprivacy` file that parses but has an empty
   `NSPrivacyAccessedAPITypes` array — the v1 `HLT-046` detector flags this
   exactly because the file's presence is meaningless without declared API
   reasons.
3. Declaring `NSPrivacyAccessedAPICategoryUserDefaults` without naming the
   matching `NSPrivacyAccessedAPITypeReasons` code from Apple's list
   (`CA92.1`, `1C8F.1`, etc.) — App Store Connect rejects submissions that
   list a category with no reason.
4. Copy-pasting another app's `PrivacyInfo.xcprivacy` wholesale without
   auditing which required-reason APIs your own code actually calls.
5. Listing data-collection types in `NSPrivacyCollectedDataTypes` that
   contradict the App Store Connect privacy questionnaire — the two must
   line up; reviewers cross-check.
6. Treating third-party SDKs' privacy manifests as the app's manifest.
   Apple's "Privacy manifest files" docs require the **app** manifest to
   reflect the app's own API usage; SDK manifests are additional, not
   substitutes.
7. Removing the manifest because "Xcode kept warning about it" instead of
   filling it in. The warning is the signal; deletion suppresses it but
   doesn't satisfy the App Store contract.
8. Letting the manifest fall out of sync with code changes — adding a
   feature that calls `FileManager.default.contentsOfDirectory` without
   adding `NSPrivacyAccessedAPICategoryFileTimestamp` to the manifest.
9. Shipping a `PrivacyInfo.xcprivacy` whose XML is malformed (unclosed
   tags, stray bytes) — the file is present but plist parsing fails. v1
   `HLT-046` catches "non-empty" but a future tier will catch "parses
   cleanly under `plutil -lint`."

## 2. Missing ATT prompts where required

1. Calling `ASIdentifierManager.advertisingIdentifier` (or accessing the
   IDFA via a third-party SDK) without first invoking
   `ATTrackingManager.requestTrackingAuthorization`.
2. Embedding an analytics SDK that fingerprints the device for
   cross-app/cross-site tracking and not surfacing an ATT prompt — Apple's
   "User Privacy and Data Use" rules require the prompt regardless of
   whether you call the IDFA APIs directly.
3. Displaying a custom "We use tracking" modal that bypasses the system
   ATT dialog. Apple's rules require the system prompt to be the first
   tracking-permission gate the user sees.
4. Showing the ATT prompt before the app has loaded enough UI for the
   user to understand the request — App Review rejects prompts shown on a
   blank launch screen.
5. Pre-fetching ATT-gated identifiers in a background task and "remembering"
   them across permission denials.
6. Re-prompting after a user has denied ATT, either by deep-linking into
   Settings on cold start or by showing a "you must enable tracking"
   blocker. The OS rate-limits re-prompts, and the dark pattern is a
   review-rejection risk.
7. Treating ATT denial as a fatal error — the app must still function;
   only personalized tracking degrades.
8. Adding `NSUserTrackingUsageDescription` to `Info.plist` without ever
   calling `requestTrackingAuthorization` — the string is dead code and
   the App Store-submitted reason becomes a lie.
9. Using "ATT denied" as a signal to silently swap to fingerprinting via
   IP, device model, and timezone, then claiming "we don't track."

## 3. Over-broad entitlements

1. Enabling `com.apple.developer.networking.HotspotConfiguration` for an
   app that doesn't configure hotspots.
2. Enabling `com.apple.developer.associated-domains` with wildcard
   domains (`applinks:*.example.com`) when only one host actually serves
   the AASA file.
3. Enabling Keychain access groups across the whole team identifier
   (`$(AppIdentifierPrefix)*`) when only one app/extension pair needs to
   share items.
4. Enabling the App Groups capability to share container access across
   apps that don't actually share data, "just in case."
5. Enabling `com.apple.developer.kernel.increased-memory-limit` for an
   app that doesn't approach the default memory budget.
6. Enabling `com.apple.developer.devicecheck.appattest-environment`
   without using App Attest, leaving an unused attestation channel.
7. Enabling `com.apple.security.application-groups` plus broad keychain
   sharing for a single-target app — the entitlements only make sense for
   extension/host pairs.
8. Granting `com.apple.developer.networking.multipath` for an app that
   isn't using multipath TCP.
9. Granting `com.apple.developer.networking.networkextension` for an app
   that doesn't ship a Network Extension target.
10. Enabling iCloud entitlements (`com.apple.developer.icloud-container-identifiers`)
    on a free-tier app that doesn't sync data — review will ask why.
11. Granting `keychain-access-groups` entries the bundle identifier
    doesn't own (typo-squatting another team's group prefix).
12. Granting `Push Notifications` capability without provisioning APNs on
    the server side — dead capability that triggers review questions.
13. Leaving development-tier entitlements (`get-task-allow = YES`) in a
    production build — the binary becomes attachable by `lldb` on
    end-user devices.

## 4. Missing app-bound domains for Universal Links

1. Declaring `applinks:` in the `Associated Domains` entitlement without
   serving a matching `apple-app-site-association` from
   `https://<domain>/.well-known/apple-app-site-association` over HTTPS
   with a valid certificate.
2. Serving an AASA file that parses as JSON but omits the `applinks.details`
   array — v1 `HLT-050` flags this exactly.
3. Serving an AASA file from an `http://` URL, behind basic auth, or with
   the wrong content-type — iOS silently rejects it.
4. Listing `appIDs` in the AASA file that don't match the iOS bundle
   identifier in `Info.plist` / `expo.ios.bundleIdentifier`. v1 doesn't
   catch this; v2 promotion will (§6.7).
5. Wildcarding the `paths` array (`["*"]`) when only specific routes
   should open in-app — gives away the URL surface to anyone reading the
   AASA.
6. Forgetting to add `applinks:<domain>` to the entitlement when adding a
   new associated domain to the AASA — the AASA serves, but iOS never
   queries it.
7. Mixing `applinks:` and `webcredentials:` declarations without
   understanding the difference; the latter shares passwords across the
   app and the web origin.
8. Serving a stale AASA after rebranding — old `appIDs` keep granting
   association to apps the team has retired.
9. Hosting the AASA on a CDN that strips JSON content-type — iOS uses
   content-type to reject HTML 404 pages that happen to be served at the
   AASA path.
10. Treating "Universal Link works in Safari" as proof — Safari opens
    Universal Links by URL pattern; the AASA contract is what the OS
    uses for native deep-link launch from messages, mail, and other
    apps.

## 5. `UserDefaults` for secrets instead of Keychain

1. Storing API tokens, session JWTs, OAuth refresh tokens, or signing
   keys in `UserDefaults`.
2. Storing biometric-gated material (e.g. "user logged in with Face ID")
   in `UserDefaults` — the storage itself is not biometric-gated.
3. Storing PII (email, phone, account ID) in `UserDefaults` and treating
   it as private — the property list is readable by anyone with a backup
   or a jailbroken device.
4. Storing the user's password in `UserDefaults` "for autofill" instead
   of using `ASAuthorizationPasswordProvider` or Keychain.
5. Using `UserDefaults(suiteName:)` to share secrets across an App Group
   — the shared container is still unencrypted.
6. Round-tripping a token through `UserDefaults` for "session
   continuity" between launches when `kSecAttrAccessibleAfterFirstUnlock`
   in Keychain is the correct primitive.
7. Storing encrypted-at-rest blobs in `UserDefaults` where the
   decryption key is also in `UserDefaults` — encryption with a
   co-located key is obfuscation, not security.
8. Naming the key something innocuous (`prefs.lastSync`) to hide that it
   holds a token — `HLT-047-MOBILE-STORAGE` heuristic-matches on
   secret-shaped values, not just key names.
9. Migrating from Keychain to `UserDefaults` to "fix" a Keychain-access
   bug instead of resolving the underlying access-control or
   access-group misconfiguration.
10. Storing app-purchase receipts in `UserDefaults` — receipts are
    sensitive and have their own validated location
    (`Bundle.main.appStoreReceiptURL`).

## 6. `NSAllowsArbitraryLoads` enabled

1. Setting `NSAllowsArbitraryLoads = YES` in `Info.plist` for a
   production build to "just make networking work" against a misconfigured
   server.
2. Setting `NSAllowsArbitraryLoadsInWebContent = YES` to silence WebView
   mixed-content errors instead of fixing the served content.
3. Setting `NSAllowsArbitraryLoadsForMedia = YES` to play HTTP video URLs
   from an internal CDN — move the CDN to HTTPS instead.
4. Enabling ATS exceptions for a specific domain
   (`NSExceptionDomains` → `NSExceptionAllowsInsecureHTTPLoads = YES`)
   when a TLS cert is available and only the rollout is annoying.
5. Disabling ATS in a debug configuration that ends up shipped because
   build-config flags weren't excluded from the release plist.
6. Granting `NSExceptionMinimumTLSVersion = TLSv1.0` for a long-tail
   integration partner — TLS 1.0 is deprecated and Apple will tighten
   the requirement again.
7. Setting `NSAllowsLocalNetworking = YES` for an app that doesn't talk
   to local devices — the entitlement broadens local-network exposure.
8. Leaving an ATS exception in place after the upstream service migrates
   to HTTPS — exceptions rot quietly.
9. Routing all traffic through an HTTP proxy by adding the proxy host to
   `NSExceptionDomains` instead of running a properly-configured HTTPS
   proxy.
10. Treating ATS exceptions as configuration rather than as security
    deltas requiring review — every `NSException*` key in the production
    `Info.plist` is a documented exception that needs a written
    justification.
