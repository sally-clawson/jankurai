//! XPath 1.0 helper layer for mobile-manifest evidence pointers
//! (mobile_app_support_plan.md §7.1 lines 2787-2842).
//!
//! Two responsibilities:
//!
//! 1. **String-literal escaping for attribute values.** XPath 1.0 has no
//!    backslash escape for `'` inside a `'...'` literal or `"` inside a
//!    `"..."` literal. This module's [`escape_string_literal`] picks the
//!    alternate quote style when only one quote class is present and falls
//!    back to the `concat()` workaround when both classes are present (per
//!    §7.1 lines 2818-2834).
//!
//! 2. **Compile-checking caller-supplied XPath expressions** so that the
//!    `FindingBuilder::evidence_redacted(...)` constructor can fail fast at
//!    the detector site rather than producing malformed evidence. The check
//!    is intentionally narrow — well-formedness rather than full semantic
//!    XPath 1.0 evaluation. We do not pull in `libxml2` for a redaction-
//!    contract validator (`crates/jankurai/Cargo.toml` carries no XML dep).
//!
//! The `android:` namespace prefix is pre-bound to
//! `http://schemas.android.com/apk/res/android` (§7.1 lines 2806-2807) so that
//! pointers like `/manifest/uses-permission[@android:name='…']` round-trip
//! through the compile check.

/// The Android XML namespace URI. Bound to the `android:` prefix in every
/// `AndroidManifest.xml`; pre-bound here so caller-supplied XPath expressions
/// using `@android:name` syntax validate without an explicit binding step.
pub const ANDROID_NAMESPACE: &str = "http://schemas.android.com/apk/res/android";

/// The prefix bound to [`ANDROID_NAMESPACE`].
pub const ANDROID_PREFIX: &str = "android";

/// Returns true if the local-name component of `qname` is a valid NCName
/// start char (XPath 1.0 / XML 1.0 NCName, simplified to letters, `_`).
fn is_ncname_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

/// Returns true if `b` is a valid NCName continuation character (XML 1.0
/// NCName, simplified to letters, digits, `_`, `-`, `.`).
fn is_ncname_cont(b: u8) -> bool {
    is_ncname_start(b) || b.is_ascii_digit() || b == b'-' || b == b'.'
}

/// Returns true if `s` is a syntactically valid NCName (no colons).
fn is_ncname(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    if !is_ncname_start(bytes[0]) {
        return false;
    }
    bytes[1..].iter().all(|b| is_ncname_cont(*b))
}

/// Returns true if `s` is a syntactically valid QName: either an NCName or
/// `prefix:local` where both halves are NCNames.
fn is_qname(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    match s.split_once(':') {
        None => is_ncname(s),
        Some((prefix, local)) => is_ncname(prefix) && is_ncname(local),
    }
}

/// Errors emitted by [`compile_check`]. Carried in
/// `finding_builder::EvidenceError::XpathInvalid` so detector callers can
/// distinguish "bad pointer grammar" from other validation failures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XPathError {
    /// Empty expression.
    Empty,
    /// Predicate brackets do not balance.
    UnbalancedBrackets,
    /// String literal (single- or double-quoted) is not terminated.
    UnterminatedLiteral,
    /// A QName component is not a valid NCName (or contains > 1 `:`).
    InvalidQName(String),
    /// A namespace prefix is referenced but not pre-bound. Only `android` is
    /// pre-bound; any other prefix is treated as unbound.
    UnboundNamespacePrefix(String),
    /// A path step is malformed (e.g. starts with a digit, contains an
    /// unexpected operator, or has an empty step between two `/`).
    MalformedStep(String),
}

impl std::fmt::Display for XPathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            XPathError::Empty => write!(f, "xpath expression is empty"),
            XPathError::UnbalancedBrackets => {
                write!(f, "xpath expression has unbalanced predicate brackets")
            }
            XPathError::UnterminatedLiteral => {
                write!(f, "xpath expression has unterminated string literal")
            }
            XPathError::InvalidQName(s) => write!(f, "xpath qname {s:?} is not a valid NCName"),
            XPathError::UnboundNamespacePrefix(p) => write!(
                f,
                "xpath namespace prefix {p:?} is not pre-bound (only `android` is)"
            ),
            XPathError::MalformedStep(s) => write!(f, "xpath step {s:?} is malformed"),
        }
    }
}

impl std::error::Error for XPathError {}

/// Compile-check a caller-supplied XPath 1.0 expression.
///
/// Validates:
/// - non-empty
/// - balanced predicate brackets `[` `]`
/// - balanced parentheses `(` `)`
/// - terminated string literals (`'…'` or `"…"`)
/// - every QName outside a literal is a valid NCName (or `prefix:local`)
/// - every namespace prefix is pre-bound (only `android` is)
/// - path steps separate by `/` and contain no empty steps (except for the
///   leading `/` which indicates an absolute path)
///
/// This is a **well-formedness** check, not a semantic XPath evaluator.
/// Per §7.1 lines 2840-2842 the goal is "fail fast at the detector site
/// rather than producing malformed evidence."
pub fn compile_check(expr: &str) -> Result<(), XPathError> {
    if expr.trim().is_empty() {
        return Err(XPathError::Empty);
    }

    // Pass 1: structural scan — bracket / paren / literal balance, with QName
    // and prefix collection outside literals.
    let bytes = expr.as_bytes();
    let mut i = 0;
    let mut bracket_depth: i32 = 0;
    let mut paren_depth: i32 = 0;
    let mut last_was_slash = false;
    let mut at_start = true; // True before we've consumed any non-/ token.

    while i < bytes.len() {
        let b = bytes[i];
        match b {
            b'\'' | b'"' => {
                // Skip over the literal. No escape mechanism in XPath 1.0;
                // the literal ends at the next matching quote.
                let quote = b;
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] != quote {
                    j += 1;
                }
                if j >= bytes.len() {
                    return Err(XPathError::UnterminatedLiteral);
                }
                i = j + 1;
                last_was_slash = false;
                at_start = false;
            }
            b'[' => {
                bracket_depth += 1;
                i += 1;
                last_was_slash = false;
                at_start = false;
            }
            b']' => {
                bracket_depth -= 1;
                if bracket_depth < 0 {
                    return Err(XPathError::UnbalancedBrackets);
                }
                i += 1;
                last_was_slash = false;
                at_start = false;
            }
            b'(' => {
                paren_depth += 1;
                i += 1;
                last_was_slash = false;
                at_start = false;
            }
            b')' => {
                paren_depth -= 1;
                if paren_depth < 0 {
                    return Err(XPathError::UnbalancedBrackets);
                }
                i += 1;
                last_was_slash = false;
                at_start = false;
            }
            b'/' => {
                // Double-slash `//` (descendant-or-self) is fine. A bare `/`
                // followed by another `/` only when used as `//`. Empty steps
                // like `/manifest//uses-permission//` are tolerated; only an
                // outright `///` triple is malformed.
                if last_was_slash {
                    // Must be the second slash of `//`. A third in a row would
                    // be malformed.
                    let next = bytes.get(i + 1).copied().unwrap_or(0);
                    if next == b'/' {
                        return Err(XPathError::MalformedStep("//".into()));
                    }
                    last_was_slash = false;
                } else {
                    last_was_slash = true;
                }
                i += 1;
                at_start = false;
            }
            b'@' => {
                // Attribute axis abbreviation. Skip the `@`, then consume a
                // QName.
                i += 1;
                let start = i;
                while i < bytes.len() && (is_ncname_cont(bytes[i]) || bytes[i] == b':') {
                    i += 1;
                }
                // Wildcard `@*` is permitted.
                if i == start && bytes.get(start).copied() == Some(b'*') {
                    i += 1;
                    last_was_slash = false;
                    at_start = false;
                    continue;
                }
                if i == start {
                    return Err(XPathError::MalformedStep("@".into()));
                }
                let qname = &expr[start..i];
                validate_qname(qname)?;
                last_was_slash = false;
                at_start = false;
            }
            b'*' => {
                // Wildcard step.
                i += 1;
                last_was_slash = false;
                at_start = false;
            }
            b' ' | b'\t' | b'\n' | b'\r' => {
                i += 1;
            }
            b'=' | b'!' | b'<' | b'>' | b',' | b'+' | b'-' | b'|' => {
                // Operator characters inside predicates. Outside a predicate
                // (bracket_depth == 0) they're suspicious unless inside a
                // function call (paren_depth > 0). Accept them in either
                // context — full operator validation is out of scope.
                i += 1;
                last_was_slash = false;
                at_start = false;
            }
            _ => {
                // Try to consume a QName / function-name / axis specifier.
                if !is_ncname_start(b) && !b.is_ascii_digit() {
                    return Err(XPathError::MalformedStep(format!(
                        "unexpected character {:?}",
                        b as char
                    )));
                }
                let start = i;
                while i < bytes.len() && (is_ncname_cont(bytes[i]) || bytes[i] == b':') {
                    i += 1;
                }
                let token = &expr[start..i];
                // Check for axis specifier `axis::nodetest` syntax.
                if let Some(rest) = expr[i..].strip_prefix("::") {
                    // Consume the `::`, then loop will pick up the node test.
                    let _ = rest;
                    i += 2;
                    last_was_slash = false;
                    at_start = false;
                    continue;
                }
                // Numeric literal? Skip qname validation entirely.
                let first_byte = token.as_bytes()[0];
                if first_byte.is_ascii_digit() {
                    last_was_slash = false;
                    at_start = false;
                    continue;
                }
                // Function call? Peek at the next non-space char.
                let mut k = i;
                while k < bytes.len() && (bytes[k] == b' ' || bytes[k] == b'\t') {
                    k += 1;
                }
                if k < bytes.len() && bytes[k] == b'(' {
                    // Function name. Validate as QName (some functions use
                    // namespace prefixes; we accept `android:foo()`).
                    validate_qname(token)?;
                    last_was_slash = false;
                    at_start = false;
                    continue;
                }
                // Plain QName as a node test.
                validate_qname(token)?;
                last_was_slash = false;
                at_start = false;
            }
        }
    }

    if bracket_depth != 0 || paren_depth != 0 {
        return Err(XPathError::UnbalancedBrackets);
    }

    // If the whole expression was just a leading `/`, that's still an absolute
    // empty location path — accept it (matches `/`, the document root).
    let _ = at_start;

    Ok(())
}

fn validate_qname(qname: &str) -> Result<(), XPathError> {
    if !is_qname(qname) {
        return Err(XPathError::InvalidQName(qname.into()));
    }
    if let Some((prefix, _)) = qname.split_once(':') {
        if prefix != ANDROID_PREFIX {
            return Err(XPathError::UnboundNamespacePrefix(prefix.into()));
        }
    }
    Ok(())
}

/// Emit an XPath 1.0 string literal that matches `value` exactly.
///
/// Per §7.1 lines 2818-2834 there is no escape mechanism inside XPath 1.0
/// string literals. The strategy is:
///
/// - If `value` contains no `'`, emit `'<value>'`.
/// - Else if `value` contains no `"`, emit `"<value>"` (alternate quoting).
/// - Else use the `concat()` workaround: split the string on `'` boundaries,
///   emit each non-empty fragment as a `'…'` literal, and emit each `'` as
///   the double-quoted literal `"'"`. Pass all pieces to `concat()` in order.
///
/// The §7.1 worked example from the bead notes:
///
/// ```text
/// input:  key with 'mixed' and "quotes"
/// output: concat('key with ', "'", 'mixed', "'", ' and "quotes"')
/// ```
///
/// Round-trips through any XPath 1.0 evaluator that treats `concat()` as
/// string concatenation (i.e. all of them).
pub fn escape_string_literal(value: &str) -> String {
    let has_single = value.contains('\'');
    let has_double = value.contains('"');

    if !has_single {
        return format!("'{value}'");
    }
    if !has_double {
        return format!("\"{value}\"");
    }

    // Mixed-quote case. Split on `'` and intersperse `"'"` separators.
    let mut parts: Vec<String> = Vec::new();
    let mut buf = String::new();
    for ch in value.chars() {
        if ch == '\'' {
            if !buf.is_empty() {
                parts.push(format!("'{buf}'"));
                buf.clear();
            }
            parts.push("\"'\"".to_string());
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        parts.push(format!("'{buf}'"));
    }
    format!("concat({})", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compile_check_accepts_simple_absolute_path() {
        assert!(compile_check("/manifest/uses-permission").is_ok());
    }

    #[test]
    fn compile_check_accepts_android_namespaced_attribute() {
        assert!(compile_check(
            "/manifest/uses-permission[@android:name='android.permission.CAMERA']"
        )
        .is_ok());
    }

    #[test]
    fn compile_check_rejects_unbound_namespace() {
        let err = compile_check("/manifest/uses-permission[@notbound:name='x']").unwrap_err();
        assert!(matches!(err, XPathError::UnboundNamespacePrefix(_)));
    }

    #[test]
    fn compile_check_rejects_unbalanced_brackets() {
        assert!(matches!(
            compile_check("/manifest/uses-permission[@android:name='x'"),
            Err(XPathError::UnbalancedBrackets) | Err(XPathError::UnterminatedLiteral)
        ));
    }

    #[test]
    fn compile_check_rejects_empty() {
        assert_eq!(compile_check(""), Err(XPathError::Empty));
        assert_eq!(compile_check("   "), Err(XPathError::Empty));
    }

    #[test]
    fn escape_single_quote_inside_value_picks_double_quoted_form() {
        assert_eq!(
            escape_string_literal("O'Brien.example"),
            "\"O'Brien.example\""
        );
    }

    #[test]
    fn escape_double_quote_inside_value_picks_single_quoted_form() {
        assert_eq!(
            escape_string_literal(r#"foo "bar" baz"#),
            r#"'foo "bar" baz'"#
        );
    }

    #[test]
    fn escape_plain_value_picks_single_quoted_form() {
        assert_eq!(escape_string_literal("plain"), "'plain'");
    }

    #[test]
    fn escape_mixed_quotes_uses_concat_workaround_per_7_1_example() {
        // Exact worked example from jk-369.4 bead notes / §7.1 lines 2962-2978.
        let input = "key with 'mixed' and \"quotes\"";
        let expected = r#"concat('key with ', "'", 'mixed', "'", ' and "quotes"')"#;
        assert_eq!(escape_string_literal(input), expected);
    }
}
