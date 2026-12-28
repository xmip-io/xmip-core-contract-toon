//! The tokens of a TOON line: a key, a quoted or bare scalar, and the
//! delimited values of a row or an inline array. The document walk is in
//! `toon`; this file reads one piece of text at a time and says where it
//! stopped. Each piece is a view of the line, and an offset is where a view
//! begins in it.

use serde_json::{Number, Value};

use crate::toon::{Line, Malformed, fail};

/// `key` and what follows it, which starts with `:` or `[`.
pub(crate) fn key<'a>(text: &'a str, line: Line<'_>) -> Result<(String, &'a str), Malformed> {
    if text.starts_with('"') {
        let (inner, after) =
            quoted(text).ok_or_else(|| fail(line, 0, "the key's quote never closes"))?;
        let key = unescape(inner, line, 0)?;
        return if after.starts_with([':', '[']) {
            Ok((key, after))
        } else {
            Err(fail(
                line,
                offset_of(text, after),
                "expected : or [ after the key",
            ))
        };
    }
    let (key, after) = text
        .find([':', '['])
        .and_then(|end| text.split_at_checked(end))
        .ok_or_else(|| fail(line, 0, "expected key: value"))?;
    let key = key.trim();
    if key.is_empty() {
        return Err(fail(line, 0, "the key is empty"));
    }
    Ok((key.to_string(), after))
}

pub(crate) fn is_field(text: &str) -> bool {
    if text.starts_with('"') {
        return quoted(text).is_some_and(|(_, after)| after.starts_with([':', '[']));
    }
    text.split_once([':', '['])
        .is_some_and(|(key, _)| !key.trim().is_empty())
}

/// The index of the quote that closes the string starting at `text[0]`.
pub(crate) fn closing_quote(text: &str) -> Option<usize> {
    let mut escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        match character {
            '\\' if !escaped => escaped = true,
            '"' if !escaped => return Some(index),
            _ => escaped = false,
        }
    }
    None
}

/// What lies between the quote `text` opens with and the quote that closes
/// it, and what follows the closing quote; `None` where it never closes.
fn quoted(text: &str) -> Option<(&str, &str)> {
    let (opened, closed) = text.split_at_checked(closing_quote(text)?)?;
    Some((opened.strip_prefix('"')?, closed.strip_prefix('"')?))
}

/// Where `rest`, a view that ends where `whole` does, begins in `whole`.
pub(crate) const fn offset_of(whole: &str, rest: &str) -> usize {
    whole.len().saturating_sub(rest.len())
}

/// `whole` up to where `rest`, a view that ends where it does, begins.
pub(crate) fn before<'a>(whole: &'a str, rest: &str) -> &'a str {
    whole.get(..offset_of(whole, rest)).unwrap_or_default()
}

/// The text of a quoted string, `inner` being what lies between its quotes,
/// escapes resolved: each run up to a backslash is copied whole.
///
/// # Errors
/// An escape TOON does not know, placed at `offset` on `line`.
pub(crate) fn unescape(inner: &str, line: Line<'_>, offset: usize) -> Result<String, Malformed> {
    let mut out = String::with_capacity(inner.len());
    let mut rest = inner;
    while let Some((run, escaped)) = rest.split_once('\\') {
        out.push_str(run);
        let mut chars = escaped.chars();
        out.push(match chars.next() {
            Some('"') => '"',
            Some('\\') => '\\',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            other => {
                let message = format!("unknown escape \\{}", other.unwrap_or(' '));
                return Err(fail(line, offset, message));
            }
        });
        rest = chars.as_str();
    }
    out.push_str(rest);
    Ok(out)
}

/// One value as written: quoted text, a keyword, a number, or bare text.
pub(crate) fn primitive(text: &str, line: Line<'_>, offset: usize) -> Result<Value, Malformed> {
    if text.starts_with('"') {
        let (inner, after) =
            quoted(text).ok_or_else(|| fail(line, offset, "the quote never closes"))?;
        if !after.trim().is_empty() {
            let at = offset.saturating_add(offset_of(text, after));
            return Err(fail(line, at, "content after the closing quote"));
        }
        return unescape(inner, line, offset).map(Value::String);
    }
    Ok(match text {
        "null" => Value::Null,
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        number if is_number(number) => number
            .parse::<i64>()
            .map(Number::from)
            .ok()
            .or_else(|| number.parse::<u64>().map(Number::from).ok())
            .or_else(|| number.parse::<f64>().ok().and_then(Number::from_f64))
            .map_or_else(|| Value::String(number.to_string()), Value::Number),
        other => Value::String(other.to_string()),
    })
}

/// The JSON number grammar, which is what an unquoted number must satisfy.
pub(crate) fn is_number(text: &str) -> bool {
    let rest = text.trim_prefix('-');
    // One 0, or a digit from 1 to 9 and any digits after it.
    let rest = if let Some(after) = rest.strip_prefix('0') {
        after
    } else if rest.starts_with(|c: char| c.is_ascii_digit()) {
        rest.trim_start_matches(|c: char| c.is_ascii_digit())
    } else {
        return false;
    };
    let rest = match rest.strip_prefix('.') {
        Some(fraction) => match digits(fraction) {
            Some(after) => after,
            None => return false,
        },
        None => rest,
    };
    let rest = match rest.strip_prefix(['e', 'E']) {
        Some(exponent) => match digits(exponent.trim_prefix(['+', '-'])) {
            Some(after) => after,
            None => return false,
        },
        None => rest,
    };
    rest.is_empty()
}

/// What follows the digits `text` opens with, where it opens with one.
fn digits(text: &str) -> Option<&str> {
    let after = text.trim_start_matches(|c: char| c.is_ascii_digit());
    (after.len() < text.len()).then_some(after)
}

/// The delimited values of an inline array or a table row, the whitespace
/// about each taken off — a tab only where it does not delimit, so an empty
/// value between two tabs is one.
pub(crate) fn split(text: &str, delimiter: char, line: Line<'_>) -> Result<Vec<Value>, Malformed> {
    let mut values = Vec::new();
    let mut rest = text;
    let blank = |c: char| c.is_whitespace() && c != delimiter;
    loop {
        let value = rest.trim_start_matches(blank);
        let start = offset_of(text, value);
        // What follows the value: its delimiter and the values after it, or
        // nothing.
        let end = if value.starts_with('"') {
            let (_, closed) =
                quoted(value).ok_or_else(|| fail(line, start, "the quote never closes"))?;
            let after = closed.trim_start_matches(blank);
            if !(after.is_empty() || after.starts_with(delimiter)) {
                let at = offset_of(text, closed);
                return Err(fail(line, at, "content after the closing quote"));
            }
            after
        } else {
            value
                .find(delimiter)
                .and_then(|at| value.get(at..))
                .unwrap_or_default()
        };
        values.push(primitive(before(value, end).trim(), line, start)?);
        match end.strip_prefix(delimiter) {
            Some(next) => rest = next,
            None => return Ok(values),
        }
    }
}
