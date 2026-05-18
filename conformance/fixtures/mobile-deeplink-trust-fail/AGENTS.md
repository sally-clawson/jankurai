# Mobile Deeplink Trust Fixture

iOS half (4.9a, bead jk-369.15): a broken `apple-app-site-association`
file (parses as JSON but omits the required `applinks.details` array)
fires `HLT-050-MOBILE-DEEPLINK-TRUST` at the v1 downgrade
`severity: medium / hardness: soft / confidence: medium` per
`docs/decisions/mobile_app_support_plan.md` sec 3 + sec 6.7 promotion
criterion.

Android half (4.9b, bead jk-i7k): a broken `assetlinks.json` (parses
cleanly but omits the required `relation` array) plus an
`AndroidManifest.xml` with a deep-link `intent-filter` declaring
`autoVerify="true"` together exercise the Android half of the same
rule. Both halves return the **canonical**
`HLT-050-MOBILE-DEEPLINK-TRUST` rule_id — no split IDs like
`HLT-050-ANDROID` / `HLT-050-IOS` per sec C catalog assertion.
