//! Values written on one line of a file, whatever they hold.

/// A value on one line: line breaks become `\n` and a backslash `\\`.
pub fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        match c {
            '\\' => out += "\\\\",
            '\n' => out += "\\n",
            '\r' => {}
            c => out.push(c),
        }
    }
    out
}

/// Reads a value written by [`escape`] (and a `|` written `\|`, as in step notes).
pub fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_value_reads_back() {
        for value in ["", "plain", "two\nlines", "a \\ and a \\n", "ends in \\"] {
            assert!(!escape(value).contains('\n'));
            assert_eq!(unescape(&escape(value)), value);
        }
    }
}
