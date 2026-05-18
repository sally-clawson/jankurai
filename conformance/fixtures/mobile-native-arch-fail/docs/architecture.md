# Architecture

Fixture for HLT-048 RN native-architecture evidence. RN-bare monorepo
layout (`apps/mobile/package.json` declaring `react-native ^0.82.0`,
`apps/mobile/ios/`, `apps/mobile/android/`) drives `MobileSurface`
auto-detection to `mobile_root = Some("apps/mobile")`. The sibling
`apps/mobile/app.json` declares `expo.newArchEnabled: false` AND
`expo.jsEngine: "jsc"` — both legs of the HLT-048 risk predicate fire.
