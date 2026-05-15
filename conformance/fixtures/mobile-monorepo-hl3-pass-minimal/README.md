# Mobile Monorepo HL3 Pass Minimal

Minimal monorepo fixture proving the §6.1 sub-root auto-detect works
WITHOUT the `--mobile-root` flag: `MobileSurface` must pick up the
`apps/mobile/` mobile project (react-native + `ios/` + `android/`) and
emit zero `HLT-044`..`HLT-051` findings.
