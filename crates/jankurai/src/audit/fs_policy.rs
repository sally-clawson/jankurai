use crate::model::FileInfo;
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::path::Path;

const DEFAULT_MAX_CAPTURE_CHARS: usize = 120_000;
const DEFAULT_EXCLUDED_PATHS: &[&str] = &["tips/"];

#[derive(Debug, Clone)]
pub struct InventoryOptions {
    pub text_capture_chars: usize,
    pub excluded_paths: Vec<String>,
    pub extra_excluded_globs: Option<GlobSet>,
}

impl Default for InventoryOptions {
    fn default() -> Self {
        Self {
            text_capture_chars: DEFAULT_MAX_CAPTURE_CHARS,
            excluded_paths: normalize_excluded_paths(DEFAULT_EXCLUDED_PATHS.iter().copied()),
            extra_excluded_globs: None,
        }
    }
}

impl InventoryOptions {
    pub fn from_policy(root: &Path) -> Self {
        #[derive(Debug, Deserialize, Default)]
        struct AuditPolicyFile {
            #[serde(default)]
            scan: ScanPolicy,
        }

        #[derive(Debug, Deserialize, Default)]
        struct ScanPolicy {
            text_capture_chars: Option<usize>,
            max_capture_chars: Option<usize>,
            #[serde(default)]
            excluded_paths: Vec<String>,
            #[serde(default)]
            extra_excluded_paths: Vec<String>,
            #[serde(default)]
            extra_excluded_globs: Vec<String>,
        }

        let parsed = std::fs::read_to_string(root.join("agent/audit-policy.toml"))
            .ok()
            .and_then(|text| toml::from_str::<AuditPolicyFile>(&text).ok())
            .unwrap_or_default();
        let scan = parsed.scan;
        let mut options = Self {
            text_capture_chars: scan
                .text_capture_chars
                .or(scan.max_capture_chars)
                .unwrap_or(DEFAULT_MAX_CAPTURE_CHARS),
            excluded_paths: normalize_excluded_paths(
                DEFAULT_EXCLUDED_PATHS
                    .iter()
                    .copied()
                    .map(str::to_string)
                    .chain(scan.excluded_paths)
                    .chain(scan.extra_excluded_paths),
            ),
            extra_excluded_globs: build_globset(&scan.extra_excluded_globs),
        };
        if options.text_capture_chars == 0 {
            options.text_capture_chars = DEFAULT_MAX_CAPTURE_CHARS;
        }
        options
    }
}

/// Opt-in dead-language term allowlist from `agent/audit-policy.toml`.
///
/// A repository may declare load-bearing API / protocol / domain words that the
/// HLT-001 future-hostile heuristic would otherwise flag — e.g. the HTML
/// `placeholder` attribute, the React `fallback` prop, or GitHub's `stale`
/// CheckConclusion wire value. Listing a term here suppresses ONLY that exact
/// word for the dead-marker check; every other dead-language, fallback-soup, and
/// security check still runs on the same files. A missing/empty section means
/// default behaviour, so repositories that do not opt in are unaffected.
///
/// ```toml
/// [dead_language]
/// allow_terms = ["placeholder", "fallback", "stale", "old"]
/// ```
pub fn dead_language_allow_terms(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("agent/audit-policy.toml"))
        .ok()
        .map(|text| parse_dead_language_allow_terms(&text))
        .unwrap_or_default()
}

fn parse_dead_language_allow_terms(text: &str) -> Vec<String> {
    #[derive(Debug, Deserialize, Default)]
    struct PolicyFile {
        #[serde(default)]
        dead_language: DeadLanguagePolicy,
    }
    #[derive(Debug, Deserialize, Default)]
    struct DeadLanguagePolicy {
        #[serde(default)]
        allow_terms: Vec<String>,
    }
    toml::from_str::<PolicyFile>(text)
        .ok()
        .map(|parsed| {
            parsed
                .dead_language
                .allow_terms
                .into_iter()
                .map(|term| term.trim().to_ascii_lowercase())
                .filter(|term| !term.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Opt-in repo-relative path prefixes where HLT-006-DIRECT-DB-WRONG-LAYER's bare
/// SQL-verb lexical heuristic (`select `/`insert `/`update `/`delete `) is
/// suppressed. On a JS/TS web/UI surface those verbs are ordinary prose, UI labels,
/// and identifiers — not database access — and a layer that is boundary-declared
/// and compile-enforced to import no DB driver (see `boundaries.toml`
/// `forbidden_web_imports`) cannot reach a database. Unambiguous DB-driver markers
/// (sqlx/diesel/psycopg/sqlite3) still flag on these prefixes; only the bare-verb
/// scan is suppressed. A missing/empty section means default behaviour (the verb
/// scan applies everywhere), so repositories that do not opt in are unaffected.
///
/// ```toml
/// [direct_db]
/// verb_scan_exempt_prefixes = ["frontend/", "apps/web/"]
/// ```
pub fn direct_db_verb_scan_exempt_prefixes(root: &Path) -> Vec<String> {
    std::fs::read_to_string(root.join("agent/audit-policy.toml"))
        .ok()
        .map(|text| parse_direct_db_verb_scan_exempt_prefixes(&text))
        .unwrap_or_default()
}

fn parse_direct_db_verb_scan_exempt_prefixes(text: &str) -> Vec<String> {
    #[derive(Debug, Deserialize, Default)]
    struct PolicyFile {
        #[serde(default)]
        direct_db: DirectDbPolicy,
    }
    #[derive(Debug, Deserialize, Default)]
    struct DirectDbPolicy {
        #[serde(default)]
        verb_scan_exempt_prefixes: Vec<String>,
    }
    toml::from_str::<PolicyFile>(text)
        .ok()
        .map(|parsed| {
            parsed
                .direct_db
                .verb_scan_exempt_prefixes
                .into_iter()
                .map(|p| p.trim().trim_start_matches("./").to_string())
                .filter(|p| !p.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn normalize_excluded_paths<I, S>(paths: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut normalized = paths
        .into_iter()
        .map(|path| {
            path.as_ref()
                .trim()
                .trim_start_matches("./")
                .trim_end_matches('/')
                .to_string()
        })
        .filter(|path| !path.is_empty())
        .collect::<Vec<_>>();
    normalized.sort();
    normalized.dedup();
    normalized
}

fn build_globset(globs: &[String]) -> Option<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let mut added = false;
    for glob in globs {
        let glob = glob.trim();
        if glob.is_empty() {
            continue;
        }
        if let Ok(glob) = Glob::new(glob) {
            builder.add(glob);
            added = true;
        }
    }
    if added {
        builder.build().ok()
    } else {
        None
    }
}

#[derive(Debug, Clone)]
pub struct InventoryResult {
    pub files: Vec<FileInfo>,
    pub timings: InventoryTimings,
}

#[derive(Debug, Clone, Default)]
pub struct InventoryTimings {
    pub walk_ms: u128,
    pub metadata_ms: u128,
    pub text_capture_ms: u128,
}

#[cfg(test)]
mod dead_language_allow_tests {
    use super::parse_dead_language_allow_terms;

    #[test]
    fn absent_section_yields_empty_allowlist() {
        // No opt-in -> default behaviour (other repos unaffected).
        assert!(parse_dead_language_allow_terms("[scan]\nexcluded_paths = []\n").is_empty());
        assert!(parse_dead_language_allow_terms("").is_empty());
    }

    #[test]
    fn parses_and_normalizes_declared_terms() {
        let terms = parse_dead_language_allow_terms(
            "[dead_language]\nallow_terms = [\"Placeholder\", \" fallback \", \"STALE\", \"\"]\n",
        );
        assert_eq!(terms, vec!["placeholder", "fallback", "stale"]);
    }

    #[test]
    fn malformed_policy_is_safe_default() {
        // A broken policy must never panic or silently disable the rule globally.
        assert!(parse_dead_language_allow_terms("not = valid = toml =").is_empty());
    }
}

#[cfg(test)]
mod direct_db_verb_scan_tests {
    use super::parse_direct_db_verb_scan_exempt_prefixes;

    #[test]
    fn absent_section_yields_empty_exemptions() {
        // No opt-in -> default behaviour (verb scan applies everywhere; other repos unaffected).
        assert!(parse_direct_db_verb_scan_exempt_prefixes("[scan]\nexcluded_paths = []\n").is_empty());
        assert!(parse_direct_db_verb_scan_exempt_prefixes("").is_empty());
    }

    #[test]
    fn parses_and_normalizes_declared_prefixes() {
        let prefixes = parse_direct_db_verb_scan_exempt_prefixes(
            "[direct_db]\nverb_scan_exempt_prefixes = [\"frontend/\", \" ./apps/web/ \", \"\"]\n",
        );
        assert_eq!(prefixes, vec!["frontend/", "apps/web/"]);
    }

    #[test]
    fn malformed_policy_is_safe_default() {
        assert!(parse_direct_db_verb_scan_exempt_prefixes("not = valid = toml =").is_empty());
    }
}
