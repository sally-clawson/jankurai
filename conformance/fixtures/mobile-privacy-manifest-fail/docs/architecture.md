# Architecture

Fixture for HLT-046 mobile privacy-manifest evidence. Monorepo RN layout
(`apps/mobile/package.json` declaring `react-native`, `apps/mobile/ios/`,
`apps/mobile/android/`) drives `MobileSurface` auto-detection. The
`ios/` directory deliberately omits `PrivacyInfo.xcprivacy` so the v1
HLT-046 detector's `condition: file-missing` sub-condition fires.
