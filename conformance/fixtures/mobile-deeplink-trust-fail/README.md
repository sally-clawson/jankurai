# Mobile Deeplink Trust Fail

Broken iOS `apple-app-site-association` (AASA) and Android `assetlinks.json`
manifests seed both halves of `HLT-050-MOBILE-DEEPLINK-TRUST` per
`docs/decisions/mobile_app_support_plan.md` sec 6.7 promotion criterion:

- `apps/mobile/ios/apple-app-site-association` parses as JSON cleanly
  but omits the required `applinks.details` array. Apple's OS-level
  Universal-Link verification would fail silently in production —
  the OS falls back to opening the URL in the browser and the
  deep-link feature is effectively broken.
- `apps/mobile/.well-known/assetlinks.json` parses as JSON cleanly
  but every association entry omits the required `relation` array.
  Google's OS-level App-Link verification (`android:autoVerify="true"`
  in `apps/mobile/android/AndroidManifest.xml`) would fail silently —
  the OS falls back to the deep-link disambiguation dialog and the
  verified-link feature is effectively broken.

Both findings carry the canonical `rule_id ==
"HLT-050-MOBILE-DEEPLINK-TRUST"` (no split IDs like `HLT-050-IOS` /
`HLT-050-ANDROID`) per sec C catalog assertion. The fixture-local
`agent/audit-policy.toml` includes `medium` in `fail_on` so the seeded
findings trigger the expected `block` audit decision (v1 ships at
`severity: medium` per the sec 3 v1 downgrade — promotion to
`severity: high` requires the §6.7 validity contract: live CDN
validation, `appIDs`-vs-`Info.plist` bundle-ID match for iOS,
package-name + SHA-256 cert-fingerprint match for Android).
