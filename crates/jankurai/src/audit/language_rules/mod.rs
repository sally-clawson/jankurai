pub mod catalog;
pub mod ci;
pub mod comments;
pub mod common;
pub mod docker;
pub mod git;
pub mod gittools;
pub mod mobile_android;
pub mod mobile_common;
pub mod mobile_ios;
pub mod mobile_rn;
pub mod python;
pub mod release;
pub mod rust;
pub mod sql;
pub mod sql_migration;
pub mod typescript;

pub use catalog::{
    ConfidencePolicy, Language, LanguageFinding, LanguageRule, Matcher, ProofWindow,
};

use crate::audit::helpers::AuditContext;

pub fn catalog() -> &'static [catalog::LanguageRule] {
    catalog::all()
}

pub fn findings(ctx: &AuditContext) -> Vec<LanguageFinding> {
    let mut out = Vec::new();
    out.extend(rust::findings(ctx));
    out.extend(sql::findings(ctx));
    out.extend(typescript::findings(ctx));
    out.extend(docker::findings(ctx));
    out.extend(python::findings(ctx));
    out.extend(ci::findings(ctx));
    out.extend(git::findings(ctx));
    out.extend(gittools::findings(ctx));
    out.extend(release::findings(ctx));
    out.extend(comments::findings(ctx));
    // Mobile rule family lives behind `MobileSurface` gates per
    // `docs/decisions/mobile_app_support_plan.md` sec 6.1. Each module's
    // `findings()` short-circuits when the surface predicate (`has_rn`
    // / `has_ios_target` / `has_android_target`) is false, so non-mobile
    // repos pay only the surface-detection cost.
    out.extend(mobile_common::findings(ctx));
    // HLT-047-MOBILE-STORAGE storage-key detector per bead jk-369.9
    // (mobile_app_support_plan.md §7.1). Lives in `mobile_common` as a
    // sibling to the HLT-044 detector — both share the `MobileSurface`
    // gate but distinct catalog entries so the `storage_findings` /
    // `storage_catalog` pair is registered independently here.
    out.extend(mobile_common::storage_findings(ctx));
    // HLT-045-MOBILE-PERMISSIONS three-surface engine per bead jk-369.7
    // (mobile_app_support_plan.md sec 6.3 + sec 10 sub-commit 4c). All three
    // halves return the canonical `HLT-045-MOBILE-PERMISSIONS` rule_id and
    // gate independently on `MobileSurface::has_{ios,android,expo*}_target`.
    //
    // mobile_ios::findings() now hosts BOTH HLT-045-IOS (permissions) and
    // HLT-046-MOBILE-PRIVACY-MANIFEST per jk-369.8 — single registration.
    // The Expo `app.json` cross-platform half lives in mobile_common per
    // plan §6.1 line 608-609 (resolved by bead jk-5oc.2 Option A).
    out.extend(mobile_ios::findings(ctx));
    out.extend(mobile_android::findings(ctx));
    out.extend(mobile_common::expo_permission_findings(ctx));
    // HLT-048-MOBILE-NATIVE-ARCH (sub-commit 4f) and HLT-051-MOBILE-A11Y
    // heuristic (sub-commit 4i / bead jk-369.16) both live in mobile_rn::findings().
    // Each gates internally on `MobileSurface::has_rn` so plain web React
    // projects (react without react-native) stay silent.
    out.extend(mobile_rn::findings(ctx));
    // HLT-045 governance modes per bead jk-blv (4.3b): overdue-expires,
    // unknown-owner, and the owner-map-absent advisory. These ride on
    // the canonical rule_id and carry mode-specific severity/hardness
    // evidence labels (the underlying `RuleSpec` pins severity at the
    // missing-justification floor of `high`).
    out.extend(mobile_common::permission_governance_findings(ctx));
    out
}
