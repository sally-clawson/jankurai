# Bad REACT NATIVE Behavior: Comprehensive Guide

This document organizes the worst REACT NATIVE behaviors that are inexcusable in production.

## Rules emitting from this doc

The mobile audit family emits the following rules against React Native surfaces.
Severity, hardness, and the cross-doc owner map live in
`docs/decisions/mobile_app_support_plan.md` §3 (the normative rule registry).

- `HLT-048-MOBILE-NATIVE-ARCH` — RN legacy architecture or non-Hermes on RN ≥ 0.82
  (reads `package.json` + `app.json`). Owner doc: this file.
- `HLT-051-MOBILE-A11Y` — heuristic accessibility-label coverage on RN screens.
  Owner doc: this file (cross-referenced from `BAD_MOBILE.md` Advisory).

Other mobile rules (`HLT-044`, `HLT-045`, `HLT-046`, `HLT-047`, `HLT-049`,
`HLT-050`) carry their canonical examples in `BAD_MOBILE.md`, `BAD_IOS.md`,
`BAD_ANDROID.md`, or `BAD_EXPO.md`; this catalog covers the RN-specific
anti-patterns those rules can incidentally surface, not the rules themselves.

## Known Best Practices

To counteract the anti-patterns listed below, ensure adherence to these core
REACT NATIVE best practices:

- **Stay on the New Architecture once you are on RN ≥ 0.82**: enable Fabric,
  TurboModules, and Hermes; do not opt back into the legacy bridge to dodge a
  migration cost.
- **Type the native boundary**: every native module, view manager, and JSI host
  object has a TypeScript interface or codegen spec that matches the native
  signature exactly. The JS side does not invent shapes the native side does
  not honor.
- **Pick navigation and list primitives that match the workload**: file-based
  routing for static URL structure, `FlashList` for long virtualized lists,
  Reanimated worklets for gestures and 60+ fps animation.
- **Treat `AsyncStorage` as a hint cache, not a database**: durable, encrypted,
  queryable, or large data goes through a real storage layer (MMKV, SQLite,
  Keychain/Keystore for secrets).
- **Keep animation work off the JS thread**: gesture handling, scroll-driven
  animation, and per-frame interpolation run on the UI thread via Reanimated
  worklets or native drivers, not via `setState` on every frame.
- **Cover screens with accessibility labels and roles**: every interactive
  element exposes `accessibilityLabel`, `accessibilityRole`, and (where
  relevant) `accessibilityState`, sized for the platform screen-reader contract.

## 1. Legacy architecture on RN ≥ 0.82

1. Shipping RN ≥ 0.82 with `newArchEnabled: false` in `app.json` without a
   dated, scoped migration ticket.
2. Setting `newArchEnabled: true` in `app.json` while leaving
   `expo.jsEngine: "jsc"` or a Podfile flag that disables Fabric/TurboModules.
3. Pinning `react-native` to a pre-0.82 patch line ("we are still on 0.81")
   while the rest of the dependency graph is on the latest major.
4. Carrying both a legacy bridge module and a TurboModule of the same name and
   letting build order decide which one resolves.
5. Suppressing the New Architecture incompatibility warnings from third-party
   libraries instead of upgrading or replacing them.
6. Mixing legacy `NativeModules.SomeModule.method(...)` call sites with codegen
   TurboModule call sites in the same package.
7. Disabling the New Architecture in CI ("the build is faster") while the
   production app ships with it enabled — or vice versa.
8. Committing a `react-native upgrade` that drops Fabric/TurboModules to "make
   the diff smaller" without an explicit rollback plan in the PR description.
9. Using `react-native@nightly` or a Git SHA in production to access an
   unreleased architecture feature.
10. Treating the New Architecture as opt-in per developer ("works on my
    machine") instead of a build-level invariant pinned in version control.
11. Shipping a Hermes-disabled debug build to QA and a Hermes-enabled release
    build to production so JS engine behavior is never tested in the path it
    ships in.
12. Claiming the app is on the New Architecture in marketing material while
    `package.json` still pins a pre-0.82 RN line.

## 2. Untyped native modules

1. Defining a TurboModule in TypeScript that returns `any` from every method.
2. Declaring a `NativeModules.X` shape as `any` and forwarding the value
   through the rest of the app untyped.
3. Hand-writing TypeScript types for a native module while the Objective-C /
   Kotlin signatures evolve without anyone updating the JS types.
4. Skipping codegen specs (`*NativeComponent.ts`, `*NativeModule.ts`) for
   first-party native modules because "the team knows the shape."
5. Using `// @ts-expect-error` over every `NativeModules.X.method(...)` call
   site instead of declaring the module's TypeScript interface once.
6. Passing arbitrary JSON across the bridge / JSI boundary without a Zod (or
   equivalent) schema validating the response on the JS side.
7. Casting bridge return values with `as` to a domain type the native code
   never promised.
8. Declaring native event payloads as `Record<string, unknown>` and forwarding
   them through `DeviceEventEmitter` without narrowing.
9. Mixing `requireNativeComponent('Foo')` with a hand-typed prop shape that
   does not match the codegen spec the native side actually consumes.
10. Hiding native-module argument coercion (`Number(x)` on the JS side because
    the native code expects `Int`) instead of declaring the type as `number`
    end-to-end.
11. Letting the native module's error shape leak through as `string | object`
    instead of a discriminated union with a code and a message.
12. Calling a native method that does not exist in the current binary
    ("only available on iOS") without a platform guard and without a typed
    `null` fallback.
13. Catching native-module errors with `catch (e: any)` and rethrowing without
    narrowing.
14. Marking every codegen spec field as optional ("just in case") so the JS
    side never has to handle missing values explicitly.
15. Returning `Promise<void>` from a native method that in fact returns a
    payload the JS side reads at the call site.

## 3. Manual navigation config where file-based routing applies

1. Hand-rolling a `Stack.Navigator` tree inside an Expo Router project instead
   of using `app/`-directory routing.
2. Duplicating the route definition twice: once in `app/_layout.tsx` and once
   in a `screens.config.ts` that the rest of the app reads.
3. Hardcoding screen paths as string literals (`navigation.navigate('Login')`)
   when typed routes (`Href<'/login'>`) are available.
4. Splitting one logical route across two registrations so that deep links and
   in-app navigation resolve to different components.
5. Maintaining a parallel `linking.config.ts` whose `screens` map drifts from
   the file-based layout.
6. Mixing `@react-navigation/native`'s manual `NavigationContainer` with Expo
   Router's automatic provider in the same tree.
7. Building dynamic routes by string-concatenating IDs (`/user/${id}`) without
   a typed route helper that validates `id` at the boundary.
8. Hiding tab/stack groups behind boolean feature flags read at module load
   time so route presence becomes non-deterministic.
9. Re-implementing modal presentation manually with `Modal` + `useState` when
   the router already exposes `presentation: 'modal'` routes.
10. Routing through a custom `Linking.addEventListener` URL parser in parallel
    with the router's built-in deep-link handler so both fire.
11. Forgetting to register a route in the typed routes manifest, then casting
    the navigation prop with `as never` to silence the type error.
12. Burying route guards inside individual screen components instead of
    declaring them in the layout file the router executes.
13. Shipping route names that differ from the URL slug (`Screen "UserProfile"`
    at `/u/:id`) so analytics and crash reports cannot correlate.

## 4. `FlatList` where `FlashList` belongs

1. Rendering a 10k-item list with `FlatList` and `windowSize={21}` instead of
   reaching for `@shopify/flash-list`.
2. Setting `initialNumToRender` to a number greater than the screen can show
   to "warm" the list, defeating virtualization on first paint.
3. Disabling `removeClippedSubviews` on Android because "items disappeared"
   instead of fixing the cell layout that broke clipping.
4. Using `getItemLayout` with a fixed height while the cell's real height
   varies per row.
5. Computing `keyExtractor` from the array index in a list where items can be
   reordered, inserted, or filtered.
6. Triggering `onEndReached` from a layout effect that fires on every
   re-render, paginating the list infinitely on mount.
7. Wrapping each cell in `React.memo` without a stable prop reference, so the
   memo never hits.
8. Allocating closures (`onPress={() => doThing(item.id)}`) in every cell
   render path of a 1k-item list.
9. Rendering heavy children (images, animations, charts) eagerly in
   off-screen cells instead of deferring with `InteractionManager` or
   `FlashList`'s `recycle` hooks.
10. Using nested vertical `FlatList`s instead of a single sectioned list or
    `FlashList` with `getItemType`.
11. Recomputing `data` with `.map` / `.filter` on every parent render so the
    list's identity changes every frame and virtualization resets.
12. Mounting a `FlatList` inside a `ScrollView` of the same axis.
13. Switching to `FlashList` without setting `estimatedItemSize` (or setting
    it to a value that does not match the rendered cells), reintroducing
    layout thrash.
14. Treating list performance regressions as a UI-thread problem when the
    actual cost is JS-thread reconciliation; profiling reveals the difference.

## 5. `AsyncStorage` as primary store

1. Treating `AsyncStorage` as the durable system of record for user-authored
   content.
2. Storing secrets (tokens, refresh tokens, API keys, session IDs, biometric
   templates) in `AsyncStorage` — Keychain/Keystore exist for this.
3. Storing large blobs (images, model files, multi-MB JSON) in
   `AsyncStorage` and reading them on the JS thread on every screen mount.
4. Building a query layer on top of `AsyncStorage` by reading all keys and
   filtering in JS, then calling it "our database."
5. Serializing class instances with `JSON.stringify` and assuming
   `JSON.parse` rehydrates them with their methods.
6. Writing to `AsyncStorage` synchronously inside a `render` / state update
   path and treating the unhandled promise as fire-and-forget.
7. Caching server-driven state without a TTL or invalidation rule so the app
   serves stale data forever after the first successful response.
8. Using `AsyncStorage` to share state between two RN apps in the same
   organization without a documented schema or migration contract.
9. Skipping the migration step when changing a key's shape, then crashing on
   `undefined.field` on next launch.
10. Calling `AsyncStorage.clear()` during sign-out and wiping unrelated app
    state in the process.
11. Logging full `AsyncStorage` contents in crash reports or analytics
    breadcrumbs.
12. Treating `AsyncStorage` round-trip latency as zero in tight loops
    (per-keystroke, per-frame).
13. Mixing `AsyncStorage` with a second key-value layer (MMKV, SQLite KV
    table) and writing to both inconsistently.
14. Persisting feature-flag values to `AsyncStorage` and never refreshing
    them, so a remote flag flip never reaches users who launched once.

## 6. Missing Hermes

1. Shipping RN ≥ 0.82 with `hermesEnabled: false` (Android `gradle.properties`)
   or `expo.jsEngine: "jsc"` (`app.json`) without a dated migration ticket.
2. Enabling Hermes for Android but leaving iOS on JSC because "we never
   tested Hermes on iOS."
3. Mixing Hermes and JSC across debug/release: debug runs JSC for faster
   reloads, release ships Hermes, so production-specific bugs never reproduce.
4. Disabling Hermes to work around a single third-party library's incompatibility
   instead of upgrading or vendoring the fix.
5. Shipping Hermes bytecode without running the Hermes-aware minifier and
   source-map upload step, breaking crash symbolication.
6. Leaving `hermes-engine` and `react-native` versions misaligned after a
   `react-native upgrade`.
7. Bundling JSC alongside Hermes in the same APK / IPA and shipping both.
8. Asserting Hermes-specific behavior (BigInt, Intl) without checking the
   pinned Hermes version's release notes.
9. Disabling Hermes in CI because "the cache is stale" and never re-enabling
   it before release.
10. Treating Hermes startup-time gains as a substitute for trimming the JS
    bundle.
11. Documenting "we use Hermes" in the README while `app.json` /
    `gradle.properties` say otherwise.

## 7. JS-bridge work in animation hot paths

1. Driving a 60 fps animation from `useState` + `setTimeout` / `setInterval`
   on the JS thread.
2. Computing per-frame interpolation in a `useEffect` that depends on the
   current animated value, causing a JS round-trip every frame.
3. Using `Animated.Value` without `useNativeDriver: true` for transforms and
   opacity changes that the native driver supports.
4. Reading layout (`measure`, `getBoundingClientRect`-equivalent) inside an
   animation frame callback so every frame pays for a native round-trip.
5. Logging from inside a Reanimated worklet or animation callback at 60+ Hz.
6. Building a gesture handler with `PanResponder` and JS-side math instead of
   `react-native-gesture-handler` + Reanimated worklets.
7. Dispatching Redux/Zustand actions on every frame of a scroll-driven
   animation.
8. Calling a native module from inside an animation frame.
9. Using `requestAnimationFrame` to schedule layout updates that the native
   driver could perform autonomously.
10. Triggering re-render of an entire screen on every value change of an
    animated counter instead of isolating the animated component.
11. Sampling sensor data (accelerometer, gyroscope) at the native side's full
    rate and serializing every sample across the bridge to JS.
12. Treating "the animation looks fine on a flagship Pixel" as proof the
    animation runs at 60 fps on mid-range Android.

## 8. Missing Reanimated worklet annotations

1. Writing a function intended to run on the UI thread without the
   `'worklet'` directive on its first line.
2. Calling a non-worklet helper from inside a worklet without
   `runOnJS(...)`, then debugging "ReferenceError" reports from production.
3. Using `runOnJS(...)` for high-frequency callbacks (per-frame, per-gesture-
   tick) so every gesture event crosses the bridge.
4. Importing a module that has side effects into a worklet, breaking the
   "pure function" contract Reanimated assumes.
5. Sharing a regular `useRef` value with a worklet instead of `useSharedValue`,
   then reading `undefined` on the UI thread.
6. Mutating a `SharedValue` from a non-worklet without going through
   `runOnUI(...)` and assuming the mutation propagates atomically.
7. Capturing a closure variable in a worklet that the bundler tree-shakes
   away from the UI-thread context.
8. Mixing `react-native-reanimated@2` worklets with `@3` worklet semantics in
   the same screen.
9. Using `useAnimatedStyle` whose worklet calls a regular JS function on every
   frame, defeating the off-thread benefit.
10. Catching errors inside a worklet with `try/catch` and silently swallowing
    them, so UI-thread bugs never surface in crash reports.
11. Declaring a `useAnimatedGestureHandler` callback without `'worklet'` on
    its inner handlers (`onStart`, `onActive`, `onEnd`) — the wrapper does
    not propagate the directive.
12. Shipping a Reanimated upgrade that flips worklet semantics without
    re-auditing every worklet for the new contract.
