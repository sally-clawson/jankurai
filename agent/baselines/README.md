# Accepted Baselines

This directory holds reviewed score baselines used by ratchet and public
badge checks, plus the HLT-049 mobile bundle-size baselines documented
below.

Rules:

- Baselines must come from a clean accepted tree, not from a candidate CI run.
- Generate candidate reports under `target/jankurai/` first.
- Review the report, then copy the accepted JSON here in a dedicated baseline update.
- Do not hand-edit baseline JSON.
- CI copies `agent/baselines/main.repo-score.json` to `target/jankurai/accepted-baseline.json` before the final ratchet audit.

## HLT-049 mobile bundle-size baselines

The bundle-size baselines and current-measurement files used by
`HLT-049-MOBILE-BUNDLE-SIZE` (per
`docs/decisions/mobile_app_support_plan.md` sec 6.5) live in this
directory and share a single JSON shape defined by
`schemas/bundle-size-baseline.schema.json`.

### Baseline shape

Same shape for both the baseline (`main.bundle-size.<platform>.json`)
and the current-measurement (`current.bundle-size.<platform>.json`).
`additionalProperties: false`, every field below is required:

```jsonc
{
  "schema_version": "1.0.0",            // string, matches the schema's $id version
  "platform": "ios",                    // enum: "ios" | "android"
  "captured_at": "2026-05-15T16:20:05Z",// ISO-8601 timestamp the measurement was captured
  "total_bytes": 0,                     // integer >= 0; HLT-049 fires when current.total_bytes > baseline.total_bytes
  "top_modules": [],                    // array of { "name": string, "bytes": integer >= 0 }; default top-N is 25
  "not_applicable": true                // boolean; when true, HLT-049 skips silently regardless of total_bytes
}
```

Notes:

- The `platform` field is the authoritative platform routing key. The
  `--current-bundle-size <PATH>` CLI flag on `jankurai audit` reads
  this field at parse time; two override files with the same
  `platform` value are rejected with a clear error before the audit
  runs.
- `captured_at` is surfaced in HLT-049 finding evidence so reviewers
  can spot a stale baseline. The detector does **not** define a
  staleness threshold — that is adopter convention.
- `top_modules` is reviewer-evidence only. Storing more rows than the
  documented top-N (default 25) is fine but should be coordinated
  with HLT-049 consumers.

### `not_applicable: true` semantics (skip-silent)

When either the baseline or the current-measurement carries
`not_applicable: true`, the HLT-049 detector **skips silently for
that platform** — zero findings, no error, no advisory. Same
behavior as an absent file. Use this when the repo has a mobile
surface but does not (yet) want HLT-049 enforcement on a given
platform.

The `not_applicable: true` baseline is also the seed pattern (below)
that keeps the rule routable but inert for new mobile repos and for
non-mobile repos that nonetheless want the baseline files committed
for forward-compatibility.

### Seeding convention (per sec 6.5 lines 1267-1268)

On a repo with **no real mobile app present** — including the
Jankurai repo itself — both bundle-size baselines are seeded with:

```jsonc
{
  "schema_version": "1.0.0",
  "platform": "ios",                   // or "android" for the sibling file
  "captured_at": "<commit date>",      // ISO-8601, set to the seeding commit's date
  "total_bytes": 0,
  "top_modules": [],
  "not_applicable": true
}
```

This keeps `HLT-049` inert (the `not_applicable: true` flag
short-circuits the comparison) while keeping the baseline files
routable for owner-map, test-map, and `agent/generated-zones.toml`
declarations. The day a real mobile app lands in the repo, swap
`not_applicable` to `false`, set `total_bytes` to the measured
bundle size, and `HLT-049` activates on the next audit.

### `--current-bundle-size` CLI flag

The `jankurai audit` subcommand accepts a repeatable
`--current-bundle-size <PATH>` flag pointing at one
current-measurement file per platform:

```bash
jankurai audit . \
  --current-bundle-size apps/mobile/dist/ios.bundle.json \
  --current-bundle-size apps/mobile/dist/android.bundle.json
```

Behavior:

- **Repeatable, platform inferred from file content.** Each value is
  parsed at CLI time; the file's `platform` field decides the
  routing. There is no `--current-bundle-size-ios` flag-suffix
  variant.
- **Duplicate platform rejected at parse time.** Two `--current-bundle-size`
  values whose files both declare `platform: "ios"` are an error,
  raised before the audit runs.
- **Default-path fallback.** Omit the flag and HLT-049 looks for
  `agent/baselines/current.bundle-size.<platform>.json` at the
  resolved audit root, for each platform whose baseline exists and
  has `not_applicable: false`.
- **Absent-at-resolved-path = silent skip.** Whether the path came
  from the flag or the default, an absent or unreadable file is a
  silent skip for that platform — same rule as absent-baseline.

The 4-row delta test
(`hlt049_not_applicable_flag_is_load_bearing` in
`crates/jankurai/tests/mobile_bad_behavior.rs`) pins the load-bearing
semantics of the flag and the `not_applicable` field across the four
contracted rows (baseline regressing fires, baseline `not_applicable:
true` skips, current absent skips, baseline absent skips).
