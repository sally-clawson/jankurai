# Architecture

Fixture for HLT-049 mobile-bundle-size Android regression. Monorepo
`apps/mobile/` layout (`apps/mobile/package.json` declaring
`react-native`, `apps/mobile/ios/`, `apps/mobile/android/`) drives
`MobileSurface` auto-detection to `mobile_root = Some("apps/mobile")`
with `has_rn = true` — the HLT-049 required-field gate.

The `agent/baselines/main.bundle-size.android.json` baseline and
`agent/baselines/current.bundle-size.android.json` current-measurement
file together exercise the regression branch: `current.total_bytes >
baseline.total_bytes` per the §6.5 strict-inequality contract.

Only the Android baseline/current pair is present. The iOS baseline is
absent so the detector skip-silents on that platform per the §6.5
absent-baseline rule — keeping the per-platform finding count
unambiguous for the §6.6 independent-invocation design.
