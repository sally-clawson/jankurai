# Fixture architecture

iOS half of `HLT-050-MOBILE-DEEPLINK-TRUST`: a broken
`apple-app-site-association` file (parses as JSON but omits the
required `applinks.details` array) under `apps/mobile/ios/`. The v1
detector (bead jk-369.15, 4.9a) flags this as
`reason: missing-applinks` with `mobile_platform: ios`. The Android
half (`assetlinks.json` validity) lands in bead jk-i7k (4.9b) and
extends `apps/mobile/android/` with a paired broken-assetlinks
fixture.
