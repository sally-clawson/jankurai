# Bad Mobile Behavior (cross-platform)

This document covers cross-platform mobile anti-patterns that Jankurai's mobile
detector pack treats as high-confidence audit signals when they appear in
active mobile-app source (React Native, Expo-managed, bare-RN, or
platform-native subprojects).

## Rules emitting from this doc

Rules in the mobile family that point readers here:

| Rule ID | Topic | Tier |
|---|---|---|
| `HLT-044-MOBILE-SECRETS` | Secrets / signing material in client bundles or assets | hard |
| `HLT-045-MOBILE-PERMISSIONS-DRIFT` | Manifest permission requests with no owner-map approval | hard |
| `HLT-046-MOBILE-PRIVACY-MANIFEST-GAP` | Missing or stale `PrivacyInfo.xcprivacy` entries | soft |
| `HLT-047-MOBILE-STORAGE` | Plaintext storage of credential/token/session/PII material on-device | hard |
| `HLT-048-MOBILE-CERT-PINNING-GAP` | Missing certificate pinning on sensitive-API hosts | advisory |
| `HLT-049-MOBILE-BUNDLE-REGRESSION` | Bundle-size regression beyond per-platform baseline | soft |
| `HLT-050-MOBILE-DEEPLINK-TRUST` | Untrusted deep-link / Universal-Link / App-Link handler | hard |
| `HLT-051-MOBILE-A11Y-MISSING-LABEL` | Interactive component with no accessibility label | advisory |

The rule registry (`crates/jankurai/src/audit/rules.rs`) is the canonical
source for category, lane, cap key, and status fields. This doc covers the
catalog content the rules point at.

## Known Best Practices

Use these practices to avoid mobile anti-patterns surfacing as audit findings:

- Keep secrets and signing material out of the JavaScript bundle and out of
  any client-side asset. The only "client-side" credential acceptable in v1
  is a build-time public identifier (e.g. Expo's `EXPO_PUBLIC_*` env-var
  convention), and even then never a private key.
- Prefer platform secure-storage APIs over plaintext key-value stores for any
  identifier that looks like a credential, token, session, or PII shape: iOS
  Keychain, Android EncryptedSharedPreferences or Keystore, or Expo
  SecureStore on top of those.
- Pin manifest permissions to the smallest workable set; every entry in
  `agent/mobile-permissions.toml` carries an owner and a justification.
- Validate every deep-link, Universal-Link, and App-Link target server-side
  before acting on it; treat the link payload as untrusted input.
- Maintain a per-platform bundle-size baseline under `agent/baselines/`; treat
  unexplained growth as a regression, not a routine merge.
- Ship `PrivacyInfo.xcprivacy` entries that match the SDK and API surface the
  app actually uses; stale or missing entries surface in the audit.
- Run the mobile lane locally before pushing: `cargo run -p jankurai -- audit .`
  exercises the same detectors CI runs.

## Never Excused Hard Classes

The mobile detector pack treats these as hard classes when they appear in
active mobile source. They affect score and apply hard caps. They are
reserved for high-confidence evidence only.

1. **HLT-044 — secrets or signing material in client bundles or assets.** A
   string literal in active mobile source whose shape matches a known
   secret-prefix pattern (see "HLT-044 Remediation" below for the enumerated
   pattern IDs).
2. **HLT-045 — manifest permission drift.** An iOS `Info.plist` usage-string
   key or an Android `<uses-permission>` entry that has no matching approved
   stanza in `agent/mobile-permissions.toml`.
3. **HLT-047 — plaintext on-device storage of sensitive material.** A
   storage-key identifier (e.g. `AsyncStorage.setItem(...)`,
   `SharedPreferences.edit().putString(...)`, `UserDefaults.standard.set(...)`)
   whose key name matches one of the four pattern classes in "HLT-047
   Pattern classes" below.
4. **HLT-050 — untrusted deep-link / Universal-Link / App-Link handler.** A
   deep-link target reached without server-side validation, or a manifest
   that binds a link host without the matching domain-association file
   (`apple-app-site-association`, `assetlinks.json`).

These hard classes can be suppressed in narrow, documented cases — see the
allowlist sections under HLT-044 and HLT-047 below — but the preferred
response is always the underlying fix, not the suppression.

## Advisory Classes

The detector pack also emits soft-tier or advisory-tier findings that are
useful to review but not strong enough to hard-fail:

1. **HLT-046 — privacy-manifest gap.** Missing or stale
   `PrivacyInfo.xcprivacy` entries for an API the app calls.
2. **HLT-048 — cert-pinning gap.** A sensitive-API host fetched without
   certificate pinning configured.
3. **HLT-049 — bundle-size regression.** A platform bundle that grew beyond
   the per-platform baseline in `agent/baselines/main.bundle-size.*.json`.
4. **HLT-051 — missing accessibility label.** An interactive component
   (button, pressable, link) with no accessibility label.

These findings are surfaced in the audit summary and PR review surfaces but
do not apply a hard score cap on their own.

## HLT-044 — Secrets / signing material in client bundles

HLT-044 reuses the HLT-010 secret-pattern matcher family and gates emission
on the mobile-surface predicates (`has_rn`, `has_expo_managed`,
`has_ios_target`, `has_android_target`). A hit in a non-mobile repo fires
under HLT-010 alone; a hit in mobile source fires under HLT-044 only —
HLT-044 and HLT-010 do not double-score.

The evidence redaction contract (sec 7.1 of
`docs/decisions/mobile_app_support_plan.md`) requires that the audit artifact
never carry the matched secret value — only a stable `pattern: <pattern-id>`
identifier, the file path, and a byte range a reviewer with repo access can
use to read the source directly.

### Pattern classes

Pattern IDs are enumerated in `crates/jankurai/src/audit/secret_patterns.rs`
(or the existing HLT-010 matcher module, until the matcher is extracted into
its own module per the mobile-support plan). Each pattern-id below has a
stable identifier that appears in evidence as `pattern: <id>`.

#### `aws_access_key_id`

AWS access-key identifiers (`AKIA` prefix followed by 16 uppercase
alphanumeric characters). Matches the canonical AWS access-key-ID shape.

##### Remediation

- **Rotate the key.** Treat any commit-history exposure as a compromise; the
  matched value is in git history even if you delete the line. Rotate the
  IAM credential and audit CloudTrail for usage from unknown sources.
- **Move to a server-side secret store.** Mobile clients should never carry
  long-lived AWS credentials. Use a backend-issued short-lived STS token
  fetched per session, or an authenticated proxy that holds the credential
  server-side.
- **If a build-time public identifier is genuinely required**, use an env
  var loaded via the mobile build system (`EXPO_PUBLIC_*` for Expo,
  `process.env.*` wired through `react-native-config` or `babel-plugin-dotenv`
  for bare RN). Never check the value into source.

```diff
- const s3 = new S3Client({
-   credentials: {
-     accessKeyId: "AKIAIOSFODNN7EXAMPLE",
-     secretAccessKey: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
-   },
- });
+ // Fetch short-lived STS credentials from the backend per session.
+ const { accessKeyId, secretAccessKey, sessionToken } = await api.getS3Credentials();
+ const s3 = new S3Client({ credentials: { accessKeyId, secretAccessKey, sessionToken } });
```

#### `stripe_live_secret`

Stripe live-mode secret keys (`sk_live_` prefix). These are full-power API
credentials and must never appear in a client bundle.

##### Remediation

- **Rotate immediately** via the Stripe dashboard; assume any committed
  value is compromised the moment it lands in a public or third-party-CI
  artifact.
- **Move the credential server-side.** Stripe's client-side SDKs use the
  publishable key (`pk_live_` / `pk_test_`); the secret key belongs on the
  backend. Replace any client-side use with a call to your own backend,
  which holds the secret key and brokers the Stripe API call.
- **Use Keychain (iOS) / EncryptedSharedPreferences (Android) for the
  server-issued session token** the client uses to authenticate against
  your backend — never the Stripe secret key.

```diff
- // apps/mobile/src/payments/stripe.ts
- const stripe = new Stripe("sk_live_51Hxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
- const charge = await stripe.charges.create({ amount, currency, source });
+ // apps/mobile/src/payments/stripe.ts
+ // The Stripe secret key stays on the backend; the client calls our API.
+ const charge = await api.post("/payments/charge", { amount, currency, source });
```

#### `generic_high_entropy`

Catch-all for high-entropy literal credentials with a recognized prefix
shape but no specific provider attribution: GitHub personal-access tokens
(`ghp_*`), Slack bot/user/access tokens (`xoxb-*`, `xoxa-*`, `xoxp-*`),
generic OpenAI-shape secret keys (`sk-*`), JWT-prefix tokens (`eyJ*`), and
PEM-encoded private-key blocks (`-----BEGIN ... PRIVATE KEY-----`).

##### Remediation

- **Rotate the underlying credential** with the issuing service before
  removing the source line; the value is already in git history.
- **Move to a server-side secret store + short-lived client token.** The
  mobile client should authenticate to your backend and receive a
  short-lived session token, never carry a long-lived provider credential.
- **Store the per-session token in platform secure storage**, not in a
  plaintext key-value store. iOS Keychain (`SecItemAdd`) or Android
  EncryptedSharedPreferences; on Expo, `expo-secure-store`'s
  `SecureStore.setItemAsync` wraps both.
- **For build-time public identifiers** (analytics IDs, public API keys
  intended to be exposed), use the env-var conventions documented above —
  these do not fire HLT-044 because they are not literal credentials.

```diff
- // apps/mobile/src/api/github.ts
- const token = "ghp_AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
- await fetch("https://api.github.com/user", { headers: { Authorization: `token ${token}` } });
+ // apps/mobile/src/api/github.ts
+ // Fetch a short-lived GitHub OAuth token from our backend per session.
+ const { token } = await api.get("/auth/github-token");
+ await SecureStore.setItemAsync("github_session_token", token);
+ await fetch("https://api.github.com/user", { headers: { Authorization: `token ${token}` } });
```

### HLT-044 Allowlist signal taxonomy

`agent/mobile-allowlist.toml` accepts narrow, time-bounded suppression of
HLT-044 findings for test-fixture and example-corpus paths (see
`docs/decisions/mobile_app_support_plan.md` sec 6.8 for the schema). An
adopter encounters the allowlist surface in three contexts:

1. **In the audit's free-text markdown summary** — the "Suppressed-count
   summary" line(s) appear once per rule that suppressed anything. Read
   these as informational hygiene metrics, not findings: a count of zero
   means no suppression happened; a count that spikes between audits
   (e.g. 2 → 47) signals an over-broad new entry, worth a spot-check.
2. **In the audit's `repo-score.json` findings list** — the five `mode:
   allowlist-*` finding modes appear as normal HLT-044 or HLT-047
   findings with a `mode:` evidence label. Treat these as first-class
   actionable: each row in the table below has a "What to do" cell that
   points at the canonical fix.
3. **On a PR adding a new `[[entry]]` row** — `mode: allowlist-overbroad`
   is the one to anticipate: it fires when the proposed glob is too
   wide. If you see it before merging your PR, narrow the glob (or
   split into multiple per-directory entries) before review.

**Bootstrap pointer.** First-allowlist adopters use the
`agent/allowlist-justifications.md` stub scaffolded by `jankurai init` (see
sec 6.8 "Bootstrap path for fresh-repo adopters" in the plan). Every "What
to do" cell below that references "justification" or "documentation" points
at headings inside that stub.

| Signal label | Trigger | Severity / hardness | Check_id / mode | What to do |
|---|---|---|---|---|
| Suppressed-count summary | Audit summary line `HLT-XXX allowlist-suppressed: N matches across M entries` | informational (not a finding) | — | Compare N against the previous audit's count. A stable count = healthy; a spike = investigate the recently-added entry. |
| Overdue entry | `[[entry]]` row's `expires` date is in the past | low / soft | `HLT-044-MOBILE-SECRETS` or `HLT-047-MOBILE-STORAGE`; `mode: allowlist-overdue` | Update `expires` to a near-future date (typically +6 to +12 months) and re-confirm the justification heading in `agent/allowlist-justifications.md` still applies; or remove the entry if the suppression is no longer needed. Entry continues to suppress until the operator decides. |
| Unknown owner | `[[entry]]` row's `owner` field names a team ID not in `agent/owner-map.json` | medium / soft | `HLT-044-MOBILE-SECRETS` or `HLT-047-MOBILE-STORAGE`; `mode: allowlist-unknown-owner` | Either (a) add the team to `agent/owner-map.json` (preferred — the team should genuinely exist), or (b) change `owner` to a real team ID already present in the owner-map. Closes the bypass where an invented owner string self-approves an allowlist entry without owner-map review. |
| Malformed entry | `[[entry]]` row missing required field, `rule_id` outside enum, or HLT-047 `path_glob` containing `**` | high / hard | `HLT-044-MOBILE-SECRETS` or `HLT-047-MOBILE-STORAGE`; `mode: allowlist-malformed` | Fix the stanza per the schema (`schemas/mobile-allowlist.schema.json`). The malformed entry is **not** honored (suppression does not apply), so the underlying HLT-044 or HLT-047 trigger fires until the stanza is fixed. Run `jankurai audit` locally to confirm the stanza parses before re-pushing. |
| Overbroad entry / aggregate over-use | Per-entry suppression count ≥10, glob depth ≤2 below mobile root, or cumulative ratio >0.5 | medium / soft | `HLT-044-MOBILE-SECRETS`; `mode: allowlist-overbroad` (HLT-044 only — HLT-047's no-`**` constraint already prevents the glob-depth class, and HLT-047 use is per-key, not bulk) | Narrow the glob (e.g. from `apps/mobile/src/**` to `apps/mobile/src/legacy/**`), split the entry into per-directory entries, or migrate to genuine secure storage and remove the allowlist entry. The suppression continues until the operator narrows. See `BAD_MOBILE.md` HLT-044 Remediation for migration patterns. |
| File-level malformed | Top-level TOML parse error in `agent/mobile-allowlist.toml` | high / hard | `HLT-044-MOBILE-SECRETS`; `mode: allowlist-file-malformed` | Fix the TOML syntax — typically a missing closing bracket, unbalanced quotes, or a stray comma. **All allowlist suppression is disabled** for the run — every HLT-044 and HLT-047 candidate emits normally until the file parses. Test locally with `cargo run -p jankurai -- audit .` before pushing. |

**Reviewer skepticism note.** Allowlist entries are an escape valve, not a
default response. A reviewer on a PR that adds an HLT-044 allowlist entry
should ask: can we move the credential server-side instead? Suppression is
the third remediation path, not the first.

## HLT-047 — Plaintext on-device storage of sensitive material

HLT-047 fires on storage-key identifiers passed to plaintext key-value
stores (`AsyncStorage`, `UserDefaults`, `SharedPreferences`, `localStorage`
under React Native Web) when the key name matches one of the pattern classes
below. The detector is a heuristic over the key name — the actual stored
value is never inspected. False positives cluster on individual feature-flag
or display-only state keys.

The evidence redaction contract (sec 7.1) requires that the audit artifact
carry only a stable `storage-key-pattern: <pattern-id>` identifier, the
call-site file path, and a byte range — never the matched key name itself.
A reviewer with repo access can read the key directly from the source file;
the audit artifact is safe to ship into third-party-CI storage.

### Pattern classes

Four stable pattern IDs, evaluated in the order below (first match wins —
later patterns are not checked once a match fires; this guarantees one
pattern-id per finding):

| Pattern ID | Trigger regex (case-insensitive, anchored to key-name word) | Example keys |
|---|---|---|
| `looks_like_credential` | `\b(secret\|password\|passwd\|priv(ate)?_?key\|api_?key\|access_?key\|client_?secret)\b` | `customer_secret`, `stripe_api_key`, `oauth_client_secret` |
| `looks_like_token` | `\b(token\|bearer\|jwt\|refresh_?token\|access_?token\|auth_?token)\b` | `access_token`, `refresh_token`, `bearer_jwt` |
| `looks_like_session` | `\b(session\|cookie\|csrf\|xsrf\|sid)\b` | `session_id`, `csrf_token`, `auth_cookie` |
| `looks_like_pii` | `\b(ssn\|tax_?id\|national_?id\|passport\|dob\|birth_?date\|credit_?card\|ccnum)\b` | `ssn`, `dob`, `credit_card_num` |

The dispatch order (credential → token → session → pii) is load-bearing: a
key named `session_token` matches both `looks_like_token` and
`looks_like_session`, and the credential→token→session→pii order biases
toward the more security-sensitive class. Changing the order is a deliberate
design decision requiring a sec 7.1 edit, not an implementation tweak.

#### `looks_like_credential`

Storage keys whose name contains a credential-shape word: `secret`,
`password`, `private_key`, `api_key`, `access_key`, `client_secret`.

##### Remediation

- **Secure-storage replacement.** Migrate the value into platform secure
  storage:
  - **iOS** — Keychain via `SecItemAdd` / `SecItemCopyMatching`. From RN
    bridge, use `react-native-keychain` or, on Expo, `expo-secure-store`'s
    `SecureStore.setItemAsync` (which delegates to Keychain).
  - **Android** — EncryptedSharedPreferences (Jetpack Security) or Keystore
    directly. From RN bridge, `react-native-keychain` and
    `expo-secure-store` both wrap EncryptedSharedPreferences.
  - **Expo** — `expo-secure-store` covers both platforms with a single API.
- **For build-time public identifiers** (analytics public keys, etc.), use
  env vars wired through the build system (`EXPO_PUBLIC_*`,
  `react-native-config`) instead of `AsyncStorage`.
- **Suppression path (tight glob only).** A per-key false-positive (e.g. a
  feature-flag key whose name happens to contain `secret_mode`) may be
  suppressed via `agent/mobile-allowlist.toml` with `rule_id =
  "HLT-047-MOBILE-STORAGE"` and an exact-file `path_glob` (no `**`
  segments). Genuine secure-storage migration is the preferred path.

```diff
- // apps/mobile/src/auth/store.ts
- import AsyncStorage from "@react-native-async-storage/async-storage";
- await AsyncStorage.setItem("oauth_client_secret", clientSecret);
+ // apps/mobile/src/auth/store.ts
+ import * as SecureStore from "expo-secure-store";
+ await SecureStore.setItemAsync("oauth_client_secret", clientSecret);
```

#### `looks_like_token`

Storage keys whose name contains a token-shape word: `token`, `bearer`,
`jwt`, `refresh_token`, `access_token`, `auth_token`.

##### Remediation

- **Secure-storage replacement.** Tokens go in the same Keychain /
  EncryptedSharedPreferences / SecureStore surfaces as credentials. The
  iOS Keychain API to use is `SecItemAdd`; on Android,
  EncryptedSharedPreferences via Jetpack Security.
- **Prefer short-lived tokens.** A short-lived access token + a securely
  stored refresh token is safer than a long-lived bearer token in any
  store. Refresh tokens belong in Keychain / EncryptedSharedPreferences;
  access tokens can stay in-memory between refreshes.
- **Suppression path (tight glob only).** A per-key false-positive may be
  suppressed via `agent/mobile-allowlist.toml` with an exact-file
  `path_glob` (no `**` segments). The reviewer skepticism note applies.

```diff
- // apps/mobile/src/auth/session.ts
- import AsyncStorage from "@react-native-async-storage/async-storage";
- await AsyncStorage.setItem("access_token", accessToken);
- await AsyncStorage.setItem("refresh_token", refreshToken);
+ // apps/mobile/src/auth/session.ts
+ import * as SecureStore from "expo-secure-store";
+ // Refresh token persists across launches; access token stays in memory.
+ await SecureStore.setItemAsync("refresh_token", refreshToken);
+ memorySession.accessToken = accessToken;
```

#### `looks_like_session`

Storage keys whose name contains a session-shape word: `session`, `cookie`,
`csrf`, `xsrf`, `sid`.

##### Remediation

- **Secure-storage replacement.** Session identifiers should live in memory
  only across the app lifecycle, or in iOS Keychain with the
  `kSecAttrAccessibleAfterFirstUnlock` accessibility class (so the value is
  protected when the device is locked but available across backgrounding).
  On Android, EncryptedSharedPreferences with `MasterKey` covers the
  equivalent threat model.
- **Never sync session IDs to the cloud.** iCloud Keychain Sync and Android
  backup must be disabled for session-store entries; the API names above
  accept attributes that suppress sync (`kSecAttrSynchronizable=false` on
  iOS; `allowBackup=false` on Android).
- **Suppression path (tight glob only).** As with the other classes,
  exact-file `path_glob` only.

```diff
- // apps/mobile/src/auth/csrf.ts
- import AsyncStorage from "@react-native-async-storage/async-storage";
- await AsyncStorage.setItem("csrf_token", csrf);
+ // apps/mobile/src/auth/csrf.ts
+ // Session-scoped value; in-memory only, cleared on app suspend.
+ memorySession.csrfToken = csrf;
```

#### `looks_like_pii`

Storage keys whose name contains a PII-shape word: `ssn`, `tax_id`,
`national_id`, `passport`, `dob`, `birth_date`, `credit_card`, `ccnum`.

##### Remediation

- **Secure-storage replacement.** PII goes in encrypted-at-rest storage —
  never `UserDefaults`, never plain `SharedPreferences`, never
  `AsyncStorage`. iOS Keychain with appropriate accessibility class;
  Android EncryptedSharedPreferences with Jetpack Security `MasterKey`.
- **Prefer server-side retention.** Mobile clients rarely need to persist
  PII across launches; fetch from the server when needed and hold in
  memory only. Persistent PII storage on-device should be a deliberate
  design decision with a documented retention policy.
- **Suppression path (tight glob only).** Same constraint — exact-file
  `path_glob` only. PII allowlist entries should be a rare event; review
  with extra skepticism.

```diff
- // apps/mobile/src/profile/cache.ts
- import AsyncStorage from "@react-native-async-storage/async-storage";
- await AsyncStorage.setItem("ssn", user.ssn);
+ // apps/mobile/src/profile/cache.ts
+ import * as SecureStore from "expo-secure-store";
+ // Encrypted-at-rest; protected by Keychain (iOS) / Keystore (Android).
+ await SecureStore.setItemAsync("ssn", user.ssn);
```

### HLT-047 allowlist note

HLT-047 entries in `agent/mobile-allowlist.toml` are subject to the same
six-row signal taxonomy documented under HLT-044 above. The one
HLT-047-specific constraint: the `path_glob` field must not contain `**`
segments — only exact-file globs are permitted. The rationale is in sec 6.8
of the mobile-support plan: HLT-047 false-positives cluster on individual
feature-flag or display-only state keys, not broad path trees, so
permitting `**` would defeat the rule. Malformed entries (including
`**`-containing globs under HLT-047) fire as `mode: allowlist-malformed`.

## False-Positive Policy

The mobile detector pack is precision-first:

- HLT-044 only fires inside the mobile-surface gate (`has_rn OR
  has_ios_target OR has_android_target`); a hit in a non-mobile repo
  emits under HLT-010 alone.
- HLT-044 reuses the HLT-010 secret-pattern matchers exactly — no separate
  matcher logic to drift. Suppression via `jankurai:allow HLT-010-...` near
  the source line is honored.
- HLT-047 evaluates only the storage-key identifier, not the stored value;
  it does not need to inspect runtime content to fire.
- Evidence emission is redacted per sec 7.1: pattern IDs and byte ranges
  only, never the matched substring or storage-key name.
- Generated zones, fixtures, and example corpora are excluded by default;
  `agent/mobile-allowlist.toml` provides the documented escape valve for
  the rare in-product false positive.

If a finding looks noisy, tighten the detector scope or add a documented
allowlist entry — do not loosen the matcher.

## Reader's guide

A reader on a small TypeScript-on-RN team encounters this catalog in three
contexts:

1. **As an audit summary line.** `jankurai audit` emits a one-line summary
   per rule that fired: `HLT-047 allowlist-suppressed: 3 matches across 1
   entry`. Treat the summary as a hygiene metric — a stable count between
   audits is healthy; a spike means the most recent allowlist entry is
   suppressing more than intended. Compare against the previous audit and
   spot-check the recently-added entry.
2. **As a repo-score findings list.** The `agent/repo-score.json`
   `findings` array lists each HLT-044 / HLT-047 hit with `rule_id`,
   `path`, `pattern-id` (or `storage-key-pattern`), and a `bytes:`
   byte-range entry. Pull the file at the byte range to see what fired;
   the audit artifact itself never carries the matched value. For
   allowlist-mode findings (`mode: allowlist-overdue`, etc.), the
   six-row signal taxonomy table above is the canonical "what does this
   mean / what should I do" reference.
3. **In a PR review.** When reviewing a PR that touches mobile source,
   expect HLT-044 / HLT-047 findings to surface on the PR itself via the
   `jankurai` GitHub Action (or the equivalent CI lane). The PR comment
   surface points each finding at the relevant subsection of this
   catalog; the reviewer's job is to confirm the fix is real
   (secure-storage migration, credential rotation, server-side
   relocation) rather than approving a wide allowlist entry.

**Bootstrap pointer.** First-time adopters use the
`agent/allowlist-justifications.md` stub scaffolded by `jankurai init` (see
sec 6.8 of `docs/decisions/mobile_app_support_plan.md` for the stub shape).
Every "What to do" cell in the HLT-044 signal taxonomy table that
references "justification" or "documentation" points at headings inside
that stub. Adopters with a fresh repo should run `jankurai init` first,
then read this catalog alongside the scaffolded stub.

## OTA-safety anti-patterns are intentionally omitted from v1

The original plan draft included an OTA-safety detector (no HLT-ID
assigned) and a native-API surface index covering OTA-update-touches-native-code
anti-patterns. Both were deferred entirely per the 2026-05-15 cull. See
`docs/decisions/mobile_followups.md` §2 (OTA-safety detector + native-API
surface index) for the deferred scope and the rationale.
