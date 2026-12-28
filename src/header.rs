//! The header a TOON array opens with: how many values it declares, what
//! delimits them and, for a table, the fields they are named by.

use std::collections::HashSet;

use crate::token::{before, unescape};
use crate::toon::{Line, Malformed, fail};

/// An array header: `[N]`, `[#N]`, `[N|]`, `[N]{f1,f2}`, followed by `:`.
pub(crate) struct Header {
    pub(crate) count: usize,
    pub(crate) delimiter: char,
    pub(crate) fields: Option<Vec<String>>,
}

impl Header {
    /// Read the header at the start of `text` and give back what follows the
    /// colon, trimmed of all whitespace but its delimiter.
    pub(crate) fn parse<'a>(
        text: &'a str,
        line: Line<'_>,
        offset: usize,
    ) -> Result<(Self, &'a str), Malformed> {
        let inner = text
            .strip_prefix('[')
            .ok_or_else(|| fail(line, offset, "expected ["))?;
        let inner = inner.trim_prefix('#');
        let rest = inner.trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = before(inner, rest);
        #[expect(
            clippy::map_err_ignore,
            reason = "no digits or too many, the refusal is the same: no length it can hold"
        )]
        let count: usize = digits.parse().map_err(|_| {
            fail(
                line,
                offset.saturating_add(1),
                "expected the array's length",
            )
        })?;
        let (delimiter, rest) = ['\t', '|']
            .into_iter()
            .find_map(|delimiter| Some((delimiter, rest.strip_prefix(delimiter)?)))
            .unwrap_or((',', rest));
        let mut rest = rest.strip_prefix(']').ok_or_else(|| {
            let at = offset.saturating_add(digits.len()).saturating_add(1);
            fail(line, at, "expected ] after the length")
        })?;
        let mut fields = None;
        if let Some(inside) = rest.strip_prefix('{') {
            let (names, after) = inside
                .split_once('}')
                .ok_or_else(|| fail(line, offset, "the field list is not closed with }"))?;
            // A quoted name with an escape TOON does not know is kept as
            // written, quotes and all.
            let names = names
                .split(delimiter)
                .map(str::trim)
                .map(|name| {
                    name.strip_circumfix('"', '"')
                        .and_then(|inner| unescape(inner, line, offset).ok())
                        .unwrap_or_else(|| name.to_string())
                })
                .collect::<Vec<_>>();
            let mut seen = HashSet::with_capacity(names.len());
            if names.iter().any(|name| !seen.insert(name)) {
                return Err(fail(line, offset, "duplicate table field"));
            }
            fields = Some(names);
            rest = after;
        }
        let rest = rest
            .strip_prefix(':')
            .ok_or_else(|| fail(line, offset, "expected : after the array header"))?;
        Ok((
            Self {
                count,
                delimiter,
                fields,
            },
            rest.trim_matches(|c: char| c.is_whitespace() && c != delimiter),
        ))
    }
}
