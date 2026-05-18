# Fixture architecture

A monorepo `apps/mobile/` React Native app whose `CheckoutScreen.tsx`
ships a `TouchableOpacity` without an `accessibilityLabel`. The §3
heuristic `HLT-051-MOBILE-A11Y` rule fires at severity low / hardness
soft / confidence medium per the bead jk-369.16 (4.10) contract.
