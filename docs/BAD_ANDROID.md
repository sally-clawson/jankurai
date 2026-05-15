# Bad Android Behavior: Comprehensive Guide

This document organizes the worst Android platform-surface behaviors that are
inexcusable in production. It is the Android-specific companion to
`BAD_MOBILE.md` and `BAD_IOS.md`; cross-platform anti-patterns live in
`BAD_MOBILE.md` and the React Native / Expo surfaces have their own catalogs.

## Rules emitting from this doc

Per `docs/decisions/mobile_app_support_plan.md` §3, the following detector IDs
can produce findings that point at this catalog:

- `HLT-045-MOBILE-PERMISSIONS` — Android half (scans `AndroidManifest.xml`
  for `<uses-permission>` entries that have no matching row in
  `agent/mobile-permissions.toml`).
- `HLT-047-MOBILE-STORAGE` — surface-specific Android examples (secret-shaped
  keys in plaintext `SharedPreferences`); cross-platform handling stays in
  `BAD_MOBILE.md`.
- `HLT-050-MOBILE-DEEPLINK-TRUST` — Android half (looks for a
  `.well-known/assetlinks.json` file when App Links are declared in the
  manifest and validates JSON parseability + the `relation` / `target`
  keys).

### Current-tier behavior pinned in v1

`HLT-050` ships at a lower-than-aspirational tier in v1; the same
`HLT-046` description is repeated here even though `HLT-046` is iOS-only,
so an Android-first reader who lands here from a cross-platform finding can
still cross-reference the iOS surface without context-switching. The full
promotion criteria live in `docs/decisions/mobile_app_support_plan.md`
§6.7.

- **`HLT-046-MOBILE-PRIVACY-MANIFEST` — v1 ships at `hardness: soft,
  confidence: medium`.** iOS-only rule, included here for cross-reference.
  The detector verifies (a) `PrivacyInfo.xcprivacy` file presence, (b) the
  plist parses as well-formed XML, and (c) `NSPrivacyAccessedAPITypes` is
  non-empty. It does **not** cross-check declared required-reason APIs
  against the iOS code that actually calls them; that coverage is the v2
  promotion criterion in §6.7. Android repos with no iOS target never see
  this finding (the rule is gated on `has_ios_target`).
- **`HLT-050-MOBILE-DEEPLINK-TRUST` — v1 ships at `hardness: soft,
  confidence: medium`.** For Android the detector verifies (a) local
  `assetlinks.json` file presence when App Links are declared in the
  manifest's `<intent-filter android:autoVerify="true">` blocks or in
  `expo.android.intentFilters`, (b) the file parses as JSON, and (c) the
  required `relation` and `target` keys are present on each entry. It
  does **not** perform live HTTPS fetch, content-type checks,
  `target.package_name`-vs-`AndroidManifest.xml` matching, or
  `target.sha256_cert_fingerprints` non-emptiness; those are the v2
  promotion criteria in §6.7. An `assetlinks.json` with an empty array or
  a placeholder fingerprint passes v1 presence but fails at OS-level App
  Link verification.

## Known Best Practices

To counteract the anti-patterns listed below, adhere to these core Android
platform best practices:

- **Declare only the permissions the app actually uses, and justify each
  one.** `AndroidManifest.xml` is read by Play Console and by users; every
  `<uses-permission>` entry should be traceable to a concrete feature and
  to a row in `agent/mobile-permissions.toml`.
- **Default to `android:exported="false"` for every component you don't
  explicitly want callable from other apps.** Android 12+ already requires
  the attribute when intent filters are declared; production apps should
  set it on every component, not just the ones the lint tool flags.
- **Use the Android Keystore for keys and `EncryptedSharedPreferences` (or
  Tink/`MasterKey`) for token-shaped values.** Plain `SharedPreferences` is
  an XML file in the app sandbox; on rooted or backed-up devices the
  values are recoverable.
- **Treat every incoming `Intent` as untrusted input.** Validate the
  action, the data scheme, the package origin, and any extras before
  dispatching. Untrusted intent handling is the dominant Android RCE/auth-
  bypass category.
- **Run R8 in `release` builds and ship a `proguard-rules.pro` that
  preserves only the reflection/serialization seeds the app actually
  uses.** Shipping unobfuscated, unminified release bytecode hands
  attackers a ready-to-reverse target and inflates the APK size.
- **Disable cleartext traffic at the manifest level and use a documented
  Network Security Config when the app must talk to internal hosts.**
  `android:usesCleartextTraffic="true"` is a global ATS-style escape
  hatch; per-domain exceptions belong in `network-security-config.xml`.

## 1. Over-broad permissions

1. Declaring `android.permission.READ_PHONE_STATE` to "get a device ID"
   when an app-scoped `Settings.Secure.ANDROID_ID` or an installation UUID
   would do.
2. Declaring `android.permission.ACCESS_FINE_LOCATION` for an app that
   only needs city-level resolution (`ACCESS_COARSE_LOCATION`).
3. Declaring `android.permission.ACCESS_BACKGROUND_LOCATION` without a
   user-visible foreground use first — Play Console will gate the
   submission.
4. Declaring `android.permission.READ_EXTERNAL_STORAGE` /
   `WRITE_EXTERNAL_STORAGE` on a `targetSdk` ≥ 30 build that should use
   Scoped Storage and the Storage Access Framework.
5. Declaring `android.permission.QUERY_ALL_PACKAGES` to "see what other
   apps are installed" — Play Console requires a documented justification
   (accessibility, antivirus, device management); other uses are rejected.
6. Declaring `android.permission.SYSTEM_ALERT_WINDOW` to draw overlay UI
   when an in-app dialog would do — flagged as a malware-class signal.
7. Declaring `android.permission.REQUEST_INSTALL_PACKAGES` without an
   actual installer flow.
8. Declaring `android.permission.READ_CONTACTS` to "find friends" without
   a documented Play Console justification.
9. Declaring `android.permission.RECORD_AUDIO` for a feature gated behind
   a paywall the user hasn't unlocked — the manifest declaration is the
   contract Play Console reviews, not the runtime gate.
10. Declaring `android.permission.SEND_SMS` /
    `android.permission.RECEIVE_SMS` for non-default-handler apps — Play
    blocks unless the app is the default SMS handler.
11. Declaring `android.permission.READ_SMS` to autofill OTPs when the
    SMS User Consent / SMS Retriever APIs are the correct primitive.
12. Adding a permission with no entry in `agent/mobile-permissions.toml`
    — `HLT-045` flags this exactly.
13. Adding a permission "in advance" of the feature that needs it,
    leaving a runtime permission request the app never makes.

## 2. Exported components without manifest restrictions

1. Declaring an `<activity>` with `android:exported="true"` and no
   `android:permission` guard, allowing any app to launch it directly.
2. Declaring a `<service>` with `android:exported="true"` and no
   signature-level permission guard — third-party apps can bind to it.
3. Declaring a `<receiver>` with `android:exported="true"` for a
   non-system broadcast — any installed app can deliver a forged
   broadcast.
4. Declaring a `<provider>` with `android:exported="true"` and no
   `android:permission`, `android:readPermission`, or
   `android:writePermission` — equivalent to a public, unauthenticated
   database.
5. Setting `android:grantUriPermissions="true"` on a provider that
   exposes user data without explicit per-call permission grants.
6. Omitting `android:exported` on components with intent filters on
   `targetSdk` ≥ 31 builds — the missing attribute is now a hard
   manifest-merger error, and "fix" by setting `exported="true"` without
   thought is the common regression.
7. Using `android:permission="android.permission.INTERNET"` as a guard
   — `INTERNET` is a normal-protection permission every app has, so it
   guards nothing.
8. Guarding a sensitive component with a custom permission declared at
   `android:protectionLevel="normal"` — the guard is bypassable by any
   app that declares the same string.
9. Marking a component `exported="true"` to satisfy a deep link without
   filtering the `<intent-filter>` `<data>` scheme and host — opens the
   component to forged intents on arbitrary schemes.
10. Exposing a `WebView`-hosting Activity with `exported="true"` and an
    intent extra that controls the loaded URL — gateway to phishing and
    universal cross-site scripting.

## 3. Plaintext `SharedPreferences` for secrets

1. Storing API tokens, session JWTs, OAuth refresh tokens, or signing
   keys in plain `SharedPreferences` via `getSharedPreferences()` /
   `PreferenceManager.getDefaultSharedPreferences()`.
2. Storing passwords in `SharedPreferences` instead of the Android
   Keystore-backed `EncryptedSharedPreferences`.
3. Storing biometric-gated state ("user is signed in with fingerprint")
   in `SharedPreferences` without binding the state to a
   `BiometricPrompt` cryptographic operation.
4. Storing PII (email, phone, account ID) in `SharedPreferences` and
   treating it as private — the XML file under `/data/data/<pkg>/shared_prefs/`
   is readable on rooted devices and via `adb backup` on misconfigured
   builds.
5. Encrypting values in `SharedPreferences` with a key also stored in
   `SharedPreferences` — co-located keys are obfuscation, not security.
6. Encrypting values with a key derived from `Settings.Secure.ANDROID_ID`
   — `ANDROID_ID` is not a secret and changes on factory reset, so the
   "encrypted" blob is both readable and brittle.
7. Storing the user's password in `SharedPreferences` "for autofill"
   instead of using `Credential Manager` / `AutofillService`.
8. Using `MODE_WORLD_READABLE` / `MODE_WORLD_WRITEABLE` on
   `getSharedPreferences()` — deprecated and a hard finding regardless of
   `targetSdk`.
9. Naming the key something innocuous (`prefs.lastSync`) to hide that it
   holds a token — `HLT-047-MOBILE-STORAGE` heuristic-matches on
   secret-shaped values, not just key names.
10. Migrating from `EncryptedSharedPreferences` back to plain
    `SharedPreferences` to "fix" a Keystore-rotation bug instead of
    resolving the underlying key-rotation handling.
11. Storing OAuth client secrets in any client-side store at all —
    public OAuth clients on mobile must use PKCE; the client secret
    isn't a thing.

## 4. Untrusted intent handling

1. Reading `intent.getStringExtra("url")` and passing the value directly
   to `WebView.loadUrl()` without scheme/host allowlisting.
2. Reading `intent.getParcelableExtra(...)` and casting to a model class
   without checking that the extras came from a trusted package.
3. Treating `getCallingPackage()` as authoritative without verifying the
   caller's signature via `PackageManager.getPackageInfo(...,
   GET_SIGNATURES)` — package names are user-controlled, signatures
   aren't.
4. Forwarding an incoming `Intent` to `startActivity(intent)` without
   sanitizing — classic "intent redirection" / confused-deputy
   vulnerability (Android CWE-926).
5. Trusting `Intent.ACTION_VIEW` `Uri` data without validating scheme,
   authority, and path — opens the door to `file://`-scheme path
   traversal into the app sandbox.
6. Implicitly broadcasting a sensitive `Intent` via `sendBroadcast()`
   when a `LocalBroadcastManager` or explicit-component broadcast is
   required.
7. Registering a `BroadcastReceiver` for `Intent.ACTION_BOOT_COMPLETED`
   without checking the sending UID — third-party apps can spoof
   broadcasts on misconfigured devices.
8. Passing intent extras into `Runtime.exec()` or
   `ProcessBuilder.start()` — direct command injection.
9. Trusting deep-link intent extras to set authentication state ("if
   intent has `?token=...`, log the user in").
10. Re-firing a received `PendingIntent` with `FLAG_IMMUTABLE` omitted
    on `targetSdk` ≥ 31 — Android now requires explicit mutability;
    mutable pending intents are an injection vector.
11. Handling Custom Tabs / browser callbacks (App Link `intent-filter`
    with `autoVerify="true"`) without re-verifying the inbound state
    matches the OAuth `state` parameter the app sent.

## 5. Missing R8 / ProGuard for release builds

1. Shipping a `release` `build.gradle(.kts)` with `minifyEnabled = false`
   — the APK contains unobfuscated class/method/field names.
2. Shipping `minifyEnabled = true` with `shrinkResources = false` —
   class names are stripped but unused resources still ship, bloating
   the APK and the attack surface.
3. Shipping `proguard-rules.pro` with a blanket `-keep class ** { *; }`
   to "fix" a reflection crash — defeats the entire point of R8 and
   produces effectively unobfuscated bytecode.
4. Disabling R8 because a Crashlytics-style symbolication setup wasn't
   wired up — the right move is to upload the mapping file, not to ship
   readable bytecode.
5. Disabling R8 for a `flavorDimensions` build that ends up in
   production because flavor-config inheritance wasn't reviewed.
6. Disabling R8 for a `targetSdk` bump and then forgetting to re-enable
   it — common regression mode.
7. Shipping release APKs / AABs without the `mapping.txt` archived
   alongside the build — when a crash arrives in Play Console, the
   stack trace is undecipherable.
8. Failing to keep the entry-point seeds R8 needs (e.g. `@Keep`
   annotations on Retrofit / Gson / Hilt entry types) and "fixing" the
   resulting `ClassNotFoundException` by disabling R8 globally.
9. Letting `buildTypes { release { minifyEnabled false } }` land via a
   "temporary" debugging change that never gets reverted.
10. Confusing R8 (modern, default) with legacy ProGuard and shipping
    `useProguard true` on AGP versions where the flag silently switches
    behavior.

## 6. Cleartext traffic enabled

1. Setting `android:usesCleartextTraffic="true"` in the `<application>`
   tag of the production manifest as a global escape hatch.
2. Shipping a release without a `network-security-config.xml` referenced
   by `android:networkSecurityConfig`, leaving the default
   cleartext-allowed posture on older API levels.
3. Declaring a `network-security-config.xml` whose `<base-config
   cleartextTrafficPermitted="true">` permits cleartext for every
   domain instead of using `<domain-config>` to scope the exception.
4. Using `<domain-config cleartextTrafficPermitted="true">` for a
   single host that already serves HTTPS — "just to be safe."
5. Disabling certificate validation in custom `TrustManager` /
   `HostnameVerifier` implementations (`checkServerTrusted` returning
   without throwing) — this is `NSAllowsArbitraryLoads`-equivalent
   damage.
6. Pinning a debug-build cleartext config that bleeds into release
   builds because `buildTypes` overrides weren't set up.
7. Allowing cleartext traffic to a local-network IP range
   (`192.168.0.0/16`) in production builds — devices on a hostile
   network can intercept and inject.
8. Routing API traffic through an HTTP proxy by adding the proxy host
   to the cleartext allowlist instead of running a properly-configured
   HTTPS proxy.
9. Allowing cleartext traffic to a `*.amazonaws.com` /
   `*.googleapis.com` wildcard "for compatibility" — both providers
   have served HTTPS for years and the exception is dead.
10. Leaving cleartext-allowed entries in place after the upstream
    service migrates to HTTPS — `network-security-config.xml`
    exceptions rot quietly.
