# Mobile Native Arch Fail

The `apps/mobile/package.json` file declares `react-native ^0.82.0` —
above the HLT-048-MOBILE-NATIVE-ARCH version floor — while the sibling
`apps/mobile/app.json` ships `expo.newArchEnabled: false` AND
`expo.jsEngine: "jsc"`. With `apps/mobile/package.json` listing
`react-native` plus checked-in `apps/mobile/ios/` and
`apps/mobile/android/` directories, `MobileSurface::detect`
auto-detects `mobile_root = Some("apps/mobile")`, sets `has_rn = true`,
and HLT-048 fires against the legacy-architecture + non-Hermes config
per `docs/decisions/mobile_app_support_plan.md` sec 3 + sec 6.1.
