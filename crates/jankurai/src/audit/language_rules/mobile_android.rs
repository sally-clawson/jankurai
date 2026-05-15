//! Android (native target) detector module skeleton.
//!
//! Per `docs/decisions/mobile_app_support_plan.md` sec 10 sub-commit 4a:
//! the four `mobile_*.rs` files land as **empty-`catalog()` skeletons**
//! (NOT `unimplemented!()`). Per-rule detector bodies and catalog entries
//! land in subsequent sub-commits (4b–4i) as the HLT-044..051 rules are
//! introduced one at a time alongside their fixtures and tests.
//!
//! Returning `&[]` from both `catalog()` and `findings()` keeps the audit
//! pipeline buildable mid-branch without false-green: an empty catalog
//! cannot trip the `mobile_rules_are_registered` table assertion (which
//! lands in 4i with the full ID set), and an empty `findings()` cannot
//! leak a partial detector into a self-audit before its fixture exists.

use super::catalog::{LanguageFinding, LanguageRule};
use crate::audit::helpers::AuditContext;

/// Android (native target — `android/` directory or Expo Android package)
/// rule catalog. Empty in sub-commit 4a; HLT-044..051 entries land per-rule
/// in 4b–4i.
pub fn catalog() -> &'static [LanguageRule] {
    &[]
}

/// Android (native target) detector entrypoint. Empty in sub-commit 4a;
/// per-rule detector bodies land in 4b–4i.
#[allow(unused_variables)]
pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    Vec::new()
}
