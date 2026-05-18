# Architecture

Fixture for HLT-047 mobile-storage evidence. Monorepo `apps/mobile/`
layout (`apps/mobile/package.json` declaring `react-native`,
`apps/mobile/ios/`, `apps/mobile/android/`) drives `MobileSurface`
auto-detection to `mobile_root = Some("apps/mobile")`.
