//! Message templates: numbered placeholders filled with values.

use std::fmt::Display;

/// Replaces the numbered placeholders `{0}`, `{1}`… of a message with `args`.
///
/// Unknown placeholders and stray braces are copied as they are, so a bad
/// translation shows up on screen instead of crashing.
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = String::with_capacity(template.len() + 16 * args.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let arg = after.find('}').and_then(|end| Some((end, args.get(after[..end].parse::<usize>().ok()?)?)));
        match arg {
            Some((end, value)) => {
                out.push_str(&value.to_string());
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}
