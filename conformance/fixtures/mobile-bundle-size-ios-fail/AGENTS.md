# Mobile Bundle Size iOS Fixture

Bundle-size regressions must be investigated (which modules grew?) and
either trimmed or — once reviewed — ratcheted into the baseline. The
HLT-049 detector is a static-file regression check; the actual capture
of `current.bundle-size.ios.json` is out-of-band (hand-authored,
shell-scripted, or via the deferred `jankurai capture-bundle`
subcommand per `docs/decisions/mobile_app_support_plan.md` §13).
