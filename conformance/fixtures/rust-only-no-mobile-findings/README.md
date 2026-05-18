# Rust-Only No-Mobile-Findings

Minimal Rust + Postgres mini-repo with no `package.json`, no `ios/`,
no `android/`, and no `app.json`. Negative-gating fixture proving that
mobile detectors `HLT-044`..`HLT-051` do not fire on non-mobile repos.
Catches the regression where a presence check is silently weakened
(e.g. a future detector keys on `Cargo.toml` instead of consulting
`MobileSurface`).
