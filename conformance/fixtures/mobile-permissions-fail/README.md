# Mobile Permissions Fail

Three surface halves each seed a permission with no matching justification
stanza in `agent/mobile-permissions.toml`:

- `apps/mobile/ios/Info.plist` declares `NSCameraUsageDescription`.
- `apps/mobile/android/AndroidManifest.xml` declares
  `android.permission.ACCESS_FINE_LOCATION`.
- `app.json`'s `expo.android.permissions` declares
  `android.permission.RECORD_AUDIO`.

All three findings carry `rule_id == "HLT-045-MOBILE-PERMISSIONS"`
(canonical, no split IDs) per `docs/decisions/mobile_app_support_plan.md`
sec 6.3 + sec C catalog assertion. The 4.3b bead jk-blv extends this
fixture with overdue + unknown-owner stanzas to exercise the remaining
two modes.
