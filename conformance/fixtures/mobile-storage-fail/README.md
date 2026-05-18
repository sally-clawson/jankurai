# Mobile Storage Fail

The changed `apps/mobile/src/screens/LoginScreen.tsx` file intentionally
calls `AsyncStorage.setItem("user_password", ...)`. With
`apps/mobile/package.json` declaring `react-native` plus checked-in
`apps/mobile/ios/` + `apps/mobile/android/` directories,
`MobileSurface::detect` auto-detects `mobile_root = Some("apps/mobile")`
and HLT-047-MOBILE-STORAGE classifies the literal `"user_password"`
storage key as `looks_like_credential` per
`docs/decisions/mobile_app_support_plan.md` sec 7.1.
