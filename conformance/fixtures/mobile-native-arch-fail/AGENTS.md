# Mobile Native Architecture Fixture

React Native projects on >= 0.82 must opt into the New Architecture
(Fabric + TurboModules) AND Hermes. Flip `newArchEnabled: true` in
`app.json` (top-level or under `expo`) and remove the explicit `jsc`
JS-engine choice (`expo.jsEngine: "hermes"`) before audit.
