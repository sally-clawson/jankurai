# Mobile A11y Fail

An RN screen ships an interactive `TouchableOpacity` with no
`accessibilityLabel`. The fixture exercises the §3 heuristic-soft
`HLT-051-MOBILE-A11Y` advisory:

- `apps/mobile/src/screens/CheckoutScreen.tsx` renders a
  `<TouchableOpacity onPress={...}>` without `accessibilityLabel`.

The finding is severity-low / hardness-soft / confidence-medium per the
heuristic contract; on its own HLT-051 does not trigger the standard
`fail_on = ["critical", "high"]` audit policy. The fixture's
`expected_audit_decision = "block"` reflects the same proof-receipt
gate the sibling `mobile-permissions-fail` and `mobile-secrets-fail`
fixtures hit — minimal fixture skeletons ship no CI proof receipts, so
the audit blocks on missing-lane-evidence while still surfacing
HLT-051 in `observed_rules`.
