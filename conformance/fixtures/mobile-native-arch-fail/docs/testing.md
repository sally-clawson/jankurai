# Testing

HLT-048 proof would flip `expo.newArchEnabled: true` and
`expo.jsEngine: "hermes"` in `apps/mobile/app.json`, then re-run the
mobile fast lane to verify the legacy-arch finding clears.
