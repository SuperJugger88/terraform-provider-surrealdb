//! SurrealQL text helpers. Everything user-controlled that is not an explicit
//! raw SurrealQL fragment goes through [`ident`] or [`lit`].

use std::fmt::Write;

/// Backtick-quoted identifier (namespace, database, table, user, ... names).
pub fn ident(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('`');
    for c in s.chars() {
        if matches!(c, '`' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('`');
    out
}

/// Single-quoted string literal.
pub fn lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

/// `[A-Za-z0-9_]+` segments joined by `::`, e.g. `util::slugify`.
pub fn is_path_name(s: &str) -> bool {
    !s.is_empty()
        && s.split("::").all(|seg| {
            !seg.is_empty() && seg.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ident_escapes_backtick_and_backslash() {
        assert_eq!(ident("a`b\\c"), "`a\\`b\\\\c`");
    }

    #[test]
    fn lit_escapes_quote_and_control() {
        assert_eq!(lit("it's\n\u{1}"), "'it\\'s\\n\\u{1}'");
    }

    #[test]
    fn path_names() {
        assert!(is_path_name("a::b_1"));
        assert!(!is_path_name("a::"));
        assert!(!is_path_name("a b"));
        assert!(!is_path_name(""));
    }
}
