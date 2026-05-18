# Mobile Bundle Size iOS Fail

Per `docs/decisions/mobile_app_support_plan.md` sec 6.5 + sec 6.6 §C row
for HLT-049 iOS sub-case (lines 1655-1657). Single-platform fixture: only
the iOS baseline + current pair carry a real regression. The Android
baseline is intentionally absent so the audit's HLT-049 detector
skip-silents on that side (sec 6.5 absent-baseline rule), keeping the
per-platform finding count unambiguous.

The captured-bundle is committed at two locations:

- `captured-bundle.ios.json` at the fixture root — this is the
  canonical fixture-side artifact the `--current-bundle-size` flag
  (deferred to jk-369.13 / sub-commit 4.7b) will point at.
- `agent/baselines/current.bundle-size.ios.json` — the default
  detector lookup path used while the flag is not yet wired.

Both files have identical content. Once the flag lands in 4.7b, the
duplicate at the default path can be removed and the conformance run
switched to the flag-form invocation.

Baseline iOS bundle size: 1,000,000 bytes.
Current iOS bundle size: 1,500,000 bytes (+500,000 over baseline).

HLT-049 fires on the regression with severity `medium` / hardness
`soft` per the §3 rule catalog. The fixture's overall `audit_decision`
ends up `block` because the minimal mini-repo shape also trips other
governance rules — that's the expected fail-fixture conformance shape
(block / block). The HLT-049 contract under test is "the rule fires
when the strict-inequality regression is present"; the `expected_rules`
list pins the HLT-049 emission while the decision check pins the
surrounding fail-fixture shape.
