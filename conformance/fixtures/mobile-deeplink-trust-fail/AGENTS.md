# Mobile Deeplink Trust Fixture

iOS half (4.9a, bead jk-369.15): a broken `apple-app-site-association`
file (parses as JSON but omits the required `applinks.details` array)
fires `HLT-050-MOBILE-DEEPLINK-TRUST` at the v1 downgrade
`severity: medium / hardness: soft / confidence: medium` per
`docs/decisions/mobile_app_support_plan.md` sec 3 + sec 6.7 promotion
criterion. The Android half (`assetlinks.json`) lands in 4.9b
(bead jk-i7k) and extends this fixture's Android surface.
