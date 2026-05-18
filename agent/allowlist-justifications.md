# Mobile allowlist justifications

This file documents the rationale behind each `[[entry]]` in
`agent/mobile-allowlist.toml`. Allowlist entries' `proof_path`
field references a heading in this file (or any other tracked
doc). The stub is scaffolded with the heading templates below;
fill in the body when you add an allowlist entry.

> **Note for first-allowlist adopters.** This file is the
> bootstrap target for `proof_path` references per
> `docs/decisions/mobile_app_support_plan.md` §6.8 ("Bootstrap
> path for fresh-repo adopters"). When you add your first
> `[[entry]]` to `agent/mobile-allowlist.toml`, point its
> `proof_path` at a heading in this file using the
> `agent/allowlist-justifications.md#hlt-044-test-fixture-suppression`
> anchor shape — i.e. the file path, a `#`, and the lower-cased
> heading slug with spaces replaced by hyphens. Once your repo
> grows profile-specific docs (e.g. `docs/profiles/expo-ts.md`)
> you can migrate the `proof_path` there; both locations are
> valid as long as the file exists and the anchor resolves.

## HLT-044 test-fixture suppression

*(fill in: which test directories, why the keys in them are not
production credentials)*

<!--
Placeholder fill-in instructions for first-allowlist adopters:
1. Replace this comment with a 1–3 paragraph justification.
2. Name the exact test directories whose secret-like strings are
   suppressed (e.g. `apps/mobile/__tests__/fixtures/`).
3. Explain why the keys in those directories are not production
   credentials (typically: synthetic test vectors, public
   demo keys, or deterministic seed values).
4. Link to the originating PR or design doc that introduced the
   fixtures, so reviewers can trace provenance.
5. Cite the corresponding `[[entry]]` stanza in
   `agent/mobile-allowlist.toml` by `rule_id` + `path_glob`.
-->

## HLT-044 example-corpus suppression

*(fill in: example/demo code paths, why the keys in them are
illustrative)*

<!--
Placeholder fill-in instructions for first-allowlist adopters:
1. Replace this comment with a 1–3 paragraph justification.
2. List the example or demo directories whose secret-like
   strings are suppressed (e.g. `examples/`, `apps/demo/`).
3. Explain why those strings are illustrative (typically:
   docs/tutorials, sample integration code, generated fixtures
   for screenshots).
4. State the published audience of the examples (internal
   training, public README walkthrough, etc.) so reviewers can
   evaluate exposure.
5. Cite the corresponding `[[entry]]` stanza in
   `agent/mobile-allowlist.toml` by `rule_id` + `path_glob`.
-->

## HLT-047 false-positive suppression

*(fill in: storage keys that pattern-match but are not sensitive
— typically feature-flag names or display-only state. Each entry
cites the exact key path.)*

<!--
Placeholder fill-in instructions for first-allowlist adopters:
1. Replace this comment with a per-key justification list.
2. For each suppressed key, name the exact storage-key string
   (e.g. `user_session_count`, `auth_flow_seen`) and the file
   path where it is read/written.
3. Explain why the key is non-sensitive (typically:
   feature-flag toggle, display-only UI state, analytics
   counter — not a session token, credential, or PII handle).
4. Recall the HLT-047 `path_glob` constraint: the corresponding
   `agent/mobile-allowlist.toml` stanza must not contain `**`;
   list the tight path(s) the suppression applies to.
5. Cite the corresponding `[[entry]]` stanza in
   `agent/mobile-allowlist.toml` by `rule_id` + `path_glob`.
-->
