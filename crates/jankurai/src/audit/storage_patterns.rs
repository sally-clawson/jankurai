//! HLT-047 storage-key pattern definitions per
//! `docs/decisions/mobile_app_support_plan.md` §7.1.
//!
//! HLT-047-MOBILE-STORAGE inspects storage-key strings (AsyncStorage,
//! UserDefaults, SharedPreferences, SQLite column names, etc.) for names
//! that classify as credential / token / session / PII material. Each
//! key-name is classified against four word-boundary-anchored patterns
//! enumerated in §7.1 lines 2687-2701.
//!
//! **First-match-wins dispatch order** (load-bearing per §7.1 normative
//! pin): `credential -> token -> session -> pii`. A key-name that
//! matches multiple patterns is classified by the first arm that fires.
//! The §C `pattern_dispatch_order_is_credential_token_session_pii` test
//! pins this ordering — e.g. `session_token` matches both the token and
//! session arms; the dispatcher classifies it as `looks_like_token`
//! because token comes first in the dispatch order.
//!
//! **Key-name word-boundary semantics**: each storage key is first
//! tokenised on `_`, `-`, `.`, and camelCase transitions (so
//! `user_password`, `userPassword`, and `user-password` all produce
//! tokens `["user", "password"]`). Each pattern's `\b(...)\b` regex is
//! then matched against the joined `_`-delimited tokenisation with a
//! leading/trailing `_` sentinel, ensuring that `_password_` matches
//! `\bpassword\b` even though Rust's `regex` crate treats `_` as a word
//! char in the default `\b`. This is the **load-bearing semantic** of
//! the §7.1 phrase "anchored to key-name word boundary": underscores,
//! hyphens, dots, and case transitions delimit lexical tokens of the
//! key.
//!
//! Per §7.1's redaction contract the **stable pattern ID string** is
//! evidence-bearing (it appears in HLT-047 findings' `storage-key-pattern:
//! <id>` evidence line via [`crate::audit::finding_builder::RedactedEvidence::StorageKey`]).
//! Adopter-facing `docs/BAD_MOBILE.md` enumerates the four IDs and their
//! remediation guidance; adding/removing/renaming a variant is a normative
//! §7.1 edit, not a refactor.

use once_cell::sync::Lazy;
use regex::Regex;

/// Stable identifier for the storage-key matcher that fired.
///
/// These IDs are **evidence-bearing**: they appear in mobile findings'
/// `evidence` array as `storage-key-pattern: <id>` lines. Adding/removing
/// /renaming a variant is a normative §7.1 edit and must ship with a
/// `docs/BAD_MOBILE.md` companion change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageKeyPatternId {
    /// `\b(secret|password|passwd|priv(ate)?_?key|api_?key|access_?key|client_?secret)\b`
    /// — long-lived credential material.
    LooksLikeCredential,
    /// `\b(token|bearer|jwt|refresh_?token|access_?token|auth_?token)\b`
    /// — short-lived bearer tokens.
    LooksLikeToken,
    /// `\b(session|cookie|csrf|xsrf|sid)\b` — session-bound identifiers.
    LooksLikeSession,
    /// `\b(ssn|tax_?id|national_?id|passport|dob|birth_?date|credit_?card|ccnum)\b`
    /// — PII identifiers.
    LooksLikePii,
}

impl StorageKeyPatternId {
    /// Stable string form used in evidence emission. **Do not rename
    /// without a §7.1 edit and a `docs/BAD_MOBILE.md` companion change.**
    pub const fn as_str(self) -> &'static str {
        match self {
            StorageKeyPatternId::LooksLikeCredential => "looks_like_credential",
            StorageKeyPatternId::LooksLikeToken => "looks_like_token",
            StorageKeyPatternId::LooksLikeSession => "looks_like_session",
            StorageKeyPatternId::LooksLikePii => "looks_like_pii",
        }
    }
}

// Case-insensitive regexes anchored to word boundaries on both sides
// (`\b...\b`). The patterns operate on a **tokenised** form of the
// key-name (see [`tokenise_key`]) where `_`, `-`, `.`, `/`, and
// camelCase transitions are replaced by a literal space. The literal
// `_?` segments from §7.1's canonical regex bodies are rewritten as
// `\s?` so that compound names like `api_key`, `api key`, and `apikey`
// all match the same `api\s?key` arm.
//
// Pattern bodies (the §7.1 canonical form on the left, the
// tokenised-space form actually compiled on the right):
//
// - `\b(secret|password|passwd|priv(ate)?_?key|api_?key|access_?key|client_?secret)\b`
//   -> `\b(secret|password|passwd|priv(ate)?\s?key|api\s?key|access\s?key|client\s?secret)\b`
// - `\b(token|bearer|jwt|refresh_?token|access_?token|auth_?token)\b`
//   -> `\b(token|bearer|jwt|refresh\s?token|access\s?token|auth\s?token)\b`
// - `\b(session|cookie|csrf|xsrf|sid)\b` (no `_?` arms, unchanged)
// - `\b(ssn|tax_?id|national_?id|passport|dob|birth_?date|credit_?card|ccnum)\b`
//   -> `\b(ssn|tax\s?id|national\s?id|passport|dob|birth\s?date|credit\s?card|ccnum)\b`
static CREDENTIAL_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(secret|password|passwd|priv(ate)?\s?key|api\s?key|access\s?key|client\s?secret)\b",
    )
    .expect("credential regex compiles")
});

static TOKEN_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\b(token|bearer|jwt|refresh\s?token|access\s?token|auth\s?token)\b")
        .expect("token regex compiles")
});

static SESSION_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"(?i)\b(session|cookie|csrf|xsrf|sid)\b").expect("session regex compiles"));

static PII_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r"(?i)\b(ssn|tax\s?id|national\s?id|passport|dob|birth\s?date|credit\s?card|ccnum)\b",
    )
    .expect("pii regex compiles")
});

/// Tokenise a storage-key name into space-separated lexical tokens.
///
/// Splits on `_`, `-`, `.`, and `/`, then further splits each segment on
/// camelCase transitions (lowercase-to-uppercase and consecutive-uppercase-
/// to-lowercase). Returned form is a single space-joined string so the
/// `\b...\b` regexes can run against natural word boundaries.
///
/// Examples:
/// - `user_password` -> `"user password"`
/// - `userPassword` -> `"user Password"`
/// - `APIKey` -> `"API Key"`
/// - `session_token` -> `"session token"`
/// - `user_pref_color` -> `"user pref color"`
fn tokenise_key(key: &str) -> String {
    // First pass: split on delimiters.
    let mut segments: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in key.chars() {
        if ch == '_' || ch == '-' || ch == '.' || ch == '/' {
            if !current.is_empty() {
                segments.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        segments.push(current);
    }

    // Second pass: split each segment on camelCase transitions.
    let mut tokens: Vec<String> = Vec::new();
    for segment in segments {
        let mut buf = String::new();
        let chars: Vec<char> = segment.chars().collect();
        for (i, &ch) in chars.iter().enumerate() {
            if i > 0 {
                let prev = chars[i - 1];
                // lowercase -> uppercase (e.g. `userPassword` between
                // `r` and `P`).
                let lower_to_upper = prev.is_ascii_lowercase() && ch.is_ascii_uppercase();
                // CamelCase acronym tail: consecutive uppercase followed
                // by a lowercase signals a new token starts at the last
                // uppercase (e.g. `APIKey` between `I` and `K`, where
                // `Key`'s `K` starts a new token).
                let acronym_tail = prev.is_ascii_uppercase()
                    && ch.is_ascii_uppercase()
                    && chars
                        .get(i + 1)
                        .copied()
                        .is_some_and(|c| c.is_ascii_lowercase());
                if (lower_to_upper || acronym_tail) && !buf.is_empty() {
                    tokens.push(std::mem::take(&mut buf));
                }
            }
            buf.push(ch);
        }
        if !buf.is_empty() {
            tokens.push(buf);
        }
    }

    tokens.join(" ")
}

/// True iff `key` contains a credential-like word substring (matched
/// against the word-boundary anchored credential regex). See module
/// docs for the canonical pattern body.
pub fn looks_like_credential(key: &str) -> bool {
    CREDENTIAL_RE.is_match(&tokenise_key(key))
}

/// True iff `key` contains a token-like word substring.
pub fn looks_like_token(key: &str) -> bool {
    TOKEN_RE.is_match(&tokenise_key(key))
}

/// True iff `key` contains a session-like word substring.
pub fn looks_like_session(key: &str) -> bool {
    SESSION_RE.is_match(&tokenise_key(key))
}

/// True iff `key` contains a PII-like word substring.
pub fn looks_like_pii(key: &str) -> bool {
    PII_RE.is_match(&tokenise_key(key))
}

/// Classify `key` against the four §7.1 patterns using first-match-wins
/// dispatch order (`credential -> token -> session -> pii`).
///
/// Returns `Some(StorageKeyPatternId)` for the first matching pattern, or
/// `None` if the key does not look like sensitive material under any
/// arm. The dispatch order is **load-bearing** per §7.1's normative pin:
/// a key that satisfies multiple arms (e.g. `session_token` matching
/// both token and session) is classified by the earliest arm.
pub fn classify_storage_key(key: &str) -> Option<StorageKeyPatternId> {
    let tokens = tokenise_key(key);
    if CREDENTIAL_RE.is_match(&tokens) {
        return Some(StorageKeyPatternId::LooksLikeCredential);
    }
    if TOKEN_RE.is_match(&tokens) {
        return Some(StorageKeyPatternId::LooksLikeToken);
    }
    if SESSION_RE.is_match(&tokens) {
        return Some(StorageKeyPatternId::LooksLikeSession);
    }
    if PII_RE.is_match(&tokens) {
        return Some(StorageKeyPatternId::LooksLikePii);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_ids_have_stable_string_form() {
        assert_eq!(
            StorageKeyPatternId::LooksLikeCredential.as_str(),
            "looks_like_credential"
        );
        assert_eq!(
            StorageKeyPatternId::LooksLikeToken.as_str(),
            "looks_like_token"
        );
        assert_eq!(
            StorageKeyPatternId::LooksLikeSession.as_str(),
            "looks_like_session"
        );
        assert_eq!(
            StorageKeyPatternId::LooksLikePii.as_str(),
            "looks_like_pii"
        );
    }

    #[test]
    fn tokenise_key_splits_on_underscore_hyphen_dot_and_camelcase() {
        assert_eq!(tokenise_key("user_password"), "user password");
        assert_eq!(tokenise_key("user-password"), "user password");
        assert_eq!(tokenise_key("user.password"), "user password");
        assert_eq!(tokenise_key("userPassword"), "user Password");
        assert_eq!(tokenise_key("APIKey"), "API Key");
        assert_eq!(tokenise_key("api_key"), "api key");
        assert_eq!(tokenise_key("session_token"), "session token");
        assert_eq!(tokenise_key("user_pref_color"), "user pref color");
    }

    #[test]
    fn looks_like_credential_matches_documented_words() {
        assert!(looks_like_credential("secret"));
        assert!(looks_like_credential("user_password"));
        assert!(looks_like_credential("passwd"));
        assert!(looks_like_credential("private_key"));
        assert!(looks_like_credential("privatekey"));
        assert!(looks_like_credential("privkey"));
        assert!(looks_like_credential("api_key"));
        assert!(looks_like_credential("apikey"));
        assert!(looks_like_credential("access_key"));
        assert!(looks_like_credential("accesskey"));
        assert!(looks_like_credential("client_secret"));
        assert!(looks_like_credential("clientSecret"));
    }

    #[test]
    fn looks_like_token_matches_documented_words() {
        assert!(looks_like_token("token"));
        assert!(looks_like_token("bearer"));
        assert!(looks_like_token("jwt"));
        assert!(looks_like_token("refresh_token"));
        assert!(looks_like_token("refreshToken"));
        assert!(looks_like_token("access_token"));
        assert!(looks_like_token("accessToken"));
        assert!(looks_like_token("auth_token"));
        assert!(looks_like_token("authToken"));
    }

    #[test]
    fn looks_like_session_matches_documented_words() {
        assert!(looks_like_session("session"));
        assert!(looks_like_session("cookie"));
        assert!(looks_like_session("csrf"));
        assert!(looks_like_session("xsrf"));
        assert!(looks_like_session("sid"));
        assert!(looks_like_session("user_session_id"));
    }

    #[test]
    fn looks_like_pii_matches_documented_words() {
        assert!(looks_like_pii("ssn"));
        assert!(looks_like_pii("tax_id"));
        assert!(looks_like_pii("taxid"));
        assert!(looks_like_pii("national_id"));
        assert!(looks_like_pii("nationalid"));
        assert!(looks_like_pii("passport"));
        assert!(looks_like_pii("dob"));
        assert!(looks_like_pii("birth_date"));
        assert!(looks_like_pii("birthdate"));
        assert!(looks_like_pii("credit_card"));
        assert!(looks_like_pii("creditcard"));
        assert!(looks_like_pii("ccnum"));
    }

    #[test]
    fn case_insensitive_classification() {
        assert!(looks_like_credential("SECRET"));
        assert!(looks_like_credential("Password"));
        assert!(looks_like_token("ACCESS_TOKEN"));
        assert!(looks_like_session("Session"));
        assert!(looks_like_pii("SSN"));
    }

    #[test]
    fn word_boundary_prevents_substring_false_positives() {
        // `user_pref_color` tokenises to "user pref color" — no pattern fires.
        assert!(!looks_like_credential("user_pref_color"));
        assert!(!looks_like_token("user_pref_color"));
        assert!(!looks_like_session("user_pref_color"));
        assert!(!looks_like_pii("user_pref_color"));
        // `cooked_food` does NOT fire `looks_like_session` because the
        // tokenisation produces "cooked food" — no isolated `cookie`
        // token. Pinning to prevent a regression that broadens the
        // matcher to substring search.
        assert!(!looks_like_session("cooked_food"));
        // `tokenize_input` does NOT fire `looks_like_token` because the
        // tokenisation produces "tokenize input" — no isolated `token`
        // token.
        assert!(!looks_like_token("tokenize_input"));
        // `passporter` does NOT fire `looks_like_pii` because the
        // tokenisation produces "passporter" — `\bpassport\b` does not
        // match a substring of a longer word.
        assert!(!looks_like_pii("passporter"));
    }

    #[test]
    fn classify_storage_key_returns_first_match() {
        assert_eq!(
            classify_storage_key("user_password"),
            Some(StorageKeyPatternId::LooksLikeCredential)
        );
        assert_eq!(
            classify_storage_key("access_token"),
            Some(StorageKeyPatternId::LooksLikeToken)
        );
        assert_eq!(
            classify_storage_key("user_session_id"),
            Some(StorageKeyPatternId::LooksLikeSession)
        );
        assert_eq!(
            classify_storage_key("user_ssn"),
            Some(StorageKeyPatternId::LooksLikePii)
        );
        assert_eq!(classify_storage_key("user_pref_color"), None);
    }

    #[test]
    fn classify_storage_key_first_match_wins_credential_over_token() {
        // `api_key_token` matches BOTH credential (`api_key`) and token
        // (`token`). First-match-wins puts credential first.
        assert_eq!(
            classify_storage_key("api_key_token"),
            Some(StorageKeyPatternId::LooksLikeCredential)
        );
    }

    #[test]
    fn classify_storage_key_first_match_wins_token_over_session() {
        // `session_token` matches BOTH token and session. Per the §7.1
        // dispatch order (credential -> token -> session -> pii) token
        // wins.
        assert_eq!(
            classify_storage_key("session_token"),
            Some(StorageKeyPatternId::LooksLikeToken)
        );
    }

    #[test]
    fn classify_storage_key_first_match_wins_session_over_pii() {
        // `session_ssn` matches BOTH session and pii. Per the §7.1
        // dispatch order session wins over pii.
        assert_eq!(
            classify_storage_key("session_ssn"),
            Some(StorageKeyPatternId::LooksLikeSession)
        );
    }
}
