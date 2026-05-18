# Web-React No-Mobile-Findings

Minimal TypeScript + React (web) mini-repo with `react` but **not**
`react-native` in `package.json`, no `app.json`, and no native targets.
Negative-gating fixture catching the "any React looks like RN"
regression in `has_rn` directly.

The fixture additionally seeds an intentionally weak `tsconfig.json`
(`"strict": false`) so an `HLT-031-TYPESCRIPT-BAD-BEHAVIOR` finding
fires reliably. The §H runner assertion uses this to prove
`observed_rules` is **non-empty** — otherwise the test would go green
even if the audit engine short-circuited the whole pipeline.
