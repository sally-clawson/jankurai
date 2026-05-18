# Mobile Privacy-Manifest Fail

The `apps/mobile/ios/` directory ships an `Info.plist` but no
`PrivacyInfo.xcprivacy`. With `apps/mobile/package.json` declaring
`react-native` plus checked-in `apps/mobile/ios/` + `apps/mobile/android/`
directories, `MobileSurface::detect` auto-detects
`mobile_root = Some("apps/mobile")` and `has_ios_target == true`, so the
HLT-046-MOBILE-PRIVACY-MANIFEST v1 detector fires its `condition:
file-missing` case (per `docs/decisions/mobile_app_support_plan.md` sec
3 v1 downgrade + sec 6.7).

The detector lives in
`crates/jankurai/src/audit/language_rules/mobile_ios.rs` and ships at
`hardness: soft, confidence: medium` in v1; promotion to
`hardness: hard, confidence: high` is gated on the v2 API-call coverage
contract in §6.7.
