use once_cell::sync::Lazy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    Sql,
    TypeScript,
    Docker,
    Python,
    Ci,
    Git,
    GitTools,
    Release,
    Comments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfidencePolicy {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Matcher {
    ContainsAny(&'static [&'static str]),
    ContainsAll(&'static [&'static str]),
    NoActiveDetectors,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofWindow {
    NearbySafetyComment,
    NearbySafetyDocs,
    NearbyAsyncContext,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageRule {
    pub id: &'static str,
    pub language: Language,
    pub hlt_rule_id: &'static str,
    pub severity: &'static str,
    pub category: &'static str,
    pub lane: &'static str,
    pub confidence: ConfidencePolicy,
    pub matcher: Matcher,
    pub proof_window: ProofWindow,
    pub problem: &'static str,
    pub fix: &'static str,
}

#[derive(Debug, Clone)]
pub struct LanguageFinding {
    pub rule_id: &'static str,
    pub matched_term: &'static str,
    pub path: String,
    pub line: Option<usize>,
    pub text: String,
    pub problem: String,
    pub reason: String,
    pub agent_fix: String,
    pub evidence: Vec<String>,
}

impl LanguageFinding {
    // Language findings are value objects; constructor arguments map one-to-one to fields.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rule_id: &'static str,
        matched_term: &'static str,
        path: impl Into<String>,
        line: Option<usize>,
        text: impl Into<String>,
        problem: impl Into<String>,
        reason: impl Into<String>,
        agent_fix: impl Into<String>,
        evidence: Vec<String>,
    ) -> Self {
        Self {
            rule_id,
            matched_term,
            path: path.into(),
            line,
            text: text.into(),
            problem: problem.into(),
            reason: reason.into(),
            agent_fix: agent_fix.into(),
            evidence,
        }
    }
}

pub fn all() -> &'static [LanguageRule] {
    static RULES: Lazy<Vec<LanguageRule>> = Lazy::new(|| {
        let mut rules = Vec::new();
        rules.extend_from_slice(crate::audit::language_rules::rust::catalog());
        rules.extend_from_slice(crate::audit::language_rules::sql::catalog());
        rules.extend_from_slice(crate::audit::language_rules::typescript::catalog());
        rules.extend_from_slice(crate::audit::language_rules::docker::catalog());
        rules.extend_from_slice(crate::audit::language_rules::python::catalog());
        rules.extend_from_slice(crate::audit::language_rules::ci::catalog());
        rules.extend_from_slice(crate::audit::language_rules::git::catalog());
        rules.extend_from_slice(crate::audit::language_rules::gittools::catalog());
        rules.extend_from_slice(crate::audit::language_rules::release::catalog());
        rules.extend_from_slice(crate::audit::language_rules::comments::catalog());
        rules.extend_from_slice(crate::audit::language_rules::mobile_common::catalog());
        // HLT-047 per bead jk-369.9 ships in `mobile_common::storage_catalog()`
        // (storage-key detector — sibling to HLT-044 mobile-secrets but
        // distinct catalog entry per §7.1).
        rules.extend_from_slice(crate::audit::language_rules::mobile_common::storage_catalog());
        // HLT-045 per bead jk-369.7 ships across three module halves; each
        // catalog entry references the canonical `HLT-045-MOBILE-PERMISSIONS`
        // hlt_rule_id (NOT split IDs). mobile_ios::catalog() additionally
        // carries the HLT-046-MOBILE-PRIVACY-MANIFEST entry per jk-369.8 —
        // single registration covers both rules from the iOS half.
        rules.extend_from_slice(crate::audit::language_rules::mobile_ios::catalog());
        rules.extend_from_slice(crate::audit::language_rules::mobile_android::catalog());
        // Expo `app.json` half of HLT-045 lives in `mobile_common`
        // per plan §6.1 line 608-609 (resolved by bead jk-5oc.2 Option A
        // — collapse `mobile_expo.rs` back into `mobile_common.rs`).
        rules.extend_from_slice(crate::audit::language_rules::mobile_common::expo_permissions_catalog());
        // HLT-048-MOBILE-NATIVE-ARCH (sub-commit 4f) and HLT-051-MOBILE-A11Y
        // (bead jk-369.16) both ship in mobile_rn::catalog().
        rules.extend_from_slice(crate::audit::language_rules::mobile_rn::catalog());
        rules
    });
    RULES.as_slice()
}
