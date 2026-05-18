# Mobile Secrets Fail

The changed `apps/mobile/src/screens/LoginScreen.tsx` file intentionally
ships a high-entropy-prefix secret literal inside React Native source.
With `apps/mobile/package.json` declaring `react-native` plus checked-in
`apps/mobile/ios/` + `apps/mobile/android/` directories,
`MobileSurface::detect` auto-detects `mobile_root = Some("apps/mobile")`
and `is_mobile_path` classifies `apps/mobile/src/screens/LoginScreen.tsx`
as a mobile path, so HLT-044-MOBILE-SECRETS fires and
HLT-010-SECRET-SPRAWL is suppressed (non-doubling contract per
`docs/decisions/mobile_app_support_plan.md` sec 6.1).
