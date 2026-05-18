# Mobile Deeplink Trust Fail

A broken `apple-app-site-association` (AASA) manifest seeds the iOS half
of `HLT-050-MOBILE-DEEPLINK-TRUST` per `docs/decisions/mobile_app_support_plan.md`
sec 6.7 promotion criterion:

- `apps/mobile/ios/apple-app-site-association` parses as JSON cleanly
  but omits the required `applinks.details` array. Apple's OS-level
  Universal-Link verification would fail silently in production —
  the OS falls back to opening the URL in the browser and the
  deep-link feature is effectively broken.

The HLT-050 finding carries the canonical `rule_id ==
"HLT-050-MOBILE-DEEPLINK-TRUST"` (no split IDs) per sec C catalog
assertion. The fixture-local `agent/audit-policy.toml` includes
`medium` in `fail_on` so the seeded finding triggers the expected
`block` audit decision (v1 ships at `severity: medium` per the sec 3
v1 downgrade — promotion to `severity: high` requires the §6.7
validity contract: live CDN validation, `appIDs`-vs-`Info.plist`
bundle-ID match, cert fingerprints).

The Android half (`assetlinks.json` validity) lands in bead jk-i7k
(4.9b) and extends this fixture's `apps/mobile/android/` surface.
